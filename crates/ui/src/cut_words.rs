//! One line of words cut with an ellipsis where its box is short of them, and
//! the tooltip that says them whole then, and only then.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, ParentElement as _, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledText, TextLayout, Window, div,
};

/// `words` in a line that narrows, and what says them whole over all of the
/// box the two are put in; `id` is that tooltip's own in the box.
pub(crate) fn cut_words(id: impl Into<ElementId>, words: SharedString) -> (gpui::Div, WhenCut) {
    let text = StyledText::new(words.clone());
    let drawn = text.layout().clone();
    let tip = div()
        .id(id)
        .absolute()
        .inset_0()
        .tooltip(crate::wrapping_tip(words.clone()))
        .into_any_element();
    let line = div()
        .min_w_0()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text);
    let whole = WhenCut {
        words,
        drawn,
        tip,
        cut: false,
    };
    (line, whole)
}

/// `tip`, there only while `drawn` holds less than `words`. Left out of the
/// frame otherwise, so a tooltip of what it stands on is not hidden by one
/// that has nothing to add.
pub(crate) struct WhenCut {
    words: SharedString,
    drawn: TextLayout,
    tip: AnyElement,
    cut: bool,
}

impl IntoElement for WhenCut {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for WhenCut {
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
        (self.tip.request_layout(window, cx), ())
    }

    // The words are laid out by now, with the ellipsis in them where they
    // were cut: this frame's own answer.
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.cut = self.drawn.text() != self.words.as_ref();
        if self.cut {
            self.tip.prepaint(window, cx);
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
        if self.cut {
            self.tip.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests;
