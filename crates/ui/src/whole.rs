//! A part drawn whole or not at all: one its strip cannot hold whole is left
//! out of the frame entirely, so it is neither half drawn nor a tab stop
//! nobody can see. A row of them ([`fit_row`]) gives way in an order.

use std::cell::Cell;
use std::rc::Rc;

use crate::Layout as _;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, FocusHandle, GlobalElementId,
    InspectorElementId, InteractiveElement as _, IntoElement, LayoutId, ParentElement as _, Pixels,
    RenderOnce, SharedString, Styled as _, Window,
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
        child: held(&holder, child),
        mark: None,
        keys: Some((holder, back)),
        drawn: Drawn::Out,
    }
}

/// `child` in a box of its own width tracking `holder`.
fn held(holder: &FocusHandle, child: impl IntoElement) -> AnyElement {
    gpui::div()
        .flex_none()
        .track_focus(holder)
        .child(child)
        .into_any_element()
}

/// `child`, drawn only where the strip whose bounds `strip` records holds all
/// of it, as [`whole`] draws one; for a part the keyboard never reaches.
pub(crate) fn whole_still(strip: StripBounds, child: impl IntoElement) -> Whole {
    Whole {
        strip,
        child: gpui::div().flex_none().child(child).into_any_element(),
        mark: None,
        keys: None,
        drawn: Drawn::Out,
    }
}

/// What of a [`Whole`] this frame draws.
#[derive(Clone, Copy, PartialEq)]
enum Drawn {
    Out,
    Child,
    Mark,
}

pub(crate) struct Whole {
    strip: StripBounds,
    child: AnyElement,
    /// What stands in the child's place where only it fits, and what tracks
    /// the keyboard on it.
    mark: Option<(FocusHandle, AnyElement)>,
    /// What tracks the keyboard on the child, and where it goes when the
    /// child is left out; none for a part the keyboard never reaches.
    keys: Option<(FocusHandle, FocusHandle)>,
    /// What was found to fit in this frame's prepaint, so its paint follows.
    drawn: Drawn,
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
    // Its mark is measured only then, at the place the child had.
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let strip = self.strip.get();
        let fits = |at| strip.is_some_and(|strip| inside(at, strip));
        self.drawn = Drawn::Out;
        if fits(bounds) {
            self.drawn = Drawn::Child;
            self.child.prepaint(window, cx);
        } else if let Some((_, mark)) = &mut self.mark {
            let size = mark.layout_as_root(AvailableSpace::min_size(), window, cx);
            if fits(Bounds::new(bounds.origin, size)) {
                self.drawn = Drawn::Mark;
                mark.prepaint_at(bounds.origin, window, cx);
            }
        }
        let Some((holder, back)) = &self.keys else {
            return;
        };
        let left = |drawn, holder: &FocusHandle| {
            self.drawn != drawn && holder.contains_focused(window, cx)
        };
        if left(Drawn::Child, holder)
            || (self.mark.as_ref()).is_some_and(|(holder, _)| left(Drawn::Mark, holder))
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
        match (self.drawn, &mut self.mark) {
            (Drawn::Child, _) => self.child.paint(window, cx),
            (Drawn::Mark, Some((_, mark))) => mark.paint(window, cx),
            (Drawn::Mark, None) | (Drawn::Out, _) => {}
        }
    }
}

/// Controls on one line that give way in an order rather than all alike: the
/// parts in the order they are needed, the most needed first, each whole, as
/// its mark alone where it has one, or left out, the last going first. It
/// takes the room its line has left, and always keeps a mark's; the keyboard
/// on a part left out goes to `back`.
///
/// What a part left out does has to be reached another way: the first one's
/// menu, say, offering what the rest do.
pub fn fit_row(id: impl Into<SharedString>, back: FocusHandle) -> FitRow {
    FitRow {
        id: id.into(),
        back,
        parts: Vec::new(),
    }
}

/// What [`fit_row`] draws.
#[derive(IntoElement)]
pub struct FitRow {
    id: SharedString,
    back: FocusHandle,
    parts: Vec<(AnyElement, Option<AnyElement>)>,
}

impl FitRow {
    /// The next part, needed less than those before it: whole, or left out.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.parts.push((part.into_any_element(), None));
        self
    }

    /// The next part: whole, or `mark` in its place where only that fits. The
    /// two take ids of their own, both being laid out where the mark is drawn.
    pub fn part_or(mut self, part: impl IntoElement, mark: impl IntoElement) -> Self {
        self.parts
            .push((part.into_any_element(), Some(mark.into_any_element())));
        self
    }
}

impl RenderOnce for FitRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let strip = StripBounds::default();
        let parts: Vec<_> = (self.parts.into_iter().enumerate())
            .map(|(i, (part, mark))| {
                let mut holder = |of: &str| {
                    let key = SharedString::from(format!("{}-{of}-{i}", self.id));
                    window
                        .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
                        .read(cx)
                        .clone()
                };
                let mark = mark.map(|mark| {
                    let holder = holder("mark");
                    let mark = held(&holder, mark);
                    (holder, mark)
                });
                Whole {
                    mark,
                    ..whole(strip.clone(), holder("part"), self.back.clone(), part)
                }
            })
            .collect();
        gpui::div()
            .relative()
            .h_flex()
            .gap_2()
            .flex_1()
            .min_w(crate::tokens::CONTROL_H)
            .overflow_hidden()
            .child(strip_bounds(strip))
            .children(parts)
    }
}

#[cfg(test)]
mod tests;
