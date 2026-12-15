//! A field of code with keys pressed in a window: Enter's indent, Tab and
//! Shift-Tab, read only, and the highlighting following every change.

use super::super::{FieldState, Mode};
use crate::{Mode as Palette, Paint as _, set_mode};
use gpui::{
    AppContext as _, Context, Entity, EntityInputHandler as _, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, TestAppContext,
    VisualTestContext, Window, div,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

struct Holder {
    field: Entity<FieldState>,
    passed: Rc<Cell<usize>>,
}

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let passed = self.passed.clone();
        div()
            .on_action::<super::super::keys::Backspace>(move |_, _, _| passed.set(passed.get() + 1))
            .child(self.field.clone())
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    field: Entity<FieldState>,
    passed: Rc<Cell<usize>>,
}

/// A field of `language` code holding `text`, its caret at `|` (and a
/// selection between two `|`).
fn rig<'a>(cx: &'a mut TestAppContext, language: &'static str, text: &str) -> Rig<'a> {
    cx.update(|cx| {
        crate::init(cx);
        super::super::bind_keys(cx);
    });
    let marks: Vec<usize> = text.match_indices('|').map(|(i, _)| i).collect();
    let plain = text.replace('|', "");
    let selected = match marks.as_slice() {
        [at] => *at..*at,
        [from, to] => *from..to - 1,
        _ => 0..0,
    };
    let passed = Rc::new(Cell::new(0));
    let (holder, cx) = cx.add_window_view({
        let passed = passed.clone();
        move |window, cx| {
            let field = cx.new(|cx| {
                let mut field = FieldState::new(Mode::Code, window, cx);
                field.set_default(&plain);
                field.hold_code(language, cx);
                field.select(selected, cx);
                field
            });
            Holder { field, passed }
        }
    });
    let field = holder.read_with(cx, |holder, _| holder.field.clone());
    cx.update(|window, cx| {
        window.activate_window();
        let focus = field.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    Rig { cx, field, passed }
}

impl Rig<'_> {
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut FieldState, &mut Context<FieldState>) -> R) -> R {
        let field = self.field.clone();
        self.cx.update(|_, cx| field.update(cx, f))
    }

    fn type_text(&mut self, words: &str) {
        let field = self.field.clone();
        self.cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                field.replace_text_in_range(None, words, window, cx)
            })
        });
        self.cx.run_until_parked();
    }

    /// What it holds, the caret at `|` (a selection between two).
    fn shows(&mut self) -> String {
        self.with(|field, _| {
            let mut text = field.value().to_string();
            let range = field.selection.range.clone();
            text.insert(range.end, '|');
            if !range.is_empty() {
                text.insert(range.start, '|');
            }
            text
        })
    }

    /// Whether what it draws is what a fresh parse of its text draws.
    fn drawn_fresh(&mut self) -> bool {
        self.with(|field, cx| {
            let syntax = cx.palette().syntax;
            let len = field.text.len();
            let language = field.code.as_ref().unwrap().highlighter.language().unwrap();
            field.code_styles(0..len, &syntax).unwrap()
                == crate::highlight::highlight(language, &field.value(), &syntax)
        })
    }
}

#[gpui::test]
fn enter_carries_the_lines_indent_on(cx: &mut TestAppContext) {
    for (language, before, after) in [
        ("rust", "  foo|", "  foo\n  |"),
        ("rust", "fn main() {|", "fn main() {\n  |"),
        ("rust", "  call(|", "  call(\n    |"),
        ("rust", "a|\n    b", "a\n    |\n    b"),
        ("rust", "  a|b", "  a\n  |b"),
        ("rust", "{|}", "{\n  |\n}"),
        ("rust", "  [|]", "  [\n    |\n  ]"),
        ("rust", "let s = \"a{|b\";", "let s = \"a{\n|b\";"),
        ("rust", "// see {|", "// see {\n|"),
        ("python", "if ready:|", "if ready:\n  |"),
        ("python", "    |)", "    \n  |)"),
        ("json", "{\"a\": (|", "{\"a\": (\n|"),
        ("json", "[|]", "[\n  |\n]"),
        ("text", "  {|}", "  {\n  |}"),
        ("markdown", "- (|", "- (\n  |"),
        ("rust", "  x|y|z", "  x\n  |z"),
    ] {
        let mut rig = rig(cx, language, before);
        rig.keys("enter");
        assert_eq!(rig.shows(), after, "{language} {before:?}");
        rig.keys("ctrl-z");
        assert_eq!(
            rig.shows().replace('|', ""),
            before.replace('|', ""),
            "one step"
        );
    }
}

