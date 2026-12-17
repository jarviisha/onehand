use crate::overlay::{Overlays as _, add_root_window, init};
use gpui::{
    AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point,
    px, size,
};
use std::cell::Cell;
use std::rc::Rc;

/// A page holding the keyboard, as the app's view always does.
struct Page(FocusHandle);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().id("page").track_focus(&self.0).size_full())
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    page: FocusHandle,
}

fn rig(cx: &mut TestAppContext) -> Rig<'_> {
    cx.update(init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let page = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let held = page.clone();
    let window = add_root_window(cx, move |_, cx| cx.new(|_| Page(held)));
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.simulate_resize(size(px(1000.), px(800.)));
    cx.update(|window, cx| window.focus(&page, cx));
    cx.run_until_parked();
    Rig { cx, page }
}

impl Rig<'_> {
    fn dialogs(&mut self) -> usize {
        self.cx
            .update(|window, cx| super::Layer::dialogs(window, cx))
    }

    fn focused(&mut self, handle: &FocusHandle) -> bool {
        let handle = handle.clone();
        self.cx.update(move |window, _| handle.is_focused(window))
    }

    fn key(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.cx.run_until_parked();
    }

    /// A key pressed and let go, as a control hears a press.
    fn press(&mut self, key: &str) {
        let keystroke = gpui::Keystroke::parse(key).expect("a key");
        self.cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.simulate_event(gpui::KeyUpEvent { keystroke });
        self.cx.run_until_parked();
    }

    fn handle(&mut self) -> FocusHandle {
        self.cx.update(|_, cx| cx.focus_handle().tab_stop(true))
    }

    fn open(&mut self, build: impl Fn(super::Dialog) -> super::Dialog + 'static) {
        self.cx
            .update(move |window, cx| window.open_dialog(cx, move |d, _, _| build(d)));
        self.cx.run_until_parked();
    }
}

fn stop(handle: &FocusHandle, id: &'static str) -> impl IntoElement {
    div().id(id).track_focus(handle).w(px(40.)).h(px(20.))
}

/// The keyboard goes into a dialog on opening, Tab never leaves it, and
/// Escape gives it back to the page.
#[gpui::test]
fn a_dialog_keeps_the_keyboard_till_it_closes(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let (one, two) = (rig.handle(), rig.handle());
    let (a, b) = (one.clone(), two.clone());
    rig.open(move |d| {
        d.close_button(false)
            .child(stop(&a, "one"))
            .child(stop(&b, "two"))
    });
    let page = rig.page.clone();
    assert!(!rig.focused(&page), "the dialog took the keyboard");
    for _ in 0..4 {
        rig.key("tab");
        assert!(rig.focused(&one) || rig.focused(&two), "Tab stays inside");
    }
    assert!(rig.focused(&two), "and goes round: one, two, one, two");
    rig.key("shift-tab");
    assert!(rig.focused(&one) || rig.focused(&two));
    rig.key("escape");
    assert_eq!(rig.dialogs(), 0);
    assert!(rig.focused(&page), "the keyboard is back on the page");
}

/// Escape closes only the dialog on top; the one under takes the keyboard.
#[gpui::test]
fn escape_closes_only_the_top_dialog(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let under = rig.handle();
    let held = under.clone();
    rig.open(move |d| d.close_button(false).child(stop(&held, "under")));
    rig.key("tab");
    assert!(rig.focused(&under));
    rig.open(|d| d);
    assert_eq!(rig.dialogs(), 2);
    rig.key("escape");
    assert_eq!(rig.dialogs(), 1);
    assert!(rig.focused(&under), "back to what held it under");
}

/// Enter closes a dialog with nothing to run, keeps one whose answer says
/// no; what closing runs runs on Escape, never on a close by hand.
#[gpui::test]
fn enter_and_escape_run_what_the_dialog_was_given(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.open(|d| d);
    rig.key("enter");
    assert_eq!(rig.dialogs(), 0, "Enter with nothing to run closes it");

    let closed = Rc::new(Cell::new(0));
    let seen = closed.clone();
    rig.open(move |d| {
        let seen = seen.clone();
        d.on_ok(|_, _, _| false)
            .on_close(move |_, _, _| seen.set(seen.get() + 1))
    });
    rig.key("enter");
    assert_eq!(rig.dialogs(), 1, "its answer kept it");
    assert_eq!(closed.get(), 0);
    rig.key("escape");
    assert_eq!(rig.dialogs(), 0);
    assert_eq!(closed.get(), 1, "Escape runs what closing runs");

    let seen = closed.clone();
    rig.open(move |d| {
        let seen = seen.clone();
        d.on_close(move |_, _, _| seen.set(seen.get() + 1))
    });
    rig.cx.update(|window, cx| window.close_dialog(cx));
    rig.cx.run_until_parked();
    assert_eq!(closed.get(), 1, "a close by hand runs nothing");
}

