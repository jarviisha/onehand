use super::metrics::{COMMAND_FADE, COMMAND_H, COMMAND_SHARE, LARGE_DIFF, MONO_ADVANCE};
use super::parts::{
    ActivityRow, DetailBox, Object, RowMark, activity_row, command_cut, command_head, detail_box,
    detail_well, line_counts, most_lines, plain_box, row_note, show_all, show_more,
};
use super::{Within, fold_key};
use crate::chat::session::ChatSession;
use crate::controls::Quiet as _;
use crate::tokens::SCROLLBAR_W;
use gpui::StyledImage as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div, rems,
};
use onehand_core::acp::{ToolContent, ToolKind, ToolStatus};
use onehand_core::chat::activity;
use onehand_core::chat::{ToolItem, TranscriptItemId};
use onehand_core::diff::Row as DiffRow;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use std::path::Path;

mod command;
mod diff;
pub(super) use command::{CommandBlock, command_cwd};
use diff::{diff_detail, diff_text};
pub(crate) use diff::{diff_rows, rows_text};

/// Less than a pixel left to scroll is the scroller's rounding, not more text
/// under the fade.
pub(super) const SCROLL_SLACK: gpui::Pixels = gpui::px(1.);

/// Diff lines drawn per tool card, **shared across all its hunks** — a
/// MultiEdit touching twenty files must not cost twenty times the budget.
const MAX_DIFF_LINES: usize = 200;

// ── tool call ───────────────────────────────────────────────────────────────

/// The drawing for a tool's kind, at the head of its row.
fn kind_icon(kind: ToolKind) -> SharedString {
    match kind {
        ToolKind::Read => Icon::File.path(),
        ToolKind::Search => Icon::Search.path(),
        // A pencil on a page: the bundled set has no pencil of any kind.
        ToolKind::Edit => onehand_ui::Icon::SquarePen.path(),
        ToolKind::Delete => Icon::Delete.path(),
        ToolKind::Move => Icon::ArrowRight.path(),
        ToolKind::Execute => Icon::SquareTerminal.path(),
        ToolKind::Fetch => Icon::Globe.path(),
        ToolKind::Think => Icon::Info.path(),
        ToolKind::Other => Icon::Settings2.path(),
    }
}

/// A tool step: one activity row, and what it opens into.
///
/// **One geometry for every kind and every status.** What differs between a
/// read and a command is only the shape of the thing underneath, once somebody
/// has asked for it.
pub(super) fn tool(
    session: &Entity<ChatSession>,
    t: &ToolItem,
    target: TranscriptItemId,
    within: Within,
    cx: &App,
) -> impl IntoElement + use<> {
    let root = session.read(cx).chat().root.clone();
    let presented = activity::presentation(t);
    let opens = t.opens_by_itself();
    let open = session.read(cx).item_is_open(target, opens);
    // **The live stream, while there is one.** A command that is still running
    // has its output in the session's terminal map rather than in the card --
    // the model folds it in at turn end -- so a detail built from the card's
    // own sections alone draws an empty box under a `cargo build` for as long
    // as the build takes, which is exactly when somebody is looking at it.
    let live: Option<&onehand_core::chat::TermView> =
        t.call.content.iter().find_map(|section| match section {
            ToolContent::Terminal(id) => session.read(cx).chat().terminals.get(id),
            _ => None,
        });
    let detail = tool_detail(t, &presented, &root, live, open, most_lines(within));
    let toggle = {
        let session = session.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            session.update(cx, |s, cx| {
                s.toggle_item(target, opens);
                cx.notify();
            });
        }
    };

    // Its turn over, a failure in it is a record rather than an alarm.
    let past = !session.read(cx).chat().in_running_turn(target);
    let row = step_row(
        t,
        &presented,
        &root,
        ("tool", fold_key(target)).into(),
        past,
        cx,
    )
    .fold(detail.is_some().then_some(open));

    div()
        .v_flex()
        .w_full()
        .min_w_0()
        .child(activity_row(row, toggle, cx))
        .children(
            open.then_some(())
                .and(detail)
                .map(|detail| detail_well(detail_frame(session, t, target, detail, within, cx))),
        )
}