#[gpui::test]
fn tab_indents_and_shift_tab_takes_only_a_whole_indent(cx: &mut TestAppContext) {
    for (before, keys, after) in [
        ("a|b", "tab", "a  |b"),
        ("|ab\ncd|", "tab", "  |ab\n  cd|"),
        ("  |ab\n  cd|", "shift-tab", "|ab\ncd|"),
        (" a|b", "shift-tab", " a|b"),
        ("  a|b", "shift-tab", "a|b"),
        ("ab\n | cd", "shift-tab", "ab\n|cd"),
        ("1|2", "tab shift-tab", "1  |2"),
        ("ab\n  | cd", "shift-tab", "ab\n| cd"),
    ] {
        let mut rig = rig(cx, "rust", before);
        rig.keys(keys);
        assert_eq!(rig.shows(), after, "{keys} on {before:?}");
    }
}

#[gpui::test]
fn read_only_code_refuses_a_persons_edits_only(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "rust", "fn |a() {}");
    rig.with(|field, _| field.read_only = true);
    rig.type_text("x");
    rig.keys("enter tab");
    assert_eq!(rig.shows(), "fn |a() {}");
    rig.keys("backspace");
    assert_eq!(rig.passed.get(), 1, "an edit key passes on");
    rig.keys("shift-right ctrl-c");
    assert_eq!(
        rig.cx
            .read_from_clipboard()
            .and_then(|c| c.text())
            .as_deref(),
        Some("a")
    );
    rig.with(|field, cx| field.set_value("let b = 1;", cx));
    assert_eq!(rig.shows(), "|let b = 1;");
    assert!(rig.drawn_fresh());
}

#[gpui::test]
fn the_colours_follow_every_change(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "rust", "fn main() {|}");
    rig.cx.update(|_, cx| set_mode(Palette::Dark, None, cx));
    assert!(rig.drawn_fresh(), "first");
    rig.type_text("let s = \"x\";");
    assert!(rig.drawn_fresh(), "typed");
    rig.keys("enter");
    assert!(rig.drawn_fresh(), "a line broken");
    rig.keys("ctrl-a backspace");
    assert!(rig.drawn_fresh(), "emptied");
    rig.keys("ctrl-z");
    assert!(rig.drawn_fresh(), "undone");
    rig.keys("ctrl-y");
    assert!(rig.drawn_fresh(), "redone");
    let field = rig.field.clone();
    rig.cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "vie", None, window, cx)
        })
    });
    assert!(rig.drawn_fresh(), "composing");
    rig.with(|field, cx| field.set_value("/* new */ struct A;", cx));
    assert!(rig.drawn_fresh(), "set from outside");
}

/// A text too long to parse on the window's thread draws its last tree a
/// moment, then the parse off the thread brings it in step.
#[gpui::test]
fn a_long_text_is_parsed_off_the_thread(cx: &mut TestAppContext) {
    let text = "|".to_string() + &"fn f() { let s = \"x\"; }\n".repeat(12_000);
    let mut rig = rig(cx, "rust", &text);
    rig.cx.executor().advance_clock(Duration::from_millis(200));
    rig.cx.run_until_parked();
    assert!(rig.drawn_fresh(), "opened");
    rig.type_text("/* open");
    rig.cx.run_until_parked();
    assert!(!rig.drawn_fresh(), "a step behind while typing");
    rig.cx.executor().advance_clock(Duration::from_millis(200));
    rig.cx.run_until_parked();
    assert!(rig.drawn_fresh(), "in step after the wait");
}

#[gpui::test]
fn redo_puts_the_caret_back_inside_a_split_pair(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "rust", "{|}");
    rig.keys("enter");
    assert_eq!(rig.shows(), "{\n  |\n}");
    rig.keys("ctrl-z");
    assert_eq!(rig.shows(), "{|}");
    rig.keys("ctrl-y");
    assert_eq!(rig.shows(), "{\n  |\n}");
}
