//! A look at a board of any columns, decided whole: the closed issues no
//! task was made for dropped, from the Backlog as from a column, and those one
//! was moved to Done once it is not at work, the entries ready
//! to move on that move on by themselves moved, and the entries waiting in
//! a column that starts on entry started, within the team's places and each
//! workflow's first-step room. Nothing in the Backlog starts or moves by
//! itself. What the look decides, the board's drive writes and carries out.

use super::model::{Board, Column};
use super::{Entry, MovesOn, Starts, Work};
use crate::connector::Connector;
use crate::issues::Issues;
use std::collections::{HashMap, HashSet};

/// The room a look has to start in: the places left on the team, and, for
/// each workflow whose first step is limited, its limit and how many hold or
/// wait for room there.
pub(crate) struct Room {
    pub(crate) team: usize,
    pub(crate) first: HashMap<String, Option<(u32, usize)>>,
}

/// What a look decided.
pub(crate) struct Decided {
    /// The board as it now stands, its starts not yet begun.
    pub(crate) board: Board,
    /// What to start, in order.
    pub(crate) starts: Vec<Begin>,
    /// The issues that entered Done, with the task each entry named.
    pub(crate) entered: Vec<(u64, Option<String>)>,
}

/// A start a look decided, in the column at `column`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Begin {
    /// Issue `issue`, which no task works yet.
    New { issue: u64, column: usize },
    /// Issue `issue`, which task `task` works: a next run of it.
    Next {
        issue: u64,
        task: String,
        column: usize,
    },
}

/// Look at `board` over its issues as just read: see the module header.
/// `usable` says whether a column's workflow can run now, `at_work` whether an
/// entry's task works or its next run is on its way.
pub(crate) fn look(
    board: &Board,
    issues: &Issues,
    forge: Option<&'static dyn Connector>,
    room: Room,
    usable: &dyn Fn(&str) -> bool,
    at_work: &dyn Fn(&Entry) -> bool,
    now: u64,
) -> Decided {
    let mut room = room;
    let open = |issue: u64| issues.get(issue).is_some_and(|i| i.open());
    // An issue no task works starts only once a person accepted it.
    let admissible =
        |issue: u64| (issues.get(issue)).is_some_and(|i| issues.workable(i, forge) && i.accepted());
    let mut board = board.clone();
    board.backlog.retain(|e| e.task.is_some() || open(e.issue));
    for column in &mut board.columns {
        column.entries.retain(|e| e.task.is_some() || open(e.issue));
    }
    let mut starts = Vec::new();
    let mut entered = Vec::new();
    // Closed already, it owes no close: opened again meanwhile, it is not to
    // be closed for having been moved.
    for issue in closed_in_columns(&board, issues, at_work) {
        board = board.to_done(issue, now);
    }
    let mut started: HashSet<u64> = HashSet::new();
    // Last first, so the room a move leaves downstream is seen by the column
    // before, and an entry moves at most once.
    for at in (0..board.columns.len()).rev() {
        let from = &board.columns[at];
        if from.moves_on != MovesOn::ByItself {
            continue;
        }
        let ready: Vec<Entry> = (from.entries.iter())
            .filter(|e| ready(from, e))
            .cloned()
            .collect();
        for entry in ready {
            let Some(next) = board.columns.get(at + 1) else {
                board = board.to_done(entry.issue, now);
                entered.push((entry.issue, entry.task.clone()));
                continue;
            };
            if next
                .limit
                .is_some_and(|limit| next.entries.len() >= limit as usize)
            {
                break;
            }
            if let Some(workflow) = starting(next) {
                if !usable(workflow) || !room.fits(workflow) {
                    break;
                }
                if entry.task.is_none() && !admissible(entry.issue) {
                    continue;
                }
                room.take(workflow);
                starts.push(begin(&entry, at + 1));
                started.insert(entry.issue);
            }
            board = board.placed(entry.issue, at + 1, None, now);
        }
    }
    for (at, column) in board.columns.iter().enumerate() {
        let Some(workflow) = starting(column) else {
            continue;
        };
        if !usable(workflow) {
            continue;
        }
        for entry in &column.entries {
            if entry.run.is_some() || entry.done || started.contains(&entry.issue) {
                continue;
            }
            if !room.fits(workflow) {
                break;
            }
            if entry.task.is_none() && !admissible(entry.issue) {
                continue;
            }
            room.take(workflow);
            starts.push(begin(entry, at));
        }
    }
    Decided {
        board,
        starts,
        entered,
    }
}

/// The issues closed while their entry stands in the Backlog or a column of
/// `board`, its task not `at_work`: a look moves them to Done, so nothing
/// starts them, now or once they are opened again.
pub(crate) fn closed_in_columns(
    board: &Board,
    issues: &Issues,
    at_work: &dyn Fn(&Entry) -> bool,
) -> Vec<u64> {
    (board.backlog.iter())
        .chain(board.columns.iter().flat_map(|column| &column.entries))
        .filter(|e| e.task.is_some() && !at_work(e))
        .filter(|e| issues.get(e.issue).is_some_and(|i| !i.open()))
        .map(|e| e.issue)
        .collect()
}

impl Board {
    /// Whether an entry stands in the Backlog or a column though its issue is
    /// closed and its task is not `at_work`: a look moves it to Done.
    pub fn closed_at_rest(&self, issues: &Issues, at_work: &dyn Fn(&str) -> bool) -> bool {
        let at_work = |entry: &Entry| entry.task.as_deref().is_some_and(at_work);
        !closed_in_columns(self, issues, &at_work).is_empty()
    }
}

/// Whether `entry` is ready to leave `column`: a person's column's always,
/// a workflow column's once its run there ended done.
fn ready(column: &Column, entry: &Entry) -> bool {
    match column.work {
        Work::Person => true,
        Work::Workflow { .. } => entry.done,
    }
}

/// The workflow `column` starts on an issue entering it, if it starts one so.
pub(super) fn starting(column: &Column) -> Option<&str> {
    match (&column.work, column.starts) {
        (Work::Workflow { id }, Starts::OnEntry) => Some(id),
        (Work::Workflow { .. }, Starts::OnPress) | (Work::Person, _) => None,
    }
}

/// The start of `entry` in the column at `column`.
fn begin(entry: &Entry, column: usize) -> Begin {
    match &entry.task {
        Some(task) => Begin::Next {
            issue: entry.issue,
            task: task.clone(),
            column,
        },
        None => Begin::New {
            issue: entry.issue,
            column,
        },
    }
}

impl Room {
    /// Whether one more run of `workflow` fits: a place on the team, and room
    /// at its first step when that is limited.
    fn fits(&self, workflow: &str) -> bool {
        let first = match self.first.get(workflow) {
            Some(Some((limit, at))) => *at < *limit as usize,
            Some(None) | None => true,
        };
        self.team > 0 && first
    }

    /// One more run of `workflow` takes its place and its room.
    fn take(&mut self, workflow: &str) {
        self.team = self.team.saturating_sub(1);
        if let Some(Some((_, at))) = self.first.get_mut(workflow) {
            *at += 1;
        }
    }
}

#[cfg(test)]
mod tests;
