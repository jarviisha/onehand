//! A named row under strain: a long and an unbroken title in a narrow box
//! and a wide one, at two rem sizes, with its `⋯` and a control at its end;
//! and the row growing for its lines.

use super::named_row;
use crate::RowAct;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px, rems,
};
use std::rc::Rc;

/// How far two edges may differ and still be the same.
const SLACK: f32 = 0.5;

struct Rows {
    title: String,
    lines: usize,
    width: gpui::Rems,
    rem: Pixels,
    focus: FocusHandle,
}

impl Render for Rows {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.rem);
        let acts: Rc<[RowAct]> = Rc::new([RowAct::new("Open", Rc::new(|_, _, _| {}))]);
        let row = (0..self.lines).fold(
            named_row("strained", &self.focus, self.title.clone()),
            |row, i| row.line(format!("line {i} ").repeat(30)),
        );
        div().w(self.width).child(
            row.acts("Strained actions", acts).control(
                div()
                    .debug_selector(|| "strained-control".into())
                    .w(rems(2.))
                    .h(rems(1.)),
            ),
        )
    }
}

fn long() -> String {
    "word ".repeat(40)
}

fn unbroken() -> String {
    "x".repeat(200)
}

#[track_caller]
fn part(cx: &mut VisualTestContext, sel: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(sel)
        .unwrap_or_else(|| panic!("nothing drawn as {sel}"))
}

fn same(a: Pixels, b: Pixels) -> bool {
    (f32::from(a) - f32::from(b)).abs() <= SLACK
}

/// The row's parts: itself, its title, its slot and its control.
fn parts(
    title: &str,
    lines: usize,
    width: f32,
    rem: f32,
    cx: &mut TestAppContext,
) -> [Bounds<Pixels>; 4] {
    let title = title.to_string();
    let (_, cx) = cx.add_window_view(move |_, cx| Rows {
        title,
        lines,
        width: rems(width),
        rem: px(rem),
        focus: cx.focus_handle(),
    });
    cx.run_until_parked();
    [
        part(cx, "strained"),
        part(cx, "strained-title"),
        part(cx, "strained-slot"),
        part(cx, "strained-control"),
    ]
}

/// How tall the first line under the title is drawn.
fn line_height(width: f32, rem: f32, cx: &mut TestAppContext) -> Pixels {
    let (_, cx) = cx.add_window_view(move |_, cx| Rows {
        title: "Notes".to_string(),
        lines: 1,
        width: rems(width),
        rem: px(rem),
        focus: cx.focus_handle(),
    });
    cx.run_until_parked();
    part(cx, "strained-line-0").size.height
}

/// The widths and rem sizes a row is drawn at.
const DRAWN: [(f32, f32); 4] = [(16., 16.), (16., 24.), (60., 16.), (60., 24.)];

#[gpui::test]
fn a_long_title_is_cut_and_the_rows_end_keeps_its_place(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    for (width, rem) in DRAWN {
        let [row, title, slot, control] = parts("Notes", 1, width, rem, cx);
        for name in [long(), unbroken()] {
            let [named_row, named, named_slot, named_control] = parts(&name, 1, width, rem, cx);
            let at = format!("at {width} rems, {rem} px, a title of {} chars", name.len());
            assert_eq!(named_slot, slot, "{at}: the slot moved");
            assert_eq!(named_control, control, "{at}: the control moved");
            assert!(
                same(named.size.height, title.size.height),
                "{at}: the title took a second line"
            );
            assert!(
                same(named_row.size.height, row.size.height),
                "{at}: the row changed its height"
            );
            assert!(
                named.right() <= named_slot.left(),
                "{at}: the title runs into the slot"
            );
            assert!(
                named_control.right() <= named_row.right(),
                "{at}: the control leaves the row"
            );
        }
    }
}

