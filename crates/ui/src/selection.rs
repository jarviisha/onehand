//! The scope a text selection keeps to, and the window's selection itself.

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement, Styled as _, Window, div,
};
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) mod window;

/// A scope a text selection keeps to: only text drawn under the window's
/// own, the default, takes part; text under any other waits aside.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct SelectionScope(u64);

impl SelectionScope {
    /// A scope of its own, never the window's, so what is drawn under it
    /// waits aside.
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Drawing a part under a selection scope.
pub trait InSelectionScope: ParentElement + IntoElement + Sized {
    /// Drawn under `scope`.
    fn in_selection_scope(self, scope: SelectionScope) -> AnyElement {
        window::Scoped {
            scope,
            child: self.into_element(),
        }
        .into_any_element()
    }
}

impl<T: ParentElement + IntoElement> InSelectionScope for T {}

/// The text selected in `window`, for a test of where a drag reaches.
#[cfg(any(test, feature = "test-support"))]
pub fn selected_text(window: &mut gpui::Window, cx: &mut gpui::App) -> String {
    window::selected_text(window, cx)
}

/// A press that selects in a part of its own starts no selection of the
/// window's text: a drag in a box selects the box's words alone.
pub(crate) fn hold_off(window: &Window, cx: &mut App) {
    window::hold_off(window, cx);
}

/// Whether `point`, where the pointer is, is on text a selection in
/// `window` can begin on.
pub(crate) fn is_selectable_at(
    point: gpui::Point<gpui::Pixels>,
    window: &Window,
    cx: &App,
) -> bool {
    window::is_selectable_at(point, window, cx)
}

/// `surface`, a window's whole drawing, with what its selection needs round
/// it: the element that hears every press, first; Copy; and, after every
/// view, dialogs included, has painted, the drag's far end aimed again.
pub(crate) fn round(surface: impl IntoElement) -> impl IntoElement {
    // `size_full`, so the surface keeps the window's size.
    div()
        .size_full()
        .key_context(window::WINDOW_CONTEXT)
        .on_action(|_: &window::Copy, window, cx| window::copy(window, cx))
        .child(window::Layer)
        .child(surface)
        .child(gpui::deferred(window::Aim).with_priority(usize::MAX))
}

/// The selection's keys, and its state dropped with each closed window.
pub(crate) fn register(cx: &mut App) {
    window::bind_keys(cx);
    window::forget_closed(cx);
}
