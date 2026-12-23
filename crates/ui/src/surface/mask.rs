//! A mask over a box scrolling one way: down, it takes the wheel while the
//! box has room to move that way, and hands it on to what holds the box once
//! the box is at an end, or has nothing to scroll. A touchpad's gesture it
//! took stays its own, at the box's end too, and one that began elsewhere it
//! leaves alone ([`super::gesture`]).
//!
//! Sideways, it takes every sideways scroll of a box that has anything to the
//! side, at its end too: nothing that holds it scrolls that way.
//!
//! It covers its parent from the top-left corner and paints nothing. It
//! listens in the capture phase, ahead of a scrolling ancestor such as a
//! `list`, whose own listener would take the vertical half of a swipe
//! first; and only where it is not covered, so a dialog over it keeps the
//! wheel.

use super::bar::Handle as _;
use super::gesture;
use gpui::{
    App, Axis, Bounds, ContentMask, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, Pixels, Position, ScrollHandle, ScrollWheelEvent,
    Style, Window, px, relative, size,
};

pub(super) struct Mask {
    pub(super) id: ElementId,
    pub(super) handle: ScrollHandle,
    pub(super) axis: Axis,
}

impl IntoElement for Mask {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Mask {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    /// Keyed, so a gesture it took is its own from one frame to the next.
    fn id(&self) -> Option<ElementId> {
        let axis = match self.axis {
            Axis::Vertical => "vertical",
            Axis::Horizontal => "horizontal",
        };
        Some((self.id.clone(), axis).into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style {
            position: Position::Absolute,
            flex_grow: 1.,
            flex_shrink: 1.,
            size: size(relative(1.).into(), relative(1.).into()),
            ..Style::default()
        };
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) -> Hitbox {
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        _: &mut App,
    ) {
        let Some(id) = id.cloned() else { return };
        let line_height = window.line_height();
        let bounds = hitbox.bounds;
        let axis = self.axis;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let view = window.current_view();
            let handle = self.handle.clone();
            let hitbox = hitbox.id;
            window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                if !phase.capture() {
                    return;
                }
                let delta = e.delta.pixel_delta(line_height);
                if gesture::axis(e, delta, cx) != Some(axis) {
                    return;
                }
                let over = hitbox.should_handle_scroll(window);
                let mut offset = handle.offset();
                // The offset clamped too: a box's own listener can leave it
                // past the end until the box lays out again, which would read
                // as room to scroll.
                let room = handle.content() - handle.viewport().size;
                let moved = |now: Pixels, by: Pixels, most: Pixels| {
                    let most = most.max(px(0.));
                    let now = now.clamp(-most, px(0.));
                    (now, (now + by).clamp(-most, px(0.)))
                };
                let (now, to) = match axis {
                    Axis::Vertical => {
                        let Some(mine) = gesture::may_take(e, &id, cx) else {
                            return;
                        };
                        let (now, to) = moved(offset.y, delta.y, room.height);
                        // Its own gesture it keeps at its end, and wherever
                        // the box has gone from under the pointer.
                        if !mine && (!over || to == now) {
                            return;
                        }
                        gesture::take(e, &id, cx);
                        offset.y = to;
                        (now, to)
                    }
                    Axis::Horizontal => {
                        if !over || room.width <= px(0.) {
                            return;
                        }
                        let (now, to) = moved(offset.x, delta.x, room.width);
                        offset.x = to;
                        (now, to)
                    }
                };
                if to != now {
                    handle.set_offset(offset);
                    cx.notify(view);
                }
                cx.stop_propagation();
            });
        });
    }
}

#[cfg(test)]
mod tests;
