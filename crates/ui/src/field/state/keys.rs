//! The keys a box takes, and what each does.
//!
//! A key a box has no use for at that moment passes on to what holds the
//! box: Left at the start, Right at the end, Backspace at the start, Enter in
//! a line, Escape always, Tab in a line or a growing area. A locked box takes
//! no editing key at all, nor does a field of code read only.

use super::{FieldState, Mode, Selection};
use crate::field::INPUT_CONTEXT;
use crate::field::history::Intent;
use gpui::{App, ClipboardItem, Context, Div, InteractiveElement as _, KeyBinding, Window};

gpui::actions!(
    field,
    [
        Backspace,
        Delete,
        DeleteWordBack,
        DeleteWordOn,
        DeleteToLineStart,
        DeleteToLineEnd,
        /// Escape in a box: it ends a composition and always passes on.
        Escape,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        ToStart,
        ToEnd,
        SelectToStart,
        SelectToEnd,
        WordBack,
        WordOn,
        SelectWordBack,
        SelectWordOn,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
        Tab,
        ShiftTab,
        CharacterPalette,
    ]
);

/// Enter in a box, with the secondary modifier or Shift held or not.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = field, no_json)]
pub(crate) struct Enter {
    secondary: bool,
    pub(super) shift: bool,
}

/// A box's bindings, gpui-component 0.8.0's, on Linux and on macOS.
pub(crate) fn bind_keys(cx: &mut App) {
    let at = Some(INPUT_CONTEXT);
    let enter = |secondary, shift| Enter { secondary, shift };
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, at),
        KeyBinding::new("shift-backspace", Backspace, at),
        KeyBinding::new("delete", Delete, at),
        KeyBinding::new("shift-delete", Delete, at),
        KeyBinding::new("enter", enter(false, false), at),
        KeyBinding::new("shift-enter", enter(false, true), at),
        KeyBinding::new("secondary-enter", enter(true, false), at),
        KeyBinding::new("escape", Escape, at),
        KeyBinding::new("left", Left, at),
        KeyBinding::new("right", Right, at),
        KeyBinding::new("shift-left", SelectLeft, at),
        KeyBinding::new("shift-right", SelectRight, at),
        KeyBinding::new("home", Home, at),
        KeyBinding::new("end", End, at),
        KeyBinding::new("shift-home", SelectHome, at),
        KeyBinding::new("shift-end", SelectEnd, at),
        KeyBinding::new("tab", Tab, at),
        KeyBinding::new("shift-tab", ShiftTab, at),
        KeyBinding::new("secondary-a", SelectAll, at),
        KeyBinding::new("secondary-c", Copy, at),
        KeyBinding::new("secondary-x", Cut, at),
        KeyBinding::new("secondary-v", Paste, at),
        KeyBinding::new("secondary-z", Undo, at),
    ]);
    super::pointer::bind_keys(at, cx);
    super::search::bind_keys(at, cx);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-backspace", DeleteWordBack, at),
        KeyBinding::new("ctrl-delete", DeleteWordOn, at),
        KeyBinding::new("ctrl-left", WordBack, at),
        KeyBinding::new("ctrl-right", WordOn, at),
        KeyBinding::new("ctrl-shift-left", SelectWordBack, at),
        KeyBinding::new("ctrl-shift-right", SelectWordOn, at),
        KeyBinding::new("alt-shift-left", SelectWordBack, at),
        KeyBinding::new("alt-shift-right", SelectWordOn, at),
        KeyBinding::new("ctrl-home", ToStart, at),
        KeyBinding::new("ctrl-end", ToEnd, at),
        KeyBinding::new("ctrl-shift-home", SelectToStart, at),
        KeyBinding::new("ctrl-shift-end", SelectToEnd, at),
        KeyBinding::new("ctrl-y", Redo, at),
    ]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("ctrl-backspace", Backspace, at),
        KeyBinding::new("cmd-backspace", DeleteToLineStart, at),
        KeyBinding::new("cmd-delete", DeleteToLineEnd, at),
        KeyBinding::new("alt-backspace", DeleteWordBack, at),
        KeyBinding::new("alt-delete", DeleteWordOn, at),
        KeyBinding::new("alt-left", WordBack, at),
        KeyBinding::new("alt-right", WordOn, at),
        KeyBinding::new("alt-shift-left", SelectWordBack, at),
        KeyBinding::new("alt-shift-right", SelectWordOn, at),
        KeyBinding::new("ctrl-a", Home, at),
        KeyBinding::new("ctrl-e", End, at),
        KeyBinding::new("cmd-left", Home, at),
        KeyBinding::new("cmd-right", End, at),
        KeyBinding::new("ctrl-shift-a", SelectHome, at),
        KeyBinding::new("ctrl-shift-e", SelectEnd, at),
        KeyBinding::new("shift-cmd-left", SelectHome, at),
        KeyBinding::new("shift-cmd-right", SelectEnd, at),
        KeyBinding::new("cmd-up", ToStart, at),
        KeyBinding::new("cmd-down", ToEnd, at),
        KeyBinding::new("cmd-shift-up", SelectToStart, at),
        KeyBinding::new("cmd-shift-down", SelectToEnd, at),
        KeyBinding::new("cmd-shift-z", Redo, at),
        KeyBinding::new("ctrl-cmd-space", CharacterPalette, at),
    ]);
}

