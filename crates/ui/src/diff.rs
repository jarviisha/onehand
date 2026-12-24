//! What changed in a file, drawn: a diff's lines, and how many it added and
//! removed.

use crate::{Layout as _, Paint as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, Div, IntoElement as _, ParentElement as _, Styled as _, div};
use onehand_core::diff::Row as DiffRow;

/// One diff, a row per line: a muted line number, the sign, and the text,
/// added and removed lines on a fill of their state's hue.
///
/// The number is the line's in the file as it is now, so a removed line has
/// none and a skipped run moves the count on by what it skipped.
///
/// `fresh` is a file the edit brought into being: its content, numbered, with
/// no fill and no sign, since every line of it is new and marking each one
/// says nothing.
///
/// `budget` is the lines still to draw, less what this drew: several files
/// share one. The box they lie in sets their face, and the size of all but a
/// skipped run's line.
pub fn diff_rows(hunks: &[DiffRow], budget: &mut usize, fresh: bool, cx: &App) -> Vec<AnyElement> {
    let status = crate::status_ink(cx);
    let muted = cx.palette().muted_foreground;
    // A changed line's wash: its hue mixed into the well it lies in, one solid
    // step rather than the hue thinned over whatever is under it.
    let wash = |base| crate::tint_over(base, cx.palette().muted, cx.palette().foreground).fill;
    let (added, removed) = (wash(cx.palette().green), wash(cx.palette().red));
    let mut out = Vec::new();
    let mut number = 1usize;
    for line in hunks {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let (sign, ink, text) = match line {
            // A skipped run is a line of its own in meta text: nothing opens
            // it, so it says how much is behind it and takes no fill.
            DiffRow::Skipped(count) => {
                out.push(
                    div()
                        .px_3()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("{count} unchanged lines"))
                        .into_any_element(),
                );
                number += count;
                continue;
            }
            DiffRow::Added(l) if fresh => (" ", None, l),
            DiffRow::Added(l) => ("+", Some((status.success, added)), l),
            DiffRow::Removed(l) => ("−", Some((status.danger, removed)), l),
            DiffRow::Context(l) => (" ", None, l),
        };
        let shown = (!matches!(line, DiffRow::Removed(_))).then(|| {
            number += 1;
            (number - 1).to_string()
        });
        out.push(
            div()
                .h_flex()
                .px_3()
                .when_some(ink, |row, (_, fill)| row.bg(fill))
                .child(
                    div()
                        .w_12()
                        .flex_none()
                        .pr_3()
                        .text_right()
                        .text_color(muted)
                        .child(shown.unwrap_or_default()),
                )
                .when(!fresh, |row| {
                    row.child(
                        div()
                            .w_4()
                            .flex_none()
                            .text_color(ink.map_or(muted, |(ink, _)| ink))
                            .child(sign),
                    )
                })
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_color(cx.palette().foreground)
                        .child(text.clone()),
                )
                .into_any_element(),
        );
    }
    out
}

/// The lines a change added and removed, mono and each side in the ink it
/// means.
///
/// `None` where nothing changed, and **`−0` is never drawn**, which colour is
/// what forces: a zero set in the ink that means "this went" is the colour of a
/// loss that did not happen. The text size is the caller's, since the rows it
/// lands on are not all at one size.
pub fn line_counts(added: usize, removed: usize, cx: &App) -> Option<Div> {
    if added == 0 && removed == 0 {
        return None;
    }
    let status = crate::status_ink(cx);
    Some(
        div()
            .h_flex()
            .items_center()
            .gap_1()
            .flex_none()
            .whitespace_nowrap()
            .font_family(cx.palette().mono_font_family.clone())
            .children(side("+", added).map(|words| div().text_color(status.success).child(words)))
            .children(side("−", removed).map(|words| div().text_color(status.danger).child(words))),
    )
}

/// One side's count as it is said, nothing for a side with no lines.
fn side(sign: &str, lines: usize) -> Option<String> {
    (lines > 0).then(|| format!("{sign}{lines}"))
}

#[cfg(test)]
mod tests;
