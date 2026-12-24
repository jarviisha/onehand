//! The one box everything a row opens into is drawn in: what a command ran,
//! what a read or a search found, what an edit changed.
//!
//! **Never taller than its cap.** What is past it scrolls inside the box, in
//! both directions, under one bar on each of the box's edges, and the line
//! under the box says how much there is and offers it whole. A box that grew
//! in place pushed the rest of the turn off screen; one that is held to a size
//! keeps the reader where they were.
//!
//! **Inside a cluster's own box it scrolls sideways alone.** There it is the
//! third thing a wheel would have to pass, so it shows a few lines and leaves
//! the rest to the dialog, which shows them at full height.

use super::*;
use crate::chat::transcript::tool::SCROLL_SLACK;

/// How many lines a box shows before it scrolls: the height it is drawn at.
pub(in crate::chat::transcript) const BOX_LINES: usize = 16;
/// How many lines a box draws at most, saying so when it leaves some out.
pub(in crate::chat::transcript) const BOX_MAX_LINES: usize = 400;
/// How many lines a box shows inside a cluster's own: its whole height there.
pub(in crate::chat::transcript) const SHORT_LINES: usize = 10;

/// How many lines a box within `within` draws at most.
pub(in crate::chat::transcript) fn most_lines(within: Within) -> usize {
    match within {
        Within::Cluster => SHORT_LINES,
        Within::Pane | Within::Float => BOX_MAX_LINES,
    }
}
/// How many lines of a command a box shows before cutting it.
const COMMAND_LINES: usize = 4;
/// How long a one-line command runs before it is cut too: about four lines of
/// a box at its usual width.
const COMMAND_CUT_CHARS: usize = 320;

/// What one box holds.
pub(in crate::chat::transcript) struct DetailBox {
    /// Its key, which keeps its scroll offset from frame to frame.
    pub key: usize,
    /// What the step was told to do, over a hairline: a command.
    pub head: Option<gpui::AnyElement>,
    /// One element a line, each carrying its own side padding so a fill can
    /// run the box's whole width.
    pub lines: Vec<gpui::AnyElement>,
    /// How many lines there are in all, the ones not drawn included.
    pub total: usize,
    /// How many of them are drawn, in the same count as `total`.
    pub drawn: usize,
    /// Opened at its end rather than its start: an output's result is its
    /// last lines.
    pub from_end: bool,
    /// Shown at the height of its lines, which are [`SHORT_LINES`] at most,
    /// rather than scrolling down.
    pub short: bool,
    /// How many files' edits it leaves out altogether, which the line under
    /// it counts: nothing drawn names them.
    pub files_left: usize,
    /// What Copy hands over, whole.
    pub copy: Option<String>,
    /// Everything, and the language it is in, for *Open*.
    pub whole: Option<(SharedString, Option<SharedString>)>,
}

