//! A popup placed by one of its corners and held inside the window, a
//! margin clear of the window's frame on every side: moved back in from the
//! right and the foot, and from the left and the top last, so a popup larger
//! than the room keeps its top-left in view. It never flips to the other
//! side of what it hangs from.
//!
//! GPUI's own `anchored` moves a popup back only once it leaves the window,
//! so a margin there is kept only by a popup already past the edge.

use gpui::{
    Anchor, AnyElement, App, Bounds, Display, Edges, Element, ElementId, GlobalElementId,
    HitboxBehavior, InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Point,
    Position, Size, Style, Window, point, px,
};
use std::cell::Cell;
use std::rc::Rc;

/// What [`placed`] makes.
pub(crate) struct Placed {
    at: Point<Pixels>,
    corner: Anchor,
    /// Where `at` is this frame, for a popup following what it hangs from.
    following: Option<Rc<Cell<Point<Pixels>>>>,
    margin: Pixels,
    blocks: bool,
    children: Vec<AnyElement>,
}

/// A popup with its top-left corner at `at`, held `margin` inside the frame.
pub(crate) fn placed(at: Point<Pixels>, margin: Pixels) -> Placed {
    Placed {
        at,
        corner: Anchor::TopLeft,
        following: None,
        margin,
        blocks: false,
        children: Vec::new(),
    }
}

impl Placed {
    /// Its corner at `at`, as an entrance moves it.
    pub(crate) fn at(mut self, at: Point<Pixels>) -> Self {
        self.at = at;
        self
    }

    /// Placed by its `corner` rather than its top-left.
    pub(crate) fn by(mut self, corner: Anchor) -> Self {
        self.corner = corner;
        self
    }

    /// At the point `at` holds when it is laid out, set earlier in the same
    /// frame by what it hangs from.
    pub(crate) fn following(mut self, at: Rc<Cell<Point<Pixels>>>) -> Self {
        self.following = Some(at);
        self
    }

    /// Keeping the pointer from what it covers.
    pub(crate) fn blocks(mut self) -> Self {
        self.blocks = true;
        self
    }
}

impl ParentElement for Placed {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// `bounds` moved inside `room` less `margin`.
pub(crate) fn clamp(
    mut bounds: Bounds<Pixels>,
    room: Size<Pixels>,
    margin: Edges<Pixels>,
) -> Bounds<Pixels> {
    let right = (room.width - margin.right).max(margin.left);
    let bottom = (room.height - margin.bottom).max(margin.top);
    if bounds.right() > right {
        bounds.origin.x -= bounds.right() - right;
    }
    if bounds.left() < margin.left {
        bounds.origin.x = margin.left;
    }
    if bounds.bottom() > bottom {
        bounds.origin.y -= bounds.bottom() - bottom;
    }
    if bounds.top() < margin.top {
        bounds.origin.y = margin.top;
    }
    bounds
}

/// The window's frame on each side: its client inset where not tiled.
fn frame(window: &Window) -> Edges<Pixels> {
    let inset = window.client_inset().unwrap_or(px(0.));
    match window.window_decorations() {
        gpui::Decorations::Server => Edges::default(),
        gpui::Decorations::Client { tiling } => {
            let side = |tiled: bool| if tiled { px(0.) } else { inset };
            Edges {
                top: side(tiling.top),
                right: side(tiling.right),
                bottom: side(tiling.bottom),
                left: side(tiling.left),
            }
        }
    }
}

impl IntoElement for Placed {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Placed {
    type RequestLayoutState = Vec<LayoutId>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let children = self
            .children
            .iter_mut()
            .map(|child| child.request_layout(window, cx))
            .collect::<Vec<_>>();
        let style = Style {
            position: Position::Absolute,
            display: Display::Flex,
            ..Style::default()
        };
        (
            window.request_layout(style, children.iter().copied(), cx),
            children,
        )
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        children: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(size) = children
            .iter()
            .map(|id| window.layout_bounds(*id))
            .reduce(|all, each| all.union(&each))
            .map(|all| all.size)
        else {
            return;
        };
        let margin = frame(window).map(|side| *side + self.margin);
        #[expect(
            clippy::disallowed_methods,
            reason = "a popup is held inside the whole window"
        )]
        let room = window.viewport_size();
        let at = self.following.as_ref().map_or(self.at, |at| at.get());
        let to = clamp(
            Bounds::from_anchor_and_size(self.corner, at, size),
            room,
            margin,
        );
        // Before its content, so it blocks what is behind it, not its own.
        if self.blocks {
            window.insert_hitbox(to, HitboxBehavior::BlockMouse);
        }
        let offset = to.origin - bounds.origin;
        window.with_element_offset(point(offset.x.round(), offset.y.round()), |window| {
            for child in &mut self.children {
                child.prepaint(window, cx);
            }
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for child in &mut self.children {
            child.paint(window, cx);
        }
    }
}
