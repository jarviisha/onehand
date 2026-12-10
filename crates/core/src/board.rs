//! What a project's board holds and which of its To do to start: the
//! decisions only, over what the caller read, so the board's page and the
//! drive that pulls agree.

use crate::connector::Connector;
use crate::issues::{Issues, LocalIssue};
use crate::project::{Project, ProjectId};
use crate::task::Task;
use crate::workflow::{Outcome, Place, Stop, Template};
use std::path::PathBuf;

pub mod drive;
pub mod file;
pub(crate) mod flow;
pub mod line;
pub mod model;
pub mod offers;

pub use model::{Board, Column, Entry, MovesOn, Starts, Work};

/// How many tasks one column of the board draws; the rest are counted.
pub const BOARD_SHOWN: usize = 50;

/// Whether the board can run `template`: it must exist and work on a
/// worktree, since several tasks work at once and a checkout holds one.
pub fn usable(template: Option<&Template>) -> Result<&Template, String> {
    let Some(template) = template else {
        return Err("The board's workflow is gone or cannot be read".to_string());
    };
    match template.place {
        Place::Worktree => Ok(template),
        Place::Checkout => Err(format!(
            "A board needs a workflow that works on a worktree: {} works in the checkout",
            template.name
        )),
    }
}

/// Where `project`'s board works: its folder and the file its issues are
/// kept in. One on a host has no board that works, its issues not kept on
/// this machine.
pub fn local(project: &Project) -> Result<(PathBuf, PathBuf), String> {
    match project.host {
        Some(_) => Err("A board works on a project on this machine".to_string()),
        None => Ok((
            project.path.clone(),
            crate::project::file::issues_file(&project.id),
        )),
    }
}

/// The issues a person may add to `board`: open ones a brief can be made
/// from, on no entry of it (the Backlog and Done counted), in the order a
/// list of issues reads.
pub fn addable<'a>(
    issues: &'a Issues,
    forge: Option<&'static dyn Connector>,
    board: &Board,
) -> Vec<&'a LocalIssue> {
    issues
        .listed()
        .into_iter()
        .filter(|issue| issues.workable(issue, forge))
        .filter(|issue| !board.on_entry(issue.number()))
        .collect()
}

/// Whether issue `issue` may go on a board, by what it is alone: open, and
/// one a brief can be made from.
pub fn addable_issue(
    issues: &Issues,
    forge: Option<&'static dyn Connector>,
    issue: u64,
) -> Result<(), String> {
    match issues.get(issue) {
        Some(found) if found.open() => match issues.workable(found, forge) {
            true => Ok(()),
            false => Err(
                "An issue brought in from a forge no longer in step cannot be worked here".into(),
            ),
        },
        Some(_) | None => Err("Only an open issue can go on the board".into()),
    }
}

/// Whether a board task that ended as `outcome` lets the board start the
/// next of its To do: one done, or one a person stopped or took over, gave
/// its place on the team back by a choice. One
/// that ended without finishing is left for a person to look at and pulls
/// nothing, deliberately: a cause the tasks share would most likely end the
/// next the same way, one after another until To do is empty.
pub(crate) fn pulls_next(outcome: Option<&Outcome>) -> bool {
    // Read from where the end leaves it, so the two cannot disagree: one that
    // leaves its column, for Done or off the board, gives its place back.
    match standing(outcome) {
        Some(true) | None => true,
        Some(false) => false,
    }
}

/// Where a board task that ended as `outcome` stands, none while it works or
/// has not ended: in its column for a person to look at (`Some(false)`), in
/// Done (`Some(true)`), or off the board (`None`), stopped or taken over by a
/// person.
pub(crate) fn standing(outcome: Option<&Outcome>) -> Option<bool> {
    match outcome {
        Some(Outcome::Done) => Some(true),
        Some(Outcome::Stopped(Stop::ByPerson | Stop::TakenOver)) => None,
        Some(
            Outcome::Stopped(Stop::TimedOut | Stop::LinkLost | Stop::Closed)
            | Outcome::Exhausted { .. }
            | Outcome::Failed(_),
        )
        | None => Some(false),
    }
}

/// How many of the tasks `board`'s work column names hold a place on its
/// team: those `holds` says do. One cut off by a restart does not, nor one
/// out of time at rest or waiting for a place.
pub fn running<'a>(
    tasks: impl Iterator<Item = &'a Task>,
    board: &Board,
    holds: &dyn Fn(&str) -> bool,
) -> usize {
    tasks
        .filter(|task| board.holds(task.id()))
        .filter(|task| holds(task.id()))
        .count()
}

/// Whether task `task`, working (`works`) and at rest waiting on a person or
/// for a place (`gives`), holds a place on `board`'s team. Only a column with
/// a limit lets a waiting run give its place up: one with none would take in
/// a new run for each that waits, without end.
pub fn holds_place(board: Option<&Board>, task: &str, works: bool, gives: bool) -> bool {
    let unbounded = board.is_some_and(|board| {
        (board.columns.iter()).any(|column| {
            column.limit.is_none()
                && (column.entries.iter()).any(|e| e.task.as_deref() == Some(task))
        })
    });
    works && (!gives || unbounded)
}

/// How an answer putting a task back to work goes: an Extend on a task out
/// of time, or a Continue on one at its approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReturnWay {
    /// At once: it still holds its place, or it has no board's team.
    Now,
    /// Once this project's board has a place for it.
    WaitForPlace(ProjectId),
}

/// How an Extend or a Continue on `task` goes: a board's task that gave its
/// place up (not `holds_team`), that its board still holds (`on_board`) and
/// whose team has no place free now (`room`, none taken by a return already
/// waiting) waits for one; any other goes on at once, taking a free place.
pub fn return_way(task: &Task, on_board: bool, holds_team: bool, room: bool) -> ReturnWay {
    match task.board_issue() {
        Some((project, _)) if !holds_team && on_board && !room => {
            ReturnWay::WaitForPlace(project.clone())
        }
        Some(_) | None => ReturnWay::Now,
    }
}

/// Which of the returns `waiting` for a place on `board`'s team, oldest first,
/// are given one while `running` hold places: as many as there is room for.
pub(crate) fn returns_given(board: &Board, running: usize, waiting: &[String]) -> Vec<String> {
    let room = usize::from(board.team).saturating_sub(running);
    waiting.iter().take(room).cloned().collect()
}

/// The tasks `board`'s work column names whose Extend or Continue waits for
/// a place, by
/// when each asked (`asked`), first first.
pub fn returns_waiting<'a>(
    tasks: impl Iterator<Item = &'a Task>,
    board: &Board,
    asked: &dyn Fn(&str) -> Option<u64>,
) -> Vec<String> {
    let mut waiting: Vec<(u64, String)> = tasks
        .filter(|task| board.holds(task.id()))
        .filter_map(|task| Some((asked(task.id())?, task.id().to_string())))
        .collect();
    waiting.sort();
    waiting.into_iter().map(|(_, id)| id).collect()
}

#[cfg(test)]
mod tests;