/// The ink a step's end words take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StepInk {
    Danger,
    Muted,
}

/// What a settled step says at its row's end, and in what ink: a failure's
/// code, or the word where there is none, in the danger ink while its turn
/// runs (`past` false) and the muted ink after; *stopped* always muted, since
/// nothing went wrong; nothing for a step that ended well or still runs.
pub(super) fn step_end(
    status: ToolStatus,
    exit_code: Option<i32>,
    past: bool,
) -> Option<(String, StepInk)> {
    match status {
        ToolStatus::Failed => Some((
            match exit_code {
                Some(code) => format!("exit {code}"),
                None => "failed".to_string(),
            },
            match past {
                true => StepInk::Muted,
                false => StepInk::Danger,
            },
        )),
        ToolStatus::Stopped => Some(("stopped".to_string(), StepInk::Muted)),
        ToolStatus::Pending | ToolStatus::InProgress | ToolStatus::Completed => None,
    }
}

/// How long a step runs before its row shows its own clock.
const LONG_STEP_SECS: u64 = 10;

/// A tool step's row as it stands, with nothing to open: what was done, to
/// what, and what came of it. A subagent's card draws its steps with it too.
pub(super) fn step_row(
    t: &ToolItem,
    presented: &activity::Presentation,
    root: &Path,
    id: gpui::ElementId,
    // Whether the turn it ran in is over.
    past: bool,
    cx: &App,
) -> ActivityRow {
    let (added, removed) = t
        .diff_summary
        .iter()
        .fold((0, 0), |(a, r), (_, plus, minus)| (a + plus, r + minus));
    let object = match t.call.kind {
        // A command is not a path and must not be split at its last slash.
        ToolKind::Execute => Some(Object::plain(activity::first_line_trunc(
            &presented.subject,
            160,
        ))),
        _ if presented.subject.trim().is_empty() => None,
        _ => Some(Object::path(activity::display_path(
            root,
            &presented.subject,
        ))),
    };

    // **The code where there is one, the word where there is not.** Only a
    // command run through the terminal extension reports a status, so a
    // failure arriving as a plain tool call has nothing but the word -- and
    // printing `failed` over a step that told us it exited 101 throws away the
    // one thing that says *what* went wrong.
    let failure = step_end(t.call.status, t.exit_code, past).map(|(words, ink)| {
        row_note(
            words,
            match ink {
                StepInk::Danger => crate::theme::status_ink(cx).danger,
                StepInk::Muted => cx.palette().muted_foreground,
            },
        )
    });
    // A step that has been going a while says for how long, so a long one
    // does not read as stuck.
    let clock = t
        .running_secs()
        .filter(|secs| *secs >= LONG_STEP_SECS)
        .map(|secs| row_note(onehand_core::duration(secs), cx.palette().muted_foreground));
    let meta = div()
        .flex_none()
        .h_flex()
        .items_center()
        .gap_2()
        .children(clock)
        .children(line_counts(added, removed, cx))
        .children(failure)
        .into_any_element();

    let mut row = ActivityRow::new(
        id,
        RowMark::of(t.call.status),
        kind_icon(t.call.kind),
        presented.verb(t.call.status),
    )
    .object(object)
    .meta(Some(meta));
    // A file that is gone strikes its own name out.
    row.struck = t.call.kind == ToolKind::Delete;
    row
}

/// What a step opens into, chosen by what the step is.
enum Detail {
    /// A command and whatever it printed.
    Command { command: String, output: String },
    /// One or more file edits.
    Diffs,
    /// A list of what was looked at, and how many lines of it were dropped to
    /// keep the box bounded.
    Lines {
        lines: Vec<SharedString>,
        hidden: usize,
        /// Every line, for Copy: the box is bounded, what is copied is not.
        all: String,
    },
    /// A picture the step produced.
    Image(std::sync::Arc<Vec<u8>>),
}

