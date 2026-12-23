//! A box of rows held to a ceiling: what goes on past an edge fades out there,
//! and its bar shows while the pointer is over it.
//!
//! It scrolls down inside itself and never sideways; a row that scrolls
//! sideways takes [`super::scroll_mask_sideways`] of its own. The wheel over it
//! follows [`super::scroll_mask`]'s rules, and a sideways one moves neither it
//! nor what holds it.

use super::gesture;
use crate::Layout as _;
use crate::tokens;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Axis, ElementId, HitboxBehavior, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Point, Rems, RenderOnce, ScrollHandle, ScrollWheelEvent,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px, rems,
};
use std::cell::Cell;
use std::rc::Rc;

/// How far the rows fade at an edge they go on past: about two of them, so the
/// cut reads as more to come rather than as a row drawn wrong.
const FADE: Rems = rems(2.75);
/// The most of a low box one fade takes, so its middle still reads.
const FADE_SHARE: f32 = 0.25;
/// How near an edge counts as at it: measures round apart by a fraction of a
/// pixel, and an offset of `-0` is under one of `0`.
const SLACK: Pixels = px(0.5);

/// Where a capped box is scrolled to, kept by whoever draws it for as long as
/// the box is open: the box itself is dropped whenever its row leaves the
/// screen.
#[derive(Clone)]
pub struct CappedScroll {
    handle: ScrollHandle,
    /// Kept at its end as rows arrive.
    follows: Rc<Cell<bool>>,
    /// Where it stood once last laid out: anything else is the reader's doing.
    stood: Rc<Cell<Point<Pixels>>>,
}

impl CappedScroll {
    /// A box just opened: at the end of rows still arriving where it
    /// `follows` them, else at its start.
    pub fn new(follows: bool) -> Self {
        Self {
            handle: ScrollHandle::new(),
            follows: Rc::new(Cell::new(follows)),
            stood: Rc::default(),
        }
    }

    /// Stay where it is whatever arrives, until the reader scrolls to its end
    /// again: they opened a row, and it is what they are looking at.
    pub fn stay(&self) {
        self.follows.set(false);
    }

    /// How far it is scrolled, as a scroll handle says it.
    pub fn offset(&self) -> Point<Pixels> {
        self.handle.offset()
    }

    /// Takes the reader's scrolling since the last frame into account, then
    /// follows the end if that is where they are.
    fn settle(&self) {
        if self.handle.offset() != self.stood.get() {
            self.follows.set(!self.more_below());
        }
        if self.follows.get() {
            self.handle.scroll_to_bottom();
        }
    }

    fn more_above(&self) -> bool {
        self.handle.offset().y < -SLACK
    }

    fn more_below(&self) -> bool {
        self.handle.max_offset().y + self.handle.offset().y > SLACK
    }
}

/// `rows` in a box at most `ceiling` tall; what [`capped`] makes.
#[derive(IntoElement)]
pub struct Capped {
    id: ElementId,
    scroll: CappedScroll,
    ceiling: Pixels,
    rows: AnyElement,
}

/// `rows` held to `ceiling`, scrolled where `scroll` says, with a lane at the
/// right for the bar whether or not it shows.
pub fn capped(
    id: impl Into<ElementId>,
    scroll: &CappedScroll,
    ceiling: Pixels,
    rows: impl IntoElement,
) -> Capped {
    Capped {
        id: id.into(),
        scroll: scroll.clone(),
        ceiling,
        rows: rows.into_any_element(),
    }
}

impl RenderOnce for Capped {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = self.scroll;
        scroll.settle();
        let edges = |scroll: &CappedScroll| (scroll.more_above(), scroll.more_below());
        // Last frame's measure; one more frame is asked for only where this
        // one's differs.
        let drawn = edges(&scroll);
        let remeasure = {
            let scroll = scroll.clone();
            canvas(
                move |_, window, cx| {
                    scroll.stood.set(scroll.handle.offset());
                    if edges(&scroll) != drawn {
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
        let fade = FADE
            .to_pixels(window.rem_size())
            .min(self.ceiling * FADE_SHARE);
        div()
            .id(self.id)
            .relative()
            .w_full()
            .min_w_0()
            // First, so its bubble listener runs after every row's.
            .child(ends_sideways())
            .child(
                div()
                    .id("rows")
                    .w_full()
                    .max_h(self.ceiling)
                    // Clipped and moved by the mask and the bar alone: a
                    // listener of its own would move it in a gesture that is
                    // not its.
                    .overflow_hidden()
                    .track_scroll(&scroll.handle)
                    .pr(tokens::SCROLLBAR_W)
                    .child(div().v_flex().w_full().min_w_0().child(self.rows)),
            )
            // After the rows, whose offset this frame settles.
            .child(remeasure)
            .when(drawn.0, |box_| {
                box_.child(
                    super::top_fade(cx)
                        .debug_selector(|| "capped-above".into())
                        .h(fade)
                        .right(tokens::SCROLLBAR_W),
                )
            })
            .when(drawn.1, |box_| {
                box_.child(
                    super::foot_fade(cx)
                        .debug_selector(|| "capped-below".into())
                        .h(fade)
                        .right(tokens::SCROLLBAR_W),
                )
            })
            .child(super::scroll_mask("mask", &scroll.handle))
            .child(super::scrollbar(&scroll.handle).shown_over_its_box())
    }
}

/// Ends a sideways scroll no row took, before what holds the box moves by the
/// little of it that goes down.
fn ends_sideways() -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        |_, hitbox, window, _| {
            let line_height = window.line_height();
            window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                let delta = e.delta.pixel_delta(line_height);
                if phase.bubble()
                    && hitbox.id.should_handle_scroll(window)
                    && gesture::axis(e, delta, cx) == Some(Axis::Horizontal)
                {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests;
