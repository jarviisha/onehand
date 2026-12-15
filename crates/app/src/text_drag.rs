//! A text drag stays in the region it began in.
//!
//! The library's text selection reads the whole window as one document: every
//! selectable block registers with the window's one selection, and a drag ends
//! on whichever block lies under the pointer, or the nearest one above it. A
//! drag begun in the conversation therefore ran on into the Workbench's
//! Markdown, and one begun there ran back into the conversation.
//!
//! The only partition the library offers is a scope, and only the window's
//! active scope takes part, which the library's root sets to the window's own
//! on every frame. So the other regions are not given a
//! scope of their own at rest: while a drag that began in one region is held,
//! every other region is drawn under a scope that is never active, and its
//! blocks drop out of the drag. Releasing the button gives them back, so the
//! next press anywhere starts as it always did. While a dialog or sheet is
//! up every region waits aside, so a drag begun in it keeps to it.

use gpui::{
    App, Div, Global, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    MouseUpEvent, Window,
};
use onehand_ui::{InSelectionScope as _, Overlays as _};

/// A part of the window a text drag cannot leave.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Region {
    Conversation,
    Workbench,
}

/// The region the held drag began in, and the scope the others wait under.
struct Held {
    region: Option<Region>,
    aside: onehand_ui::SelectionScope,
}

impl Global for Held {}

fn held(cx: &mut App) -> &mut Held {
    if !cx.has_global::<Held>() {
        cx.set_global(Held {
            region: None,
            aside: onehand_ui::SelectionScope::new(),
        });
    }
    cx.global_mut::<Held>()
}

/// `body` as `region`: a press in it claims the drag for it, the release
/// (wherever it lands) frees it, and while another region holds the drag its
/// text takes no part in the selection, nor while a dialog or sheet is up.
pub(crate) fn region(
    region: Region,
    body: Div,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let layered = window.has_dialog(cx) || window.has_sheet(cx);
    let state = held(cx);
    let scope = match state.region {
        _ if layered => state.aside,
        Some(other) if other != region => state.aside,
        _ => onehand_ui::SelectionScope::default(),
    };
    // A press anywhere in the region, in the capture phase, so a block that
    // stops the press for its own selection still claims the drag here.
    let claim = move |_: &MouseDownEvent, _: &mut Window, cx: &mut App| {
        if held(cx).region != Some(region) {
            held(cx).region = Some(region);
            cx.refresh_windows();
        }
    };
    let free = |_: &MouseUpEvent, _: &mut Window, cx: &mut App| {
        if held(cx).region.take().is_some() {
            cx.refresh_windows();
        }
    };
    body.capture_any_mouse_down(claim)
        .capture_any_mouse_up(free)
        .on_mouse_up_out(MouseButton::Left, free)
        .in_selection_scope(scope)
}

#[cfg(test)]
mod tests {
    use super::{Region, region};
    use gpui::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
        ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div,
        point, px, size,
    };
    use onehand_ui::Overlays as _;

    struct Page;

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let body = div().size_full().child(
                div()
                    .debug_selector(|| "page".into())
                    .w(px(300.))
                    .child(onehand_ui::markdown("page", "page words here").selectable(true)),
            );
            region(Region::Conversation, body, window, cx)
        }
    }

    /// A drag begun in a dialog's text and carried out over the page keeps to
    /// the dialog.
    #[gpui::test]
    fn a_drag_in_a_dialog_keeps_out_of_the_page(cx: &mut TestAppContext) {
        cx.update(onehand_ui::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = onehand_ui::add_root_window(cx, |_, cx| cx.new(|_| Page));
        let cx = VisualTestContext::from_window(window, cx).into_mut();
        cx.simulate_resize(size(px(1000.), px(800.)));
        cx.update(|window, cx| {
            window.open_dialog(cx, |dialog, _, _| {
                dialog.close_button(false).child(
                    div()
                        .debug_selector(|| "words".into())
                        .w(px(300.))
                        .child(onehand_ui::markdown("words", "dialog words").selectable(true)),
                )
            });
        });
        cx.run_until_parked();
        let words = cx.debug_bounds("words").expect("drawn");
        let page = cx.debug_bounds("page").expect("drawn");
        let from = point(words.left() + px(60.), words.top() + px(6.));
        let to = point(page.left() + px(2.), page.top() + px(6.));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        for step in 1..=4 {
            let at = from + (to - from) * (step as f32 / 4.);
            cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
        }
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        let picked = cx.update(onehand_ui::selected_text);
        assert!(picked.contains("dia"), "selected {picked:?}");
        assert!(!picked.contains("page"), "selected {picked:?}");
    }
}