/// `detail` in its box, with the line under it where it holds more than shows.
pub(in crate::chat::transcript) fn detail_box(detail: DetailBox, cx: &App) -> gpui::Div {
    let key = detail.key;
    let total = detail.total;
    let drawn = detail.drawn;
    let from_end = detail.from_end;
    let short = detail.short;
    let whole = detail.whole;
    let lines = detail.lines;
    let head = detail.head;
    let copy = detail.copy;
    let has_lines = !lines.is_empty();
    let frame = plain_box(cx)
        .relative()
        .v_flex()
        .children(head.map(|head| {
            div()
                .px_3()
                .pt_2()
                .pb_2()
                .when(has_lines, |head| {
                    head.border_b_1().border_color(cx.palette().border)
                })
                // Clear of Copy in the corner: a control's width in from
                // the bar's.
                .child(
                    div()
                        .mr(SCROLLBAR_W)
                        .pr(crate::tokens::CONTROL_H)
                        .child(head),
                )
        }))
        .when(has_lines, |frame| {
            // At least the box's width, so a line's fill reaches its edge
            // however short the longest line is.
            let lines = div()
                .v_flex()
                .min_w_full()
                .pt_2()
                // A short box keeps its sideways bar's lane from the start:
                // whether it needs one is known a frame late, and a height
                // that follows moves the rows under it.
                .map(|column| match short {
                    true => column.pb(SCROLLBAR_W),
                    false => column.pb_2(),
                })
                .children(lines)
                .into_any_element();
            match short {
                true => frame.child(ShortBody {
                    key,
                    cut: (drawn < total).then_some(from_end),
                    lines,
                }),
                false => frame.child(ScrollBody {
                    key,
                    max_h: DETAIL_OPEN_H,
                    from_end,
                    children: vec![lines],
                }),
            }
        })
        // **Over the corner, clear of the bar**, on the box's own fill so a
        // long first line runs under it rather than through it.
        .children(copy.map(|text| {
            div()
                .absolute()
                .top(TIGHT_GAP)
                .right(SCROLLBAR_W)
                .rounded(cx.palette().radius)
                .bg(cx.palette().muted)
                .child(copy_button(("detail-copy", key), text, "Copy this", cx))
        }));
    let foot = box_words(total, drawn, from_end, detail.files_left).map(|words| {
        div()
            .h_flex()
            .items_center()
            .gap_2()
            .text_xs()
            .text_color(cx.palette().muted_foreground)
            .child(words)
            .children(whole.map(|(text, lang)| {
                crate::controls::action(("detail-open", key))
                    .secondary()
                    .short()
                    .label("Open")
                    .on_click(move |_, window, cx| {
                        super::super::code_view::open(text.clone(), lang.clone(), window, cx)
                    })
            }))
    });
    div()
        .v_flex()
        .gap_1()
        .w_full()
        .min_w_0()
        .child(frame)
        .children(foot)
}

/// A short box's lines: as tall as they are, scrolling sideways alone, fading
/// where they are cut.
#[derive(IntoElement)]
struct ShortBody {
    key: usize,
    /// Where lines were left out: before these where it holds the last of
    /// them, after them where it holds the first; `None` for one with all.
    cut: Option<bool>,
    lines: gpui::AnyElement,
}

