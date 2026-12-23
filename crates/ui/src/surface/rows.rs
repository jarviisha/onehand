//! The rows a scrolling box draws of a long list: a window of them that moves
//! along as the reader does, so all of the list can be reached and no more
//! than [`DRAWN`] rows ever stand at once.
//!
//! At an end the window cuts stands a control that moves it, and scrolling to
//! within a box's height of that end moves it too. Half the rows are in both
//! windows, so the row at the reader's top edge is still there and keeps its
//! place, whatever the ones put in above it turn out to measure.

use crate::button::{Quiet as _, action};
use crate::{Layout as _, Paint as _, Short as _, tokens};
use gpui::{
    AnyElement, App, Div, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point,
    ScrollHandle, Stateful, StatefulInteractiveElement as _, Styled as _, canvas, div, px,
};
use onehand_core::cut::Noun;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

/// The most rows drawn at once.
const DRAWN: usize = 200;
/// How far the window moves at a time: half of it, so half stays.
const STEP: usize = DRAWN / 2;
/// How near an edge counts as at it: measures round apart by a fraction of a
/// pixel, and an offset of `-0` is under one of `0`.
const SLACK: Pixels = px(0.5);
/// What the list holds, in its controls' words.
const ROWS: Noun = Noun::new("row", "rows");

/// Where a box of rows is scrolled to and which of them it draws, kept by
/// whoever draws it for as long as the box is open: the box itself is dropped
/// whenever it leaves the screen.
#[derive(Clone)]
pub struct RowScroll {
    pub(super) handle: ScrollHandle,
    state: Rc<RefCell<State>>,
}

#[derive(Default)]
struct State {
    /// Kept at its end as rows arrive.
    follows: bool,
    /// The first row drawn.
    first: usize,
    /// How many rows there were when the reader last had the end in sight;
    /// none before the first frame.
    seen: Option<usize>,
    /// Where it stood once last laid out: anything else is the reader's doing.
    stood: Point<Pixels>,
    /// What was last laid out.
    laid: Option<Laid>,
    /// The row to keep in place in the next frame, whose window has moved.
    keep: Option<Keep>,
}

/// A frame's rows, and where they stand among the box's children.
#[derive(Clone)]
struct Laid {
    rows: Range<usize>,
    total: usize,
    /// The child that put a row in its place, if the frame had one.
    mark: Option<usize>,
}

/// A row, and how far above the box's top edge its own top stands.
#[derive(Clone, Copy)]
struct Keep {
    row: usize,
    past: Pixels,
}

impl Laid {
    /// Which child `row` is: after the control over a cut start, and the mark.
    fn child(&self, row: usize) -> usize {
        let child = usize::from(self.rows.start > 0) + row - self.rows.start;
        child + usize::from(self.mark.is_some_and(|mark| mark <= child))
    }
}

/// The window [`STEP`] rows on from `rows`, of `total`, toward the start when
/// `earlier`.
fn moved(rows: &Range<usize>, total: usize, earlier: bool) -> usize {
    match earlier {
        true => rows.start.saturating_sub(STEP),
        false => (rows.start + STEP).min(total.saturating_sub(DRAWN)),
    }
}

impl RowScroll {
    /// A box just opened: at the end of rows still arriving where it
    /// `follows` them, else at its start.
    pub fn new(follows: bool) -> Self {
        Self {
            handle: ScrollHandle::new(),
            state: Rc::new(RefCell::new(State {
                follows,
                ..State::default()
            })),
        }
    }

    /// Stay where it is whatever arrives, until the reader scrolls to its end
    /// again: they opened a row, and it is what they are looking at.
    pub fn stay(&self) {
        self.state.borrow_mut().follows = false;
    }

    /// How far it is scrolled, as a scroll handle says it.
    pub fn offset(&self) -> Point<Pixels> {
        self.handle.offset()
    }

