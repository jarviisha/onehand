//! A row's states: what answers and what does not, the ring over any fill
//! without moving a word, and every builder's words starting on one edge.

use super::{RowKeys, row_frame};
use crate::{Layout as _, Refuses as _, fold_row, lead_row, named_row, pick_row};
use gpui::{
    Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px, rems,
};
use std::cell::Cell;
use std::rc::Rc;

const REMS: [f32; 2] = [16., 24.];

fn words(name: &'static str) -> impl IntoElement {
    div()
        .debug_selector(move || name.into())
        .flex_1()
        .child("Notes")
}

/// Every builder's row, and a frame of each kind, one under another.
struct Rows {
    focus: Vec<FocusHandle>,
    pressed: Rc<Cell<usize>>,
    refused: bool,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let press = || {
            let pressed = self.pressed.clone();
            Rc::new(
                move |_: &gpui::ClickEvent, _: &mut Window, _: &mut gpui::App| {
                    pressed.set(pressed.get() + 1)
                },
            )
        };
        let f = &self.focus;
        div()
            .w(rems(20.))
            .v_flex()
            .child(
                row_frame("own", RowKeys::Own(&f[0]))
                    .debug_selector(|| "own".into())
                    .opens(press())
                    .refuses(self.refused.then_some("Not while it runs"))
                    .child(words("own-title")),
            )
            .child(named_row("named", &f[1], "Notes").opens(press()))
            .child(lead_row("lead", &f[2], "Notes").opens(press()))
            .child(pick_row("pick", true, "Notes").picks(press()))
            .child(fold_row("fold", &f[3], "Notes").toggles(false, press()))
            .child(
                row_frame("still", RowKeys::Still)
                    .debug_selector(|| "still".into())
                    .child(words("still-title")),
            )
    }
}

fn mounted(
    rem: f32,
    refused: bool,
    cx: &mut TestAppContext,
) -> (gpui::Entity<Rows>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        window.set_rem_size(px(rem));
        Rows {
            focus: (0..4).map(|_| cx.focus_handle().tab_stop(true)).collect(),
            pressed: Rc::default(),
            refused,
        }
    });
    cx.run_until_parked();
    (view, cx)
}

#[track_caller]
fn at(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("nothing drawn as {name}"))
}

fn key(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse(key).expect("a key"),
    });
    cx.run_until_parked();
}

/// Every kind of row starts its words the same inset in, at any zoom.
#[gpui::test]
fn every_rows_words_start_on_one_edge(cx: &mut TestAppContext) {
    for rem in REMS {
        let (_, cx) = mounted(rem, false, cx);
        let edge = at(cx, "own").left() + px(0.5 * rem);
        for name in [
            "own-title",
            "named-title",
            "lead-title",
            "pick-title",
            "still-title",
        ] {
            assert_eq!(at(cx, name).left(), edge, "{name} at {rem}");
        }
    }
}

/// The ring lies over the whole row, once, and moves nothing.
#[gpui::test]
fn the_ring_covers_the_row_and_moves_nothing(cx: &mut TestAppContext) {
    for rem in REMS {
        let (view, cx) = mounted(rem, false, cx);
        for (i, row, title) in [
            (0, "own", "own-title"),
            (1, "named", "named-title"),
            (2, "lead", "lead-title"),
            (3, "fold", "fold-title"),
        ] {
            let rest = (at(cx, row), at(cx, title));
            // A key first: the ring is the keyboard's, not a press's.
            key(cx, "shift");
            cx.update(|window, cx| view.read(cx).focus[i].clone().focus(window, cx));
            cx.run_until_parked();
            assert_eq!(at(cx, "row-ring"), rest.0, "{row} at {rem}");
            assert_eq!((at(cx, row), at(cx, title)), rest, "{row} moved");
        }
    }
}

/// A press that takes the focus draws no ring.
#[gpui::test]
fn a_pointers_focus_shows_no_ring(cx: &mut TestAppContext) {
    let (view, cx) = mounted(16., false, cx);
    let row = at(cx, "own");
    cx.simulate_click(row.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| view.read(cx).pressed.get()), 1);
    assert!(cx.debug_bounds("row-ring").is_none());
}

/// Enter and Space press each row that holds the keys, once each; one that
/// refuses answers neither them nor the pointer.
#[gpui::test]
fn the_keys_press_a_row_once_and_a_refusing_one_never(cx: &mut TestAppContext) {
    let (view, cx) = mounted(16., false, cx);
    for i in 0..4 {
        cx.update(|window, cx| view.read(cx).focus[i].clone().focus(window, cx));
        cx.run_until_parked();
        let before = cx.update(|_, cx| view.read(cx).pressed.get());
        key(cx, "enter");
        key(cx, "space");
        let after = cx.update(|_, cx| view.read(cx).pressed.get());
        assert_eq!(after - before, 2, "row {i}");
    }
    let (view, cx) = mounted(16., true, cx);
    cx.update(|window, cx| view.read(cx).focus[0].clone().focus(window, cx));
    cx.run_until_parked();
    key(cx, "enter");
    let row = at(cx, "own");
    cx.simulate_click(row.center(), gpui::Modifiers::none());
    assert_eq!(cx.update(|_, cx| view.read(cx).pressed.get()), 0);
}

struct Unreached;

impl Render for Unreached {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        row_frame("unreached", RowKeys::Still).on_click(|_, _, _| {})
    }
}

#[gpui::test]
#[should_panic(expected = "how the keys reach it")]
fn a_press_the_keys_cannot_reach_is_refused(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.add_window_view(|_, _| Unreached);
    cx.run_until_parked();
}
