//! What the list draws, one item under another: a row a file, and under an
//! open one its lines. And what of it changed between two plans, so the list
//! is told of those items alone and what is being read stays where it is.

use onehand_core::changes::{File, Text};
use onehand_core::diff::{Row, numbers};
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

/// How many items of an open file stand before its lines: its row and its
/// tools.
pub(super) const HEAD_ITEMS: usize = 2;

/// How far a run of lines alike is followed each way to tell which of
/// several equal lines is the one that was being read.
const ALIKE_MOST: usize = 32;

/// One item of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Item<'a> {
    /// The file's own row.
    File,
    /// The open file's path and its *Copy*.
    Tools,
    /// Its lines are on their way.
    Waiting,
    /// Nothing to show in it.
    Nothing,
    /// A line, by its place in the text.
    Line(&'a Row),
    /// How many lines the cap left out.
    Cut(usize),
}

/// The lines of an open file, once read.
#[derive(Clone, Debug)]
pub(super) struct Lines {
    pub(super) text: Rc<Text>,
    /// The number of each line drawn.
    pub(super) numbers: Rc<[Option<usize>]>,
}

impl Lines {
    pub(super) fn of(text: &Text) -> Self {
        let numbers = numbers(text.shown().0).collect();
        Self {
            text: Rc::new(text.clone()),
            numbers,
        }
    }

    /// The number of the line at `place` among its file's items.
    pub(super) fn number(&self, place: usize) -> Option<usize> {
        let line = place.checked_sub(HEAD_ITEMS)?;
        self.numbers.get(line).copied().flatten()
    }
}

/// How a file stands in the list.
#[derive(Clone, Debug)]
pub(super) enum Body {
    Shut,
    Waiting,
    Open(Lines),
}

/// A file, and what is under its row.
#[derive(Clone, Debug)]
pub(super) struct Section {
    pub(super) file: File,
    pub(super) body: Body,
}

impl Section {
    /// Whether it is open, its lines read or not.
    pub(super) fn is_open(&self) -> bool {
        match &self.body {
            Body::Shut => false,
            Body::Waiting | Body::Open(_) => true,
        }
    }

    /// How many items it draws.
    fn len(&self) -> usize {
        match &self.body {
            Body::Shut => 1,
            Body::Waiting => 2,
            Body::Open(lines) => {
                let (shown, left_out) = lines.text.shown();
                // The row and the tools, then the lines or what says there
                // are none, then the cut.
                HEAD_ITEMS + shown.len().max(1) + usize::from(left_out > 0)
            }
        }
    }

    /// Its item at `at`, which is under [`Self::len`].
    pub(super) fn item(&self, at: usize) -> Item<'_> {
        let lines = match (&self.body, at) {
            (_, 0) => return Item::File,
            (Body::Shut | Body::Waiting, _) => return Item::Waiting,
            (Body::Open(_), 1) => return Item::Tools,
            (Body::Open(lines), _) => lines,
        };
        let (shown, left_out) = lines.text.shown();
        match shown.get(at - HEAD_ITEMS) {
            Some(row) => Item::Line(row),
            None if shown.is_empty() => Item::Nothing,
            None => Item::Cut(left_out),
        }
    }
}

/// Every section, and where each starts among the list's items.
#[derive(Clone, Debug, Default)]
pub(super) struct Plan {
    pub(super) sections: Vec<Section>,
    starts: Vec<usize>,
    items: usize,
}

/// Items of the list before, and how many stand in their place.
pub(super) type Splice = (Range<usize>, Range<usize>);

impl Plan {
    pub(super) fn new(sections: Vec<Section>) -> Self {
        let mut items = 0;
        let starts = sections
            .iter()
            .map(|section| {
                let start = items;
                items += section.len();
                start
            })
            .collect();
        Self {
            sections,
            starts,
            items,
        }
    }

    /// The section item `at` is in, and its place there.
    pub(super) fn find(&self, at: usize) -> Option<(usize, usize)> {
        if at >= self.items {
            return None;
        }
        let section = self.starts.partition_point(|start| *start <= at) - 1;
        Some((section, at - self.starts[section]))
    }

    /// Where the row of the file at `path` stands.
    pub(super) fn row_of(&self, path: &Path) -> Option<usize> {
        let at = self.sections.iter().position(|s| s.file.path == path)?;
        Some(self.starts[at])
    }

    /// Where the item at `place` of the file at `path` stands, or its last
    /// where it has fewer now.
    pub(super) fn line_of(&self, path: &Path, place: usize) -> Option<usize> {
        let row = self.row_of(path)?;
        let (section, _) = self.find(row)?;
        Some(row + place.min(self.sections[section].len() - 1))
    }

