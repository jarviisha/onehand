//! What the dock area draws around the window's three panels: a box each.
//! The conversation and the Workbench share the centre's split, and the
//! terminal is the bottom dock under both.
//!
//! Each region holds one panel and draws no tab bar -- a single tab that can
//! never have a sibling is a duplicate title, and every panel here draws its
//! own chrome. What a region does draw is the panel's box
//! ([`crate::region`]), inset by the region gap along its leading edges, its
//! left and its top: every box carries its own gap to the neighbour before
//! it, so two boxes side by side or one over the other stand one gap apart in
//! any split, and the shell pads the window's trailing edges to match. A dock
//! adds the edge it is dragged by, and that edge, hugging the dock's leading
//! side, lies in the gap rather than over the box.
//!
//! **Every panel but the conversation is drawn cached.** A panel that has not
//! notified is painted from its last frame, so a conversation streaming an
//! answer -- a frame per chunk -- does not lay out the terminal grid, Neovim
//! and the editor again with every one. The conversation itself is not:
//! it is the one that changes every frame, and caching it buys nothing.

use super::{Area, DockEvent, Group};
use crate::resize::edge_handle;
use crate::tokens::REGION_GAP;
use crate::{h_resizable, split_panel};
use gpui::{
    AnyElement, App, AppContext as _, Axis, Context, Empty, EntityId, InteractiveElement as _,
    IntoElement, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render, StyleRefinement,
    Styled as _, Window, canvas, div, prelude::FluentBuilder as _, px,
};
use std::rc::Rc;

/// The view a dock edge's drag carries: nothing, the edge is what moves.
#[derive(Clone)]
struct ResizeDock;

impl Render for ResizeDock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl Render for Area {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let area = cx.weak_entity();
        let frame = div()
            .id("dock-area")
            .relative()
            .size_full()
            .overflow_hidden()
            .flex()
            .flex_row()
            .child(
                canvas(
                    {
                        let area = area.clone();
                        move |bounds, _, cx| {
                            _ = area.update(cx, |area, _| area.bounds = bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .track_focus(&self.focus);
        if let Some(zoomed) = self.zoomed_group() {
            return frame.child(group(zoomed, self.chat, cx));
        }
        frame.child(
            div()
                .id("dock-area-center")
                .flex()
                .flex_1()
                .flex_col()
                .overflow_hidden()
                .children(self.centre(cx))
                .children(self.bottom(cx)),
        )
    }
}

impl Area {
    /// The centre's split: a slot given a size holds it, but the first slot
    /// drawn takes what the others leave, so the split always fills. When the
    /// area itself grows or shrinks, as when the rail's divider is dragged,
    /// that first slot, the conversation, takes the change on the frame it
    /// happens. The split then shares its new length out in proportion, and
    /// the Workbench is back at the width wanted only because its owner asks
    /// for that width again before the next frame is drawn, as the shell does
    /// every frame.
    fn centre(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let centre = self.centre.as_ref()?;
        let shown = centre.groups.each_ref().map(|group| group.panel.shown(cx));
        let grows = shown.iter().position(|shown| *shown);
        let area = cx.weak_entity();
        let split = centre
            .groups
            .iter()
            .zip(centre.sizes)
            .enumerate()
            .fold(
                h_resizable("dock-split")
                    .with_state(&centre.split)
                    .between_regions(),
                |split, (ix, (each, size))| {
                    let panel = split_panel()
                        .shown(shown[ix])
                        .child(group(each, self.chat, cx));
                    split.child(match size {
                        None => panel,
                        Some(size) if Some(ix) == grows => panel.size(size),
                        Some(size) => panel.size(size).flex_none(),
                    })
                },
            )
            .on_resize(move |split, _, cx| {
                let sizes = split.sizes(cx);
                _ = area.update(cx, |area, cx| area.split_let_go(sizes, cx));
            });
        Some(
            div()
                .id("dock-split-frame")
                .size_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_hidden()
                .child(split)
                .into_any_element(),
        )
    }

    /// The terminal's dock at its height, its top edge dragged anywhere in
    /// the window once taken.
    fn bottom(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let bottom = self.bottom.as_ref()?;
        let resizing = self.resizing.clone();
        let edge = edge_handle("dock-edge-bottom", Axis::Vertical)
            .between_regions()
            .on_drag(ResizeDock, move |drag, _, _, cx| {
                cx.stop_propagation();
                resizing.set(true);
                cx.new(|_| drag.clone())
            });
        let (area, resizing) = (cx.weak_entity(), self.resizing.clone());
        // Let go on a release, or on a move with no button pressed: a release
        // never heard, as when the dock was not drawn at the time.
        let let_go = Rc::new(move |cx: &mut App| {
            // The height moved with the pointer and said nothing; let go, it
            // is one to save.
            if resizing.replace(false) {
                _ = area.update(cx, |_, cx| cx.emit(DockEvent::LayoutChanged));
            }
        });
        let (area, resizing) = (cx.weak_entity(), self.resizing.clone());
        let tracker = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event({
                    let let_go = let_go.clone();
                    move |e: &MouseMoveEvent, phase, window, cx| {
                        if !phase.bubble() || !resizing.get() {
                            return;
                        }
                        match e.pressed_button {
                            None => {
                                // GPUI's own drag missed the release too, and
                                // would refuse the next one.
                                cx.stop_active_drag(window);
                                let_go(cx)
                            }
                            Some(_) => {
                                _ = area.update(cx, |area, cx| area.drag_bottom(e.position, cx))
                            }
                        }
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        let_go(cx);
                    }
                });
            },
        )
        .absolute()
        .size_0();
        Some(
            div()
                .flex()
                .flex_none()
                .relative()
                .overflow_hidden()
                .w_full()
                .h(bottom.height)
                .child(
                    div()
                        .flex()
                        .size_full()
                        .relative()
                        .child(group(&bottom.group, self.chat, cx))
                        .child(edge)
                        .child(tracker),
                )
                .into_any_element(),
        )
    }
}

/// One panel's region: its box, inset by the gap along its leading edges,
/// keeping the panel's focus (or its own, while the panel is hidden).
fn group(group: &Group, chat: EntityId, cx: &App) -> AnyElement {
    let shown = group.panel.shown(cx);
    let focus = match shown {
        true => group.panel.focus(cx),
        false => group.idle.clone(),
    };
    let content = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .overflow_hidden()
        .when(shown, |content| content.child(boxed(group, chat, cx)));
    div()
        .id("tab-group")
        .flex()
        .flex_col()
        .size_full()
        .overflow_hidden()
        .track_focus(&focus)
        .tab_group()
        .child(content)
        .into_any_element()
}

/// The panel in its box. The box is the positioned parent, inside the gap,
/// so a cached view laid out absolute fills the box and not the gap with it.
fn boxed(group: &Group, chat: EntityId, cx: &App) -> AnyElement {
    let view = group.panel.view();
    let live = view.entity_id() == chat;
    let boxed = crate::region(cx).relative().map(|slot| match live {
        true => slot.child(view),
        false => slot.child(view.cached(StyleRefinement::default().absolute().size_full())),
    });
    div()
        .flex_1()
        .size_full()
        .pl(REGION_GAP)
        .pt(REGION_GAP)
        .child(boxed)
        .into_any_element()
}
