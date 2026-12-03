//! A part drawn whole or not at all: one its strip cannot hold whole is left
//! out of the frame entirely, so it is neither half drawn nor a tab stop
//! nobody can see.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, FocusHandle, GlobalElementId, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, ParentElement as _, Pixels, Styled as _,
    Window,
};

/// How far past the clip a part may reach and still count as whole: under a
/// pixel, the rounding of a fractional layout.
const SLACK: f32 = 0.5;

/// Where a strip of parts drawn whole stands, as its frame finds it: read by
/// each part as it is laid out, after the strip.
pub(crate) type StripBounds = Rc<Cell<Option<Bounds<Pixels>>>>;

/// What records a strip's bounds: put first in the strip, `absolute` over it
/// whole, so it is prepainted before the parts that read them.
pub(crate) fn strip_bounds(into: StripBounds) -> impl IntoElement {
    gpui::canvas(move |bounds, _, _| into.set(Some(bounds)), |_, _, _, _| {})
        .absolute()
        .size_full()
}

/// `child`, drawn only where the strip whose bounds `strip` records holds all
/// of it. Measured against the strip itself, not against what clips it, so a
/// row scrolled half out of its list keeps its parts as they were. The child
/// stands in a box tracking `holder`, no tab stop of its own, so the keyboard
/// on the child when it is left out is known, and goes to `back`.
pub(crate) fn whole(
    strip: StripBounds,
    holder: FocusHandle,
    back: FocusHandle,
    child: impl IntoElement,
) -> Whole {
    Whole {
        strip,
        child: gpui::div()
            .flex_none()
            .track_focus(&holder)
            .child(child)
            .into_any_element(),
        keys: Some((holder, back)),
        shown: false,
    }
}

/// `child`, drawn only where the strip whose bounds `strip` records holds all
/// of it, as [`whole`] draws one; for a part the keyboard never reaches.
pub(crate) fn whole_still(strip: StripBounds, child: impl IntoElement) -> Whole {
    Whole {
        strip,
        child: gpui::div().flex_none().child(child).into_any_element(),
        keys: None,
        shown: false,
    }
}

pub(crate) struct Whole {
    strip: StripBounds,
    child: AnyElement,
    /// What tracks the keyboard on the child, and where it goes when the
    /// child is left out; none for a part the keyboard never reaches.
    keys: Option<(FocusHandle, FocusHandle)>,
    /// Whether the child was found whole in this frame's prepaint, so its
    /// paint follows.
    shown: bool,
}

impl IntoElement for Whole {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// Whether `inner` stands inside `outer`, give or take [`SLACK`].
fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    let slack = gpui::px(SLACK);
    inner.left() >= outer.left() - slack
        && inner.top() >= outer.top() - slack
        && inner.right() <= outer.right() + slack
        && inner.bottom() <= outer.bottom() + slack
}

impl Element for Whole {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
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
        (self.child.request_layout(window, cx), ())
    }

    // The strip recorded its bounds in its first child's prepaint, so
    // whether the child fits is known here, in the frame that draws it; a
    // child left out registers no hitbox and, never painted, no tab stop.
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.shown = self.strip.get().is_some_and(|strip| inside(bounds, strip));
        if self.shown {
            self.child.prepaint(window, cx);
        } else if let Some((holder, back)) = &self.keys
            && holder.contains_focused(window, cx)
        {
            // The keyboard was on it in the frame before: it goes back to the
            // row, which stays in this one, so it is never on what is not
            // drawn. A focus moved while drawing asks for no frame of its own,
            // so one is asked for once this one is done.
            window.focus(back, cx);
            window.defer(cx, |window, _| window.refresh());
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.shown {
            self.child.paint(window, cx);
        }
    }
}
