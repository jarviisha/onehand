//! A plate keeps one size whatever is on it, and its corner's press is its
//! own.

use super::*;
use gpui::{Context, Render, TestAppContext, px};
use std::cell::Cell;

struct Tray {
    focus: FocusHandle,
    opened: Rc<Cell<usize>>,
    taken_off: Rc<Cell<usize>>,
}

impl Render for Tray {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (opened, off) = (self.opened.clone(), self.taken_off.clone());
        let marked = |name: &'static str, plate: Plate| {
            div().debug_selector(move || name.into()).child(plate)
        };
        div()
            .h_flex()
            .items_start()
            .child(marked(
                "opens",
                plate("opens", None, "a-name-far-too-long-for-its-plate.txt")
                    .holds(&self.focus)
                    .opens(move |_, _| opened.set(opened.get() + 1))
                    .corner(
                        div().debug_selector(|| "off".into()).child(
                            crate::action("off")
                                .on_plate()
                                .icon(glyph(Icon::Close))
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    off.set(off.get() + 1)
                                }),
                        ),
                    ),
            ))
            .child(marked(
                "plain",
                plate("plain", None, "a").fault(Some("unreadable")),
            ))
    }
}

#[gpui::test]
fn a_plate_answers_the_keys_and_keeps_its_size(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| Tray {
        focus: cx.focus_handle().tab_stop(true),
        opened: Rc::default(),
        taken_off: Rc::default(),
    });
    cx.run_until_parked();
    let at =
        |cx: &mut gpui::VisualTestContext, name: &'static str| cx.debug_bounds(name).expect(name);
    let size = at(cx, "opens").size;
    assert_eq!((size.width, size.height), (px(92.), px(62.)));
    assert_eq!(at(cx, "plain").size, size);
    let to = at(cx, "off").center();
    cx.simulate_click(to, gpui::Modifiers::none());
    let read = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| (view.read(cx).opened.get(), view.read(cx).taken_off.get()))
    };
    assert_eq!(read(cx), (0, 1), "the corner's press is its own");
    cx.simulate_keystrokes("shift");
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").expect("a key"),
    });
    cx.run_until_parked();
    assert_eq!(read(cx), (1, 1));
    assert!(cx.debug_bounds("edge-ring").is_some());
    assert_eq!(at(cx, "opens").size, size, "the keys on it move nothing");
}
