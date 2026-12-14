use super::{ENTER, EXIT, STAND, TICK};
use crate::Paint as _;
use crate::overlay::{Overlays as _, add_root_window, init, toasts_shown};
use gpui::{
    AppContext as _, Bounds, Context, IntoElement, Modifiers, MouseButton, ParentElement as _,
    Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px, size,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
}

fn rig(cx: &mut TestAppContext) -> Rig<'_> {
    cx.update(init);
    // Drawn where they rest, not mid-slide.
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = add_root_window(cx, |_, cx| cx.new(|_| Page));
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.simulate_resize(size(px(1000.), px(800.)));
    cx.run_until_parked();
    Rig { cx }
}

impl Rig<'_> {
    fn push(&mut self, toast: crate::Toast) {
        self.cx.update(move |window, cx| window.toast(toast, cx));
        self.cx.run_until_parked();
    }

    fn shown(&mut self) -> usize {
        self.cx.update(toasts_shown)
    }

    fn wait(&mut self, time: Duration) {
        // A tick at a time, so every timer due on the way runs.
        let mut left = time;
        while !left.is_zero() {
            let step = left.min(TICK);
            self.cx.executor().advance_clock(step);
            self.cx.run_until_parked();
            left -= step;
        }
    }

    fn bounds(&mut self, selector: &str) -> Option<Bounds<Pixels>> {
        self.cx
            .debug_bounds(Box::leak(selector.to_string().into_boxed_str()))
    }

    fn hover(&mut self, at: gpui::Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.cx.run_until_parked();
    }
}

/// A way out that counts its presses.
fn way_out(what: &str, presses: &Rc<Cell<u32>>) -> crate::Toast {
    let presses = presses.clone();
    crate::toast::failed_then(what, "no room", "Try again", move |_, _| {
        presses.set(presses.get() + 1)
    })
}

#[gpui::test]
fn a_toast_leaves_by_itself_after_it_stood(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.push(crate::toast::info("Copied"));
    assert_eq!(rig.shown(), 1);
    assert!(rig.bounds("toast-1").is_some(), "drawn");
    rig.wait(ENTER + STAND - TICK);
    assert_eq!(rig.shown(), 1, "still standing");
    rig.wait(TICK);
    assert_eq!(rig.shown(), 1, "going, still there");
    rig.wait(EXIT);
    assert_eq!(rig.shown(), 0, "gone");
    assert!(rig.bounds("toast-1").is_none());
}

#[gpui::test]
fn the_pointer_over_the_column_holds_its_toasts(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.push(crate::toast::info("Copied"));
    let card = rig.bounds("toast-1").expect("drawn");
    rig.hover(card.center());
    rig.wait(ENTER + STAND * 2);
    assert_eq!(rig.shown(), 1, "held while the pointer is over it");
    rig.hover(gpui::point(px(10.), px(700.)));
    rig.wait(STAND + EXIT);
    assert_eq!(rig.shown(), 0, "gone once the pointer left");
}