impl RenderOnce for ShortBody {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = self.key;
        let scroll = window
            .use_keyed_state(("detail-side-scroll", key), cx, |_, _| {
                ScrollHandle::default()
            })
            .read(cx)
            .clone();
        // **A line cut at the side fades there**: the bar shows only under the
        // pointer, so at rest nothing else would say the line goes on. Last
        // frame's measure; one more frame is asked for where this one's
        // differs.
        let cut_aside =
            |scroll: &ScrollHandle| scroll.max_offset().x + scroll.offset().x > SCROLL_SLACK;
        let aside = cut_aside(&scroll);
        let remeasure = {
            let scroll = scroll.clone();
            gpui::canvas(
                move |_, window, cx| {
                    if cut_aside(&scroll) != aside {
                        window.defer(cx, |window, _| window.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0()
        };
        let surface = cx.palette().muted;
        let corner = cx.palette().radius_lg;
        div()
            .debug_selector(|| "detail-short".into())
            .relative()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .id(("detail-side", key))
                    .v_flex()
                    // Not stretched to the box: a stretched column is exactly
                    // the box's width, so a long line had nowhere to scroll to.
                    .items_start()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .track_scroll(&scroll)
                    .child(self.lines),
            )
            .child(remeasure)
            .when(aside, |body| {
                body.child(
                    div()
                        .debug_selector(|| "detail-aside".into())
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .w(COMMAND_FADE)
                        // Of the surface's own fill, so it turns the box's
                        // corners as the box does.
                        .rounded_r(corner)
                        .bg(gpui::linear_gradient(
                            90.,
                            gpui::linear_color_stop(surface.alpha(0.), 0.),
                            gpui::linear_color_stop(surface, 1.),
                        )),
                )
            })
            .when_some(self.cut, |body, from_end| {
                let fade = div().absolute().left_0().right_0().h(COMMAND_FADE);
                let (fade, angle) = match from_end {
                    true => (fade.top_0(), 180.),
                    false => (fade.bottom_0().rounded_b(corner), 0.),
                };
                body.child(fade.bg(gpui::linear_gradient(
                    angle,
                    gpui::linear_color_stop(surface, 0.),
                    gpui::linear_color_stop(surface.alpha(0.), 1.),
                )))
            })
            .child(onehand_ui::scroll_mask_sideways(
                ("detail-side-mask", key),
                &scroll,
            ))
            .child(onehand_ui::scrollbar_horizontal(&scroll).shown_over_its_box())
    }
}

/// The words under a box: its [`box_count`], and how many files it names
/// nowhere.
fn box_words(total: usize, drawn: usize, from_end: bool, files_left: usize) -> Option<String> {
    let files = match files_left {
        0 => None,
        1 => Some("1 more file".to_string()),
        n => Some(format!("{n} more files")),
    };
    let said: Vec<String> = box_count(total, drawn, from_end)
        .into_iter()
        .chain(files)
        .collect();
    (!said.is_empty()).then(|| said.join(" · "))
}

/// What the line under a box says: how many lines it holds, and how many of
/// them it draws where that is fewer; nothing for one that shows them all.
pub(in crate::chat::transcript) fn box_count(
    total: usize,
    drawn: usize,
    from_end: bool,
) -> Option<String> {
    if total <= BOX_LINES && drawn >= total {
        return None;
    }
    Some(match (drawn < total, from_end) {
        (false, _) => format!("{total} lines"),
        (true, true) => format!("Last {drawn} of {total} lines"),
        (true, false) => format!("First {drawn} of {total} lines"),
    })
}

/// How many lines a command has, where it is long enough to be cut: past four
/// lines, or one line long enough to wrap past them.
pub(in crate::chat::transcript) fn command_cut(command: &str) -> Option<usize> {
    let lines = command.lines().count();
    (lines > COMMAND_LINES || command.chars().count() > COMMAND_CUT_CHARS).then_some(lines)
}

/// A command as a box's head: whole, wrapped so it reads as typed, cut at four
/// lines until `whole`, a dollar ahead of it.
pub(in crate::chat::transcript) fn command_head(command: &str, whole: bool, cx: &App) -> gpui::Div {
    div()
        .h_flex()
        .items_start()
        .gap_2()
        .min_w_0()
        .child(
            div()
                .flex_none()
                .text_color(cx.palette().muted_foreground)
                .child("$"),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(cx.palette().foreground)
                .when(!whole, |text| text.line_clamp(COMMAND_LINES))
                .child(command.to_string()),
        )
}

#[cfg(test)]
mod tests {
    use super::{BOX_LINES, box_count, box_words, command_cut};

    #[test]
    fn a_box_says_how_much_it_holds_only_past_its_cap() {
        assert_eq!(box_count(BOX_LINES, BOX_LINES, false), None);
        assert_eq!(box_count(90, 90, true).as_deref(), Some("90 lines"));
        assert_eq!(
            box_count(12, 10, true).as_deref(),
            Some("Last 10 of 12 lines"),
            "cut under the cap, as a short box is"
        );
        assert_eq!(
            box_count(900, 400, true).as_deref(),
            Some("Last 400 of 900 lines")
        );
        assert_eq!(
            box_count(900, 400, false).as_deref(),
            Some("First 400 of 900 lines")
        );
    }

    #[test]
    fn a_box_counts_the_files_it_does_not_name() {
        assert_eq!(
            box_words(52, 9, false, 2).as_deref(),
            Some("First 9 of 52 lines · 2 more files")
        );
        assert_eq!(box_words(4, 4, false, 0), None);
    }

    #[test]
    fn a_command_is_cut_past_four_lines_or_one_long_line() {
        assert_eq!(command_cut("cargo test"), None);
        assert_eq!(command_cut("a\nb\nc\nd"), None);
        assert_eq!(command_cut("a\nb\nc\nd\ne"), Some(5));
        assert_eq!(command_cut(&"x".repeat(400)), Some(1));
    }
}
