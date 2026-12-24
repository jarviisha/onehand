//! Line diffing for the transcript's `EDIT` sections.
//!
//! ACP hands over a tool call's edit as `{ path, old_text, new_text }` — two
//! whole files, with no hunk information. The transcript used to render that
//! literally: every line of `old` with a `-`, then every line of `new` with a
//! `+`. A one-line change in a 300-line file read as "the whole file was
//! deleted and a different one written", and because the render budget is spent
//! in order, a file longer than the budget showed a screen of nothing but
//! deletions and a "truncated" note — the actual change never reached the
//! screen at all.
//!
//! So the hunks are computed here. Pure and GUI-free, which is where this kind
//! of rule belongs (shared rules live in core).

/// One line of a rendered diff, borrowed from the two texts being compared.
///
/// Internal to the diff: the elision below throws away most of what the script
/// produces, and borrowing is what keeps a 300-line file with a one-line edit
/// from allocating 600 strings to discard 590 of them. What a caller keeps is
/// [`Row`].
#[derive(Debug, Clone, PartialEq, Eq)]
enum Line<'a> {
    Context(&'a str),
    Removed(&'a str),
    Added(&'a str),
}

/// One line of a rendered diff, owning its text.
///
/// What a caller keeps. Computing hunks is quadratic in the worst case and the
/// answer only changes when the edit does, so it belongs beside the edit — held
/// once, not recomputed by whoever happens to be drawing it. Elision means a
/// row list is roughly the size of the change rather than the size of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Context(String),
    Removed(String),
    Added(String),
    Skipped(usize),
}

impl Row {
    /// What stands for a run of `count` unchanged lines: *12 unchanged lines*.
    pub fn skipped_said(count: usize) -> String {
        const LINES: crate::cut::Noun = crate::cut::Noun::new("unchanged line", "unchanged lines");
        LINES.counted(count)
    }
}

/// The number of each of `rows` in the file as it is now: none for a removed
/// line, nor for a skipped run, which moves the count on by what it skipped.
pub fn numbers(rows: &[Row]) -> impl Iterator<Item = Option<usize>> + '_ {
    rows.iter().scan(1, |next, row| {
        let here = *next;
        let (shown, step) = match row {
            Row::Context(_) | Row::Added(_) => (Some(here), 1),
            Row::Removed(_) => (None, 0),
            Row::Skipped(count) => (None, *count),
        };
        *next += step;
        Some(shown)
    })
}

/// `rows` as they are copied: the lines of a unified diff, or a new file's
/// own lines where `fresh`, with no sign before them.
pub fn lines_of(rows: &[Row], fresh: bool) -> Vec<String> {
    rows.iter()
        .map(|row| match (row, fresh) {
            (Row::Added(l) | Row::Context(l), true) => l.clone(),
            (Row::Context(l), false) => format!(" {l}"),
            (Row::Added(l), false) => format!("+{l}"),
            (Row::Removed(l), _) => format!("-{l}"),
            (Row::Skipped(n), _) => format!("@@ {} @@", Row::skipped_said(*n)),
        })
        .collect()
}

/// Diff `old` against `new`, line by line, with [`CONTEXT`] lines of context
/// and a [`Row::Skipped`] marker standing in for each elided run.
///
/// The whole point is that the caller's render budget is spent on *changes*, so
/// a long file with a small edit still shows the edit.
pub(crate) fn rows(old: &str, new: &str) -> Vec<Row> {
    let a: Vec<&str> = split(old);
    let b: Vec<&str> = split(new);
    with_context(&script(&a, &b))
}

/// How many unchanged lines to keep either side of a change.
const CONTEXT: usize = 3;

/// Split into lines, treating "" as no lines rather than one empty one — a
/// created file has no `old` side, and an empty first row would render as a
/// spurious deletion.
fn split(text: &str) -> Vec<&str> {
    if text.is_empty() {
        Vec::new()
    } else {
        text.lines().collect()
    }
}