#[gpui::test]
fn a_row_grows_for_each_line_and_never_wraps_one(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    for (width, rem) in DRAWN {
        let drawn: Vec<[Bounds<Pixels>; 4]> = (0..3)
            .map(|lines| parts("Notes", lines, width, rem, cx))
            .collect();
        let heights: Vec<Pixels> = drawn.iter().map(|parts| parts[0].size.height).collect();
        let at = format!("at {width} rems, {rem} px");
        assert!(
            heights[0] >= px(rem * crate::tokens::ROW_H.0) - px(SLACK),
            "{at}: a row of one line is under its height"
        );
        // Each line is cut on one line at the meta size: shorter than the
        // title's line, and the row grows by that one line and its gap,
        // where wrapped it would grow by two.
        let title = drawn[0][1].size.height;
        for lines in 1..3 {
            let grew = heights[lines] - heights[lines - 1];
            assert!(grew > px(0.), "{at}: line {lines} did not grow the row");
            assert!(
                grew < px(rem * 1.5),
                "{at}: line {lines} took more than one line's room"
            );
        }
        let line = line_height(width, rem, cx);
        assert!(
            line < title,
            "{at}: a line is {line:?} tall, not under the title's {title:?}"
        );
    }
}

/// The answers a waiting row is drawn with, worded as a task row's are, the
/// first the most wanted.
const ANSWERS: [&str; 3] = ["Resume", "Retry…", "Dismiss"];

/// A row waiting on the person, `width` wide: its answers, its acts (or
/// none), and how many times opening it ran.
struct Waiting {
    width: gpui::Rems,
    /// How tall the box clipping the row is, as a list scrolled to cut it
    /// shows it; none, the row whole.
    clip: Option<Pixels>,
    acts: bool,
    focus: FocusHandle,
    opened: Rc<std::cell::Cell<usize>>,
    /// The answers it waits on, by their words.
    answers: Vec<&'static str>,
    /// The words of each answer pressed, in order.
    pressed: Rc<std::cell::RefCell<Vec<&'static str>>>,
}

impl Render for Waiting {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let acts: Rc<[RowAct]> = match self.acts {
            true => (self.answers.iter())
                .map(|label| {
                    let (label, pressed) = (*label, self.pressed.clone());
                    let press = Rc::new(move |_: &_, _: &mut _, _: &mut _| {
                        pressed.borrow_mut().push(label)
                    });
                    RowAct::new(label, press).answer(true)
                })
                .collect(),
            false => Rc::new([]),
        };
        let opened = self.opened.clone();
        div()
            .w(self.width)
            .when_some(self.clip, |b, h| b.h(h).overflow_hidden())
            .child(
                named_row("waiting", &self.focus, long())
                    .line("Needs you")
                    .opens(Rc::new(move |_, _, _| opened.set(opened.get() + 1)))
                    .acts("Waiting actions", acts),
            )
    }
}

/// A waiting row drawn `width` rems wide, and what opening it counts.
fn waiting(
    width: f32,
    clip: Option<Pixels>,
    acts: bool,
    cx: &mut TestAppContext,
) -> (
    gpui::Entity<Waiting>,
    &mut VisualTestContext,
    Rc<std::cell::Cell<usize>>,
) {
    let opened = Rc::new(std::cell::Cell::new(0));
    let counted = opened.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Waiting {
        width: rems(width),
        clip,
        acts,
        focus: cx.focus_handle().tab_stop(true),
        opened: counted,
        answers: ANSWERS.to_vec(),
        pressed: Rc::default(),
    });
    cx.run_until_parked();
    (view, cx, opened)
}

#[gpui::test]
fn answers_give_way_last_first_and_whole_before_the_title_does(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let least = f32::from(px(16.)) * crate::row::NAME_LEAST.0;
    let mut before = 0;
    let mut partly = false;
    for width in [10., 14., 18., 22., 26., 30., 34., 60.] {
        let (_, cx, _) = waiting(width, None, true, cx);
        let at = format!("at {width} rems");
        let drawn: Vec<Option<Bounds<Pixels>>> = (0..ANSWERS.len())
            .map(|i| cx.debug_bounds(Box::leak(format!("waiting-answer-{i}").into_boxed_str())))
            .collect();
        let shown = drawn.iter().take_while(|b| b.is_some()).count();
        assert!(
            drawn[shown..].iter().all(Option::is_none),
            "{at}: an answer was left out before one after it"
        );
        assert!(shown >= before, "{at}: a wider row shows fewer answers");
        before = shown;
        partly |= 0 < shown && shown < ANSWERS.len();
        let [title, slot] = [part(cx, "waiting-title"), part(cx, "waiting-slot")];
        assert!(shown >= 1, "{at}: the answer the row waits on was left out");
        if shown > 1 {
            assert!(
                f32::from(title.size.width) >= least - SLACK,
                "{at}: a later answer stayed while the title went under its least"
            );
        }
        for b in drawn.iter().flatten() {
            assert!(
                b.left() >= title.right(),
                "{at}: an answer lies over the title"
            );
            assert!(b.right() <= slot.left(), "{at}: an answer lies over the ⋯");
        }
        let strip = cx.debug_bounds("waiting-answers");
        for b in drawn.iter().skip(1).flatten() {
            let strip = strip.expect("later answers drawn with no strip round them");
            assert!(
                b.left() >= strip.left() - px(SLACK) && b.right() <= strip.right() + px(SLACK),
                "{at}: an answer is cut by its strip"
            );
        }
    }
    assert_eq!(before, ANSWERS.len(), "a wide row left an answer out");
    assert!(partly, "no width drew some answers and left others out");
}

