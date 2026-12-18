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
//! A split lays its panels out with flex: a panel given a size starts there,
//! one given none shares what is left, and each is dragged no smaller than
//! its range (100 pixels where it names none). Once laid out, each panel is
//! drawn at the size [`SplitState`] holds for it, which a drag of a divider
//! changes and a change of the split's own length shares out again.

use crate::Layout as _;
use gpui::{
    AnyElement, App, AppContext as _, Axis, ElementId, Empty, Entity, InteractiveElement as _,
    IntoElement, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Refineable as _, Render,
    RenderOnce, StyleRefinement, Styled, Window, canvas, div, prelude::FluentBuilder as _, px,
};
use std::ops::Range;
use std::rc::Rc;

mod handle;
mod state;

pub(crate) use handle::Handle;
pub(crate) use state::PANEL_MIN;
use state::Sizes;

/// How thick the held seam's line is: the hairline every other edge is.
const SEAM_LINE: Pixels = px(1.);

/// Where a split's dividers stand, kept across frames.
#[derive(Clone)]
pub struct SplitState(Entity<Sizes>);

impl SplitState {
    /// A split at the sizes its panels start at.
    pub fn new(cx: &mut App) -> Self {
        Self(cx.new(|_| Sizes::default()))
    }

    /// Each panel's size along the split, first to last.
    pub fn sizes(&self, cx: &App) -> Vec<Pixels> {
        self.0.read(cx).sizes()
    }

    /// Draw the panels at `sizes`, as shares of the split's length once it
    /// has one and every panel is given a size; a panel given none is laid
    /// out by flex and measured again.
    pub(crate) fn adopt(&self, sizes: &[Option<Pixels>], cx: &mut App) {
        self.0.update(cx, |held, cx| {
            if held.adopt(sizes) {
                cx.notify();
            }
        });
    }
}

type OnResize = Rc<dyn Fn(&SplitState, &mut Window, &mut App)>;

/// A split: what [`h_resizable`] and [`v_resizable`] make.
#[derive(IntoElement)]
pub struct Split {
    id: ElementId,
    axis: Axis,
    state: Option<SplitState>,
    panels: Vec<SplitPanel>,
    on_resize: Option<OnResize>,
    inset: gpui::DefiniteLength,
}

impl Split {
    /// Its panels' boxes stand a region gap after each divider, so a held
    /// line is drawn down the middle of that gap.
    pub(crate) fn between_regions(mut self) -> Self {
        self.inset = (crate::tokens::REGION_GAP / 2.).into();
        self
    }

    /// Keeping its dividers in `state`.
    pub fn with_state(mut self, state: &SplitState) -> Self {
        self.state = Some(state.clone());
        self
    }

    /// `panel` after the panels before it.
    pub fn child(mut self, panel: SplitPanel) -> Self {
        self.panels.push(panel);
        self
    }

