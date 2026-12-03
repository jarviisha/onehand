//! The app's splits and dock edges: a seam that draws nothing until it is held.
//!
//! Every seam a split or a dock edge sits on is already marked by what is
//! either side of it -- the gap between two boxes, or the fill a tree stands
//! on -- so a resting line there would be a second edge beside the first.
//! Pointing
//! at one draws nothing either: the cursor already says it can be dragged.
//! Only while it is pressed or dragged is the seam the thing being looked at,
//! and then it is one line in the focus colour, as a dragged panel's edge is.
//!
//! The band, its cursor and the drag are the library's; this is only what is
//! painted inside it.

use gpui::{
    Axis, ElementId, IntoElement, Pixels, Render, Styled as _, div, prelude::FluentBuilder as _, px,
};
use gpui_base::{
    HandleEdge, ResizablePanelGroup, ResizeHandle, ResizeHandleContext, ResizeHandleRenderer,
};
use gpui_component::ActiveTheme as _;
use std::rc::Rc;

/// How thick the held seam's line is: the hairline every other edge is.
const SEAM_LINE: Pixels = px(1.);

/// Where a split's dividers stand, kept across frames.
#[derive(Clone)]
pub struct SplitState(gpui::Entity<gpui_base::ResizableState>);

impl SplitState {
    /// A split at the sizes its panels start at.
    pub fn new(cx: &mut gpui::App) -> Self {
        use gpui::AppContext as _;
        Self(cx.new(|_| gpui_base::ResizableState::default()))
    }

    /// Each panel's size along the split, first to last.
    pub fn sizes(&self, cx: &gpui::App) -> Vec<Pixels> {
        self.0.read(cx).sizes().clone()
    }
}

/// A split: what [`h_resizable`] and [`v_resizable`] make.
#[derive(IntoElement)]
pub struct Split(ResizablePanelGroup);

impl Split {
    /// Keeping its dividers in `state`.
    pub fn with_state(self, state: &SplitState) -> Self {
        Self(self.0.with_state(&state.0))
    }

    /// `panel` after the panels before it.
    pub fn child(self, panel: SplitPanel) -> Self {
        Self(self.0.child(panel.0))
    }

    /// What a drag of a divider runs once it ends, with the split's state.
    pub fn on_resize(
        self,
        resized: impl Fn(&SplitState, &mut gpui::Window, &mut gpui::App) + 'static,
    ) -> Self {
        Self(
            self.0.on_resize(move |state, window, cx| {
                resized(&SplitState(state.clone()), window, cx)
            }),
        )
    }
}

impl gpui::RenderOnce for Split {
    fn render(self, _: &mut gpui::Window, _: &mut gpui::App) -> impl IntoElement {
        self.0
    }
}

/// One panel of a split: what [`split_panel`] makes.
pub struct SplitPanel(gpui_base::ResizablePanel);

/// A panel for a split.
pub fn split_panel() -> SplitPanel {
    SplitPanel(gpui_base::resizable_panel())
}

impl SplitPanel {
    /// Starting at `size` along the split.
    pub fn size(self, size: impl Into<Pixels>) -> Self {
        Self(self.0.size(size))
    }

    /// Dragged no smaller or larger than `range`.
    pub fn size_range(self, range: impl Into<std::ops::Range<Pixels>>) -> Self {
        Self(self.0.size_range(range))
    }

    /// Keeping its size when the split resizes, which shares out to the rest.
    pub fn fixed(self) -> Self {
        Self(self.0.fixed())
    }
}

impl gpui::Styled for SplitPanel {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        gpui::Styled::style(&mut self.0)
    }
}

impl gpui::ParentElement for SplitPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.0.extend(elements)
    }
}

/// A split laid out left to right, its dividers drawn the app's way.
pub fn h_resizable(id: impl Into<ElementId>) -> Split {
    Split(gpui_base::h_resizable(id).with_handle_appearance(seam()))
}

/// A split laid out top to bottom, its dividers drawn the app's way.
pub fn v_resizable(id: impl Into<ElementId>) -> Split {
    Split(gpui_base::v_resizable(id).with_handle_appearance(seam()))
}

/// A lone handle hugging `edge` of its container, for an edge no split owns:
/// a dock's. What the drag resizes is the caller's.
pub(crate) fn edge_handle<T: 'static, E: 'static + Render>(
    id: impl Into<ElementId>,
    axis: Axis,
    edge: HandleEdge,
) -> ResizeHandle<T, E> {
    gpui_base::resize_handle(id, axis)
        .inside(edge)
        .with_appearance(seam())
}

fn seam() -> ResizeHandleRenderer {
    Rc::new(|handle, _, cx| Some(seam_line(handle, cx.theme().ring).into_any_element()))
}

/// The painted part of a handle: nothing at rest or under the pointer, the
/// line while held. Never `None`, which would put the library's own resting
/// line back. Public for a skin that draws a handle's line somewhere else in
/// its band (the dock area, down the middle of the gap between boxes).
pub(crate) fn seam_line(handle: &ResizeHandleContext, ink: gpui::Hsla) -> gpui::Div {
    div()
        .flex_none()
        .map(|line| match handle.axis() {
            Axis::Horizontal => line.h_full().w(SEAM_LINE),
            Axis::Vertical => line.w_full().h(SEAM_LINE),
        })
        .when(handle.is_active(), |line| line.bg(ink))
}

#[cfg(test)]
mod tests;
