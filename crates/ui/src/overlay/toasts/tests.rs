use super::{ENTER, EXIT, STAND, TICK};
use crate::overlay::{Overlays as _, add_root_window, init, toasts_shown};
use gpui::{
    AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window,
    div, px, size,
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
    let stood = rig.bounds("toast-1").expect("drawn");
    rig.wait(TICK);
    assert_eq!(rig.shown(), 1, "going, still there");
    // The way out is drawn: with motion reduced it lands at once.
    let going = rig.bounds("toast-1").expect("drawn");
    assert!(going.top() < stood.top(), "{going:?} from {stood:?}");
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
fn the_pointer_leaving_the_window_lets_its_toasts_go(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.push(crate::toast::info("Copied"));
    let card = rig.bounds("toast-1").expect("drawn");
    rig.hover(card.center());
    rig.cx.simulate_event(gpui::MouseExitEvent {
        position: card.center(),
        ..Default::default()
    });
    rig.cx.run_until_parked();
    rig.wait(ENTER + STAND + EXIT);
    assert_eq!(rig.shown(), 0, "gone though no move left the column");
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
    rig.wait(EXIT);
    assert_eq!(rig.shown(), 10, "the oldest two went as the newest came");
    for n in 1..=2 {
        assert!(rig.bounds(&format!("toast-{n}")).is_none(), "{n} gone");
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
fn a_dialog_stands_over_a_toast(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.cx.update(|window, cx| {
        window.open_dialog(crate::DialogRole::Question, cx, |dialog, _, _| {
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
    assert_eq!(rig.shown(), 1, "the dialog took the press");
    assert!(rig.cx.update(|window, cx| window.has_dialog(cx)));
}

#[gpui::test]
fn a_toast_stands_beside_a_sheet(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.cx
        .update(|window, cx| window.open_sheet(cx, |sheet, _, _| sheet));
    rig.cx.run_until_parked();
    rig.push(crate::toast::info("Copied"));
    let card = rig.bounds("toast-1").expect("drawn");
    assert_eq!(card.right(), px(1000.) - px(420.) - super::COLUMN_EDGE);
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
    // CSS `ease`, cubic-bezier(.25, .1, .25, 1), at each tenth, as the
    // library's easing gave it.
    const EASE: [f32; 11] = [
        0.0, 0.094795, 0.29524457, 0.5133153, 0.6825404, 0.8024034, 0.8852293, 0.94076467,
        0.97562546, 0.9943164, 1.0,
    ];
    for (n, want) in EASE.iter().enumerate() {
        let t = n as f32 / 10.;
        assert!((super::ease(t) - want).abs() < 1e-3, "{t}");
    }
    for n in 0..100 {
        let (t, next) = (n as f32 / 100., (n + 1) as f32 / 100.);
        assert!(super::ease(next) >= super::ease(t), "it never falls: {t}");
    }
}

/// A page with one field-like stop, holding the keyboard.
struct Desk(gpui::FocusHandle);

impl Render for Desk {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            div()
                .id("desk")
                .track_focus(&self.0)
                .key_context("Desk")
                .size_4(),
        )
    }
}

fn desk(cx: &mut TestAppContext) -> (Rig<'_>, gpui::FocusHandle) {
    cx.update(init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let stop = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let held = stop.clone();
    let window = add_root_window(cx, move |_, cx| cx.new(|_| Desk(held)));
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.simulate_resize(size(px(1000.), px(800.)));
    let on = stop.clone();
    cx.update(|window, cx| window.focus(&on, cx));
    cx.run_until_parked();
    (Rig { cx }, stop)
}

impl Rig<'_> {
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    /// Enter pressed and let go, as a button needs it.
    fn enter(&mut self) {
        let keystroke = gpui::Keystroke::parse("enter").expect("a key");
        self.cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.simulate_event(gpui::KeyUpEvent { keystroke });
        self.cx.run_until_parked();
    }

    fn on(&mut self, stop: &gpui::FocusHandle) -> bool {
        self.cx.update(|window, _| stop.is_focused(window))
    }
}

/// Tab passes a toast that leaves by itself, which has nothing to answer.
#[gpui::test]
fn tab_passes_a_toast_with_no_way_out(cx: &mut TestAppContext) {
    let (mut rig, stop) = desk(cx);
    rig.push(crate::toast::info("Copied"));
    rig.keys("tab");
    assert!(rig.on(&stop));
}

/// Tab reaches the way out, and the keyboard is back on the page by the time
/// its press runs, so what that opens goes back there too.
#[gpui::test]
fn tab_reaches_a_way_out_and_its_press_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (mut rig, stop) = desk(cx);
    let back = Rc::new(Cell::new(None));
    let (seen, page) = (back.clone(), stop.clone());
    rig.push(crate::toast::failed_then(
        "Saving",
        "no room",
        "Try again",
        move |window, _| seen.set(Some(page.is_focused(window))),
    ));
    rig.keys("tab");
    assert!(!rig.on(&stop), "in the toast");
    rig.enter();
    assert_eq!(back.get(), Some(true));
    rig.wait(EXIT);
    assert_eq!(rig.shown(), 0);
    assert!(rig.on(&stop));
}

/// The close mark is the next stop, drawn with no pointer near, and gives the
/// keyboard back without the way out's press; the same failure again, taking
/// the toast's place under the keyboard, gives it back as well.
#[gpui::test]
fn a_toast_that_goes_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (mut rig, stop) = desk(cx);
    let presses = Rc::new(Cell::new(0));
    rig.push(way_out("Saving", &presses));
    assert!(rig.bounds("toast-close-1").is_some());
    rig.keys("tab tab");
    rig.enter();
    assert_eq!(presses.get(), 0);
    assert!(rig.on(&stop), "closed");
    rig.wait(EXIT);
    assert_eq!(rig.shown(), 0);

    rig.push(way_out("Saving", &presses));
    rig.keys("tab");
    assert!(!rig.on(&stop));
    rig.push(way_out("Saving", &presses));
    assert!(rig.on(&stop), "replaced");
}

/// A press on a toast's words, or one closing it, leaves the keyboard where it
/// is, and an answered one answers nothing twice on its way out.
#[gpui::test]
fn a_press_on_a_toast_leaves_the_keyboard(cx: &mut TestAppContext) {
    let (mut rig, stop) = desk(cx);
    let presses = Rc::new(Cell::new(0));
    rig.push(way_out("Saving", &presses));
    rig.wait(ENTER);
    let card = rig.bounds("toast-1").expect("drawn");
    let words = gpui::point(card.left() + px(60.), card.center().y);
    rig.cx.simulate_click(words, Modifiers::none());
    assert!(rig.on(&stop), "its words");
    let button = rig.bounds("toast-way-out-1").expect("drawn").center();
    rig.cx.simulate_click(button, Modifiers::none());
    rig.cx.run_until_parked();
    // Where it is drawn on its way out.
    let going = rig.bounds("toast-way-out-1").expect("drawn").center();
    rig.cx.simulate_click(going, Modifiers::none());
    assert_eq!(presses.get(), 1);
    rig.keys("tab");
    assert!(rig.on(&stop), "no stop on its way out");
    rig.wait(EXIT);
    rig.push(crate::toast::warning("Half done"));
    let at = rig.bounds("toast-2").expect("drawn").center();
    rig.cx
        .simulate_mouse_down(at, MouseButton::Middle, Modifiers::none());
    rig.cx
        .simulate_mouse_up(at, MouseButton::Middle, Modifiers::none());
    assert!(rig.on(&stop), "closed by the middle button");
}

/// The eleventh toast sends the oldest away, and the keyboard in it goes back.
#[gpui::test]
fn a_toast_pushed_out_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (mut rig, stop) = desk(cx);
    let presses = Rc::new(Cell::new(0));
    rig.push(way_out("Saving", &presses));
    rig.keys("tab");
    assert!(!rig.on(&stop));
    for n in 0..super::SHOWN {
        rig.push(crate::toast::info(format!("Toast {n}")));
    }
    assert!(rig.on(&stop));
}

/// The keyboard in the column holds every toast, as the pointer does.
#[gpui::test]
fn the_keyboard_in_the_column_holds_its_toasts(cx: &mut TestAppContext) {
    let (mut rig, stop) = desk(cx);
    let presses = Rc::new(Cell::new(0));
    rig.push(way_out("Saving", &presses));
    rig.push(crate::toast::info("Copied"));
    rig.keys("tab");
    rig.wait(ENTER + STAND * 2);
    assert_eq!(rig.shown(), 2, "held");
    rig.cx.update(|window, cx| window.focus(&stop, cx));
    rig.wait(STAND + EXIT);
    assert_eq!(rig.shown(), 1, "gone once the keyboard left");
}
