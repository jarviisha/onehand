//! A box read as it is typed into, an input method's composition included;
//! the key context a field is focused in; a code buffer's text.

use super::{CodeBuffer, INPUT_CONTEXT, TextArea, TextBox, on_typed, on_typed_in};
use gpui::{
    Context, EntityInputHandler as _, FocusHandle, IntoElement, ParentElement as _, Render,
    TestAppContext, Window, div,
};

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

/// A composed word, and the end of its composition, reach the watcher as
/// typed; a notify with nothing changed does not.
#[gpui::test]
fn a_composed_word_reads_as_typed(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (heard, cx) = cx.add_window_view(|_, _| Heard::default());
    let (line, area) = cx.update(|window, cx| {
        heard.update(cx, |_, cx| {
            let line = TextBox::new(window, cx, |b| b);
            let area = TextArea::new(window, cx, |b| b);
            on_typed(&line, cx, |heard: &mut Heard, line, cx| {
                heard.line.push(line.value(cx).to_string())
            })
            .detach();
            on_typed_in(&area, window, cx, |heard: &mut Heard, area, _, cx| {
                heard.area.push(area.value(cx).to_string())
            })
            .detach();
            (line, area)
        })
    });
    // As an input method types: the word held in composition, shown.
    cx.update(|window, cx| {
        line.0.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "viết", None, window, cx)
        });
        area.0.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "tiếng", None, window, cx)
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| line.0.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    heard.read_with(cx, |heard, _| {
        assert_eq!(heard.line, ["viết"]);
        assert_eq!(heard.area, ["tiếng"]);
    });
}

struct OneField {
    field: TextBox,
}

impl Render for OneField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().child(super::text_input(&self.field, cx))
    }
}

/// A focused field's key context stack holds the context the keymap's
/// `!Input` bindings name, so a binding never steals a key the field needs.
#[gpui::test]
fn the_field_context_is_the_librarys(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (view, cx) = cx.add_window_view(|window, cx| OneField {
        field: TextBox::new(window, cx, |b| b),
    });
    cx.run_until_parked();
    let focus: FocusHandle = cx.update(|_, cx| view.read(cx).field.focus_handle(cx));
    cx.update(|window, cx| window.focus(&focus, cx));
    cx.run_until_parked();
    let contexts = cx.update(|window, _| window.context_stack());
    assert!(
        contexts.iter().any(|c| c.contains(INPUT_CONTEXT)),
        "{INPUT_CONTEXT} is not on the focused field's stack: {contexts:?}"
    );
}

/// A code buffer gives back the text it was set to.
#[gpui::test]
fn a_code_buffer_keeps_its_text(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (heard, cx) = cx.add_window_view(|_, _| Heard::default());
    cx.update(|window, cx| {
        heard.update(cx, |_, cx| {
            let buffer = CodeBuffer::new("fn main() {}", "rust", window, cx);
            buffer.set_value("let x = 1;", window, cx);
            assert_eq!(buffer.value(cx).as_ref(), "let x = 1;");
        })
    });
}

/// A box read as it is typed, its subscription let go, is released once
/// nothing else holds it: the watch never keeps the box alive by itself.
#[gpui::test]
fn a_watched_box_is_released_when_dropped(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (heard, cx) = cx.add_window_view(|_, _| Heard::default());
    let weak = cx.update(|window, cx| {
        heard.update(cx, |_, cx| {
            let line = TextBox::new(window, cx, |b| b);
            on_typed(&line, cx, |_: &mut Heard, _, _| {}).detach();
            line.0.downgrade()
        })
    });
    cx.run_until_parked();
    assert!(
        weak.upgrade().is_none(),
        "the box outlived every handle to it"
    );
}
