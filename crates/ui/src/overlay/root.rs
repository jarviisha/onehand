//! The root every window is drawn under: the window's view with the dialog,
//! sheet and toast layers over it, in the window's frame, round which the
//! window's selection and a key released anywhere are heard.

use super::{KeyUpHook, frame::Frame, layer::Layer, toasts::Toasts};
use crate::Paint as _;
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div, px,
};

gpui::actions!(
    page,
    [
        /// Focus the next part that takes the keyboard.
        Tab,
        /// Focus the part before.
        TabPrev
    ]
);

/// The key context round a window's page, beneath every part's own: a part
/// deeper in binds its own keys over the page's.
const CONTEXT: &str = "Root";

/// The size of a rem: each part's size is in rems of it.
const REM: gpui::Pixels = px(16.);

pub(crate) struct Root {
    view: AnyView,
    layer: Entity<Layer>,
    toasts: Entity<Toasts>,
}

impl Root {
    pub(crate) fn new(view: AnyView, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let layer = cx.new(|cx| Layer::new(window, cx));
        // Each layer is a view of its own, drawn again when it changes.
        let toasts = cx.new(|cx| Toasts::new(window, cx));
        Self {
            view,
            layer,
            toasts,
        }
    }

    /// The root of `window`; none for a window not built under it.
    pub(crate) fn of(window: &Window) -> Option<Entity<Self>> {
        window.root::<Self>().flatten()
    }

    pub(crate) fn view(&self) -> &AnyView {
        &self.view
    }

    pub(crate) fn layer(&self) -> &Entity<Layer> {
        &self.layer
    }

    pub(crate) fn toasts(&self) -> &Entity<Toasts> {
        &self.toasts
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(REM);
        let palette = cx.palette();
        let page = div()
            .id("root")
            .key_context(CONTEXT)
            .on_action({
                let toasts = self.toasts.clone();
                move |_: &Tab, window, cx| {
                    Toasts::tabbed(&toasts, window, cx, |window, cx| window.focus_next(cx))
                }
            })
            .on_action({
                let toasts = self.toasts.clone();
                move |_: &TabPrev, window, cx| {
                    Toasts::tabbed(&toasts, window, cx, |window, cx| window.focus_prev(cx))
                }
            })
            .relative()
            .size_full()
            .font_family(palette.font_family)
            .bg(palette.background)
            .text_color(palette.foreground)
            // Before the view, to hear a scroll before anything in it.
            .child(crate::surface::gesture::watch())
            .child(self.view.clone())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(self.layer.clone())
                    .child(self.toasts.clone()),
            );
        // The selection inside the frame: the frame keeps the moves over its
        // content to itself, and a listener painted after it hears them first.
        let selecting = Frame::new(crate::selection::round(page));
        let heard = cx.try_global::<KeyUpHook>().map(|hook| hook.0);
        let view = self.view.clone();
        // Round everything, the layers too, so a key let go in a dialog is
        // heard; `size_full`, or the window shrinks to its content.
        div()
            .size_full()
            .capture_key_up(move |event: &gpui::KeyUpEvent, window, cx| {
                if event.keystroke.key == "enter" {
                    Layer::enter_went(false, window, cx);
                }
                if let Some(heard) = heard {
                    heard(&view, event, cx)
                }
            })
            .child(selecting)
    }
}

/// The page's keys.
pub(super) fn bind_keys(cx: &mut App) {
    // Heard before any binding, which keeps a key from its listeners.
    cx.intercept_keystrokes(|event, window, cx| {
        if event.keystroke.key == "enter" {
            Layer::enter_went(true, window, cx)
        }
    })
    .detach();
    cx.bind_keys([
        gpui::KeyBinding::new("tab", Tab, Some(CONTEXT)),
        gpui::KeyBinding::new("shift-tab", TabPrev, Some(CONTEXT)),
    ]);
}

#[cfg(test)]
mod tests;