impl Detail {
    /// The whole of what the box holds, as text.
    ///
    /// **What Copy hands over, and why there is a Copy at all.** The rows here
    /// are drawn from plain elements, which the renderer does not let a drag
    /// select -- the one selectable text in the transcript is the agent's prose,
    /// and it is selectable because it goes through a markdown renderer that
    /// owns its own selection. A diff cannot: its three columns are layout, and
    /// running them through that renderer to gain a drag would cost the columns.
    /// So the block answers in whole rather than in part, which is also what
    /// somebody pasting a failure into a bug report wants.
    fn text(&self, rows: &[String]) -> Option<String> {
        match self {
            Self::Command { command, output } => Some(match output.is_empty() {
                true => command.clone(),
                false => format!("{command}\n\n{output}"),
            }),
            Self::Lines { all, .. } => Some(all.clone()),
            Self::Diffs => Some(rows.join("\n")),
            // Bytes are not text, and a clipboard image is a different feature.
            Self::Image(_) => None,
        }
    }
}

///
/// **Read in full only while `open`.** Every card on screen asks this on every
/// frame, closed ones only for whether there is anything to open; redacting all
/// of a long output to answer that was the cost of each frame.
fn tool_detail(
    t: &ToolItem,
    presented: &activity::Presentation,
    root: &Path,
    live: Option<&onehand_core::chat::TermView>,
    open: bool,
    most: usize,
) -> Option<Detail> {
    if t.call.kind == ToolKind::Execute {
        let command = onehand_core::chat::redact(t.call.title.trim());
        if !open {
            return (!command.is_empty()).then(|| Detail::Command {
                command,
                output: String::new(),
            });
        }
        let mut output = t
            .call
            .content
            .iter()
            .filter_map(|c| match c {
                ToolContent::Text(text) => Some(onehand_core::chat::redact(text)),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        // A running command's output is not in its card yet. Appended rather
        // than substituted, since a step can have said something of its own
        // before the terminal it opened started printing.
        if let Some(view) = live.filter(|view| !view.output.is_empty()) {
            if !output.is_empty() {
                output.push('\n');
            }
            output.push_str(&onehand_core::chat::redact(&view.output));
        }
        return (!command.is_empty()).then_some(Detail::Command { command, output });
    }
    if t.call
        .content
        .iter()
        .any(|c| matches!(c, ToolContent::Diff { .. }))
    {
        return Some(Detail::Diffs);
    }
    if let Some(ToolContent::Image(bytes)) = t
        .call
        .content
        .iter()
        .find(|c| matches!(c, ToolContent::Image(_)))
    {
        return Some(Detail::Image(bytes.clone()));
    }
    // A read or a search says what it looked at, one line each — the paths a
    // merged row stands for, or whatever the tool printed back.
    let raw: Vec<&str> = t
        .call
        .content
        .iter()
        .filter_map(|c| match c {
            ToolContent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .flat_map(|text| text.lines())
        .collect();
    if raw.is_empty() {
        let subject = activity::display_path(root, &presented.subject);
        return (!subject.trim().is_empty()).then(|| Detail::Lines {
            all: subject.clone(),
            lines: vec![subject.into()],
            hidden: 0,
        });
    }
    if !open {
        return Some(Detail::Lines {
            lines: Vec::new(),
            hidden: 0,
            all: String::new(),
        });
    }
    // Bounded, and the bound is counted rather than swallowed: a list cut
    // with nothing said is a list claiming the step looked at only that much.
    // Only the lines drawn are redacted for drawing.
    let hidden = raw.len().saturating_sub(most);
    let lines: Vec<SharedString> = raw
        .iter()
        .take(most)
        .map(|line| SharedString::from(onehand_core::chat::redact(line)))
        .collect();
    let all = onehand_core::chat::redact(&raw.join("\n"));
    Some(Detail::Lines { lines, hidden, all })
}

/// The box a row opens into: what the step holds, and a way to copy it.
fn detail_frame(
    session: &Entity<ChatSession>,
    t: &ToolItem,
    target: TranscriptItemId,
    detail: Detail,
    within: Within,
    cx: &App,
) -> gpui::Div {
    let short = within == Within::Cluster;
    let rows = diff_text(t);
    let copy = detail.text(&rows);
    let key = fold_key(target);
    match detail {
        Detail::Command { command, output } => {
            command_detail(session, target, &command, &output, copy, within, cx)
        }
        Detail::Diffs => diff_detail(session, t, target, rows, copy, within, cx),
        Detail::Image(bytes) => plain_box(cx).p_3().map(|well| {
            // A recognised signature is no promise the bytes decode, and gpui
            // draws nothing for an image that fails to; both say so the same way.
            let ink = cx.palette().muted_foreground;
            let unrecognized = format!("[unrecognized image, {} bytes]", bytes.len());
            match session.read(cx).image(&bytes) {
                Some(handle) => {
                    well.child(gpui::img(handle).max_w_full().with_fallback(move || {
                        div()
                            .text_color(ink)
                            .child(unrecognized.clone())
                            .into_any_element()
                    }))
                }
                None => well.text_color(ink).child(unrecognized),
            }
        }),
        // A read or a search opens on what it found first.
        Detail::Lines { lines, hidden, all } => {
            let total = lines.len() + hidden;
            detail_box(
                DetailBox {
                    key,
                    head: None,
                    lines: lines
                        .into_iter()
                        .map(|line| {
                            div()
                                .px_3()
                                .whitespace_nowrap()
                                .text_color(crate::theme::meta_ink(cx))
                                .child(line)
                                .into_any_element()
                        })
                        .collect(),
                    drawn: total - hidden,
                    total,
                    from_end: false,
                    short,
                    files_left: 0,
                    whole: (total > 0).then(|| (all.clone().into(), None)),
                    copy,
                },
                cx,
            )
        }
    }
}

/// A command over a hairline, then what it printed, opened at its end.
///
/// **The end, because that is where an output keeps its point**: the error,
/// the summary line, the prompt coming back. What is above it is a scroll
/// away where the box scrolls, and the whole of it a press on *Open*.
fn command_detail(
    session: &Entity<ChatSession>,
    target: TranscriptItemId,
    command: &str,
    output: &str,
    copy: Option<String>,
    within: Within,
    cx: &App,
) -> gpui::Div {
    let whole = session.read(cx).out_is_open(target, 0);
    let lines: Vec<&str> = output.lines().collect();
    let skipped = lines.len().saturating_sub(most_lines(within));
    let danger = crate::theme::status_ink(cx).danger;
    let key = fold_key(target);
    let head = div()
        .v_flex()
        .gap_1()
        .child(command_head(command, whole, cx))
        .children(command_cut(command).map(|count| {
            fold_link(
                session,
                target,
                match whole {
                    true => "Show less".to_string(),
                    false => show_all(count),
                },
                cx,
            )
        }));
    detail_box(
        DetailBox {
            key,
            head: Some(head.into_any_element()),
            lines: lines[skipped..]
                .iter()
                .map(|line| {
                    // A failure names itself in what it printed, so the ink
                    // follows the words rather than the row.
                    div()
                        .px_3()
                        .whitespace_nowrap()
                        .text_color(match is_error_line(line) {
                            true => danger,
                            false => crate::theme::meta_ink(cx),
                        })
                        .child(line.to_string())
                        .into_any_element()
                })
                .collect(),
            total: lines.len(),
            drawn: lines.len() - skipped,
            from_end: true,
            short: within == Within::Cluster,
            files_left: 0,
            whole: (!output.is_empty()).then(|| (output.to_string().into(), None)),
            copy,
        },
        cx,
    )
}

/// Whether a line of output reports a failure: one that starts with what a
/// failure starts with, or a test marked `FAILED`. A count such as `0 failed`
/// in a passing summary is not one.
pub(super) fn is_error_line(line: &str) -> bool {
    let lower = line.trim_start().to_lowercase();
    ["error", "failed", "fatal", "panic", "assertion", "thread '"]
        .iter()
        .any(|mark| lower.starts_with(mark))
        || line.ends_with(" FAILED")
        || line.contains("result: FAILED")
}

/// The [`show_more`] under a well, opening and closing what it holds back.
fn fold_link(
    session: &Entity<ChatSession>,
    target: TranscriptItemId,
    label: impl Into<SharedString>,
    cx: &App,
) -> gpui::Div {
    let session = session.clone();
    div().h_flex().child(
        show_more(("detail-fold", fold_key(target)), label, cx).on_click(
            move |_, _, cx: &mut App| {
                session.update(cx, |s, cx| {
                    s.toggle_out(target, 0);
                    cx.notify();
                });
            },
        ),
    )
}
