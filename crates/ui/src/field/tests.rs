//! A box read as it is typed into, an input method's composition included.

use super::{on_typed, on_typed_in};
use gpui::{
    AppContext as _, Context, EntityInputHandler as _, IntoElement, Render, TestAppContext, Window,
    div,
};
use gpui_component::input::{InputState, TextareaState};

/// What a watcher heard of its boxes.
#[derive(Default)]
struct Heard {
    line: Vec<String>,
    area: Vec<String>,
}

impl Render for Heard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui::test]
fn a_box_is_heard_as_a_word_is_composed_and_once_per_change(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (heard, cx) = cx.add_window_view(|_, _| Heard::default());
    let (line, area) = cx.update(|window, cx| {
        heard.update(cx, |_, cx| {
            let line = cx.new(|cx| InputState::new(window, cx));
            let area = cx.new(|cx| TextareaState::new(window, cx));
            on_typed(&line, cx, |heard: &mut Heard, state, cx| {
                heard.line.push(state.read(cx).value().to_string())
            })
            .detach();
            on_typed_in(&area, window, cx, |heard: &mut Heard, state, _, cx| {
                heard.area.push(state.read(cx).value().to_string())
            })
            .detach();
            (line, area)
        })
    });
    // As an input method types: the word held in composition, shown.
    cx.update(|window, cx| {
        line.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "viết", None, window, cx)
        });
        area.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "tiếng", None, window, cx)
        });
    });
    cx.run_until_parked();
    // A notify with nothing changed is not a change.
    cx.update(|_, cx| line.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    heard.read_with(cx, |heard, _| {
        assert_eq!(heard.line, ["viết"]);
        assert_eq!(heard.area, ["tiếng"]);
    });
}
