//! A mask over a box scrolling down: it takes the wheel while the box has
//! room to move that way, and hands it on to what holds the box once the box
//! is at an end, or has nothing to scroll.
//!
//! It covers its parent from the top-left corner and paints nothing. It
//! listens in the capture phase, ahead of a scrolling ancestor such as a
//! `list`, whose own listener would take the vertical half of a swipe
//! first; and only where it is not covered, so a dialog over it keeps the
//! wheel.

use super::bar::Handle as _;
use gpui::{
    App, Bounds, ContentMask, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, OngoingScroll, Pixels, Position, ScrollHandle,
    ScrollWheelEvent, Style, Window, px, relative, size,
};
use std::cell::RefCell;
use std::rc::Rc;

pub(super) struct Mask {
    pub(super) id: ElementId,
    pub(super) handle: ScrollHandle,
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

    /// Keyed, so a swipe's axis lock holds from one frame to the next.
    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "vertical").into())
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
        let line_height = window.line_height();
        let bounds = hitbox.bounds;
        let swipe = id
            .map(|id| {
                window.with_element_state::<Rc<RefCell<OngoingScroll>>, _>(id, |state, _| {
                    let state = state.unwrap_or_default();
                    (state.clone(), state)
                })
            })
            .unwrap_or_default();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let view = window.current_view();
            let handle = self.handle.clone();
            let hitbox = hitbox.id;
            window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                if !(phase.capture() && hitbox.should_handle_scroll(window)) {
                    return;
                }
                let mut offset = handle.offset();
                let mut delta = e.delta.pixel_delta(line_height);
                if e.delta.precise() {
                    swipe.borrow_mut().filter(&mut delta, e.touch_phase);
                }
                // One way at a time: a touchpad sends both; the larger wins.
                if delta.x != px(0.) && delta.y != px(0.) {
                    match delta.x.abs() > delta.y.abs() {
                        true => delta.y = px(0.),
                        false => delta.x = px(0.),
                    }
                }
                // The offset clamped too: a box's own listener can leave it
                // past the end until the box lays out again, which would read
                // as room to scroll.
                let most = (handle.content().height - handle.viewport().size.height).max(px(0.));
                let now = offset.y.clamp(-most, px(0.));
                let to = (now + delta.y).clamp(-most, px(0.));
                if to == now {
                    return;
                }
                offset.y = to;
                handle.set_offset(offset);
                cx.notify(view);
                cx.stop_propagation();
            });
        });
    }
}

#[cfg(test)]
mod tests;
