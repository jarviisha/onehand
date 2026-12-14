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

/// Make `scope` the window's active one: text under any other takes no part
/// in a selection till another is made so.
pub(crate) fn activate(scope: SelectionScope, window: &mut gpui::Window, cx: &mut gpui::App) {
    gpui_base::TextSelection::activate_scope(scope.0, window, cx);
}
