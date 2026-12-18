//! Reading a rope as tree-sitter reads text: as bytes from any offset, even
//! one inside a character, since a tree a step behind the text can ask for
//! one, and a panic inside the parser's read callback aborts the process.

use ropey::Rope;
use std::ops::Range;
use tree_sitter::{Node, Point};

/// The bytes from `offset` to the end of the chunk holding it.
pub(super) fn bytes_at(text: &Rope, offset: usize) -> &[u8] {
    if offset >= text.len_bytes() {
        return &[];
    }
    let (chunk, start, _, _) = text.chunk_at_byte(offset);
    &chunk.as_bytes()[offset - start..]
}

/// A node's bytes, chunk by chunk, for a query's predicates.
pub(super) struct Source<'a>(pub(super) &'a Rope);

/// The chunks under one node.
pub(super) struct Chunks<'a> {
    text: &'a Rope,
    at: usize,
    end: usize,
}

impl<'a> tree_sitter::TextProvider<&'a [u8]> for Source<'a> {
    type I = Chunks<'a>;

    fn text(&mut self, node: Node) -> Self::I {
        let range = node.byte_range();
        Chunks {
            text: self.0,
            at: range.start,
            end: range.end.min(self.0.len_bytes()),
        }
    }
}

impl<'a> Iterator for Chunks<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if self.at >= self.end {
            return None;
        }
        let bytes = bytes_at(self.text, self.at);
        let bytes = &bytes[..bytes.len().min(self.end - self.at)];
        self.at += bytes.len();
        (!bytes.is_empty()).then_some(bytes)
    }
}

/// Whether `offset` falls on a character's boundary of `text`.
pub(super) fn on_boundary(text: &Rope, offset: usize) -> bool {
    offset <= text.len_bytes() && text.char_to_byte(text.byte_to_char(offset)) == offset
}

/// `offset` moved back onto a character's boundary.
pub(super) fn floor(text: &Rope, offset: usize) -> usize {
    let offset = offset.min(text.len_bytes());
    text.char_to_byte(text.byte_to_char(offset))
}

/// `offset` moved on onto a character's boundary.
pub(super) fn ceil(text: &Rope, offset: usize) -> usize {
    let back = floor(text, offset);
    match back == offset.min(text.len_bytes()) {
        true => back,
        false => text.char_to_byte(text.byte_to_char(back) + 1),
    }
}

/// The row and the byte in its row of `offset`, rows ending at `\n`.
pub(super) fn point(text: &Rope, offset: usize) -> Point {
    let offset = offset.min(text.len_bytes());
    let row = text.byte_to_line(offset);
    Point::new(row, offset - text.line_to_byte(row))
}

/// The point after `inserted` written from `start`.
pub(super) fn point_after(start: Point, inserted: &str) -> Point {
    match inserted.rfind('\n') {
        Some(last) => Point::new(
            start.row + inserted.matches('\n').count(),
            inserted.len() - last - 1,
        ),
        None => Point::new(start.row, start.column + inserted.len()),
    }
}

/// The edit that puts `inserted` in place of `range` of `before`, the text
/// as it stood before the edit.
pub(crate) fn edit(before: &Rope, range: Range<usize>, inserted: &str) -> tree_sitter::InputEdit {
    let start_position = point(before, range.start);
    tree_sitter::InputEdit {
        start_byte: range.start,
        old_end_byte: range.end,
        new_end_byte: range.start + inserted.len(),
        start_position,
        old_end_position: point(before, range.end),
        new_end_position: point_after(start_position, inserted),
    }
}

/// The one edit that makes `after` from `before`: the bytes between the
/// longest start and end they share, both on characters. Pieces the two
/// ropes hold in common (one an earlier copy of the other) are passed whole,
/// so a small change in a large text reads little more than the change.
pub(crate) fn difference(before: &Rope, after: &Rope) -> tree_sitter::InputEdit {
    let shortest = before.len_bytes().min(after.len_bytes());
    let same = |a: &str, b: &str| std::ptr::eq(a, b);
    let mut start: usize = before
        .chunks()
        .zip(after.chunks())
        .take_while(|(a, b)| same(a, b))
        .map(|(a, _)| a.len())
        .sum();
    start += before
        .bytes_at(start)
        .zip(after.bytes_at(start))
        .take_while(|(a, b)| a == b)
        .count();
    start = floor(before, start);
    let (mut ends, ..) = before.chunks_at_byte(before.len_bytes());
    let (mut after_ends, ..) = after.chunks_at_byte(after.len_bytes());
    let mut shared = 0;
    while let (Some(a), Some(b)) = (ends.prev(), after_ends.prev()) {
        if !same(a, b) || shared + a.len() > shortest - start {
            break;
        }
        shared += a.len();
    }
    let mut back = (
        before.bytes_at(before.len_bytes() - shared),
        after.bytes_at(after.len_bytes() - shared),
    );
    while shared < shortest - start {
        match (back.0.prev(), back.1.prev()) {
            (Some(a), Some(b)) if a == b => shared += 1,
            _ => break,
        }
    }
    let old_end = ceil(before, before.len_bytes() - shared);
    let shared = before.len_bytes() - old_end;
    let new_end = after.len_bytes() - shared;
    let inserted = after.byte_slice(start..new_end).to_string();
    edit(before, start..old_end, &inserted)
}
