//! A field holding a file's code: highlighted in its language as it is
//! edited, Enter carrying the line's indent on, and a level more after an
//! opening bracket.
//!
//! Each change to the text reaches the highlighter as an edit, and the text
//! is parsed again within a couple of milliseconds; a longer parse, or any
//! parse of a long text, runs off the window's thread a moment after typing
//! stops, the last tree drawing meanwhile.

use super::{FieldState, Selection};
use crate::field::history::Intent;
use crate::field::text::Text;
use crate::highlight::{Context as Place, Highlighter};
use gpui::{Context, HighlightStyle, Pixels, Task};
use std::cell::Cell;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long a parse on the window's thread may take, and the longest text
/// it is tried on at all.
const PARSE_BUDGET: Duration = Duration::from_millis(2);
const PARSE_MOST: usize = 256 * 1024;
/// How long after the last edit a parse off the thread starts.
const PARSE_WAIT: Duration = Duration::from_millis(150);

/// One indent: two spaces.
const INDENT: &str = "  ";

/// What a field of code keeps besides its text.
pub(crate) struct Code {
    /// The language's name, as given.
    name: String,
    pub(super) highlighter: Highlighter,
    /// Set to stop the parse running off the thread, if one is.
    stop: Arc<AtomicBool>,
    parse: Option<Task<()>>,
    /// The widest row's width, and the text's stamp and size it was
    /// measured for.
    pub(crate) longest: Cell<Option<((u64, Pixels), Pixels)>>,
}

impl Code {
    pub(crate) fn new(language: &str) -> Self {
        Self {
            name: language.to_lowercase(),
            highlighter: Highlighter::new(language),
            stop: Arc::default(),
            parse: None,
            longest: Cell::default(),
        }
    }

    /// The pairs Enter splits, and what opens a level: none in plain text,
    /// braces and brackets in JSON, a colon too in Python, any bracket
    /// elsewhere.
    fn opens(&self, before: &str) -> bool {
        let before = before.trim_end();
        match self.name.as_str() {
            "text" => false,
            "json" => before.ends_with(['{', '[']),
            "python" => before.ends_with(['{', '(', '[', ':']),
            _ => before.ends_with(['(', '[', '{']),
        }
    }

    /// Whether what follows the caret on its line closes a level: only
    /// Python says so, by a closing bracket first on it.
    fn closes(&self, after: &str) -> bool {
        self.name == "python" && after.trim_start().starts_with(['}', ')', ']'])
    }

    fn pairs(&self) -> &'static [(char, char)] {
        match self.name.as_str() {
            "text" => &[],
            "json" => &[('{', '}'), ('[', ']')],
            _ => &[('(', ')'), ('[', ']'), ('{', '}')],
        }
    }
}

impl FieldState {
    /// Bring the highlighter to the text after a change from `before`: an
    /// edit followed where one made it, else the difference found.
    pub(super) fn follow_text(&mut self, before: &Text, cx: &mut Context<Self>) {
        let Some(code) = &mut self.code else {
            return;
        };
        let edit = match self.text.edit() {
            Some(edit) if edit.from == before.stamp() => {
                let inserted = self
                    .text
                    .slice(edit.range.start..edit.range.start + edit.len);
                crate::highlight::edit(before.rope(), edit.range.clone(), &inserted)
            }
            _ => crate::highlight::difference(before.rope(), self.text.rope()),
        };
        code.highlighter.edit(&edit);
        self.parse_code(cx);
    }

    /// Read the whole text afresh, as after it was set from outside.
    pub(super) fn reread_code(&mut self, cx: &mut Context<Self>) {
        if let Some(code) = &mut self.code {
            code.highlighter.forget();
            self.parse_code(cx);
        }
    }

