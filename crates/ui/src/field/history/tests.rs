//! A field's undo: runs of typing, of Backspace and of Delete, what breaks
//! them, a composed word, and redo.

use super::{History, Intent};
use crate::field::text::Text;
use std::ops::Range;

/// A field with its caret, edited and kept the way the field state does.
struct Field {
    text: Text,
    caret: usize,
    history: History<usize>,
}

impl Field {
    fn new(text: &str) -> Self {
        Self {
            text: Text::new(text),
            caret: text.len(),
            history: History::default(),
        }
    }

    fn edit(&mut self, intent: Intent, range: Range<usize>, inserted: &str) {
        let before = (self.text.clone(), self.caret);
        let removed = self.text.slice(range.clone());
        self.text.replace(range.clone(), inserted);
        self.caret = range.start + inserted.len();
        let after = (self.text.clone(), self.caret);
        self.history
            .record(intent, range, &removed, inserted, before, after);
    }

    fn typed(&mut self, words: &str) {
        for c in words.chars() {
            let at = self.caret;
            self.edit(Intent::Typing, at..at, &c.to_string());
        }
    }

    fn backspace(&mut self) {
        let at = self.caret;
        let back = self.text.prev_boundary(at);
        self.edit(Intent::Backspace, back..at, "");
    }

    fn undo(&mut self) -> bool {
        self.history
            .undo()
            .map(|(text, caret)| (self.text, self.caret) = (text, caret))
            .is_some()
    }

    fn redo(&mut self) -> bool {
        self.history
            .redo()
            .map(|(text, caret)| (self.text, self.caret) = (text, caret))
            .is_some()
    }

    fn says(&self) -> String {
        self.text.to_string()
    }
}

#[test]
fn a_run_of_typing_is_one_step_spaces_and_all() {
    let mut field = Field::new("");
    field.typed("xin chào bạn");
    assert!(field.undo());
    assert_eq!(field.says(), "");
    assert!(!field.undo(), "nothing more");
    assert!(field.redo());
    assert_eq!(field.says(), "xin chào bạn");
    assert_eq!(field.caret, field.text.len());
}

#[test]
fn a_caret_move_a_newline_or_a_paste_breaks_the_run() {
    let mut field = Field::new("");
    field.typed("ab");
    field.history.boundary();
    field.typed("cd");
    field.edit(Intent::Alone, 4..4, "\n");
    field.typed("ef");
    field.edit(Intent::Alone, 7..7, "pasted");
    let mut seen = Vec::new();
    while field.undo() {
        seen.push(field.says());
    }
    assert_eq!(seen, ["abcd\nef", "abcd\n", "abcd", "ab", ""]);
}

#[test]
fn typing_somewhere_else_starts_a_step() {
    let mut field = Field::new("");
    field.typed("ab");
    field.caret = 0;
    field.typed("x");
    assert!(field.undo());
    assert_eq!(field.says(), "ab");
}

#[test]
fn backspaces_run_together_and_give_the_caret_back_where_it_was() {
    let mut field = Field::new("hello");
    field.backspace();
    field.backspace();
    field.backspace();
    assert_eq!(field.says(), "he");
    assert!(field.undo());
    assert_eq!(field.says(), "hello");
    assert_eq!(field.caret, 5);
    assert!(!field.undo());
}

#[test]
fn backspace_and_delete_do_not_mix() {
    let mut field = Field::new("abcd");
    field.caret = 2;
    field.backspace();
    field.edit(Intent::Delete, 1..2, "");
    field.edit(Intent::Delete, 1..2, "");
    assert_eq!(field.says(), "a");
    assert!(field.undo());
    assert_eq!(field.says(), "acd", "the deletes, as one");
    assert!(field.undo());
    assert_eq!(field.says(), "abcd");
}

#[test]
fn an_edit_that_changes_nothing_keeps_redo() {
    let mut field = Field::new("");
    field.typed("ab");
    assert!(field.undo());
    field.edit(Intent::Alone, 0..0, "");
    assert!(field.redo());
    assert_eq!(field.says(), "ab");
    // A real edit drops it.
    assert!(field.undo());
    field.typed("z");
    assert!(!field.redo());
}

#[test]
fn a_composed_word_is_one_step_of_its_own() {
    let mut field = Field::new("");
    field.typed("ab ");
    // An input method marks "v", "vi", "việ", then commits "việt".
    for mark in ["v", "vi", "việ", "việt"] {
        let before = (field.text.clone(), field.caret);
        let start = 3;
        field.text.replace(start..field.caret, mark);
        field.caret = start + mark.len();
        field
            .history
            .compose(before, (field.text.clone(), field.caret));
    }
    field.history.end_composition();
    field.typed("!");
    let mut seen = Vec::new();
    while field.undo() {
        seen.push(field.says());
    }
    assert_eq!(seen, ["ab việt", "ab ", ""]);
}

#[test]
fn a_composition_given_up_keeps_nothing() {
    let mut field = Field::new("ab");
    let before = (field.text.clone(), field.caret);
    field.text.replace(2..2, "x");
    field.history.compose(before, (field.text.clone(), 3));
    let before = (field.text.clone(), 3);
    field.text.replace(2..3, "");
    field.history.compose(before, (field.text.clone(), 2));
    field.history.end_composition();
    assert!(!field.undo());
}

#[test]
fn a_thousand_steps_are_kept() {
    let mut field = Field::new("");
    for _ in 0..1005 {
        let at = field.caret;
        field.edit(Intent::Alone, at..at, "x");
    }
    let mut steps = 0;
    while field.undo() {
        steps += 1;
    }
    assert_eq!(steps, 1000);
    assert_eq!(field.says(), "xxxxx");
}

#[test]
fn text_set_from_outside_forgets_every_step() {
    let mut field = Field::new("");
    field.typed("ab");
    assert!(field.undo());
    field.typed("c");
    field.history.clear();
    assert!(!field.undo());
    assert!(!field.redo());
}
