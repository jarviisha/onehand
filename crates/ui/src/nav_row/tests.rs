//! A place's row: its words never move with what it says about itself, and
//! its own control keeps its presses.

use super::nav_row;
use crate::{Icon, Layout as _, Refuses as _, RowKeys, action};
use gpui::{
    Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px, rems,
};
use std::cell::Cell;
use std::rc::Rc;

struct Rows {
    focus: Vec<FocusHandle>,
    pressed: Rc<Cell<usize>>,
    more: Rc<Cell<usize>>,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = |i: usize, key: &'static str| {
            let pressed = self.pressed.clone();
            nav_row(key, Icon::Folder, "Projects", RowKeys::Own(&self.focus[i]))
                .on_click(move |_, _, _| pressed.set(pressed.get() + 1))
        };
        let more = self.more.clone();
        div()
            .w(rems(16.))
            .v_flex()
            .child(row(0, "plain"))
            .child(row(1, "chosen").chosen(true).on_window())
            .child(
                row(2, "counted")
                    .count("3", true)
                    .count("12 to review", false),
            )
            .child(row(3, "quiet").quiet())
            .child(row(4, "refused").refuses(Some("Add a project first")))
            .child(
                row(5, "leads").leads().shortcut(Some("Ctrl+N")).more(
                    div().debug_selector(|| "more".into()).child(
                        action("more")
                            .label("More")
                            .on_click(move |_, _, _| more.set(more.get() + 1)),
                    ),
                ),
            )
    }
}

fn mounted(rem: f32, cx: &mut TestAppContext) -> (gpui::Entity<Rows>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        window.set_rem_size(px(rem));
        Rows {
            focus: (0..6).map(|_| cx.focus_handle().tab_stop(true)).collect(),
            pressed: Rc::default(),
            more: Rc::default(),
        }
    });
    cx.run_until_parked();
    (view, cx)
}

fn at(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name).expect(name)
}

/// No list stands round a place, so it is not heard as an option of one.
#[gpui::test]
fn a_place_is_no_option_of_a_list(cx: &mut TestAppContext) {
    let focus = cx.update(|cx| cx.focus_handle());
    assert!(
        nav_row("a", Icon::Folder, "Tasks", RowKeys::Own(&focus))
            .frame
            .place
    );
}

/// One height and one edge for its words, whatever it says about itself; its
/// counts stand after them, inside it.
#[gpui::test]
fn a_places_words_stand_still(cx: &mut TestAppContext) {
    for rem in [16., 24.] {
        let (_, cx) = mounted(rem, cx);
        let (row, label) = (at(cx, "plain"), at(cx, "plain-label"));
        for (name, words) in [
            ("chosen", "chosen-label"),
            ("counted", "counted-label"),
            ("quiet", "quiet-label"),
            ("refused", "refused-label"),
            ("leads", "leads-label"),
        ] {
            assert_eq!(at(cx, name).size, row.size, "{name} at {rem}");
            assert_eq!(at(cx, words).left(), label.left(), "{name} at {rem}");
        }
        let counts = [at(cx, "counted-count-0"), at(cx, "counted-count-1")];
        assert!(at(cx, "counted-label").right() <= counts[0].left());
        assert!(counts[0].right() <= counts[1].left());
        assert!(counts[1].right() <= at(cx, "counted").right());
    }
}

/// A press on its own control is that control's alone, and one that refuses
/// takes none.
#[gpui::test]
fn its_control_keeps_its_press(cx: &mut TestAppContext) {
    let (view, cx) = mounted(16., cx);
    let read = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| (view.read(cx).pressed.get(), view.read(cx).more.get()))
    };
    let press = |name: &'static str, cx: &mut VisualTestContext| {
        let to = at(cx, name).center();
        cx.simulate_mouse_move(to, None, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.simulate_click(to, gpui::Modifiers::none());
        cx.run_until_parked();
    };
    press("plain", cx);
    assert_eq!(read(cx), (1, 0));
    // Its control shows once the pointer is on the row.
    let row = at(cx, "leads").center();
    cx.simulate_mouse_move(row, None, gpui::Modifiers::none());
    cx.run_until_parked();
    press("more", cx);
    assert_eq!(read(cx), (1, 1));
    press("refused", cx);
    assert_eq!(read(cx), (1, 1));
}
