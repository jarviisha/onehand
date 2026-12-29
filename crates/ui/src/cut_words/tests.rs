//! Cut words said whole on a hover, and words drawn whole saying nothing.

use crate::{Action, BadgeTone, Layout as _, action, badge};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, px, rems,
};
use std::time::Duration;

const LONG: &str = "Give this session's branch back to the workspace";

/// `one` at the start of a row `width` wide, which says something of its own.
struct Row {
    width: f32,
    one: fn() -> AnyElement,
}

impl Render for Row {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("row")
            .w(rems(self.width))
            .h_flex()
            .tooltip(crate::tip(|window, cx| {
                crate::Tip::element(|_, _| div().debug_selector(|| "the-rows".into()).size_4())
                    .build(window, cx)
            }))
            .child(
                div()
                    .debug_selector(|| "one".into())
                    .flex()
                    .w_full()
                    .child((self.one)()),
            )
    }
}

/// Whether a tooltip shows, and whether it is the row's, with the pointer
/// resting on `one` in a row `width` wide.
fn said(width: f32, one: fn() -> AnyElement, cx: &mut TestAppContext) -> (bool, bool) {
    cx.update(crate::init);
    let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(move |_, _| Row { width, one });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    draw(cx);
    let one = cx.debug_bounds("one").expect("drawn");
    let on = point(one.left() + px(12.), one.center().y);
    cx.simulate_mouse_move(on, None, Modifiers::default());
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    draw(cx);
    (
        cx.debug_bounds("tooltip").is_some(),
        cx.debug_bounds("the-rows").is_some(),
    )
}

fn button(make: fn(Action) -> Action) -> AnyElement {
    make(action("b").label(LONG)).into_any_element()
}

#[gpui::test]
fn cut_words_are_said_whole_and_whole_ones_leave_the_rows_tooltip(cx: &mut TestAppContext) {
    let parts: [(&str, fn() -> AnyElement); 3] = [
        ("a button that gives way", || button(|b| b.gives_way())),
        ("a button as wide as its row", || button(|b| b.fills())),
        ("a badge", || {
            badge(LONG, BadgeTone::Neutral)
                .gives_way("one")
                .into_any_element()
        }),
    ];
    for (name, one) in parts {
        assert_eq!(said(8., one, cx), (true, false), "{name}, cut");
        assert_eq!(said(60., one, cx), (true, true), "{name}, whole");
    }
}

/// What it opens stands where the tooltip would; a tooltip of its own is the
/// one it shows.
#[gpui::test]
fn an_open_button_keeps_its_cut_words_to_itself(cx: &mut TestAppContext) {
    let open = || button(|b| b.gives_way().opened(true));
    assert_eq!(said(8., open, cx), (true, true));
    let own = || button(|b| b.gives_way().tooltip("Gives it back"));
    assert_eq!(said(8., own, cx), (true, false));
}