    /// Parse the text again here if it is quick, else off the thread soon.
    fn parse_code(&mut self, cx: &mut Context<Self>) {
        let Some(code) = &mut self.code else {
            return;
        };
        code.stop.store(true, Ordering::Relaxed);
        code.parse = None;
        let rope = self.text.rope();
        let done = match rope.len_bytes() > PARSE_MOST {
            true => {
                code.highlighter.follow(rope);
                false
            }
            false => code.highlighter.parse(rope, Some(PARSE_BUDGET)),
        };
        if done {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        code.stop = stop.clone();
        code.parse = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PARSE_WAIT).await;
            let Ok(Some(job)) = this.read_with(cx, |this, _| {
                this.code.as_ref().and_then(|code| code.highlighter.job())
            }) else {
                return;
            };
            let parsed = cx
                .background_executor()
                .spawn(async move { job.run(&stop) })
                .await;
            if let Some(parsed) = parsed {
                _ = this.update(cx, |this, cx| {
                    if let Some(code) = &mut this.code {
                        code.highlighter.take(parsed);
                        cx.notify();
                    }
                });
            }
        }));
    }

    /// How `range` of a field of code is drawn, or `None` for another field.
    pub(crate) fn code_styles(
        &self,
        range: Range<usize>,
        syntax: &crate::Syntax,
    ) -> Option<Vec<(Range<usize>, HighlightStyle)>> {
        Some(self.code.as_ref()?.highlighter.styles(range, syntax))
    }

    /// Enter in a field of code: a line break and the indent the next line
    /// takes, or, between a pair of brackets, the pair opened onto a line of
    /// its own a level in.
    pub(super) fn code_enter(&mut self, cx: &mut Context<Self>) {
        let Some(code) = &self.code else {
            return;
        };
        let at = self.cursor();
        let in_code = code.highlighter.context_at(at) == Place::Code;
        let line_start = self.text.line_start(at);
        let indent = leading_blanks(&self.text.slice(line_start..self.text.len().min(at + 4096)));
        if self.selection.range.is_empty() && in_code {
            let before = self.text.slice(self.text.prev_boundary(at)..at);
            let after = self.text.slice(at..self.text.next_boundary(at));
            let pair = code
                .pairs()
                .iter()
                .any(|(open, close)| before.starts_with(*open) && after.starts_with(*close));
            if pair {
                let inner = format!("{indent}{INDENT}");
                self.edit(at..at, &format!("\n{inner}\n{indent}"), Intent::Alone, cx);
                self.selection = Selection::caret(at + 1 + inner.len());
                return;
            }
        }
        let indent = self.next_indent(at, in_code);
        self.edit(
            self.selection.range.clone(),
            &format!("\n{indent}"),
            Intent::Alone,
            cx,
        );
    }

    /// The indent the line after a break at `at` takes: its own line's, or
    /// the next line's where that is deeper, a level more after an opener
    /// in code, a level less before a closer.
    fn next_indent(&self, at: usize, in_code: bool) -> String {
        let text = &self.text;
        let start = text.line_start(at);
        let end = text.line_end(at);
        let next = text.next_boundary(end);
        let reach = |from: usize| text.slice(from..text.len().min(from + 4096));
        let mut indent = leading_blanks(&reach(start));
        let below = match next > end {
            true => leading_blanks(&reach(next)),
            false => String::new(),
        };
        if below.len() > indent.len() {
            return below;
        }
        let Some(code) = &self.code else {
            return indent;
        };
        if !in_code {
            return indent;
        }
        if code.opens(&text.slice(start..at)) {
            indent.push_str(INDENT);
        } else if code.closes(&text.slice(at..next)) {
            match indent.ends_with('\t') {
                true => _ = indent.pop(),
                false => {
                    let kept = indent.trim_end_matches(' ').len();
                    indent.truncate(kept.max(indent.len().saturating_sub(INDENT.len())));
                }
            }
        }
        indent
    }
}

/// The blanks a line starts with, up to its end.
fn leading_blanks(line: &str) -> String {
    line.chars()
        .take_while(|c| c.is_whitespace() && *c != '\n' && *c != '\r')
        .collect()
}

#[cfg(test)]
mod tests;
