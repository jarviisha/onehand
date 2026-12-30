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
                    .tip(vec!["its name whole".into()])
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
    cx.update(crate::init);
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

/// A row with nothing to open is no tab stop: Tab passes it by.
#[gpui::test]
fn a_fold_row_without_toggles_takes_no_tab_stop(cx: &mut TestAppContext) {
    let (view, cx) = mounted(cx);
    cx.run_until_parked();
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    let still = cx.update(|_, cx| view.read(cx).still.clone());
    assert!(!cx.update(|window, _| still.is_focused(window)));
}

const WHY: &str = "why it ran, in words long enough to want the room";

struct Detailed;

impl Render for Detailed {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::InteractiveElement as _;
        window.set_rem_size(px(16.));
        let focus = cx.focus_handle();
        div()
            .child(
                // The words at their own width, in a row that does not stretch them.
                div().flex().child(
                    div()
                        .debug_selector(|| "natural".into())
                        .text_xs()
                        .child(WHY),
                ),
            )
            .child(
                div().w(rems(40.)).child(
                    fold_row("detailed", &focus, "Run 2")
                        .detail(WHY)
                        .time("2h ago")
                        .toggles(false, Rc::new(|_, _, _| {})),
                ),
            )
    }
}

/// The detail takes all the room the name and the time leave it: where it
/// fits whole there, it is drawn whole.
#[gpui::test]
fn a_fold_rows_detail_takes_the_room_left(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| Detailed);
    cx.run_until_parked();
    let whole = cx.debug_bounds("natural").expect("words").size.width;
    let drawn = cx
        .debug_bounds("detailed-detail")
        .expect("detail")
        .size
        .width;
    assert!(
        drawn >= whole,
        "the detail is cut to {drawn:?} under its {whole:?}"
    );
}

struct AtStep;

impl Render for AtStep {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = cx.focus_handle();
        div()
            .child(fold_row("plain", &focus, "Plan").toggles(false, Rc::new(|_, _, _| {})))
            .child(
                fold_row("step", &focus, "Plan")
                    .in_timeline()
                    .toggles(false, Rc::new(|_, _, _| {})),
            )
    }
}

/// What a row opens onto stands under its name, in a timeline too.
#[gpui::test]
fn a_fold_rows_name_starts_where_its_body_does(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|window, _| {
        window.set_rem_size(px(16.));
        AtStep
    });
    cx.run_until_parked();
    for (row, title) in [("plain", "plain-title"), ("step", "step-title")] {
        let left = cx.debug_bounds(row).expect(row).left();
        let name = cx.debug_bounds(title).expect(title).left();
        assert_eq!(name - left, super::FOLD_ROW_INDENT.to_pixels(px(16.)));
    }
}

/// A name the row cuts is said whole on a hover.
#[gpui::test]
fn a_fold_rows_tip_shows_on_a_hover(cx: &mut TestAppContext) {
    let (_, cx) = mounted(cx);
    cx.run_until_parked();
    assert!(cx.debug_bounds("tooltip").is_none());
    let row = cx.debug_bounds("folds").expect("row");
    cx.simulate_mouse_move(row.center(), None, gpui::Modifiers::none());
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    assert!(cx.debug_bounds("tooltip").is_some());
}
