//! A row's states: what answers and what does not, the ring over any fill
//! without moving a word, and every builder's words starting on one edge.

use super::{RowKeys, look, row_frame};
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

/// Every state is told from the others in both palettes: only a row that
/// answers a press lights up, and a chosen one keeps its fill.
#[gpui::test]
fn each_state_has_its_look(cx: &mut TestAppContext) {
    use crate::{Mode, Paint as _, chosen_fill, chosen_ink, row_muted, set_mode};
    cx.update(|cx| {
        crate::init(cx);
        for mode in [Mode::Dark, Mode::Light] {
            set_mode(mode, None, cx);
            let p = cx.palette();
            let (rest, still) = (
                look(false, true, false, false, cx),
                look(false, false, false, false, cx),
            );
            assert_eq!(
                (rest.fill, rest.hovered, rest.ink),
                (None, Some(p.list_hover), None)
            );
            assert_eq!((still.fill, still.hovered, still.ink), (None, None, None));
            assert_eq!(
                look(false, true, false, true, cx).hovered,
                Some(p.window_hover)
            );
            let chosen = look(true, true, false, false, cx);
            assert_eq!(chosen.fill, Some(chosen_fill(cx)));
            assert_eq!((chosen.hovered, chosen.ink), (None, Some(chosen_ink(cx))));
            for chosen in [false, true] {
                let refusing = look(chosen, false, true, false, cx);
                assert_eq!(refusing.hovered, None, "{mode:?}");
                assert_eq!(refusing.ink, Some(row_muted(chosen, cx)));
                assert_eq!(refusing.fill.is_some(), chosen);
            }
            assert_ne!(Some(chosen_fill(cx)), rest.hovered, "{mode:?}");
        }
    });
}

/// A screen reader hears an option of a list as chosen, and a place, which has
/// no list round it, as a button held down while it shows.
#[gpui::test]
fn a_screen_reader_hears_a_place_apart_from_an_option(cx: &mut TestAppContext) {
    use gpui::{Element as _, Role, accesskit};
    let window = cx.add_empty_window();
    window.update(|_, _| {
        for on in [true, false] {
            let node = |place: bool| {
                let row =
                    super::heard(div().id("row"), Some("Tasks".into()), Some(on), place, true)
                        .into_element();
                let mut node = accesskit::Node::new(row.a11y_role().expect("a role"));
                row.write_a11y_info(&mut node);
                node
            };
            let held = match on {
                true => accesskit::Toggled::True,
                false => accesskit::Toggled::False,
            };
            let (place, option) = (node(true), node(false));
            assert_eq!(place.role(), Role::Button);
            assert_eq!((place.toggled(), place.is_selected()), (Some(held), None));
            assert_eq!(place.label(), Some("Tasks"));
            assert_eq!(option.role(), Role::ListBoxOption);
            assert_eq!((option.toggled(), option.is_selected()), (None, Some(on)));
        }
    });
}

struct Held;

impl Render for Held {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Two rows: the first carries its number, the second takes `1` alone.
struct Drags {
    carried: u8,
    dropped: Rc<Cell<usize>>,
}

impl Render for Drags {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui::AppContext as _;
        let dropped = self.dropped.clone();
        div()
            .w(rems(20.))
            .v_flex()
            .child(
                row_frame("from", RowKeys::List { here: false })
                    .debug_selector(|| "from".into())
                    .on_click(|_, _, _| {})
                    .drags(self.carried, |_, _, _, cx| cx.new(|_| Held))
                    .child(words("from-title")),
            )
            .child(
                row_frame("to", RowKeys::Still)
                    .debug_selector(|| "to".into())
                    .takes(
                        |held: &u8| *held == 1,
                        move |_, _, _| dropped.set(dropped.get() + 1),
                    )
                    .child(words("to-title")),
            )
    }
}

/// A row dragged is let go on the one that takes it, and on no other.
#[gpui::test]
fn a_row_is_carried_to_the_one_that_takes_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for (carried, lands) in [(1, 1), (2, 0)] {
        let dropped = Rc::new(Cell::new(0));
        let seen = dropped.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Drags { carried, dropped });
        cx.run_until_parked();
        let (from, to) = (at(cx, "from").center(), at(cx, "to").center());
        let none = gpui::Modifiers::none();
        cx.simulate_mouse_down(from, gpui::MouseButton::Left, none);
        cx.simulate_mouse_move(
            from + gpui::point(px(8.), px(0.)),
            gpui::MouseButton::Left,
            none,
        );
        cx.simulate_mouse_move(to, gpui::MouseButton::Left, none);
        cx.simulate_mouse_up(to, gpui::MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(seen.get(), lands, "carrying {carried}");
    }
}
