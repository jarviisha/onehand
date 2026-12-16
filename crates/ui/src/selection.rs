//! The scope a text selection keeps to, and the window's selection itself.
//!
//! Two selections run side by side until the Markdown view is ours
//! everywhere: the library's, for the text it still draws, and ours.

use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement, Render,
    Styled as _, Window, div,
};

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "reached once the Markdown view is ours")
)]
pub(crate) mod window;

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
        let theirs = gpui_base::ElementExt::text_selection_scope(self, scope.0);
        window::Scoped {
            scope,
            child: theirs.into_element(),
        }
        .into_any_element()
    }
}

impl<T: ParentElement + IntoElement> InSelectionScope for T {}

/// The text selected in `window`, for a test of where a drag reaches.
#[cfg(any(test, feature = "test-support"))]
pub fn selected_text(window: &mut gpui::Window, cx: &mut gpui::App) -> String {
    let theirs = gpui_base::TextSelection::selected_text(window, cx).to_string();
    match theirs.is_empty() {
        true => window::selected_text(window, cx),
        false => theirs,
    }
}

/// A press that selects in a part of its own starts no selection of the
/// window's text: a drag in a box selects the box's words alone.
pub(crate) fn hold_off(window: &Window, cx: &mut App) {
    gpui_base::GlobalState::suppress_text_selection(cx);
    window::hold_off(window, cx);
}

/// Whether `point` is on text a selection in `window` can begin on, the
/// library's or ours.
pub(crate) fn is_selectable_at(
    point: gpui::Point<gpui::Pixels>,
    window: &Window,
    cx: &mut App,
) -> bool {
    gpui_base::TextSelection::is_selectable_at(point, window, cx)
        || window::is_selectable_at(point, window, cx)
}

/// What a window's root carries for its selection: the element that hears
/// every press, first in the root.
struct Layer;

impl Render for Layer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

impl gpui_base::RootPlugin for Layer {
    fn decorate(
        &self,
        surface: AnyElement,
        _: &gpui_base::Root,
        _: &mut Window,
        _: &mut App,
    ) -> impl IntoElement {
        // `size_full`, as the key-up layer's, so the surface keeps the
        // window's size.
        div()
            .size_full()
            .key_context(window::WINDOW_CONTEXT)
            .on_action(|_: &window::Copy, window, cx| window::copy(window, cx))
            .child(window::Layer)
            .child(surface)
            // After every view, dialogs included, has painted.
            .child(gpui::deferred(window::Aim).with_priority(usize::MAX))
    }
}

/// Every window built from here on carries the selection's layer.
pub(crate) fn register(cx: &mut App) {
    window::bind_keys(cx);
    gpui_base::Root::register_plugin::<Layer>(cx, |_, _| Layer);
}
