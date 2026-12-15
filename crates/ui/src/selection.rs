//! The scope a text selection keeps to.

use gpui::{AnyElement, IntoElement, ParentElement};

/// A scope a text selection keeps to: text drawn under one takes part in a
/// selection only while that scope is the window's active one.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct SelectionScope(gpui_base::TextSelectionScopeId);

impl SelectionScope {
    /// A scope of its own, never the window's active one unless made so.
    pub fn new() -> Self {
        Self(gpui_base::TextSelectionScopeId::new())
    }
}

/// Drawing a part under a selection scope.
pub trait InSelectionScope: ParentElement + IntoElement + Sized {
    /// Drawn under `scope`.
    fn in_selection_scope(self, scope: SelectionScope) -> AnyElement {
        gpui_base::ElementExt::text_selection_scope(self, scope.0).into_any_element()
    }
}

impl<T: ParentElement + IntoElement> InSelectionScope for T {}

/// The text selected in `window`, for a test of where a drag reaches.
#[cfg(any(test, feature = "test-support"))]
pub fn selected_text(window: &mut gpui::Window, cx: &mut gpui::App) -> String {
    gpui_base::TextSelection::selected_text(window, cx).to_string()
}

/// A press that selects in a part of its own starts no selection of the
/// window's text: a drag in a box selects the box's words alone.
pub(crate) fn hold_off(cx: &mut gpui::App) {
    gpui_base::GlobalState::suppress_text_selection(cx);
}
