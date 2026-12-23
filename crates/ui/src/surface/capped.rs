//! A box of rows held to a ceiling: what goes on past an edge fades out there,
//! and its bar shows while the pointer is over it.
//!
//! It scrolls down inside itself and never sideways; a row that scrolls
//! sideways takes [`super::scroll_mask_sideways`] of its own. The wheel over it
//! follows [`super::scroll_mask`]'s rules, and a sideways one moves neither it
//! nor what holds it.

use super::gesture;
use super::rows::Rows;
use crate::tokens;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Axis, ElementId, HitboxBehavior, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Rems, RenderOnce, ScrollWheelEvent, Styled as _, Window, canvas, div, rems,
};

/// How far the rows fade at an edge they go on past: about two of them, so the
/// cut reads as more to come rather than as a row drawn wrong.
const FADE: Rems = rems(2.75);
/// The most of a low box one fade takes, so its middle still reads.
const FADE_SHARE: f32 = 0.25;
/// `rows` in a box at most `ceiling` tall; what [`capped`] makes.
#[derive(IntoElement)]
pub struct Capped {
    id: ElementId,
    rows: Rows,
    ceiling: Pixels,
}

/// `rows` held to `ceiling`, with a lane at the right for the bar whether or
/// not it shows.
pub fn capped(id: impl Into<ElementId>, rows: Rows, ceiling: Pixels) -> Capped {
    Capped {
        id: id.into(),
        rows,
        ceiling,
    }
}

impl RenderOnce for Capped {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = self.rows.scroll.handle.clone();
        let (above, below) = self.rows.scroll.edges();
        let fade = FADE
            .to_pixels(window.rem_size())
            .min(self.ceiling * FADE_SHARE);
        let (rows, fresh) = self.rows.laid(
            div()
                .id("rows")
                .w_full()
                .max_h(self.ceiling)
                // Clipped and moved by the mask and the bar alone: a listener
                // of its own would move it in a gesture that is not its.
                .overflow_hidden()
                .pr(tokens::SCROLLBAR_W),
            cx,
        );
        div()
            .id(self.id)
            .relative()
            .w_full()
            .min_w_0()
            // First, so its bubble listener runs after every row's.
            .child(ends_sideways())
            .children(rows)
            .when(above, |box_| {
                box_.child(
                    super::top_fade(cx)
                        .debug_selector(|| "capped-above".into())
                        .h(fade)
                        .right(tokens::SCROLLBAR_W),
                )
            })
            .when(below, |box_| {
                box_.child(
                    super::foot_fade(cx)
                        .debug_selector(|| "capped-below".into())
                        .h(fade)
                        .right(tokens::SCROLLBAR_W),
                )
            })
            .children(fresh)
            .child(super::scroll_mask("mask", &handle))
            .child(super::scrollbar(&handle).shown_over_its_box())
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