    /// What a drag of a divider runs once it ends, with the split's state.
    pub fn on_resize(
        mut self,
        resized: impl Fn(&SplitState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_resize = Some(Rc::new(resized));
        self
    }
}

/// The view a divider's drag carries: nothing, the seam is what moves.
#[derive(Clone)]
struct Dragging;

impl Render for Dragging {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl RenderOnce for Split {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Split {
            id,
            axis,
            state,
            panels,
            on_resize,
            inset,
        } = self;
        let state = state.unwrap_or_else(|| {
            SplitState(window.use_keyed_state(id.clone(), cx, |_, _| Sizes::default()))
        });
        let count = panels.len();
        state.0.update(cx, |sizes, cx| {
            if sizes.hold(axis, count) {
                cx.notify();
            }
        });
        let group = match axis {
            Axis::Horizontal => div().h_flex(),
            Axis::Vertical => div().v_flex(),
        };
        let measured = state.0.clone();
        let heard = state.clone();
        group
            .id(id)
            .size_full()
            .children(
                panels
                    .into_iter()
                    .enumerate()
                    .map(|(ix, panel)| panel.laid(ix, axis, inset, &state.0, cx)),
            )
            // The split's own box, heard after its panels have been measured.
            .child(
                canvas(
                    move |bounds, window, cx| {
                        if measured.read(cx).bounds_are(bounds) {
                            return;
                        }
                        measured.update(cx, |sizes, cx| {
                            if sizes.set_bounds(bounds) {
                                cx.notify();
                                // A notify raised while drawing schedules no
                                // frame: deferred, the settling frame comes
                                // now rather than at the next input.
                                let sizes = cx.entity();
                                window
                                    .defer(cx, move |_, cx| sizes.update(cx, |_, cx| cx.notify()));
                            }
                        })
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            // A divider being dragged follows the pointer anywhere in the
            // window, and lets go on any release, or on a move with no button
            // pressed: a release it never heard, as when it was not drawn.
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, cx| {
                        let Some(ix) = heard.0.read(cx).resizing else {
                            return;
                        };
                        let sizes = heard.0.clone();
                        let let_go = Rc::new(move |window: &mut Window, cx: &mut App| {
                            if heard
                                .0
                                .update(cx, |sizes, _| sizes.resizing.take())
                                .is_none()
                            {
                                return;
                            }
                            if let Some(resized) = &on_resize {
                                resized(&heard, window, cx);
                            }
                        });
                        window.on_mouse_event({
                            let let_go = let_go.clone();
                            move |e: &MouseMoveEvent, phase, window, cx| {
                                if !phase.bubble() || sizes.read(cx).resizing.is_none() {
                                    return;
                                }
                                if e.pressed_button.is_none() {
                                    // GPUI's own drag missed the release too,
                                    // and would refuse the next one.
                                    cx.stop_active_drag(window);
                                    return let_go(window, cx);
                                }
                                sizes.update(cx, |sizes, cx| {
                                    let along = match axis {
                                        Axis::Horizontal => e.position.x,
                                        Axis::Vertical => e.position.y,
                                    };
                                    sizes.resize_at(ix, along - sizes.lead(ix));
                                    cx.notify();
                                });
                            }
                        });
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                            if phase.bubble() {
                                let_go(window, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            )
    }
}

/// One panel of a split: what [`split_panel`] makes.
pub struct SplitPanel {
    shown: bool,
    start: Option<Pixels>,
    range: Range<Pixels>,
    fixed: bool,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

/// A panel for a split.
pub fn split_panel() -> SplitPanel {
    SplitPanel {
        shown: true,
        start: None,
        range: PANEL_MIN..Pixels::MAX,
        fixed: false,
        style: StyleRefinement::default(),
        children: Vec::new(),
    }
}

impl SplitPanel {
    /// Starting at `size` along the split.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.start = Some(size.into());
        self
    }

    /// Dragged no smaller or larger than `range`.
    pub fn size_range(mut self, range: impl Into<Range<Pixels>>) -> Self {
        self.range = range.into();
        self
    }

    /// Keeping its size when the split resizes, which shares out to the rest.
    pub fn fixed(mut self) -> Self {
        self.fixed = true;
        self
    }

    /// Drawn, or taking no room and keeping its size for when it is again.
    pub(crate) fn shown(mut self, shown: bool) -> Self {
        self.shown = shown;
        self
    }

    /// Drawn as panel `ix` of a split along `axis` whose sizes `sizes` holds:
    /// flex till it has a size, then that size within its range, its caller's
    /// style between the two, and the divider before it when it has one.
    fn laid(
        self,
        ix: usize,
        axis: Axis,
        inset: gpui::DefiniteLength,
        sizes: &Entity<Sizes>,
        cx: &App,
    ) -> AnyElement {
        let SplitPanel {
            shown,
            start,
            range,
            fixed,
            style,
            children,
        } = self;
        if !shown {
            return div().id(("resizable-panel", ix)).into_any_element();
        }
        let size = sizes.read(cx).slot(ix).and_then(|slot| slot.size);
        // A fixed panel needs a size to keep; without one it lays out as usual.
        let fixed = fixed && start.is_some();
        let mut panel = div()
            .id(("resizable-panel", ix))
            .flex()
            .flex_grow_1()
            .size_full()
            .relative();
        panel.style().refine(&style);
        let measured = sizes.clone();
        let kept = range.clone();
        panel
            .map(|panel| match axis {
                Axis::Horizontal => panel.min_w(range.start).max_w(range.end),
                Axis::Vertical => panel.min_h(range.start).max_h(range.end),
            })
            .map(|panel| match start {
                None => panel.flex_shrink_1(),
                Some(start) => panel
                    .when(size.is_none() && start != px(0.), |panel| panel.flex_none())
                    .flex_basis(start),
            })
            .when_some(size, |panel, size| {
                panel.flex_basis(size.min(range.end).max(range.start))
            })
            // Neither growing nor shrinking with the split, so a resize's
            // first frame already has it right. Not `flex_none`, which would
            // put the basis back.
            .when(fixed, |panel| panel.flex_grow_0().flex_shrink_0())
            .child(
                canvas(
                    move |bounds, _, cx| {
                        if !measured.read(cx).measure_changes(ix, bounds, &kept, fixed) {
                            return;
                        }
                        measured.update(cx, |sizes, cx| {
                            sizes.measure(ix, bounds, kept, fixed);
                            cx.notify();
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(children)
            .when(ix > 0, |panel| {
                let sizes = sizes.clone();
                let handle = Handle::new(("resizable-handle", ix - 1), axis).held_line_at(inset);
                panel.child(handle.on_drag(Dragging, move |drag, _, _, cx| {
                    cx.stop_propagation();
                    sizes.update(cx, |sizes, _| sizes.resizing = Some(ix - 1));
                    cx.new(|_| drag.clone())
                }))
            })
            .into_any_element()
    }
}

impl Styled for SplitPanel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui::ParentElement for SplitPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

/// A split laid out left to right, its dividers drawn the app's way.
pub fn h_resizable(id: impl Into<ElementId>) -> Split {
    split(id, Axis::Horizontal)
}

/// A split laid out top to bottom, its dividers drawn the app's way.
pub fn v_resizable(id: impl Into<ElementId>) -> Split {
    split(id, Axis::Vertical)
}

fn split(id: impl Into<ElementId>, axis: Axis) -> Split {
    Split {
        id: id.into(),
        axis,
        state: None,
        panels: Vec::new(),
        on_resize: None,
        inset: px(0.).into(),
    }
}

/// A lone handle hugging its container's leading edge, for an edge no split
/// owns: a dock's. What the drag resizes is the caller's.
pub(crate) fn edge_handle(id: impl Into<ElementId>, axis: Axis) -> Handle {
    Handle::new(id, axis).hugging()
}

/// The painted part of a handle: nothing at rest or under the pointer, the
/// line in `ink` while held.
pub(crate) fn seam_line(axis: Axis, held: bool, ink: gpui::Hsla) -> gpui::Div {
    div()
        .flex_none()
        .map(|line| match axis {
            Axis::Horizontal => line.h_full().w(SEAM_LINE),
            Axis::Vertical => line.w_full().h(SEAM_LINE),
        })
        .when(held, |line| line.bg(ink))
}

#[cfg(test)]
mod tests;
