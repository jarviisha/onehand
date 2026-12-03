//! A row that opens what is under it: toggled by a press and by the keys,
//! its chevron's column kept on a row with nothing to open, its time whole.

use super::fold_row;
use gpui::{
    Context, FocusHandle, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px, rems,
};
use std::cell::Cell;
use std::rc::Rc;

struct Folds {
    focus: FocusHandle,
    still: FocusHandle,
    toggled: Rc<Cell<usize>>,
}

impl Render for Folds {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let toggled = self.toggled.clone();
        div()
            .w(rems(14.))
            .child(
                fold_row("folds", &self.focus, "word ".repeat(30))
                    .detail("why it ran")
                    .time("2h ago")
                    .toggles(
                        false,
                        Rc::new(move |_, _, _| toggled.set(toggled.get() + 1)),
                    ),
            )
            .child(fold_row("still", &self.still, "a binary file").code_title())
    }
}

fn mounted(cx: &mut TestAppContext) -> (gpui::Entity<Folds>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    cx.add_window_view(|_, cx| Folds {
        focus: cx.focus_handle().tab_stop(true),
        still: cx.focus_handle().tab_stop(true),
        toggled: Rc::default(),
    })
}

fn key(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse(key).unwrap(),
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_fold_row_toggles_on_press_enter_and_space(cx: &mut TestAppContext) {
    let (view, cx) = mounted(cx);
    cx.run_until_parked();
    let row = cx.debug_bounds("folds").expect("row");
    cx.simulate_click(row.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    cx.run_until_parked();
    key(cx, "enter");
    key(cx, "space");
    assert_eq!(cx.update(|_, cx| view.read(cx).toggled.get()), 3);
}

#[gpui::test]
fn a_fold_row_without_toggles_keeps_the_chevrons_column(cx: &mut TestAppContext) {
    let (_, cx) = mounted(cx);
    cx.run_until_parked();
    let one = cx.debug_bounds("folds-title").expect("title");
    let two = cx.debug_bounds("still-title").expect("title");
    assert_eq!(one.left(), two.left());
}

#[gpui::test]
fn fold_row_time_stays_whole_at_the_narrowest(cx: &mut TestAppContext) {
    let (_, cx) = mounted(cx);
    cx.run_until_parked();
    let row = cx.debug_bounds("folds").expect("row");
    let time = cx.debug_bounds("folds-time").expect("time");
    let title = cx.debug_bounds("folds-title").expect("title");
    assert!(time.right() <= row.right(), "{time:?} inside {row:?}");
    assert!(title.right() <= time.left(), "{title:?} before {time:?}");
}
