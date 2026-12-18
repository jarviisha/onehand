//! What a field holds: a rope read and edited by byte offsets, always on a
//! character's boundary, and the steps a caret takes through it.
//!
//! A step is one character, never a grapheme cluster: Backspace after a
//! letter written with a combining mark takes the mark first. The one pair a
//! caret never stops inside is `\r\n`. Lines end at `\n` alone, counted here
//! rather than by the rope, whose own line breaks follow its build features.

use ropey::Rope;
use std::borrow::Cow;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use unicode_segmentation::UnicodeSegmentation as _;

/// How far a double-click's word runs each side of the pressed character.
const WORD_REACH: usize = 128;

/// The next text's stamp: every text and every edit takes a new one.
static STAMPS: AtomicU64 = AtomicU64::new(1);

fn stamp() -> u64 {
    STAMPS.fetch_add(1, Ordering::Relaxed)
}

/// A field's text, and a stamp no other text or edit has: two texts with one
/// stamp hold the same words.
#[derive(Clone)]
pub(crate) struct Text {
    rope: Rope,
    stamp: u64,
    edit: Option<Edit>,
}

/// The edit that made a text from the one stamped `from`: `range` of its
/// bytes replaced by `len` bytes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edit {
    pub(crate) from: u64,
    pub(crate) range: Range<usize>,
    pub(crate) len: usize,
}

impl Default for Text {
    fn default() -> Self {
        Self::new("")
    }
}

