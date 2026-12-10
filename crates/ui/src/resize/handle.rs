//! The band a divider or a dock's edge is dragged by: nine pixels across a
//! split's seam, half on either side, or five inside a box hugging its edge,
//! its line on the box's outermost pixel. It occludes what is behind it, takes
//! the resize cursor, and draws its line only while held.

use super::seam_line;
use crate::Paint as _;
use gpui::{
    AnyElement, App, Axis, Bounds, DefiniteLength, Div, Element, ElementId, Entity,
    GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, InteractiveElement as _,
    IntoElement, LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _,
    Pixels, Point, Render, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use std::cell::Cell;
use std::rc::Rc;

/// The band's room either side of its line.
const PAD: Pixels = px(4.);

/// Which edge of its box a handle hugs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    /// The left of a box resized sideways, the top of one resized up and down.
    Leading,
    /// The right, or the bottom.
    Trailing,
}

/// How far the pointer has gone with a handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Hold {
    #[default]
    Idle,
    Hovered,
    Pressed,
    Dragging,
}

impl Hold {
    /// Held: pressed on, or dragged.
    pub(super) fn active(self) -> bool {
        matches!(self, Self::Pressed | Self::Dragging)
    }
}

/// A handle's hold, shared by the element and its listeners: a bare `Cell`
/// would be copied into each listener and the stored hold never move.
#[derive(Clone, Default)]
struct Shared(Rc<Cell<Hold>>);

impl Shared {
    /// True when it changed, so a listener redraws only for news.
    fn set(&self, hold: Hold) -> bool {
        self.0.replace(hold) != hold
    }
}

type Drag = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div>>;

/// A band that resizes along `axis` when dragged; what the drag resizes is
/// the caller's.
pub(crate) struct Handle {
    id: ElementId,
    axis: Axis,
    edge: Option<Edge>,
    inset: DefiniteLength,
    drag: Option<Drag>,
}

impl Handle {
    pub(super) fn new(id: impl Into<ElementId>, axis: Axis) -> Self {
        Self {
            id: id.into(),
            axis,
            edge: None,
            inset: px(0.).into(),
            drag: None,
        }
    }

    /// Hugging `edge` of its box rather than straddling a seam.
    pub(super) fn inside(mut self, edge: Edge) -> Self {
        self.edge = Some(edge);
        self
    }

    /// Its held line drawn `inset` further along than the band's line: down
    /// the middle of a gap that starts there.
    pub(crate) fn line_inset(mut self, inset: impl Into<DefiniteLength>) -> Self {
        self.inset = inset.into();
        self
    }

    /// A press moved on it starts a drag carrying `value`, as GPUI's own drag
    /// does, so a listener following a `T` hears it.
    pub(crate) fn on_drag<T: 'static, E: Render + 'static>(
        mut self,
        value: T,
        view: impl Fn(&T, &Point<Pixels>, &mut Window, &mut App) -> Entity<E> + 'static,
    ) -> Self {
        self.drag = Some(Box::new(move |band| {
            band.on_drag(value, move |value, at, window, cx| {
                view(value, &at, window, cx)
            })
        }));
        self
    }

    fn band(&mut self, held: bool, cx: &App) -> AnyElement {
        let (axis, inset) = (self.axis, self.inset);
        let hug = super::SEAM_LINE + PAD;
        let across = super::SEAM_LINE + PAD * 2.;
        div()
            .id(self.id.clone())
            .occlude()
            .absolute()
            .flex_shrink_0()
            .when_some(self.drag.take(), |band, drag| drag(band))
            .map(|band| match (self.edge, axis) {
                (Some(Edge::Trailing), Axis::Horizontal) => {
                    band.top_0().right_0().h_full().w(hug).pl(PAD)
                }
                (Some(Edge::Leading), Axis::Horizontal) => {
                    band.top_0().left_0().h_full().w(hug).pr(PAD)
                }
                (Some(Edge::Trailing), Axis::Vertical) => {
                    band.bottom_0().left_0().w_full().h(hug).pt(PAD)
                }
                (Some(Edge::Leading), Axis::Vertical) => {
                    band.top_0().left_0().w_full().h(hug).pb(PAD)
                }
                (None, Axis::Horizontal) => band.top_0().left(-PAD).h_full().w(across).px(PAD),
                (None, Axis::Vertical) => band.top(-PAD).left_0().w_full().h(across).py(PAD),
            })
            .map(|band| match axis {
                Axis::Horizontal => band.cursor_col_resize(),
                Axis::Vertical => band.cursor_row_resize(),
            })
            .child(
                seam_line(axis, held, cx.palette().ring)
                    .debug_selector(|| "seam".into())
                    .map(|line| match axis {
                        Axis::Horizontal => line.ml(inset),
                        Axis::Vertical => line.mt(inset),
                    }),
            )
            .into_any_element()
    }
}

impl IntoElement for Handle {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Handle {
    type RequestLayoutState = AnyElement;
    /// Its own hitbox: whether the pointer is really on it, not merely within
    /// its bounds under something drawn over it.
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let id = id.expect("a handle has an id");
        window.with_element_state(id, |hold: Option<Shared>, window| {
            let hold = hold.unwrap_or_default();
            let mut band = self.band(hold.0.get().active(), cx);
            let layout = band.request_layout(window, cx);
            ((layout, band), hold)
        })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        band: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        band.prepaint(window, cx);
        // After the band, whose own box occludes: inserted before it, this
        // would lie under it and never read as hovered.
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        band: &mut AnyElement,
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        band.paint(window, cx);
        let id = id.expect("a handle has an id");
        let hitbox = hitbox.clone();
        window.with_element_state(id, |hold: Option<Shared>, window| {
            let hold = hold.unwrap_or_default();
            window.on_mouse_event({
                let (hold, hitbox) = (hold.clone(), hitbox.clone());
                move |e: &MouseDownEvent, phase, window, _| {
                    if phase.bubble()
                        && hitbox.is_hovered_at(e.position, window)
                        && hold.set(Hold::Pressed)
                    {
                        window.refresh();
                    }
                }
            });
            window.on_mouse_event({
                let (hold, hitbox) = (hold.clone(), hitbox.clone());
                move |e: &MouseMoveEvent, phase, window, _| {
                    if !phase.bubble() {
                        return;
                    }
                    // Held, it stays held till the button comes up: a drag
                    // leaves the band within a frame or two.
                    let next = match hold.0.get() {
                        held if held.active() => Hold::Dragging,
                        _ if hitbox.is_hovered_at(e.position, window) => Hold::Hovered,
                        _ => Hold::Idle,
                    };
                    if hold.set(next) {
                        window.refresh();
                    }
                }
            });
            window.on_mouse_event({
                let hold = hold.clone();
                move |e: &MouseUpEvent, _, window, _| {
                    if !hold.0.get().active() {
                        return;
                    }
                    let next = match hitbox.is_hovered_at(e.position, window) {
                        true => Hold::Hovered,
                        false => Hold::Idle,
                    };
                    if hold.set(next) {
                        window.refresh();
                    }
                }
            });
            ((), hold)
        });
    }
}
