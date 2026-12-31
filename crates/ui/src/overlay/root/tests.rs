//! The root a window is drawn under: tests.

use crate::overlay::{Overlays as _, add_root_window, init};
use gpui::{
    AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Three parts that take the keyboard, and a count of the keys that reach
/// the page unhandled.
struct Page {
    stops: [FocusHandle; 3],
    keys: Arc<AtomicUsize>,
}

impl Render for Page {
    #[expect(
        clippy::disallowed_methods,
        reason = "a key no binding handled reaches the part with the keyboard, as a terminal hears it"
    )]
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let keys = self.keys.clone();
        div()
            .size_full()
            .on_key_down(move |_, _, _| _ = keys.fetch_add(1, Ordering::SeqCst))
            .children(
                self.stops
                    .iter()
                    .map(|stop| div().track_focus(&stop.clone().tab_stop(true)).h(px(20.))),
            )
    }
}

fn page(cx: &mut TestAppContext) -> (&mut VisualTestContext, [FocusHandle; 3], Arc<AtomicUsize>) {
    cx.update(init);
    let keys = Arc::new(AtomicUsize::new(0));
    let made = std::rc::Rc::new(std::cell::RefCell::new(None));
    let window = add_root_window(cx, {
        let (keys, made) = (keys.clone(), made.clone());
        move |_, cx| {
            let stops = [cx.focus_handle(), cx.focus_handle(), cx.focus_handle()];
            *made.borrow_mut() = Some(stops.clone());
            cx.new(|_| Page { stops, keys })
        }
    });
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    let stops = made.take().expect("built");
    (cx, stops, keys)
}

/// Tab and Shift-Tab step through the page's parts, round from the last to
/// the first.
#[gpui::test]
fn tab_steps_through_the_page(cx: &mut TestAppContext) {
    let (cx, stops, _) = page(cx);
    let focused = |cx: &mut VisualTestContext| {
        cx.update(|window, _| stops.iter().position(|stop| stop.is_focused(window)))
    };
    cx.update(|window, cx| window.focus(&stops[0], cx));
    cx.simulate_keystrokes("tab");
    assert_eq!(focused(cx), Some(1));
    cx.simulate_keystrokes("tab tab");
    assert_eq!(focused(cx), Some(0), "round");
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(focused(cx), Some(2));
}

/// Copy with nothing selected goes on to the part that has the keyboard,
/// as a terminal's Ctrl+C must.
#[gpui::test]
fn copy_with_nothing_selected_goes_on(cx: &mut TestAppContext) {
    let (cx, stops, keys) = page(cx);
    cx.update(|window, cx| window.focus(&stops[0], cx));
    cx.simulate_keystrokes("ctrl-c");
    assert_eq!(keys.load(Ordering::SeqCst), 1);
}

/// A dialog opened from a task draws with nothing else asking a redraw;
/// the page is drawn at a rem of 16 pixels.
#[gpui::test]
fn a_dialog_opened_from_a_task_draws(cx: &mut TestAppContext) {
    let (cx, _, _) = page(cx);
    assert_eq!(cx.update(|window, _| window.rem_size()), px(16.));
    cx.update(|window, cx| {
        window
            .spawn(cx, async move |cx| {
                cx.update(|window, cx| {
                    window.open_dialog(crate::DialogRole::Question, cx, |dialog, _, _| {
                        dialog.child(div().debug_selector(|| "inside".into()).h(px(10.)))
                    })
                })
                .ok();
            })
            .detach();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("inside").is_some(), "drawn");
}

/// A window not built under the root has no layers to open a dialog in.
#[gpui::test]
fn a_plain_window_has_no_layers(cx: &mut TestAppContext) {
    cx.update(init);
    let window = cx.add_window(|_, _| Plain);
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    assert!(!cx.update(|window, cx| window.has_dialog(cx)));
}

struct Plain;

impl Render for Plain {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