#[gpui::test]
fn the_keyboard_inside_the_column_holds_its_toasts(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.push(crate::toast::info("Copied"));
    rig.cx.update(|window, cx| {
        let toasts = super::Toasts::of(window, cx).expect("the layer");
        let focus = toasts.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    rig.wait(ENTER + STAND * 2);
    assert_eq!(rig.shown(), 1, "held while the keyboard is inside");
}

#[gpui::test]
fn a_way_out_stays_until_pressed_and_runs_once(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let presses = Rc::new(Cell::new(0));
    rig.push(way_out("Saving", &presses));
    // A toast beside it that keeps the clock running.
    rig.push(crate::toast::info("Copied"));
    rig.wait(ENTER + STAND + EXIT);
    assert_eq!(rig.shown(), 1, "a way out never leaves by itself");
    let button = rig.bounds("toast-way-out-1").expect("its button");
    rig.cx.simulate_click(button.center(), Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(presses.get(), 1);
    rig.wait(EXIT);
    assert_eq!(rig.shown(), 0, "answered, it goes");
    assert_eq!(presses.get(), 1, "once");
}

#[gpui::test]
fn the_close_mark_closes_without_the_way_out(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let presses = Rc::new(Cell::new(0));
    rig.push(way_out("Saving", &presses));
    rig.wait(ENTER);
    let card = rig.bounds("toast-1").expect("drawn");
    rig.hover(card.center());
    let close = rig
        .bounds("toast-close-1")
        .expect("shown under the pointer");
    rig.cx.simulate_click(close.center(), Modifiers::none());
    rig.cx.run_until_parked();
    rig.hover(gpui::point(px(10.), px(700.)));
    rig.wait(EXIT);
    assert_eq!(rig.shown(), 0);
    assert_eq!(presses.get(), 0);
}

#[gpui::test]
fn a_middle_press_closes_a_toast(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.push(crate::toast::warning("Half done"));
    let at = rig.bounds("toast-1").expect("drawn").center();
    rig.cx
        .simulate_mouse_down(at, MouseButton::Middle, Modifiers::none());
    rig.cx
        .simulate_mouse_up(at, MouseButton::Middle, Modifiers::none());
    rig.hover(gpui::point(px(10.), px(700.)));
    rig.wait(EXIT);
    assert_eq!(rig.shown(), 0);
}

#[gpui::test]
fn the_same_failure_takes_the_standing_ones_place(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let presses = Rc::new(Cell::new(0));
    rig.push(way_out("Saving", &presses));
    rig.push(way_out("Saving", &presses));
    assert_eq!(rig.shown(), 1, "replaced");
    assert!(rig.bounds("toast-1").is_none() && rig.bounds("toast-2").is_some());
    rig.push(way_out("Loading", &presses));
    assert_eq!(rig.shown(), 2, "another failure stands beside it");
    rig.push(crate::toast::failed("Saving", "no room"));
    rig.push(crate::toast::failed("Saving", "no room"));
    assert_eq!(rig.shown(), 4, "a plain failure never takes a place");
}

#[gpui::test]
fn the_newest_stands_on_top_and_ten_are_shown(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    for n in 1..=12 {
        rig.push(crate::toast::info(format!("Toast {n}")));
    }
    assert_eq!(rig.shown(), 12, "older ones wait unseen");
    for n in 1..=2 {
        assert!(rig.bounds(&format!("toast-{n}")).is_none(), "{n} unseen");
    }
    let mut above = None::<Bounds<Pixels>>;
    for n in (3..=12).rev() {
        let card = rig.bounds(&format!("toast-{n}")).expect("shown");
        if let Some(above) = above {
            assert_eq!(card.top() - above.bottom(), super::TOAST_GAP, "{n}");
        }
        above = Some(card);
    }
    let newest = rig.bounds("toast-12").expect("shown");
    assert_eq!(newest.size.width, super::COLUMN_W);
    assert_eq!(newest.right(), px(1000.) - super::COLUMN_EDGE);
}

#[gpui::test]
fn a_toast_stands_over_a_dialog(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.cx.update(|window, cx| {
        window.open_dialog(cx, |dialog, _, _| {
            dialog.child(div().h(px(400.)).child("A long form"))
        })
    });
    rig.cx.run_until_parked();
    rig.push(crate::toast::info("Copied"));
    let card = rig.bounds("toast-1").expect("drawn");
    // Inside the dialog, which spans the window's middle.
    let at = gpui::point(px(650.), card.center().y);
    rig.cx
        .simulate_mouse_down(at, MouseButton::Middle, Modifiers::none());
    rig.cx
        .simulate_mouse_up(at, MouseButton::Middle, Modifiers::none());
    rig.hover(gpui::point(px(10.), px(10.)));
    rig.wait(EXIT);
    assert_eq!(rig.shown(), 0, "the press reached the toast");
    assert!(rig.cx.update(|window, cx| window.has_dialog(cx)));
}

#[gpui::test]
fn a_toast_stands_beside_a_sheet(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.cx
        .update(|window, cx| window.open_sheet(cx, |sheet, _, _| sheet.size(px(300.))));
    rig.cx.run_until_parked();
    rig.push(crate::toast::info("Copied"));
    let card = rig.bounds("toast-1").expect("drawn");
    assert_eq!(card.right(), px(1000.) - px(300.) - super::COLUMN_EDGE);
}

#[gpui::test]
fn a_report_says_what_it_has_to(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.cx
        .update(|window, cx| crate::toast::report::<String>(window, cx, "Saving", None, Ok(())));
    assert_eq!(rig.shown(), 0, "nothing to say");
    rig.cx.update(|window, cx| {
        crate::toast::report::<String>(window, cx, "Saving", Some("Saved"), Ok(()))
    });
    assert_eq!(rig.shown(), 1);
    rig.cx.update(|window, cx| {
        crate::toast::report(window, cx, "Saving", None, Err("no room".to_string()))
    });
    assert_eq!(rig.shown(), 2);
}

#[test]
fn the_curve_is_css_ease() {
    let theirs = gpui_base::animation::cubic_bezier(0.25, 0.1, 0.25, 1.);
    for n in 0..=100 {
        let t = n as f32 / 100.;
        assert!((super::ease(t) - theirs(t)).abs() < 1e-3, "{t}");
    }
}

#[gpui::test]
fn the_keyboard_reaches_a_way_out(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let presses = Rc::new(Cell::new(0));
    rig.push(way_out("Saving", &presses));
    rig.cx.update(|window, cx| {
        let toasts = super::Toasts::of(window, cx).expect("the layer");
        let focus = toasts.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.focus_next(cx);
    });
    rig.cx.run_until_parked();
    // Pressed and let go, as a control hears a press.
    let enter = gpui::Keystroke::parse("enter").expect("a key");
    rig.cx.simulate_event(gpui::KeyDownEvent {
        keystroke: enter.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    rig.cx.simulate_event(gpui::KeyUpEvent { keystroke: enter });
    rig.cx.run_until_parked();
    assert_eq!(presses.get(), 1, "Tab from the column lands on its button");
}

#[gpui::test]
fn each_kind_takes_the_librarys_hue(cx: &mut TestAppContext) {
    cx.update(init);
    for mode in [crate::Mode::Light, crate::Mode::Dark] {
        cx.update(|cx| {
            crate::set_mode(mode, None, cx);
            let (ours, theirs) = (cx.palette().clone(), gpui_component::Theme::global(cx));
            assert_eq!(ours.info, theirs.info);
            assert_eq!(ours.success, theirs.success);
            assert_eq!(ours.warning, theirs.warning);
            assert_eq!(ours.danger, theirs.danger);
        });
    }
}