/// The keyboard comes back after an Enter only once the dialog has settled.
#[gpui::test]
fn the_keyboard_comes_back_after_enter_once_settled(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.open(|d| d);
    rig.key("enter");
    let page = rig.page.clone();
    assert!(!rig.focused(&page));
    rig.cx.executor().advance_clock(super::SETTLE);
    rig.cx.run_until_parked();
    assert!(rig.focused(&page));
}

/// A dialog opened while the keyboard is still on its way back takes it
/// over, and gives the keyboard back to the page when it closes.
#[gpui::test]
fn a_dialog_opened_while_settling_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.open(|d| d);
    rig.key("enter");
    rig.open(|d| d);
    rig.cx.executor().advance_clock(super::SETTLE);
    rig.cx.run_until_parked();
    rig.key("escape");
    let page = rig.page.clone();
    assert!(rig.focused(&page));
}

/// A press on the dim closes a dialog that allows it, never one that does
/// not, never an alert, and never in the window's top band.
#[gpui::test]
fn a_press_outside_closes_only_what_allows_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let outside = point(px(20.), px(700.));
    let band = point(px(20.), px(10.));
    let press = |rig: &mut Rig, at| {
        rig.cx.simulate_click(at, gpui::Modifiers::none());
        rig.cx.run_until_parked();
    };
    rig.open(|d| d);
    press(&mut rig, band);
    assert_eq!(rig.dialogs(), 1, "the top band passes through");
    press(&mut rig, outside);
    assert_eq!(rig.dialogs(), 0);

    rig.open(|d| d.overlay_closable(false));
    press(&mut rig, outside);
    assert_eq!(rig.dialogs(), 1);
    rig.key("escape");

    rig.cx
        .update(|window, cx| window.open_alert(cx, |alert, _, _| alert.title("Sure?")));
    rig.cx.run_until_parked();
    press(&mut rig, outside);
    assert_eq!(rig.dialogs(), 1, "an alert is answered");
}

/// Escape closes the sheet and the keyboard goes back; a second sheet takes
/// the first one's place.
#[gpui::test]
fn a_sheet_closes_on_escape_and_a_second_replaces_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let has = |rig: &mut Rig| {
        rig.cx
            .update(|window, cx| super::Layer::has_sheet(window, cx))
    };
    for _ in 0..2 {
        rig.cx
            .update(|window, cx| window.open_sheet(cx, |sheet, _, _| sheet.title("Details")));
        rig.cx.run_until_parked();
    }
    assert!(has(&mut rig));
    rig.key("escape");
    assert!(!has(&mut rig), "one Escape closes it: there was one");
    let page = rig.page.clone();
    assert!(rig.focused(&page));
}

/// *Keep* closes a question and runs nothing; its danger word closes it and
/// runs what it asked for, once.
#[gpui::test]
fn a_question_runs_its_answer_once(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let ran = Rc::new(Cell::new(0));
    let on = rig.cx.update(|_, cx| cx.new(|_| ()));
    let ask = |rig: &mut Rig, ran: Rc<Cell<i32>>| {
        let on = on.clone();
        rig.cx.update(move |window, cx| {
            let ask = crate::Confirm {
                id: "q",
                title: "Remove it?".into(),
                act: "Remove",
                ..Default::default()
            };
            crate::confirm_on(on, ask, window, cx, move |_, _, _| ran.set(ran.get() + 1));
        });
        rig.cx.run_until_parked();
    };
    // Tab reaches its words in order, *Keep* first; Space presses one.
    ask(&mut rig, ran.clone());
    rig.key("tab");
    rig.press("space");
    assert_eq!((rig.dialogs(), ran.get()), (0, 0));
    ask(&mut rig, ran.clone());
    rig.key("enter");
    assert_eq!((rig.dialogs(), ran.get()), (0, 0), "Enter keeps");
    ask(&mut rig, ran.clone());
    rig.key("tab");
    rig.key("tab");
    rig.press("space");
    assert_eq!((rig.dialogs(), ran.get()), (0, 1));
}

