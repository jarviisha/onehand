//! A line's one edge, whatever leads it and whether it holds the keys, and
//! what answers a press.

use super::reading_line;
use crate::{Icon, Layout as _, glyph};
use gpui::{
    Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px, rems,
};
use std::cell::Cell;
use std::rc::Rc;

struct Lines {
    focus: FocusHandle,
    pressed: Rc<Cell<usize>>,
}

impl Render for Lines {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let words = |name: &'static str| {
            div()
                .debug_selector(move || name.into())
                .flex_none()
                .child("Read 3 files")
        };
        let press = || {
            let pressed = self.pressed.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, _: &mut gpui::App| {
                pressed.set(pressed.get() + 1)
            }
        };
        div()
            .w(rems(20.))
            .pl(rems(1.))
            .v_flex()
            .child(reading_line("plain").child(words("plain")))
            .child(
                reading_line("fold")
                    .folds(true)
                    .on_click(press())
                    .child(words("fold")),
            )
            .child(
                reading_line("mark")
                    .mark(glyph(Icon::CornerDownRight))
                    .on_click(press())
                    .child(words("mark")),
            )
            .child(
                reading_line("held")
                    .folds(false)
                    .holds(&self.focus)
                    .on_click(press())
                    .child(words("held")),
            )
    }
}

fn mounted(rem: f32, cx: &mut TestAppContext) -> (gpui::Entity<Lines>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        window.set_rem_size(px(rem));
        Lines {
            focus: cx.focus_handle().tab_stop(true),
            pressed: Rc::default(),
        }
    });
    cx.run_until_parked();
    (view, cx)
}

fn left(cx: &mut VisualTestContext, name: &'static str) -> Pixels {
    cx.debug_bounds(name).expect(name).left()
}

#[gpui::test]
fn every_lines_words_start_on_one_edge(cx: &mut TestAppContext) {
    for rem in [16., 24.] {
        let (_, cx) = mounted(rem, cx);
        let edge = left(cx, "plain");
        for name in ["fold", "mark", "held"] {
            assert_eq!(left(cx, name), edge, "{name} at {rem}");
        }
    }
}

/// The pointer presses a line that has a press and nothing else; Enter and
/// Space press the one that holds the keys, once each.
#[gpui::test]
fn a_line_answers_only_with_a_press(cx: &mut TestAppContext) {
    let (view, cx) = mounted(16., cx);
    for (name, pressed) in [("plain", 0), ("fold", 1), ("mark", 2), ("held", 3)] {
        let at = cx.debug_bounds(name).expect(name).center();
        cx.simulate_click(at, gpui::Modifiers::none());
        assert_eq!(
            cx.update(|_, cx| view.read(cx).pressed.get()),
            pressed,
            "{name}"
        );
    }
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    cx.run_until_parked();
    for key in ["enter", "space"] {
        cx.simulate_keystrokes(key);
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(key).expect("a key"),
        });
    }
    assert_eq!(cx.update(|_, cx| view.read(cx).pressed.get()), 5);
}