/// Cap on the LCS table, in cells: the product of the two sides, which is what
/// it costs in memory and time, on the UI thread at every update of the step.
/// A million cells is about 4 MB. Above it the quadratic table is both slow and
/// pointless — the render budget is a couple of hundred lines either way — so
/// the whole-block fallback stands in.
const MAX_LCS_CELLS: usize = 1_000_000;

/// The edit script: `Context` / `Removed` / `Added`, no elision yet.
fn script<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<Line<'a>> {
    // Trimming the common head and tail first is what keeps the table small for
    // the case this exists for: a large file with a small edit in the middle.
    let head = a
        .iter()
        .zip(b.iter())
        .take_while(|(x, y)| x == y)
        .count()
        .min(a.len().min(b.len()));
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();

    let (mid_a, mid_b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);

    let mut out: Vec<Line<'a>> = a[..head].iter().copied().map(Line::Context).collect();

    if mid_a.len().saturating_mul(mid_b.len()) > MAX_LCS_CELLS {
        // Too big to diff properly: fall back to replace-the-block. Still far
        // better than before, because the untouched head and tail stay context.
        out.extend(mid_a.iter().copied().map(Line::Removed));
        out.extend(mid_b.iter().copied().map(Line::Added));
    } else {
        out.extend(lcs_script(mid_a, mid_b));
    }

    out.extend(a[a.len() - tail..].iter().copied().map(Line::Context));
    out
}

/// Classic LCS-table diff over the trimmed middle.
fn lcs_script<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<Line<'a>> {
    let (n, m) = (a.len(), b.len());
    // `table[i][j]` = length of the LCS of `a[i..]` and `b[j..]`.
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if a[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }

    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push(Line::Context(a[i]));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            out.push(Line::Removed(a[i]));
            i += 1;
        } else {
            out.push(Line::Added(b[j]));
            j += 1;
        }
    }
    out.extend(a[i..].iter().copied().map(Line::Removed));
    out.extend(b[j..].iter().copied().map(Line::Added));
    out
}

