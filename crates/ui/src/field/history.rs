//! A field's undo: each step keeps the text and selection from before and
//! after it, the rope shared rather than copied.
//!
//! No timer: a run of typing is one step, as is a run of Backspace or of
//! Delete, until something breaks the run (a caret move, a press, the field
//! losing the keyboard, a newline, a paste). A word an input method composes
//! is one step of its own.

use super::text::Text;
use std::ops::Range;

/// Steps kept; the oldest goes first.
const KEPT: usize = 1000;

/// What an edit was, for whether it runs on from the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Intent {
    Typing,
    Backspace,
    Delete,
    /// Anything that stands alone: a paste, a cut, a newline, a whole
    /// selection replaced.
    Alone,
}

/// Where a run of edits could go on from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Run {
    /// Typing that ended here.
    Typed(usize),
    /// Backspaces that reached back to here.
    Backspaced(usize),
    /// Deletes forward, all at here.
    Deleted(usize),
    None,
}

struct Step<S> {
    before: (Text, S),
    after: (Text, S),
    run: Run,
}

pub(crate) struct History<S> {
    undo: Vec<Step<S>>,
    redo: Vec<Step<S>>,
    /// Whether the next edit may run on in the last step.
    open: bool,
    /// Whether the last step is a composition still going.
    composing: bool,
}

impl<S> Default for History<S> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            open: false,
            composing: false,
        }
    }
}

impl<S: Clone> History<S> {
    /// Keep an edit of `range` (before it) from `removed` to `inserted`.
    /// An edit that changed nothing keeps nothing, and breaks the run.
    pub(crate) fn record(
        &mut self,
        intent: Intent,
        range: Range<usize>,
        removed: &str,
        inserted: &str,
        before: (Text, S),
        after: (Text, S),
    ) {
        if removed == inserted {
            self.open = false;
            return;
        }
        self.redo.clear();
        let run = match intent {
            Intent::Typing if range.is_empty() && !inserted.contains(['\n', '\r']) => {
                Run::Typed(range.start + inserted.len())
            }
            Intent::Backspace => Run::Backspaced(range.start),
            Intent::Delete => Run::Deleted(range.start),
            _ => Run::None,
        };
        let last = self.undo.last_mut().filter(|_| self.open);
        let runs_on = last.as_ref().is_some_and(|last| match (last.run, run) {
            (Run::Typed(end), Run::Typed(_)) => end == range.start,
            (Run::Backspaced(start), Run::Backspaced(_)) => range.end == start,
            (Run::Deleted(at), Run::Deleted(_)) => at == range.start,
            _ => false,
        });
        match last {
            Some(last) if runs_on => {
                last.after = after;
                last.run = run;
            }
            _ => self.push(Step { before, after, run }),
        }
        self.open = run != Run::None;
    }

    /// Keep a word an input method is composing: the first mark opens a
    /// step, every later one joins it.
    pub(crate) fn compose(&mut self, before: (Text, S), after: (Text, S)) {
        match self.undo.last_mut().filter(|_| self.composing) {
            Some(last) => last.after = after,
            None => {
                self.redo.clear();
                self.push(Step {
                    before,
                    after,
                    run: Run::None,
                });
                self.composing = true;
            }
        }
        self.open = false;
    }

    /// The composition is over; one that left the text as it was keeps
    /// nothing.
    pub(crate) fn end_composition(&mut self) {
        if std::mem::take(&mut self.composing)
            && let Some(last) = self.undo.last()
            && last.before.0.same_as(&last.after.0)
        {
            self.undo.pop();
        }
        self.open = false;
    }

    /// The run is broken: the next edit starts a step of its own.
    pub(crate) fn boundary(&mut self) {
        self.open = false;
    }

    /// The text and selection from before the last step, which moves to redo.
    pub(crate) fn undo(&mut self) -> Option<(Text, S)> {
        self.end_composition();
        let step = self.undo.pop()?;
        let before = step.before.clone();
        self.redo.push(step);
        Some(before)
    }

    /// The text and selection from after the step last undone.
    pub(crate) fn redo(&mut self) -> Option<(Text, S)> {
        self.open = false;
        let step = self.redo.pop()?;
        let after = step.after.clone();
        self.undo.push(step);
        Some(after)
    }

    /// The last step ends with `selection` in place of the one it was kept
    /// with: an edit that places the selection after it is recorded.
    pub(crate) fn reselect_last(&mut self, selection: S) {
        if let Some(last) = self.undo.last_mut() {
            last.after.1 = selection;
        }
    }

    /// Forget every step: the text was set from outside.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    fn push(&mut self, step: Step<S>) {
        if self.undo.len() == KEPT {
            self.undo.remove(0);
        }
        self.undo.push(step);
    }
}

#[cfg(test)]
mod tests;