impl Text {
    pub(crate) fn new(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
            stamp: stamp(),
            edit: None,
        }
    }

    /// The edit that made it, if an edit did.
    pub(crate) fn edit(&self) -> Option<&Edit> {
        self.edit.as_ref()
    }

    /// Its stamp; the same stamp, the same words.
    pub(crate) fn stamp(&self) -> u64 {
        self.stamp
    }

    /// The rope it holds.
    pub(crate) fn rope(&self) -> &Rope {
        &self.rope
    }

    pub(crate) fn len(&self) -> usize {
        self.rope.len_bytes()
    }

    /// Whether it holds the same words as `other`.
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        self.stamp == other.stamp || self.rope == other.rope
    }

    /// `offset` moved back onto a character's boundary, inside the text.
    pub(crate) fn clip(&self, offset: usize) -> usize {
        let offset = offset.min(self.len());
        self.rope.char_to_byte(self.rope.byte_to_char(offset))
    }

    fn clip_range(&self, range: Range<usize>) -> Range<usize> {
        let (start, end) = (self.clip(range.start), self.clip(range.end));
        start.min(end)..end.max(start)
    }

    /// The text in `range`.
    pub(crate) fn slice(&self, range: Range<usize>) -> String {
        let range = self.clip_range(range);
        self.rope.byte_slice(range).to_string()
    }

    /// Put `text` in place of `range`; the range is clipped to the text.
    pub(crate) fn replace(&mut self, range: Range<usize>, text: &str) {
        let range = self.clip_range(range);
        let (start, end) = (
            self.rope.byte_to_char(range.start),
            self.rope.byte_to_char(range.end),
        );
        self.rope.remove(start..end);
        self.rope.insert(start, text);
        self.edit = Some(Edit {
            from: self.stamp,
            range,
            len: text.len(),
        });
        self.stamp = stamp();
    }

    fn char_at(&self, offset: usize) -> Option<char> {
        let offset = self.clip(offset);
        (offset < self.len()).then(|| self.rope.char(self.rope.byte_to_char(offset)))
    }

    fn char_before(&self, offset: usize) -> Option<char> {
        let index = self.rope.byte_to_char(self.clip(offset));
        (index > 0).then(|| self.rope.char(index - 1))
    }

    /// Between a `\r` and the `\n` after it.
    fn inside_crlf(&self, offset: usize) -> bool {
        self.char_before(offset) == Some('\r') && self.char_at(offset) == Some('\n')
    }

    /// `offset`, stepped back out of a `\r\n` it fell inside.
    pub(crate) fn outside_crlf(&self, offset: usize) -> usize {
        match self.inside_crlf(offset) {
            true => offset - 1,
            false => offset,
        }
    }

    /// One character back from `offset`, past a `\r\n` whole.
    pub(crate) fn prev_boundary(&self, offset: usize) -> usize {
        let index = self.rope.byte_to_char(self.clip(offset)).saturating_sub(1);
        let back = self.rope.char_to_byte(index);
        match self.inside_crlf(back) {
            true => back - 1,
            false => back,
        }
    }

    /// One character on from `offset`, past a `\r\n` whole.
    pub(crate) fn next_boundary(&self, offset: usize) -> usize {
        let index = (self.rope.byte_to_char(self.clip(offset)) + 1).min(self.rope.len_chars());
        let on = self.rope.char_to_byte(index);
        match self.inside_crlf(on) {
            true => on + 1,
            false => on,
        }
    }

    /// Where the line holding `offset` starts: just after the `\n` before it.
    pub(crate) fn line_start(&self, offset: usize) -> usize {
        let offset = self.clip(offset);
        let mut at = offset;
        let mut chars = self.rope.chars_at(self.rope.byte_to_char(offset));
        while let Some(c) = chars.prev() {
            if c == '\n' {
                break;
            }
            at -= c.len_utf8();
        }
        at
    }

    /// Where the line holding `offset` ends: before its `\n`, or its `\r\n`.
    pub(crate) fn line_end(&self, offset: usize) -> usize {
        let mut at = self.clip(offset);
        for c in self.rope.chars_at(self.rope.byte_to_char(at)) {
            if c == '\n' {
                break;
            }
            at += c.len_utf8();
        }
        match self.char_before(at) == Some('\r') && self.char_at(at) == Some('\n') {
            true => at - 1,
            false => at,
        }
    }

    /// The line holding `offset`, without its line end.
    pub(crate) fn line_range(&self, offset: usize) -> Range<usize> {
        self.line_start(offset)..self.line_end(offset)
    }

    /// How many lines it holds: one more than its `\n`s. The rope counts
    /// them, built to break lines at `\n` alone.
    pub(crate) fn rows(&self) -> usize {
        self.rope.len_lines()
    }

    /// The line `offset` is on, from zero.
    pub(crate) fn row_of(&self, offset: usize) -> usize {
        self.rope.byte_to_line(offset.min(self.len()))
    }

    /// Where line `row` starts, held inside the text.
    pub(crate) fn row_start(&self, row: usize) -> usize {
        self.rope.line_to_byte(row.min(self.rows()))
    }

    /// The offset `chars` characters into line `line` (both from zero),
    /// held inside the text and the line.
    pub(crate) fn offset_of(&self, line: usize, chars: usize) -> usize {
        let mut start = 0;
        for _ in 0..line {
            let end = self.line_end(start);
            let next = self.next_boundary(end);
            if next == end {
                break;
            }
            start = next;
        }
        let end = self.line_end(start);
        let index = self.rope.byte_to_char(start) + chars;
        self.rope
            .char_to_byte(index.min(self.rope.len_chars()))
            .min(end)
    }

    /// The start of the word before `offset`, by Unicode's word boundaries:
    /// the last stretch before it that is not all blank, or the start.
    pub(crate) fn prev_word(&self, offset: usize) -> usize {
        // A word never runs across a `\n`, so lines are read one at a time.
        let mut end = self.clip(offset);
        loop {
            let start = self.line_start(end);
            let line = self.slice(start..end);
            let found = line
                .split_word_bound_indices()
                .rev()
                .find(|(_, part)| !part.trim().is_empty());
            if let Some((at, _)) = found {
                return start + at;
            }
            if start == 0 {
                return 0;
            }
            end = self.prev_boundary(start);
        }
    }

    /// The end of the word after `offset`: the first stretch after it that
    /// is not all blank, or the end.
    pub(crate) fn next_word(&self, offset: usize) -> usize {
        let mut start = self.clip(offset);
        loop {
            let end = self.line_end(start);
            let line = self.slice(start..end);
            let found = line
                .split_word_bound_indices()
                .find(|(_, part)| !part.trim().is_empty());
            if let Some((at, part)) = found {
                return start + at + part.len();
            }
            let next = self.next_boundary(end);
            if next == end {
                return self.len();
            }
            start = next;
        }
    }

    /// The word a double-click at `offset` selects: a run of letters, or of
    /// blanks, around the character there; any other character alone.
    pub(crate) fn word_at(&self, offset: usize) -> Option<Range<usize>> {
        let offset = self.outside_crlf(self.clip(offset));
        let c = self.char_at(offset)?;
        // Past a line's end, the word the line ends on; on an empty line,
        // none: a line end is never taken as a word.
        if matches!(c, '\r' | '\n') {
            let before = self
                .char_before(offset)
                .filter(|c| !matches!(c, '\r' | '\n'))?;
            return self.word_at(offset - before.len_utf8());
        }
        let kind = Kind::of(c);
        let joins = |next: &char| kind.runs() && Kind::of(*next) == kind;
        let index = self.rope.byte_to_char(offset);
        let mut back = self.rope.chars_at(index);
        let start = std::iter::from_fn(|| back.prev())
            .take(WORD_REACH)
            .take_while(joins)
            .fold(offset, |at, c| at - c.len_utf8());
        let end = self
            .rope
            .chars_at(index + 1)
            .take(WORD_REACH)
            .take_while(joins)
            .fold(offset + c.len_utf8(), |at, c| at + c.len_utf8());
        Some(start..end)
    }

    /// `offset` in UTF-16 code units, as an input method counts.
    pub(crate) fn offset_to_utf16(&self, offset: usize) -> usize {
        self.rope
            .char_to_utf16_cu(self.rope.byte_to_char(self.clip(offset)))
    }

    /// An input method's UTF-16 offset in bytes, on a boundary.
    pub(crate) fn utf16_to_offset(&self, units: usize) -> usize {
        let units = units.min(self.rope.len_utf16_cu());
        self.rope.char_to_byte(self.rope.utf16_cu_to_char(units))
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for chunk in self.rope.chunks() {
            f.write_str(chunk)?;
        }
        Ok(())
    }
}

/// What a double-click reads a character as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Blank,
    LineEnd,
    Other,
}

impl Kind {
    fn of(c: char) -> Self {
        let letter = c == '_'
            || c.is_ascii_alphanumeric()
            // Latin with its accents (Vietnamese among them), Cyrillic, and
            // combining marks.
            || matches!(c, '\u{00C0}'..='\u{024F}' | '\u{0400}'..='\u{04FF}'
                | '\u{1E00}'..='\u{1EFF}' | '\u{0300}'..='\u{036F}');
        match c {
            _ if letter => Self::Word,
            '\n' | '\r' => Self::LineEnd,
            _ if c.is_whitespace() => Self::Blank,
            _ => Self::Other,
        }
    }

    fn runs(self) -> bool {
        matches!(self, Self::Word | Self::Blank)
    }
}

/// `text` for a field of one line: its line ends taken out.
pub(crate) fn one_line(text: &str) -> Cow<'_, str> {
    match text.contains(['\r', '\n']) {
        true => Cow::Owned(text.replace(['\r', '\n'], "")),
        false => Cow::Borrowed(text),
    }
}

#[cfg(test)]
mod tests;