/// Collapse runs of context longer than `2 * CONTEXT` into a [`Row::Skipped`],
/// taking ownership of only the lines that survive.
fn with_context(script: &[Line<'_>]) -> Vec<Row> {
    let changed: Vec<bool> = script
        .iter()
        .map(|l| !matches!(l, Line::Context(_)))
        .collect();
    if !changed.iter().any(|c| *c) {
        // Identical sides. ACP sends these (a tool that rewrote a file with the
        // same bytes), and showing the whole file as context is noise.
        return Vec::new();
    }

    // A line is kept when a change is within CONTEXT of it.
    let keep: Vec<bool> = (0..script.len())
        .map(|i| {
            let lo = i.saturating_sub(CONTEXT);
            let hi = (i + CONTEXT + 1).min(script.len());
            changed[lo..hi].iter().any(|c| *c)
        })
        .collect();

    let mut out = Vec::new();
    let mut skipped = 0usize;
    for (i, line) in script.iter().enumerate() {
        if keep[i] {
            if skipped > 0 {
                out.push(Row::Skipped(skipped));
                skipped = 0;
            }
            out.push(match *line {
                Line::Context(l) => Row::Context(l.to_string()),
                Line::Removed(l) => Row::Removed(l.to_string()),
                Line::Added(l) => Row::Added(l.to_string()),
            });
        } else {
            skipped += 1;
        }
    }
    if skipped > 0 {
        out.push(Row::Skipped(skipped));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is copied of a new file is its own lines; of a changed one, the
    /// diff's.
    #[test]
    fn a_new_file_is_copied_as_its_content() {
        let new = [Row::Added("fn main() {}".into()), Row::Added("".into())];
        assert_eq!(lines_of(&new, true), ["fn main() {}", ""]);
        assert_eq!(lines_of(&new, false), ["+fn main() {}", "+"]);
        let one = [Row::Skipped(1), Row::Removed("a".into())];
        assert_eq!(lines_of(&one, false), ["@@ 1 unchanged line @@", "-a"]);
    }

    /// A line is numbered as it stands in the file now: a removed one has no
    /// number, and a skipped run moves the count on.
    #[test]
    fn lines_are_numbered_as_the_file_has_them_now() {
        let rows = [
            Row::Context("a".into()),
            Row::Removed("b".into()),
            Row::Added("c".into()),
            Row::Skipped(10),
            Row::Context("d".into()),
        ];
        let numbers: Vec<_> = numbers(&rows).collect();
        assert_eq!(numbers, [Some(1), None, Some(2), None, Some(13)]);
    }

    /// **The table is bounded by its size, not by the length of one side.**
    /// Three thousand lines a side was nine million cells, built on the UI
    /// thread at every update of the step; past the bound the changed block is
    /// shown replaced, as it always was past the old one.
    #[test]
    fn a_middle_past_the_table_bound_is_shown_replaced() {
        let old: String = (0..1100).map(|i| format!("line {i}\n")).collect();
        // Every other line changed: an exact diff keeps half as context.
        let new: String = (0..1100)
            .map(|i| match i % 2 {
                0 => format!("line {i}\n"),
                _ => format!("edited {i}\n"),
            })
            .collect();
        let rows = rows(&old, &new);
        // The first line is the same on both sides and stays context; after
        // it, the middle is one block replaced, with no context kept inside.
        let first_removed = rows
            .iter()
            .position(|r| matches!(r, Row::Removed(_)))
            .unwrap();
        assert!(
            rows[first_removed..]
                .iter()
                .all(|r| !matches!(r, Row::Context(_))),
            "the middle was diffed line by line"
        );
    }

    #[test]
    fn a_one_line_change_in_a_long_file_shows_the_change() {
        // The case the old renderer got wrong: 300 lines, one edit. It used to
        // emit 600 rows, the first 300 of them deletions, and the render budget
        // ran out long before the edit.
        let old: String = (0..300)
            .map(|i| format!("line {i}\n"))
            .collect::<Vec<_>>()
            .concat();
        let new = old.replace("line 150\n", "line 150 CHANGED\n");

        let diff = rows(&old, &new);
        assert!(
            diff.len() < 20,
            "expected a small hunk, got {} rows",
            diff.len()
        );
        assert!(diff.contains(&Row::Removed("line 150".into())));
        assert!(diff.contains(&Row::Added("line 150 CHANGED".into())));
        assert!(diff.contains(&Row::Context("line 149".into())));
        // And the 290-odd untouched lines are accounted for, not dropped
        // silently.
        let skipped: usize = diff
            .iter()
            .filter_map(|l| match l {
                Row::Skipped(n) => Some(*n),
                _ => None,
            })
            .sum();
        assert_eq!(skipped, 300 - (diff.len() - 3));
    }

    #[test]
    fn a_new_file_is_all_additions() {
        let diff = rows("", "a\nb\n");
        assert_eq!(diff, vec![Row::Added("a".into()), Row::Added("b".into())]);
    }

    #[test]
    fn a_deleted_body_is_all_removals() {
        let diff = rows("a\nb\n", "");
        assert_eq!(
            diff,
            vec![Row::Removed("a".into()), Row::Removed("b".into())]
        );
    }

    #[test]
    fn identical_sides_produce_nothing() {
        assert!(rows("a\nb\n", "a\nb\n").is_empty());
    }

    #[test]
    fn an_insertion_is_not_reported_as_a_rewrite() {
        let diff = rows("a\nb\nc\n", "a\nb\nx\nc\n");
        assert_eq!(
            diff,
            vec![
                Row::Context("a".into()),
                Row::Context("b".into()),
                Row::Added("x".into()),
                Row::Context("c".into()),
            ]
        );
    }

    #[test]
    fn separate_edits_become_separate_hunks() {
        let old: String = (0..60).map(|i| format!("l{i}\n")).collect();
        let new = old.replace("l5\n", "l5!\n").replace("l50\n", "l50!\n");
        let diff = rows(&old, &new);
        let gaps = diff.iter().filter(|l| matches!(l, Row::Skipped(_))).count();
        // Head gap, middle gap, tail gap -- the middle one is the point: two
        // hunks, not one run spanning the file.
        assert!(gaps >= 2, "expected separate hunks, got {diff:?}");
    }
}