    /// The rows this frame draws of `total`, each built by `row`, once the
    /// reader's scrolling since the last frame is taken into account.
    pub fn show<E: IntoElement>(&self, total: usize, row: impl FnMut(usize) -> E) -> Rows {
        self.settle(total);
        let first = self.state.borrow().first;
        let drawn = first..total.min(first + DRAWN);
        Rows {
            scroll: self.clone(),
            elements: drawn
                .clone()
                .map(row)
                .map(IntoElement::into_any_element)
                .collect(),
            drawn,
            total,
        }
    }

    /// Asked more than once a frame, it settles the same way: it moves only
    /// the window last laid out.
    fn settle(&self, total: usize) {
        let mut state = self.state.borrow_mut();
        let offset = self.handle.offset();
        let scrolled = offset != state.stood;
        let end = state
            .laid
            .as_ref()
            .filter(|laid| laid.rows.end == laid.total && !self.more_below())
            .map(|laid| laid.total);
        if scrolled {
            state.follows = end.is_some();
        }
        if state.follows {
            state.first = total.saturating_sub(DRAWN);
            state.seen = Some(total);
            state.keep = None;
            self.handle.scroll_to_bottom();
            return;
        }
        // Rows fewer than before end sooner: a stretch of them closed.
        state.first = state.first.min(total.saturating_sub(DRAWN));
        state.seen = Some(end.or(state.seen).unwrap_or(total).min(total));
        drop(state);
        if scrolled {
            let near = self.handle.bounds().size.height;
            if -offset.y < near {
                self.step(true, total);
            } else if self.handle.max_offset().y + offset.y < near {
                self.step(false, total);
            }
        }
    }

    /// Moves the window toward the start when `earlier`, else toward the end,
    /// the row at the reader's top edge kept where it stands. Nothing where
    /// that end is not cut, or while a move waits to be laid out.
    fn step(&self, earlier: bool, total: usize) {
        let mut state = self.state.borrow_mut();
        let Some(laid) = state
            .laid
            .clone()
            .filter(|laid| laid.rows.start == state.first && state.keep.is_none())
        else {
            return;
        };
        let first = moved(&laid.rows, total, earlier);
        if first == state.first {
            return;
        }
        let top = self.handle.bounds().top() - self.handle.offset().y;
        state.keep = laid
            .rows
            .clone()
            .filter(|row| (first..first + DRAWN).contains(row))
            .find_map(|row| {
                let bounds = self.handle.bounds_for_item(laid.child(row))?;
                (bounds.bottom() > top + SLACK).then(|| Keep {
                    row,
                    past: top - bounds.top(),
                })
            });
        state.first = first;
        state.follows = false;
    }

    /// Goes to the newest row, and follows on from there.
    fn to_end(&self) {
        self.state.borrow_mut().follows = true;
        // What the reader scrolled before the press is no longer theirs.
        self.state.borrow_mut().stood = self.handle.offset();
    }

    pub(super) fn more_above(&self) -> bool {
        self.handle.offset().y < -SLACK
    }

    pub(super) fn more_below(&self) -> bool {
        self.handle.max_offset().y + self.handle.offset().y > SLACK
    }

    /// Whether rows go on past the top edge and past the bottom one, as last
    /// laid out.
    pub(super) fn edges(&self) -> (bool, bool) {
        (self.more_above(), self.more_below())
    }
}

/// A window of rows, as [`RowScroll::show`] built them for one frame.
pub struct Rows {
    pub(super) scroll: RowScroll,
    drawn: Range<usize>,
    total: usize,
    elements: Vec<AnyElement>,
}

impl Rows {
    /// The rows in `body`, which scrolls them, under what counts the ones that
    /// arrived past the reader. The box is as tall as `body`, and gives way
    /// as it does.
    pub fn scrolled(self, body: Stateful<Div>, cx: &App) -> Div {
        let (body, fresh) = self.laid(body, cx);
        div()
            .relative()
            .v_flex()
            .min_h_0()
            .min_w_0()
            .children(body)
            .children(fresh)
    }

