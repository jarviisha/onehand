//! A tool's diff: the lines it changed, their path, and the rows they draw as.

use super::*;
use crate::controls::Short as _;

/// A diff's rows as the lines they would be in a file: a new file's as its
/// own content. Several files' each follow a line naming the file.
pub(super) fn diff_text(t: &ToolItem) -> Vec<String> {
    let several = file_count(t) > 1;
    t.call
        .content
        .iter()
        .enumerate()
        .filter_map(|(key, content)| {
            let fresh = matches!(content, ToolContent::Diff { old: None, .. });
            let rows = t.diff_rows.get(&key)?;
            let named = match content {
                ToolContent::Diff { path, .. } if several => Some(format!("+++ {path}")),
                _ => None,
            };
            Some(named.into_iter().chain(rows_text(rows, fresh)))
        })
        .flatten()
        .collect()
}

/// How many files' edits `t` carries, one each.
fn file_count(t: &ToolItem) -> usize {
    t.call
        .content
        .iter()
        .filter(|content| matches!(content, ToolContent::Diff { .. }))
        .count()
}

/// Whether every edit of `t` brought its file into being, so what it hands
/// over is content rather than a diff.
pub(super) fn all_fresh(t: &ToolItem) -> bool {
    t.call
        .content
        .iter()
        .filter(|content| matches!(content, ToolContent::Diff { .. }))
        .all(|content| matches!(content, ToolContent::Diff { old: None, .. }))
}

/// `rows` as what Copy and *Open* hand over: the lines of a unified diff, or
/// a new file's own lines where `fresh`, with no sign before them.
pub(crate) fn rows_text(rows: &[DiffRow], fresh: bool) -> Vec<String> {
    rows.iter()
        .map(|row| match (row, fresh) {
            (DiffRow::Added(l) | DiffRow::Context(l), true) => l.clone(),
            (DiffRow::Context(l), false) => format!(" {l}"),
            (DiffRow::Added(l), false) => format!("+{l}"),
            (DiffRow::Removed(l), _) => format!("-{l}"),
            (DiffRow::Skipped(n), _) => format!("@@ {n} unchanged lines @@"),
        })
        .collect()
}

/// Every edit the step made, one diff after another, in one box.
pub(super) fn diff_detail(
    session: &Entity<ChatSession>,
    t: &ToolItem,
    target: TranscriptItemId,
    text: Vec<String>,
    copy: Option<String>,
    within: Within,
    cx: &App,
) -> gpui::Div {
    let open = session.read(cx).out_is_open(target, 0);
    let key = fold_key(target);
    let changed: usize = t
        .diff_summary
        .iter()
        .map(|(_, plus, minus)| plus + minus)
        .sum();
    // **Offered rather than drawn.** A diff this size is searched and not read,
    // and every line of it is an element in a list that is already virtualising
    // rows for the same reason. A short box draws its first lines whatever the
    // size, and has nothing to put away.
    let short = within == Within::Cluster;
    let large = changed > LARGE_DIFF && !short;
    if large && !open {
        let session = session.clone();
        return plain_box(cx)
            .p_3()
            .font_family(cx.palette().font_family.clone())
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .text_color(cx.palette().muted_foreground)
                    .child(format!("Large diff · {changed} changed lines, not drawn"))
                    .child(div().flex_1())
                    .child(
                        crate::controls::action(("load-diff", key))
                            .quiet(cx)
                            .short()
                            .label("Load diff")
                            .on_click(move |_, _, cx: &mut App| {
                                session.update(cx, |s, cx| {
                                    s.toggle_out(target, 0);
                                    cx.notify();
                                });
                            }),
                    ),
            );
    }

    let root = session.read(cx).chat().root.clone();
    let most = match short {
        true => most_lines(within),
        false => MAX_DIFF_LINES,
    };
    let mut budget = most;
    let mut rows: Vec<gpui::AnyElement> = Vec::new();
    let files = file_count(t);
    let (mut shown, mut heads) = (0, 0);
    for (key, content) in t.call.content.iter().enumerate() {
        let ToolContent::Diff { path, old, .. } = content else {
            continue;
        };
        // A short box's height is its rows', so a file's name is one of them,
        // and none is named with no line under it.
        if short && files > 1 {
            if budget < 2 {
                break;
            }
            budget -= 1;
            heads += 1;
        }
        shown += 1;
        // **A header only where there is more than one file**, and it is the
        // way into the editor: reviewing a diff and wanting to touch it up is
        // one motion, not two. With a single file the row above already names
        // it, and a second copy an inch under the first says nothing twice.
        if files > 1 {
            rows.push(diff_path(session, &root, key, path, cx));
        }
        let hunks = t.diff_rows.get(&key).map(Vec::as_slice).unwrap_or_default();
        rows.extend(onehand_ui::diff_rows(hunks, &mut budget, old.is_none(), cx));
    }
    // What the budget left out is said under the box, counted in the diff's
    // own lines, the file headers not among them.
    let drawn = most - budget - heads;
    // A diff loaded past the large-diff bound can be put away again.
    let head = large.then(|| {
        super::fold_link(session, target, "Put the large diff away", cx)
            .font_family(cx.palette().font_family.clone())
            .into_any_element()
    });
    detail_box(
        DetailBox {
            key,
            head,
            lines: rows,
            // Less the lines that name the files.
            total: text.len().saturating_sub(if files > 1 { files } else { 0 }),
            files_left: files - shown,
            drawn,
            from_end: false,
            short,
            whole: (!text.is_empty()).then(|| {
                (
                    text.join("\n").into(),
                    (!all_fresh(t)).then(|| "diff".into()),
                )
            }),
            copy,
        },
        cx,
    )
}

/// Which file the rows under it belong to, and the way into it.
pub(super) fn diff_path(
    session: &Entity<ChatSession>,
    root: &Path,
    key: usize,
    path: &str,
    cx: &App,
) -> gpui::AnyElement {
    let shown = onehand_core::chat::activity::display_path(root, path);
    // Resolved here, where the project root is known: the Workbench opens
    // whatever path it is handed, and a relative one there resolves against the
    // process working directory.
    let full = onehand_core::editor::resolve_in_root(root, path);
    let session = session.clone();
    div()
        .h_flex()
        .items_center()
        .h(crate::tokens::CONTROL_H)
        .px_3()
        .child(
            onehand_ui::path_link(("diff-path", key), shown, cx).on_click(
                move |_, _, cx: &mut App| {
                    session.update(cx, |_, cx| {
                        cx.emit(crate::chat::session::ChatEvent::OpenFile(full.clone()))
                    });
                },
            ),
        )
        .into_any_element()
}
