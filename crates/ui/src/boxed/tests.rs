//! What a caller of a box relies on: a card pressed whole answers the keys
//! and rings without moving, and a bounded box gives way to what holds it.

use super::*;
use crate::page_card;
use gpui::{Context, Render, TestAppContext, VisualTestContext, rems};
use std::cell::Cell;

struct Cards {
    focus: FocusHandle,
    pressed: Rc<Cell<usize>>,
}

impl Render for Cards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pressed = self.pressed.clone();
        let mark = |name: &'static str| div().debug_selector(move || name.into()).child("Notes");
        div()
            .w(rems(20.))
            .h(rems(30.))
            .v_flex()
            .child(
                div()
                    .h(rems(8.))
                    .v_flex()
                    .debug_selector(|| "cell".into())
                    .child(
                        press_card("card", Some(&self.focus))
                            .debug_selector(|| "card".into())
                            .on_click(move |_, _, _| pressed.set(pressed.get() + 1))
                            .child(mark("card-words")),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "column".into())
                    .max_h(rems(6.))
                    .v_flex()
                    .child(
                        page_card("Long", None, None, cx)
                            .bounded()
                            .debug_selector(|| "bounded".into())
                            .child(
                                div()
                                    .id("rows")
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .child(div().h(rems(40.))),
                            ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "float".into())
                    .max_h(rems(6.))
                    .v_flex()
                    .child(
                        float_panel(cx)
                            .debug_selector(|| "panel".into())
                            .child(div().h(rems(40.))),
                    ),
            )
    }
}

fn mounted(rem: f32, cx: &mut TestAppContext) -> (gpui::Entity<Cards>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        window.set_rem_size(px(rem));
        Cards {
            focus: cx.focus_handle().tab_stop(true),
            pressed: Rc::default(),
        }
    });
    cx.run_until_parked();
    (view, cx)
}

fn at(cx: &mut VisualTestContext, name: &'static str) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(name).expect(name)
}

#[gpui::test]
fn a_card_rings_for_the_keys_and_moves_nothing(cx: &mut TestAppContext) {
    for rem in [16., 24.] {
        let (view, cx) = mounted(rem, cx);
        let rest = (at(cx, "card"), at(cx, "card-words"));
        assert_eq!(rest.0, at(cx, "cell"), "it fills the column round it");
        cx.simulate_click(rest.0.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("edge-ring").is_none(), "a press rings it");
        for key in ["enter", "space"] {
            cx.simulate_keystrokes(key);
            cx.simulate_event(gpui::KeyUpEvent {
                keystroke: gpui::Keystroke::parse(key).expect("a key"),
            });
            cx.run_until_parked();
        }
        assert!(cx.debug_bounds("edge-ring").is_some(), "the keys do not");
        assert_eq!((at(cx, "card"), at(cx, "card-words")), rest);
        assert_eq!(cx.update(|_, cx| view.read(cx).pressed.get()), 3);
    }
}

#[gpui::test]
fn a_box_gives_way_to_the_height_round_it(cx: &mut TestAppContext) {
    let (_, cx) = mounted(16., cx);
    assert_eq!(at(cx, "bounded").size, at(cx, "column").size);
    assert_eq!(at(cx, "bounded").size.height, px(96.));
    assert_eq!(at(cx, "panel").size, at(cx, "float").size);
    assert_eq!(at(cx, "panel").size.height, px(96.));
}