    /// Whether item `at` is a file's row, and which.
    pub(super) fn file_at(&self, at: usize) -> Option<&File> {
        let (section, place) = self.find(at)?;
        (place == 0).then(|| &self.sections[section].file)
    }

    /// What of this plan `next` replaces, last first, so each can be told to
    /// the list as it stands. Files stand by path in both.
    pub(super) fn splices(&self, next: &Plan) -> Vec<Splice> {
        let mut found = Vec::new();
        let (mut old, mut new) = (0, 0);
        loop {
            let (ours, theirs) = (self.sections.get(old), next.sections.get(new));
            let order = match (ours, theirs) {
                (None, None) => break,
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(ours), Some(theirs)) => ours.file.path.cmp(&theirs.file.path),
            };
            let (from, to) = (self.start(old), next.start(new));
            match order {
                std::cmp::Ordering::Less => {
                    old += 1;
                    found.push((from..self.start(old), to..to));
                }
                std::cmp::Ordering::Greater => {
                    new += 1;
                    found.push((from..from, to..next.start(new)));
                }
                std::cmp::Ordering::Equal => {
                    let changed = changed(&self.sections[old], &next.sections[new]);
                    if let Some((ours, theirs)) = changed {
                        found.push((
                            from + ours.start..from + ours.end,
                            to + theirs.start..to + theirs.end,
                        ));
                    }
                    old += 1;
                    new += 1;
                }
            }
        }
        found.reverse();
        found
    }

    /// Where item `at` stands in `next`, this plan's `splices` made, and
    /// whether it is the same item there. One that is gone gives its place to
    /// what its file has nearest, or to the next file's row with the file.
    pub(super) fn carried(&self, next: &Plan, splices: &[Splice], at: usize) -> (usize, bool) {
        let Some((old, new)) = splices.iter().find(|(old, _)| old.contains(&at)) else {
            // Counted in one direction, so neither sum falls under nothing.
            let past = splices.iter().filter(|(old, _)| old.end <= at);
            let (gone, come) = past.fold((0, 0), |(gone, come), (old, new)| {
                (gone + old.len(), come + new.len())
            });
            return ((at + come - gone).min(next.items), true);
        };
        let alike = |to: usize| self.alike(at, old, next, to, new);
        // The nearest of those standing among the most of the same lines.
        let found = new
            .clone()
            .map(|to| (alike(to), std::cmp::Reverse(to.abs_diff(at)), to))
            .filter(|(alike, ..)| *alike > 0)
            .max();
        if let Some((.., to)) = found {
            return (to, true);
        }
        let file = |plan: &Plan, at: usize| {
            let (section, _) = plan.find(at)?;
            Some(plan.sections[section].file.path.clone())
        };
        let own = file(self, at);
        let kept = own.as_ref().is_some_and(|own| next.row_of(own).is_some());
        // The line after what went, unless that is already another file's.
        match kept && file(next, new.start) != own {
            true => (new.start - 1, false),
            false => (new.start, false),
        }
    }

    /// How many items alike run on from `at` here and `to` in `next`, both
    /// ways and inside what was replaced; none where the two are not alike.
    fn alike(
        &self,
        at: usize,
        old: &Range<usize>,
        next: &Plan,
        to: usize,
        new: &Range<usize>,
    ) -> usize {
        let same = |by: usize, down: bool| {
            let (at, to) = match down {
                true => (Some(at + by), Some(to + by)),
                false => (at.checked_sub(by), to.checked_sub(by)),
            };
            let (Some(at), Some(to)) = (at, to) else {
                return false;
            };
            old.contains(&at) && new.contains(&to) && self.item(at) == next.item(to)
        };
        match same(0, true) {
            true => {
                let run = |down: bool| (1..ALIKE_MOST).take_while(|by| same(*by, down)).count();
                1 + run(true) + run(false)
            }
            false => 0,
        }
    }

    /// Item `at`, wherever it is.
    fn item(&self, at: usize) -> Option<Item<'_>> {
        let (section, place) = self.find(at)?;
        Some(self.sections[section].item(place))
    }

    pub(super) fn start(&self, section: usize) -> usize {
        self.starts.get(section).copied().unwrap_or(self.items)
    }
}

/// The items of `old` that differ in `new`, less what both begin and end
/// with; none where they are one and the same.
fn changed(old: &Section, new: &Section) -> Option<Splice> {
    let (ours, theirs) = (old.len(), new.len());
    let least = ours.min(theirs);
    let head = (0..least)
        .take_while(|at| old.item(*at) == new.item(*at))
        .count();
    if head == ours && head == theirs {
        return None;
    }
    let tail = (1..=least - head)
        .take_while(|back| old.item(ours - back) == new.item(theirs - back))
        .count();
    Some((head..ours - tail, head..theirs - tail))
}

#[cfg(test)]
mod tests;