#[gpui::test]
fn a_row_scrolled_half_out_of_its_list_keeps_its_answers(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx, _) = waiting(60., Some(px(12.)), true, cx);
    for i in 0..ANSWERS.len() {
        let sel: &'static str = Box::leak(format!("waiting-answer-{i}").into_boxed_str());
        assert!(
            cx.debug_bounds(sel).is_some(),
            "answer {i} went with the list's clip, not its own room"
        );
    }
}

#[gpui::test]
fn enter_and_space_open_the_row_the_keyboard_holds(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (view, cx, opened) = waiting(60., None, true, cx);
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    cx.run_until_parked();
    // The test window sends a key's press alone; a focused element is
    // clicked on the release, as the platform sends it.
    let press = |cx: &mut VisualTestContext, key: &str| {
        cx.simulate_keystrokes(key);
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
        });
    };
    press(cx, "enter");
    assert_eq!(opened.get(), 1, "Enter did not open the row");
    press(cx, "space");
    assert_eq!(opened.get(), 2, "Space did not open the row");
    press(cx, "x");
    assert_eq!(opened.get(), 2, "another key opened the row");
}

#[gpui::test]
fn a_row_with_no_acts_draws_no_more(app: &mut TestAppContext) {
    app.update(gpui_component::init);
    {
        let (_, cx, _) = waiting(60., None, false, app);
        assert!(
            cx.debug_bounds("waiting-slot").is_none(),
            "a ⋯ with nothing in it"
        );
    }
    let (_, cx, _) = waiting(60., None, true, app);
    assert!(cx.debug_bounds("waiting-slot").is_some(), "acts with no ⋯");
}

#[gpui::test]
fn the_keyboard_on_an_answer_left_out_goes_back_to_its_row(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (view, cx, _) = waiting(60., None, true, cx);
    let focus = cx.update(|_, cx| view.read(cx).focus.clone());
    // The row, then its answers in order: the last of them holds the keys.
    cx.update(|window, cx| {
        focus.focus(window, cx);
        for _ in 0..ANSWERS.len() {
            window.focus_next(cx);
        }
    });
    cx.run_until_parked();
    let on_last =
        cx.update(|window, cx| focus.contains_focused(window, cx) && !focus.is_focused(window));
    assert!(on_last, "the keys never reached the row's last answer");
    // Narrowed until that answer is left out.
    view.update(cx, |view, cx| {
        view.width = rems(10.);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("waiting-answer-2").is_none(),
        "the last answer still drawn at the narrow width"
    );
    assert!(
        cx.update(|window, _| focus.is_focused(window)),
        "the keys stayed on an answer no longer drawn"
    );
}

#[gpui::test]
fn the_keyboard_stays_on_its_act_when_the_acts_before_it_go(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (view, cx, _) = waiting(60., None, true, cx);
    let focus = cx.update(|_, cx| view.read(cx).focus.clone());
    // On the second answer, Retry.
    cx.update(|window, cx| {
        focus.focus(window, cx);
        window.focus_next(cx);
        window.focus_next(cx);
    });
    cx.run_until_parked();
    // The first answer goes: Retry now stands first, Dismiss second.
    view.update(cx, |view, cx| {
        view.answers = vec!["Retry…", "Dismiss"];
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    let pressed = cx.update(|_, cx| view.read(cx).pressed.borrow().clone());
    assert_eq!(
        pressed,
        vec!["Retry…"],
        "Enter ran another act than the one in hand"
    );
}
