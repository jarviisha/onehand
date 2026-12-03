use super::{Overlays as _, add_root_window, hear_key_up, init};
use gpui::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div,
};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Empty;

impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A window under the root has the dialog layer: a dialog opened on it is
/// open, and closes again.
#[gpui::test]
fn a_window_root_opens_and_closes_a_dialog(cx: &mut TestAppContext) {
    cx.update(init);
    let window = add_root_window(cx, |_, cx| cx.new(|_| Empty));
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.run_until_parked();
    cx.update(|window, cx| window.open_dialog(cx, |dialog, _, _| dialog));
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_dialog(cx)));
    cx.update(|window, cx| window.close_dialog(cx));
    cx.run_until_parked();
    assert!(!cx.update(|window, cx| window.has_dialog(cx)));
}

struct Focused(gpui::FocusHandle);

impl Render for Focused {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.0).size_full()
    }
}

static HEARD: AtomicUsize = AtomicUsize::new(0);

/// A key released in a window built after the hook was set is heard.
#[gpui::test]
fn a_key_released_is_heard_on_a_window_built_after(cx: &mut TestAppContext) {
    cx.update(init);
    cx.update(|cx| hear_key_up(cx, |_, _, _| _ = HEARD.fetch_add(1, Ordering::SeqCst)));
    let window = add_root_window(cx, |_, cx| cx.new(|cx| Focused(cx.focus_handle())));
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.run_until_parked();
    // Focus a part of the window's view, as the app always holds it.
    cx.update(|window, cx| {
        let view = window
            .root::<gpui_component::Root>()
            .flatten()
            .expect("root");
        let focus = view
            .read(cx)
            .view()
            .clone()
            .downcast::<Focused>()
            .expect("view")
            .read(cx)
            .0
            .clone();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    let before = HEARD.load(Ordering::SeqCst);
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("a").unwrap(),
    });
    cx.run_until_parked();
    assert!(HEARD.load(Ordering::SeqCst) > before);
}
