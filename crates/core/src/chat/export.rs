//! Rendering a conversation to a Markdown document.
//!
//! It reads the whole conversation and draws nothing, so it lives with the
//! model: an export that dropped a block in one front end and not another would
//! be the same bug reported twice.

use crate::acp::ToolContent;
use crate::chat::model::{Chat, ChatItem};

/// Render the whole conversation (history + live) to a Markdown document.
pub fn export_markdown(chat: &Chat) -> String {
    let mut out = String::new();
    out.push_str("# onehand conversation\n\n");
    if chat.earlier().is_some() {
        out.push_str("_Earlier messages of this conversation are not in this file._\n\n");
    }
    push_items(&mut out, chat, chat.history.iter().chain(chat.items.iter()));
    out
}

fn push_items<'a>(out: &mut String, chat: &Chat, items: impl Iterator<Item = &'a ChatItem>) {
    for item in items {
        match item {
            // onehand's own note to the agent: not the person's words.
            ChatItem::User(u) if u.note => {
                out.push_str(&format!("> {}\n\n", u.text.replace('\n', "\n> ")));
            }
            ChatItem::User(u) => {
                out.push_str("## You\n\n");
                out.push_str(&u.text);
                for attachment in &u.attachments {
                    out.push_str(&format!("\n\n_📎 {}_", attachment.path.display()));
                }
                out.push_str("\n\n");
            }
            ChatItem::Agent(md) => {
                out.push_str("## Agent\n\n");
                out.push_str(&md.source);
                out.push_str("\n\n");
            }
            ChatItem::Thought(th) => {
                out.push_str("> _thinking_ ");
                out.push_str(&th.md.source.replace('\n', " "));
                out.push_str("\n\n");
            }
            ChatItem::Tool(t) => {
                let tc = &t.call;
                out.push_str(&format!(
                    "**Tool: {}** ({})\n\n",
                    tc.title,
                    tc.status.as_str()
                ));
                for c in &tc.content {
                    match c {
                        ToolContent::Text(t) => push_fenced(out, "", t),
                        ToolContent::Diff { path, new, .. } => {
                            push_fenced(out, "diff", &format!("# {path}\n{new}"))
                        }
                        ToolContent::Terminal(id) => {
                            let o = chat
                                .terminals
                                .get(id)
                                .map(|v| v.output.as_str())
                                .unwrap_or("");
                            push_fenced(out, "", o)
                        }
                        ToolContent::Image(_) => out.push_str("_(image)_\n\n"),
                    }
                }
            }
            ChatItem::Plan(p) => {
                out.push_str("**Todos**\n\n");
                for e in &p.entries {
                    let mark = match e.status {
                        crate::acp::PlanStatus::Completed => "x",
                        _ => " ",
                    };
                    out.push_str(&format!("- [{mark}] {}\n", e.content));
                }
                out.push('\n');
            }
            ChatItem::Notice { text, .. } => {
                out.push_str(&format!("_{text}_\n\n"));
            }
            ChatItem::Switched(note) => {
                out.push_str(&format!("_{}_\n\n", note.said()));
            }
            ChatItem::Permission(_) | ChatItem::Woke(_) => {}
            // Its steps as a quote under it, so a nested card nests deeper.
            ChatItem::Subagent(card) => {
                out.push_str(&format!(
                    "**Subagent: {}** ({})\n\n",
                    card.name,
                    card.state.as_str()
                ));
                // A line each, so a task of several paragraphs stays one
                // emphasis per line rather than one broken across them.
                if let Some(task) = &card.task {
                    for line in task.lines().filter(|line| !line.trim().is_empty()) {
                        out.push_str(&format!("_{}_\n", line.trim()));
                    }
                    out.push('\n');
                }
                let mut inner = String::new();
                push_items(&mut inner, chat, card.items.iter());
                for line in inner.trim_end().lines() {
                    out.push_str(if line.is_empty() { ">" } else { "> " });
                    out.push_str(line);
                    out.push('\n');
                }
                out.push('\n');
            }
            // Only an answered question is worth exporting — the prompt plus
            // what the user picked, as a one-line Q&A.
            ChatItem::Ask(a) => {
                if let Some(answer) = &a.resolved {
                    out.push_str(&format!("**{}** → {answer}\n\n", a.req.message));
                }
            }
        }
    }
}

/// Append `body` as a fenced code block whose fence is longer than any
/// backtick run *inside* it — tool output containing ``` would otherwise
/// close the fence early and garble the rest of the export.
fn push_fenced(out: &mut String, info: &str, body: &str) {
    let mut longest = 0usize;
    let mut run = 0usize;
    for c in body.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat((longest + 1).max(3));
    out.push_str(&fence);
    out.push_str(info);
    out.push('\n');
    out.push_str(body);
    out.push('\n');
    out.push_str(&fence);
    out.push_str("\n\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::model::UserMsg;

    /// Output holding a fence of its own does not end the block early.
    ///
    /// This is the one piece of arithmetic in the export, and getting it wrong
    /// does not fail loudly: the document still opens, and everything after the
    /// run of backticks inside the block is silently read as prose. A command
    /// that printed a markdown file is enough to trigger it.
    #[test]
    fn a_fence_is_longer_than_any_backtick_run_inside_it() {
        let mut out = String::new();
        push_fenced(&mut out, "text", "before\n````\nafter");
        assert!(
            out.starts_with("`````text\n"),
            "five backticks for a body holding four, got {out:?}"
        );
        assert!(
            out.trim_end().ends_with("`````"),
            "closed at the same width"
        );

        // Nothing unusual inside still gets markdown's ordinary three.
        let mut plain = String::new();
        push_fenced(&mut plain, "", "no fence here");
        assert!(plain.starts_with("```\n"), "got {plain:?}");

        // A run broken by other characters is not one long run.
        let mut split = String::new();
        push_fenced(&mut split, "", "`` x ``");
        assert!(split.starts_with("```\n"), "got {split:?}");
    }

    /// History and live items are one document, in that order.
    #[test]
    fn the_export_runs_history_then_live() {
        let mut chat = Chat::default();
        chat.history = vec![ChatItem::User(UserMsg::text("asked first"))];
        chat.items = vec![ChatItem::User(UserMsg::text("asked second"))];
        let out = export_markdown(&chat);
        let first = out.find("asked first").expect("history is exported");
        let second = out.find("asked second").expect("live items are exported");
        assert!(first < second, "history comes first");
    }

    /// A card is its name and how it ended, with its steps under it.
    #[test]
    fn markdown_export_lists_a_card() {
        use crate::chat::model::{Md, SubagentItem, SubagentState};
        let mut chat = Chat::default();
        chat.items = vec![ChatItem::Subagent(SubagentItem {
            id: "c1".into(),
            name: "explore".into(),
            task: Some("find the loader".into()),
            state: SubagentState::Failed,
            items: vec![ChatItem::Agent(Md::parse("looked in src"))],
            started: None,
            secs: None,
        })];
        let out = export_markdown(&chat);
        assert!(
            out.contains("**Subagent: explore** (failed)"),
            "got {out:?}"
        );
        assert!(out.contains("find the loader"), "got {out:?}");
        assert!(
            out.contains("> ## Agent\n>\n> looked in src"),
            "got {out:?}"
        );
    }
}
