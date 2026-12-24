//! What changed in a file, drawn: a diff's lines, and how many it added and
//! removed.

use crate::{Layout as _, Paint as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, Div, IntoElement as _, ParentElement as _, Styled as _, div};
use onehand_core::diff::{Row as DiffRow, numbers};

/// What a line longer than its box does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LongLine {
    /// It runs on, for a box that scrolls sideways.
    RunsOn,
    /// It wraps under its own start, for a box read down in a narrow dock,
    /// and is cut past [`WRAPPED_MOST`].
    Wraps,
}

/// The characters of a line that wraps which are drawn: a file written on one
/// line would else be laid out whole as a single row.
const WRAPPED_MOST: usize = 2000;

/// `line` as it is drawn where it wraps.
fn wrapped(line: &str) -> String {
    match line.char_indices().nth(WRAPPED_MOST) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.to_string(),
    }
}

/// One diff, a row per line, as [`diff_row`] draws each.
///
/// `budget` is the lines still to draw, less what this drew: several files
/// share one.
pub fn diff_rows(hunks: &[DiffRow], budget: &mut usize, fresh: bool, cx: &App) -> Vec<AnyElement> {
    let drawn: Vec<AnyElement> = hunks
        .iter()
        .zip(numbers(hunks))
        .take(*budget)
        .map(|(line, number)| diff_row(line, number, fresh, LongLine::RunsOn, cx))
        .collect();
    *budget -= drawn.len();
    drawn
}

/// One line of a diff: a muted line number, the sign, and the text, an added
/// or removed line on a fill of its state's hue.
///
/// `number` is the line's in the file as it is now, so a removed line has
/// none ([`numbers`]).
///
/// `fresh` is a file the edit brought into being: its content, numbered, with
/// no fill and no sign, since every line of it is new and marking each one
/// says nothing.
///
/// The box it lies in sets its face, and the size of all but a skipped run's
/// line.
pub fn diff_row(
    line: &DiffRow,
    number: Option<usize>,
    fresh: bool,
    long: LongLine,
    cx: &App,
) -> AnyElement {
    let status = crate::status_ink(cx);
    let muted = cx.palette().muted_foreground;
    // A changed line's wash: its hue mixed into the well it lies in, one solid
    // step rather than the hue thinned over whatever is under it.
    let wash = |base| crate::tint_over(base, cx.palette().muted, cx.palette().foreground).fill;
    let (sign, ink, text) = match line {
        // A skipped run is a line of its own in meta text: nothing opens
        // it, so it says how much is behind it and takes no fill.
        DiffRow::Skipped(count) => {
            return div()
                .px_3()
                .text_xs()
                .text_color(muted)
                .child(DiffRow::skipped_said(*count))
                .into_any_element();
        }
        DiffRow::Added(l) if fresh => (" ", None, l),
        DiffRow::Added(l) => ("+", Some((status.success, wash(cx.palette().green))), l),
        DiffRow::Removed(l) => ("−", Some((status.danger, wash(cx.palette().red))), l),
        DiffRow::Context(l) => (" ", None, l),
    };
    let text = div()
        .text_color(cx.palette().foreground)
        .map(|words| match long {
            LongLine::RunsOn => words.whitespace_nowrap().child(text.clone()),
            LongLine::Wraps => words.flex_1().min_w_0().child(wrapped(text)),
        });
    div()
        .h_flex()
        .when(long == LongLine::Wraps, |row| row.items_start())
        .px_3()
        .when_some(ink, |row, (_, fill)| row.bg(fill))
        .child(
            div()
                .w_12()
                .flex_none()
                .pr_3()
                .text_right()
                .text_color(muted)
                .child(number.map(|n| n.to_string()).unwrap_or_default()),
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
        .child(text)
        .into_any_element()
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
