//! A box scrolling down with its bar: what [`crate::Scrolls`] makes.
//!
//! The box stays where its caller lays it out: a root takes its size, its
//! bounds and its share of a flex row, clipped down so it gives way to its
//! siblings rather than pushing them out; inside it, an area scrolls the
//! caller's box, grown to its content and at least the area's height. Over
//! both lies a bar at its own weight ([`bar::THUMB_PLAIN`]), measuring the
//! box it lies in.
//!
//! **It keeps the wheel.** While it has anything to scroll, a wheel over it
//! scrolls it and goes no further, even at an end, so a page behind it never
//! moves under a pointer resting on it. A box like it inside it acts first,
//! and keeps the wheel in turn.

use super::bar;
use gpui::{
    AnyElement, App, Bounds, DefiniteLength, Div, ElementId, Hitbox, HitboxBehavior,
    InteractiveElement as _, IntoElement, Length, OngoingScroll, Overflow, ParentElement as _,
    Pixels, PointRefinement, Refineable as _, ScrollHandle, ScrollWheelEvent, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div, px,
};
use std::cell::RefCell;
use std::rc::Rc;

/// What every scrolling box is keyed under, as the one call that made them
/// all was before; one beside another under one parent needs a parent each.
const ID: &str = "scroll-y";

/// The caller's outer layout, for the root to stand in it as the box would
/// have: its size and bounds, its share of a flex line, clipped down.
fn root_style(style: &StyleRefinement) -> StyleRefinement {
    StyleRefinement {
        size: style.size.clone(),
        min_size: style.min_size.clone(),
        max_size: style.max_size.clone(),
        flex_grow: style.flex_grow,
        flex_shrink: style.flex_shrink,
        flex_basis: style.flex_basis,
        align_self: style.align_self,
        overflow: PointRefinement {
            x: None,
            y: Some(Overflow::Hidden),
        },
        ..Default::default()
    }
}

/// A box made to scroll down with its bar, drawn when it is laid out.
#[derive(IntoElement)]
pub(super) struct ScrollY {
    pub(super) content: Stateful<Div>,
    pub(super) style: StyleRefinement,
}

impl gpui::RenderOnce for ScrollY {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        scrolls(self.content, self.style, window, cx)
    }
}

/// The id a caller's plain box takes as the scrolled content.
pub(super) fn content_id() -> ElementId {
    (ElementId::from(ID), "content").into()
}

/// `content`, the caller's box with `style` its own, scrolling down with its
/// bar.
fn scrolls(
    mut content: Stateful<Div>,
    style: StyleRefinement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = ElementId::from(ID);
    let handle = window
        .use_keyed_state(id.clone(), cx, |_, _| ScrollHandle::default())
        .read(cx)
        .clone();
    // A swipe's axis, held from one frame to the next.
    let swipe = window
        .use_keyed_state((id.clone(), "swipe"), cx, |_, _| {
            Rc::new(RefCell::new(OngoingScroll::default()))
        })
        .read(cx)
        .clone();
    // The most the caller's box may stand is the area's, not its content's:
    // held to it, the content would have nothing left to scroll.
    content.style().max_size.height = None;
    let mut area = div()
        .id((id.clone(), "area"))
        .size_full()
        .track_scroll(&handle)
        .overflow_y_scroll()
        // Else a sideways swipe would scroll it down.
        .restrict_scroll_to_axis()
        .child(content.flex_none().h_auto().min_h_full());
    // A share of the parent holds the root alone, which the area fills.
    if let Some(Length::Definite(DefiniteLength::Absolute(_))) = style.max_size.height {
        area.style().max_size.height = style.max_size.height;
    }
    let mut root = div().id(id.clone()).size_full();
    root.style().refine(&root_style(&style));
    root.relative()
        .child(area)
        .child(keeps_the_wheel(handle.clone(), swipe))
        .child(super::overlaid_bar((id, "scrollbar"), &handle))
        .into_any_element()
}

/// Laid over the area once it has painted, so a box inside acts first: a
/// wheel over the area, while it has room, scrolls it down or up to its
/// ends and is taken.
fn keeps_the_wheel(handle: ScrollHandle, swipe: Rc<RefCell<OngoingScroll>>) -> impl IntoElement {
    canvas(
        |bounds: Bounds<Pixels>, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox: Hitbox, window, _| {
            let view = window.current_view();
            let line_height = window.line_height();
            window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                use bar::Handle as _;
                if !phase.capture() || !hitbox.id.should_handle_scroll(window) {
                    return;
                }
                let most = (handle.content().height - handle.viewport().size.height).max(px(0.));
                if most <= px(0.) {
                    return;
                }
                let mut delta = e.delta.pixel_delta(line_height);
                if e.delta.precise() {
                    swipe.borrow_mut().filter(&mut delta, e.touch_phase);
                }
                if delta.x.abs() > delta.y.abs() {
                    return;
                }
                let before = handle.offset();
                let mut offset = before;
                offset.y = (before.y + delta.y).clamp(-most, px(0.));
                handle.set_offset(offset);
                cx.stop_propagation();
                if offset != before {
                    cx.notify(view);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests;
