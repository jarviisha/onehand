//! A routed program the agent names by its path: seen in the commands it
//! runs, and said in the transcript when the command would have gone to a
//! build host.

use super::{Conn, HostOf};
use crate::host::route::bypass::{named_by_path, Bypass};
use serde_json::Value;

impl Conn {
    /// The routed program the command of `update` names by its path, once
    /// per command, and only once the session is open, so a conversation
    /// loaded back says nothing of its old commands.
    pub(super) fn bypass_in(&mut self, update: &Value) -> Option<Bypass> {
        let routes = self.opts.routes.as_ref().filter(|_| self.ready)?;
        let id = update.get("toolCallId").and_then(Value::as_str)?;
        let field = |key: &str| update.get(key).and_then(Value::as_str);
        match field("sessionUpdate")? {
            "tool_call" if field("kind") == Some("execute") => {
                self.unsaid.insert(id.to_string());
            }
            "tool_call_update" if self.unsaid.contains(id) => {}
            _ => return None,
        }
        let bypass = command_of(update).and_then(|c| named_by_path(&c, &routes.programs));
        if bypass.is_some() || matches!(field("status"), Some("completed" | "failed")) {
            self.unsaid.remove(id);
        }
        bypass
    }
}

/// What is said of `bypass`, when the command would have gone to a build
/// host as the project stands now: the transcript's notice, and the note
/// the agent's next prompt carries. Free of the connection, which is not
/// shared across the wait.
pub(super) async fn notice(bypass: Bypass, host_of: HostOf) -> Option<(String, String)> {
    let program = bypass.program.clone();
    let host =
        tokio::task::spawn_blocking(move || host_of(&bypass.program, bypass.args.as_deref()))
            .await
            .ok()??;
    let notice = format!(
        "`{program}` named by its path skips onehand's routing: this command runs on this \
         machine, not on {host}"
    );
    Some((notice, agent_note(&program, &host)))
}

/// How the agent's note begins and ends, to know it again when the agent
/// plays the person's message back.
const NOTE_HEAD: &str = "onehand: earlier, `";
const NOTE_TAIL: &str = "for the folder on the Builds chip.";

/// `text`, a user message the agent plays back, without the note onehand
/// added to it; `None` when the note was all of it.
pub(super) fn without_note(text: String) -> Option<String> {
    let Some(at) = text.rfind(NOTE_HEAD) else {
        return Some(text);
    };
    if !text.ends_with(NOTE_TAIL) {
        return Some(text);
    }
    let kept = text[..at].trim_end();
    (!kept.is_empty()).then(|| kept.to_string())
}

/// What the agent is told of `program` run by its path, where its folder
/// builds on `host`: to name it plainly, or to ask the person for this
/// machine.
pub(super) fn agent_note(program: &str, host: &str) -> String {
    format!(
        "onehand: earlier, `{program}` was run by its path, so it built on this machine \
         instead of {host}, where this folder builds. Run `{program}` by its plain name. If \
         this work must build on this machine, ask the person to pin This machine for the \
         folder on the Builds chip."
    )
}

/// The command line a tool call runs: the agent's own words when it gives
/// them, a line or a program and its arguments, else its title.
fn command_of(update: &Value) -> Option<String> {
    let given = update
        .get("rawInput")
        .and_then(|input| input.get("command"));
    match given {
        Some(Value::String(line)) => Some(line.clone()),
        Some(Value::Array(words)) => Some(
            words
                .iter()
                .filter_map(Value::as_str)
                .map(|word| match word.contains(char::is_whitespace) {
                    true => format!("'{word}'"),
                    false => word.to_string(),
                })
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => update
            .get("title")
            .and_then(Value::as_str)
            .map(String::from),
    }
}
