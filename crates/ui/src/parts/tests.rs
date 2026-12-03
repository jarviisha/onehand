use super::key_cap_for;
use gpui::{Context, IntoElement, KeyBinding, Render, TestAppContext, Window, div};

gpui::actions!(parts_test, [Go]);

struct Empty;

impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The key shown for an action is the one bound to it now: rebound, the new
/// key shows, so a control never names a key that no longer does anything.
#[gpui::test]
fn a_key_cap_follows_a_rebinding(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(|cx| cx.bind_keys([KeyBinding::new("ctrl-g", Go, Some("Here"))]));
    let (_, cx) = cx.add_window_view(|_, _| Empty);
    let key = cx.update(|window, _| {
        key_cap_for(&Go, Some("Here"), window).map(|k| k.keystroke().key.clone())
    });
    assert_eq!(key.as_deref(), Some("g"));
    cx.update(|_, cx| {
        cx.clear_key_bindings();
        cx.bind_keys([KeyBinding::new("ctrl-j", Go, Some("Here"))]);
    });
    let key = cx.update(|window, _| {
        key_cap_for(&Go, Some("Here"), window).map(|k| k.keystroke().key.clone())
    });
    assert_eq!(key.as_deref(), Some("j"));
}