/// A window under the root, and the boxes of the dialogs it opens.
fn bounds_of(
    cx: &mut TestAppContext,
    tall: bool,
    stacked: bool,
    narrow: bool,
) -> Vec<gpui::Bounds<gpui::Pixels>> {
    let window = add_root_window(cx, |_, cx| cx.new(|cx| Page(cx.focus_handle())));
    let cx = &mut VisualTestContext::from_window(window, cx);
    let width = if narrow { px(400.) } else { px(1000.) };
    cx.simulate_resize(size(width, px(800.)));
    cx.run_until_parked();
    let height = if tall { px(2000.) } else { px(100.) };
    let shown = if stacked { 2 } else { 1 };
    for _ in 0..shown {
        cx.update(move |window, cx| {
            let body = move || div().w(px(200.)).h(height);
            window.open_dialog(cx, move |d, _, _| d.close_button(false).child(body()));
        });
        cx.run_until_parked();
    }
    ["dialog-0", "dialog-1"][..shown]
        .iter()
        .map(|name| cx.debug_bounds(name).expect("drawn"))
        .collect()
}

/// Each dialog stands where gpui-component's stood: a question's width centred
/// a tenth down, a tall one held a margin inside, a narrow window's width,
/// each stacked one a step lower. Taken while the two agreed exactly; each
/// case is tall, stacked, narrow as its bits say, x, y, width and height.
#[gpui::test]
fn a_dialog_stands_where_the_table_says(cx: &mut TestAppContext) {
    const STANDS: [&[[f32; 4]]; 8] = [
        &[[276., 80., 448., 134.]],
        &[[276., 16., 448., 768.]],
        &[[276., 80., 448., 134.], [276., 96., 448., 134.]],
        &[[276., 16., 448., 768.], [276., 32., 448., 752.]],
        &[[16., 80., 368., 134.]],
        &[[16., 16., 368., 768.]],
        &[[16., 80., 368., 134.], [16., 96., 368., 134.]],
        &[[16., 16., 368., 768.], [16., 32., 368., 752.]],
    ];
    cx.update(init);
    cx.update(|cx| cx.set_reduce_motion(true));
    for (case, stands) in STANDS.iter().enumerate() {
        let (tall, stacked, narrow) = (case & 1 != 0, case & 2 != 0, case & 4 != 0);
        let want: Vec<_> = stands
            .iter()
            .map(|[x, y, w, h]| {
                gpui::Bounds::new(gpui::point(px(*x), px(*y)), size(px(*w), px(*h)))
            })
            .collect();
        assert_eq!(
            bounds_of(cx, tall, stacked, narrow),
            want,
            "tall {tall}, stacked {stacked}, narrow {narrow}"
        );
    }
}

#[test]
fn the_entrance_curve_ends_where_it_starts_and_stops() {
    assert_eq!(crate::overlay::settle(0.), 0.);
    assert!((crate::overlay::settle(1.) - 1.).abs() < 1e-6);
    assert!(crate::overlay::settle(0.5) > 0.5, "quick out, slow in");
}

/// Text in a dialog takes a drag across it, and the selection lives on
/// through the frames drawn while the drag is held.
#[gpui::test]
fn text_in_a_dialog_takes_a_selection(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.open(|d| {
        d.close_button(false).child(
            div()
                .debug_selector(|| "words".into())
                .w(px(300.))
                .child(crate::markdown("words", "alpha beta gamma delta").selectable(true)),
        )
    });
    let words = rig.cx.debug_bounds("words").expect("drawn");
    let (from, to) = (
        point(words.left() + px(2.), words.top() + px(6.)),
        point(words.right() - px(2.), words.top() + px(6.)),
    );
    rig.cx
        .simulate_mouse_down(from, gpui::MouseButton::Left, gpui::Modifiers::none());
    for step in 1..=4 {
        let at = point(from.x + (to.x - from.x) * (step as f32 / 4.), from.y);
        rig.cx
            .simulate_mouse_move(at, gpui::MouseButton::Left, gpui::Modifiers::none());
        rig.cx.run_until_parked();
    }
    rig.cx
        .simulate_mouse_up(to, gpui::MouseButton::Left, gpui::Modifiers::none());
    rig.cx.run_until_parked();
    let picked = rig.cx.update(crate::selection::selected_text);
    assert!(picked.contains("beta"), "selected {picked:?}");
}