/// How far Tab indents a line of a field that does not grow.
const INDENT: &str = "  ";

impl FieldState {
    /// `root` hearing the keys this box takes as it is now.
    pub(super) fn on_keys(&self, root: Div, cx: &mut Context<Self>) -> Div {
        let root = root
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                this.select_to(this.text.prev_boundary(this.selection.head()), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                this.select_to(this.text.next_boundary(this.selection.head()), cx)
            }))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(|this, _: &Home, _, cx| this.move_to(this.home(), cx)))
            .on_action(cx.listener(|this, _: &End, _, cx| this.move_to(this.end(), cx)))
            .on_action(cx.listener(|this, _: &SelectHome, _, cx| this.select_to(this.home(), cx)))
            .on_action(cx.listener(|this, _: &SelectEnd, _, cx| this.select_to(this.end(), cx)))
            .on_action(cx.listener(|this, _: &ToStart, _, cx| this.move_to(0, cx)))
            .on_action(cx.listener(|this, _: &ToEnd, _, cx| this.move_to(this.text.len(), cx)))
            .on_action(cx.listener(|this, _: &SelectToStart, _, cx| this.select_to(0, cx)))
            .on_action(
                cx.listener(|this, _: &SelectToEnd, _, cx| this.select_to(this.text.len(), cx)),
            )
            .on_action(cx.listener(|this, _: &WordBack, _, cx| this.move_to(this.word_back(), cx)))
            .on_action(cx.listener(|this, _: &WordOn, _, cx| this.move_to(this.word_on(), cx)))
            .on_action(
                cx.listener(|this, _: &SelectWordBack, _, cx| this.select_to(this.word_back(), cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectWordOn, _, cx| this.select_to(this.word_on(), cx)),
            )
            .on_action(cx.listener(Self::copy))
            .on_action(
                cx.listener(|_, _: &CharacterPalette, window, _| window.show_character_palette()),
            );
        if self.disabled || self.read_only {
            return root;
        }
        let root = root
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(|this, _: &DeleteWordBack, _, cx| {
                let back = this.word_back();
                this.delete_back_to(back, cx)
            }))
            .on_action(cx.listener(|this, _: &DeleteWordOn, _, cx| {
                let on = this.word_on();
                this.delete_on_to(on, cx)
            }))
            .on_action(cx.listener(|this, _: &DeleteToLineStart, _, cx| {
                let head = this.selection.head();
                let start = this.text.line_start(head);
                let back = match start == head {
                    true => this.text.prev_boundary(head),
                    false => start,
                };
                this.delete_back_to(back, cx)
            }))
            .on_action(cx.listener(|this, _: &DeleteToLineEnd, _, cx| {
                let head = this.selection.head();
                let end = this.text.line_end(head);
                let on = match end == head {
                    true => this.text.next_boundary(head),
                    false => end,
                };
                this.delete_on_to(on, cx)
            }))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.undo(cx)))
            .on_action(cx.listener(|this, _: &Redo, _, cx| this.redo(cx)));
        match self.mode {
            Mode::Area { grow: None, .. } | Mode::Code => root
                .on_action(cx.listener(Self::tab))
                .on_action(cx.listener(Self::shift_tab)),
            _ => root,
        }
    }

    fn home(&self) -> usize {
        match self.mode {
            Mode::Line => 0,
            Mode::Area { .. } | Mode::Code => self.text.line_start(self.selection.head()),
        }
    }

    fn end(&self) -> usize {
        match self.mode {
            Mode::Line => self.text.len(),
            Mode::Area { .. } | Mode::Code => self.text.line_end(self.selection.head()),
        }
    }

    /// The start of the word before the caret; a hidden box's start.
    fn word_back(&self) -> usize {
        match self.masked {
            true => 0,
            false => self.text.prev_word(self.selection.head()),
        }
    }

    fn word_on(&self) -> usize {
        match self.masked {
            true => self.text.len(),
            false => self.text.next_word(self.selection.head()),
        }
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        let selection = &self.selection;
        match selection.range.is_empty() {
            true if selection.head() == 0 => cx.propagate(),
            true => self.move_to(self.text.prev_boundary(selection.head()), cx),
            false => self.move_to(selection.range.start, cx),
        }
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        let selection = &self.selection;
        match selection.range.is_empty() {
            true if selection.head() == self.text.len() => cx.propagate(),
            true => self.move_to(self.text.next_boundary(selection.head()), cx),
            false => self.move_to(selection.range.end, cx),
        }
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(Selection::spanning(0, self.text.len()), cx);
        // The whole text selected never scrolls the view.
        self.reveal = false;
    }

    fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        let selection = self.selection.clone();
        match selection.range.is_empty() {
            true if selection.head() == 0 => cx.propagate(),
            true => {
                let back = self.text.prev_boundary(selection.head());
                self.edit(back..selection.head(), "", Intent::Backspace, cx)
            }
            false => self.edit(selection.range, "", Intent::Alone, cx),
        }
    }

    fn delete(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        let selection = self.selection.clone();
        match selection.range.is_empty() {
            true => {
                let on = self.text.next_boundary(selection.head());
                self.edit(selection.head()..on, "", Intent::Delete, cx)
            }
            false => self.edit(selection.range, "", Intent::Alone, cx),
        }
    }

    /// Delete the selection, or back from the caret to `to`.
    fn delete_back_to(&mut self, to: usize, cx: &mut Context<Self>) {
        let selection = self.selection.clone();
        let range = match selection.range.is_empty() {
            true => to..selection.head(),
            false => selection.range,
        };
        self.edit(range, "", Intent::Alone, cx);
    }

    /// Delete the selection, or on from the caret to `to`.
    fn delete_on_to(&mut self, to: usize, cx: &mut Context<Self>) {
        let selection = self.selection.clone();
        let range = match selection.range.is_empty() {
            true => selection.head()..to,
            false => selection.range,
        };
        self.edit(range, "", Intent::Alone, cx);
    }

    fn enter(&mut self, enter: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let newline = match self.mode {
            Mode::Line => false,
            Mode::Code => {
                self.code_enter(cx);
                cx.emit(crate::field::BoxEvent::Enter {
                    secondary: enter.secondary,
                    shift: enter.shift,
                });
                return;
            }
            Mode::Area {
                submit_on_enter, ..
            } => !submit_on_enter || enter.shift,
        };
        match newline {
            true => self.edit(self.selection.range.clone(), "\n", Intent::Alone, cx),
            false => {
                self.boundary();
                cx.propagate();
            }
        }
        cx.emit(crate::field::BoxEvent::Enter {
            secondary: enter.secondary,
            shift: enter.shift,
        });
    }

    /// Passes on, and leaves a word being composed to the input method:
    /// gpui cannot tell the platform a composition ended, so one dropped
    /// here would see the next preedit land beside the word left behind.
    fn escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        cx.propagate();
    }

    /// With none of its own words selected, the key is the window's: what is
    /// selected there may have lost the keyboard to this field.
    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        match self.copyable() {
            Some(words) => cx.write_to_clipboard(ClipboardItem::new_string(words)),
            None if self.selection.range.is_empty() => cx.propagate(),
            None => {}
        }
    }

    fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(words) = self.copyable() {
            cx.write_to_clipboard(ClipboardItem::new_string(words));
            self.edit(self.selection.range.clone(), "", Intent::Alone, cx);
        }
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let Some(words) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        if words.is_empty() {
            return;
        }
        self.edit(self.selection.range.clone(), &words, Intent::Alone, cx);
    }

    /// The lines the selection touches, as their starts.
    fn touched_lines(&self) -> Vec<usize> {
        let range = self.selection.range.clone();
        let mut starts = vec![self.text.line_start(range.start)];
        loop {
            let end = self.text.line_end(*starts.last().expect("one"));
            let next = self.text.next_boundary(end);
            if next >= range.end || next == end {
                return starts;
            }
            starts.push(next);
        }
    }

    fn tab(&mut self, _: &Tab, _: &mut Window, cx: &mut Context<Self>) {
        if self.selection.range.is_empty() {
            let at = self.selection.head();
            return self.edit(at..at, INDENT, Intent::Alone, cx);
        }
        self.reindent(true, cx);
    }

    fn shift_tab(&mut self, _: &ShiftTab, _: &mut Window, cx: &mut Context<Self>) {
        self.reindent(false, cx);
    }

    /// Indent every line the selection touches, or take up to an indent's
    /// spaces off each (in code, only a whole indent), as one step, the
    /// selection kept on the same words.
    fn reindent(&mut self, indent: bool, cx: &mut Context<Self>) {
        let starts = self.touched_lines();
        let (first, last) = (starts[0], *starts.last().expect("one"));
        let mut block = String::new();
        // Each line's start before the edit, and how far its words moved.
        let mut moves = Vec::with_capacity(starts.len());
        for (n, &start) in starts.iter().enumerate() {
            let end = self.text.line_end(start);
            let line = self.text.slice(start..end);
            let moved = match indent {
                true => {
                    block.push_str(INDENT);
                    INDENT.len() as isize
                }
                false => {
                    let blanks = line.len() - line.trim_start_matches(' ').len();
                    let taken = match self.mode {
                        Mode::Code if blanks < INDENT.len() => 0,
                        _ => blanks.min(INDENT.len()),
                    };
                    -(taken as isize)
                }
            };
            block.push_str(&line[moved.min(0).unsigned_abs()..]);
            if let Some(&next) = starts.get(n + 1) {
                block.push_str(&self.text.slice(end..next));
            }
            moves.push((start, moved));
        }
        let Selection { range, reversed } = self.selection.clone();
        let lines = first..self.text.line_end(last);
        let changed = self.text.slice(lines.clone()) != block;
        self.edit(lines, &block, Intent::Alone, cx);
        // A place moves with the lines up to its own; one inside the blanks
        // taken off its line goes to that line's start.
        let place = |at: usize| {
            let by: isize = moves
                .iter()
                .take_while(|(start, _)| *start <= at)
                .map(|&(start, moved)| match moved < 0 {
                    true => -(moved.unsigned_abs().min(at - start) as isize),
                    false => moved,
                })
                .sum();
            at.saturating_add_signed(by).max(first)
        };
        self.selection = Selection {
            range: place(range.start)..place(range.end),
            reversed,
        };
        // Undone and done again, the block comes back selected.
        if changed {
            self.history.reselect_last(self.selection.clone());
        }
    }
}
