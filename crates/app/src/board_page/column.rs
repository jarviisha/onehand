//! One column of the board: its key, its parts and the box they are drawn in.

use crate::page_parts::{page_card, ruled};
use gpui::{
    App, InteractiveElement, ParentElement, Pixels, Rems, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, div, rems,
};
use onehand_core::board::BOARD_SHOWN;
use onehand_ui::Layout;
use onehand_ui::Paint;

/// How wide each column stands: a task's title and its line of facts with
/// room for its `⋯`, so a board of four steps fits a wide pane and a longer
/// one scrolls sideways rather than squeezing every title.
pub(super) const COLUMN_W: Rems = rems(17.);

/// How thick the line is that marks where a dragged issue would land.
pub(super) const DROP_LINE: Rems = rems(0.125);

/// How near the board's edge a drag scrolls it sideways, and how far each
/// tick of a drag held there scrolls it.
pub(super) const DRAG_EDGE: Rems = rems(3.);
pub(super) const DRAG_STEP: Rems = rems(0.5);

/// How often the board scrolls on while an issue is held near its edge.
pub(super) const DRAG_TICK: std::time::Duration = std::time::Duration::from_millis(30);

/// How far the scrollbar's frame reaches back through the card's own inset
/// (`pr_3`), so its thumb runs down the card's edge and never over a row.
const SCROLLBAR_PULL: Rems = rems(-0.75);

/// Which column a scroll handle is kept for.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum ColumnKey {
    Backlog,
    /// A column of the board, by its id.
    Board(String),
    Done,
}

impl ColumnKey {
    /// The id of the element scrolling this column's rows.
    fn scroll_id(&self) -> SharedString {
        let key = match self {
            Self::Backlog => "backlog".to_string(),
            Self::Board(id) => id.clone(),
            Self::Done => "Done".to_string(),
        };
        format!("board-column-{key}").into()
    }

    /// The id of the scrollbar beside [`Self::scroll_id`]'s rows.
    fn bar_id(&self) -> SharedString {
        format!("{}-bar", self.scroll_id()).into()
    }
}

/// What a column is drawn from.
pub(super) struct ColumnParts {
    pub(super) title: SharedString,
    /// How many it holds, of which [`BOARD_SHOWN`] are drawn.
    pub(super) count: usize,
    /// What the head says of `count` beside its title, muted.
    pub(super) said: SharedString,
    pub(super) rows: Vec<gpui::AnyElement>,
    /// Said where there is nothing to list, in its ink.
    pub(super) note: Option<(String, gpui::Hsla)>,
    /// Under the rows, where a drop puts the issue last: none where the
    /// column takes no drop, or holds no row.
    pub(super) end: Option<gpui::AnyElement>,
    /// At the head's end.
    pub(super) control: Option<gpui::AnyElement>,
    pub(super) key: ColumnKey,
    /// Where the rows stand scrolled.
    pub(super) scroll: ScrollHandle,
}

/// A column: a box with its name and count, `control` at its head's end,
/// `rows` capped at [`BOARD_SHOWN`] (said under them when it bites), and
/// `note` where there is nothing to list. As tall as its rows, up to the
/// board's height; past it the rows scroll under `scroll`, the head and the
/// cap's line kept in place.
pub(super) fn column(parts: ColumnParts, cx: &App) -> gpui::Div {
    let ColumnParts {
        title,
        count,
        said,
        rows,
        note,
        end,
        control,
        key,
        scroll,
    } = parts;
    let muted = cx.palette().muted_foreground;
    let hidden = count.saturating_sub(BOARD_SHOWN);
    // A column with rows to scroll keeps the wheel; one that fits hands it
    // on to the board, which moves sideways. Its own axis only, so a
    // sideways swipe over it moves the board too.
    let wheel_scroll = scroll.clone();
    let list = div()
        .id(key.scroll_id())
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&scroll)
        // The card's own inset, given back to the rows: the frame below
        // reaches through it, so the thumb runs down the card's edge in that
        // lane and never over a row.
        .pr_3()
        .on_scroll_wheel(move |event, window, cx| {
            let delta = event.delta.pixel_delta(window.line_height());
            if wheel_scroll.max_offset().y > gpui::px(0.) && delta.y != gpui::px(0.) {
                cx.stop_propagation();
            }
        })
        .child(ruled(rows, cx));
    // The count stands in the head's count slot, muted, as a box's count
    // does; the slot takes a number, and a limit's "n of m" is words. The
    // name is a person's own, of any length, so it gives way first and is
    // said whole on a hover; the count stays whole beside it.
    let id = key.scroll_id();
    let head = div()
        .h_flex()
        .items_center()
        .gap_2()
        .child(
            onehand_ui::cut_name(SharedString::from(format!("{id}-title")), title)
                .debug_selector(move || format!("{id}-title")),
        )
        .child(
            div()
                .debug_selector(|| format!("{}-said", key.scroll_id()))
                .text_xs()
                .font_weight(gpui::FontWeight::NORMAL)
                .text_color(muted)
                .child(said),
        );
    let card = page_card(head, None, control, cx)
        .bounded()
        .children(note.map(|(text, ink)| {
            (div().debug_selector(|| format!("{}-note", key.scroll_id())))
                .text_xs()
                .text_color(ink)
                .child(text)
        }))
        .child(
            div()
                .relative()
                .v_flex()
                .min_h_0()
                // Its rows' words on the head's axis, drawn out by their
                // inset. The left alone: the right is the bar's lane.
                .ml_neg_2()
                .mr(SCROLLBAR_PULL)
                .child(list)
                .child(onehand_ui::scrollbar(&scroll).id(key.bar_id())),
        )
        .children(end)
        .children(onehand_ui::cut_line(&onehand_ui::Cut::more(hidden), cx));
    // As tall as its rows, and no taller than the board.
    div()
        .debug_selector(|| format!("{}-box", key.scroll_id()))
        .flex_none()
        .w(COLUMN_W)
        .max_h_full()
        .min_h_0()
        .v_flex()
        .child(card)
}

/// Where the board scrolls to with an issue dragged to `x` over a scroller
/// spanning `left` to `right`, scrolled to `at` of at most `most`: a `step`
/// back within `edge` of its left, a step on within it of its right, held to
/// its ends; none away from the edges, or already at the end it nears.
pub(super) fn dragged_to(
    x: Pixels,
    (left, right): (Pixels, Pixels),
    (at, most): (Pixels, Pixels),
    (edge, step): (Pixels, Pixels),
) -> Option<Pixels> {
    let to = if x < left + edge {
        (at + step).min(Pixels::ZERO)
    } else if x > right - edge {
        (at - step).max(-most)
    } else {
        return None;
    };
    (to != at).then_some(to)
}

/// What a board column's head says of how many it holds: how full it is
/// when it holds a limit.
pub(crate) fn column_count(column: &onehand_core::board::Column) -> String {
    match column.limit {
        Some(limit) => format!("{} of {limit}", column.entries.len()),
        None => column.entries.len().to_string(),
    }
}