    /// The rows a step apart in `body`, with what measures it after it; and
    /// what counts the ones that arrived past the reader, to stand over them.
    pub(super) fn laid(
        self,
        body: Stateful<Div>,
        cx: &App,
    ) -> ([AnyElement; 2], Option<impl IntoElement + use<>>) {
        let elements = self.elements;
        let (scroll, drawn, total) = (self.scroll, self.drawn, self.total);
        let (keep, seen, follows) = {
            let state = scroll.state.borrow();
            (state.keep, state.seen.unwrap_or(total), state.follows)
        };
        let before = drawn.start;
        let after = total - drawn.end;
        // Last frame's measure; one more frame is asked for only where this
        // one's differs.
        let edges = scroll.edges();
        let fresh = match !follows && edges.1 {
            true => total.saturating_sub(seen),
            false => 0,
        };

        let mut laid = Laid {
            rows: drawn.clone(),
            total,
            mark: None,
        };
        let step = |earlier: bool| {
            let to = moved(&drawn, total, earlier);
            let (id, which) = match earlier {
                true => ("rows-earlier", "earlier"),
                false => ("rows-later", "later"),
            };
            let scroll = scroll.clone();
            div()
                .debug_selector(move || id.into())
                .h_flex()
                .child(
                    action(id)
                        .quiet(cx)
                        .short()
                        .label(format!(
                            "Show {}",
                            ROWS.count(to.abs_diff(drawn.start), which)
                        ))
                        .on_click(move |_, window, _| {
                            scroll.step(earlier, total);
                            window.refresh();
                        }),
                )
                .into_any_element()
        };
        let mut children: Vec<AnyElement> = (before > 0)
            .then(|| step(true))
            .into_iter()
            .chain(elements)
            .chain((after > 0).then(|| step(false)))
            .enumerate()
            .map(|(i, row)| {
                let row = div().w_full().min_w_0().child(row);
                match i {
                    0 => row,
                    _ => row.pt_2(),
                }
                .into_any_element()
            })
            .collect();
        // Stands at the point of the row that is to be at the top edge, which
        // is the one thing a scroll handle can be told to put there before
        // the rows over it are measured.
        if let Some(keep) = keep.filter(|keep| drawn.contains(&keep.row)) {
            let at = laid.child(keep.row);
            children.insert(
                at,
                div()
                    .w_full()
                    .h_0()
                    .relative()
                    .top(keep.past)
                    .into_any_element(),
            );
            scroll.handle.scroll_to_top_of_item(at);
            laid.mark = Some(at);
        }

        let measured = {
            let scroll = scroll.clone();
            canvas(
                move |_, window, cx| {
                    {
                        let mut state = scroll.state.borrow_mut();
                        state.stood = scroll.handle.offset();
                        state.laid = Some(laid);
                        state.keep = None;
                    }
                    if scroll.edges() != edges {
                        // After this frame: a refresh asked for mid-draw is
                        // dropped.
                        window.defer(cx, |window, _| window.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0()
        };
        let body = body.track_scroll(&scroll.handle).children(children);
        (
            // Measured after the rows, whose offset this frame settles.
            [body.into_any_element(), measured.into_any_element()],
            (fresh > 0).then(|| new_rows(fresh, scroll, cx)),
        )
    }
}

/// What arrived past the reader, over the rows' foot so it moves none of
/// them; pressed, it goes there.
fn new_rows(count: usize, scroll: RowScroll, cx: &App) -> Div {
    div()
        .absolute()
        .bottom_1()
        .left_0()
        .right_0()
        .h_flex()
        .justify_center()
        .child(
            // Opaque and lifted, so the rows under it cannot show through.
            div()
                .debug_selector(|| "rows-new".into())
                .rounded(cx.palette().radius)
                .bg(cx.palette().popover.alpha(1.))
                .shadow(tokens::lift(cx))
                .child(
                    action("rows-new")
                        .quiet(cx)
                        .short()
                        .label(ROWS.count(count, "new"))
                        .on_click(move |_, window, _| {
                            scroll.to_end();
                            window.refresh();
                        }),
                ),
        )
}

#[cfg(test)]
mod tests;
