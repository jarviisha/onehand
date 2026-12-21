use super::{Overlays as _, add_root_window, hear_key_up, init};
use gpui::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div,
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
        let view = window.root::<super::root::Root>().flatten().expect("root");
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

/// Each size a dialog takes by its role stands inside a window narrower
/// than it, its title row at its whole width.
#[gpui::test]
fn a_dialog_role_never_runs_past_the_window(cx: &mut TestAppContext) {
    use super::DialogSize;
    cx.update(init);
    let window = add_root_window(cx, |_, cx| cx.new(|_| Empty));
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.simulate_resize(gpui::size(gpui::px(720.), gpui::px(480.)));
    cx.run_until_parked();
    for size in [
        DialogSize::Question,
        DialogSize::Form,
        DialogSize::Viewer,
        DialogSize::Table,
    ] {
        cx.update(move |window, cx| {
            window.open_dialog(cx, move |dialog, window, _| {
                dialog
                    .size(size, window)
                    .content(|body, _, cx| body.titled("A dialog", cx))
            })
        });
        cx.run_until_parked();
        let title = cx.debug_bounds("dialog-title").expect("title row");
        assert!(
            title.left() >= gpui::px(0.) && title.right() <= gpui::px(720.),
            "{size:?} runs past the window: {title:?}"
        );
        cx.update(|window, cx| window.close_dialog(cx));
        cx.run_until_parked();
    }
}

struct Footed;

impl Render for Footed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(gpui::px(600.)).child(
            super::dialog_actions(crate::action("dismiss").label("Cancel"))
                .primary(crate::action("primary").label("Save"))
                .third(crate::action("third").label("Use the automatic title")),
        )
    }
}

/// A dialog's actions stand in one order: a third at the start, apart, then
/// the one that dismisses, then the primary at the end.
#[gpui::test]
fn dialog_actions_stand_in_order(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| Footed);
    cx.run_until_parked();
    let third = cx.debug_bounds("dialog-third").expect("third");
    let dismiss = cx.debug_bounds("dialog-dismiss").expect("dismiss");
    let primary = cx.debug_bounds("dialog-primary").expect("primary");
    let row = cx.debug_bounds("dialog-actions").expect("actions");
    assert!(third.right() < dismiss.left() && dismiss.right() <= primary.left());
    assert_eq!(primary.right(), row.right());
}

/// An alert asks one thing and has no close mark: it is answered.
#[gpui::test]
fn an_alert_has_no_close_mark(cx: &mut TestAppContext) {
    cx.update(init);
    let window = add_root_window(cx, |_, cx| cx.new(|_| Empty));
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.open_alert(cx, |alert, _, _| {
            alert
                .title("Retry it?")
                .actions(super::dialog_actions(crate::action("no").label("Keep it")))
        })
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("dialog-actions").is_some());
    assert!(cx.debug_bounds("dialog-close").is_none());
}

/// A form's body scrolls under a plain wheel and stays put under a sideways
/// one, which is a wide table's in it.
#[gpui::test]
fn a_sideways_wheel_leaves_a_form_where_it_is(cx: &mut TestAppContext) {
    use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, TouchPhase, point, px, size};
    cx.update(init);
    let window = add_root_window(cx, |_, cx| cx.new(|_| Empty));
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.simulate_resize(size(px(800.), px(500.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.open_dialog(cx, |dialog, _, _| {
            dialog.content(|content, window, cx| {
                content.form("wheel-form", "Form", div().h(px(2000.)), window, cx)
            })
        })
    });
    cx.run_until_parked();
    let mut after = |x: f32, y: f32| {
        cx.simulate_event(ScrollWheelEvent {
            position: point(px(400.), px(250.)),
            delta: ScrollDelta::Pixels(point(px(x), px(y))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
        });
        cx.run_until_parked();
        cx.debug_bounds("wheel-form").expect("no form").origin.y
    };
    let start = after(0., 0.);
    assert_eq!(
        after(-100., 0.),
        start,
        "a sideways wheel scrolled the form"
    );
    assert_eq!(after(0., -100.), start - px(100.));
}
