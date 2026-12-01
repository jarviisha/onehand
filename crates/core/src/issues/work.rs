//! The work done on an issue, worked out from the tasks that name it.
//!
//! A project's issues are drawn by two views; both read the same answer from
//! here, so neither decides which task is the one in hand.

use crate::project::file::issues_file;
use crate::task::work::Work;
use crate::task::{PrAsk, Task, Working};
use std::collections::BTreeMap;
use std::path::Path;

/// How many earlier tasks an issue lists; the rest are only counted.
pub const EARLIER_SHOWN: usize = 20;

/// One task's work on an issue.
#[derive(Debug, Clone, PartialEq)]
pub struct Worked {
    pub task: String,
    /// The id of its last run.
    pub run: String,
    pub title: String,
    pub workflow: String,
    pub work: Work,
    pub pull_request: Option<PrAsk>,
}

/// All the work on one issue.
#[derive(Debug, Clone, PartialEq)]
pub struct OnIssue {
    /// The task last moved.
    pub in_hand: Option<Worked>,
    /// The others, newest first, at most [`EARLIER_SHOWN`].
    pub earlier: Vec<Worked>,
    /// How many more there were than are listed.
    pub earlier_left_out: usize,
}

pub type ByNumber = BTreeMap<u64, OnIssue>;

/// The work on each issue kept in `file`, from the tasks that name one of
/// its project's issues.
pub fn of_file<'a>(
    file: &Path,
    tasks: impl Iterator<Item = (&'a Task, Option<Working>)>,
) -> ByNumber {
    let mut found: BTreeMap<u64, Vec<(&Task, Option<Working>)>> = BTreeMap::new();
    for (task, working) in tasks {
        if let Some(issue) = task.issue().filter(|i| issues_file(&i.project) == file) {
            found.entry(issue.number).or_default().push((task, working));
        }
    }
    found
        .into_iter()
        .map(|(number, mut tasks)| {
            tasks.sort_by_key(|(task, _)| std::cmp::Reverse(task.recency()));
            let mut worked = tasks.into_iter().map(|(task, working)| Worked {
                task: task.id.clone(),
                run: task.runs.last().map(|r| r.id.clone()).unwrap_or_default(),
                title: task.brief.title.clone(),
                workflow: task
                    .runs
                    .last()
                    .map(|r| r.template.name.clone())
                    .unwrap_or_default(),
                work: Work::of(task, working, None),
                pull_request: task.pull_request_ask(),
            });
            let in_hand = worked.next();
            let earlier: Vec<Worked> = worked.collect();
            let earlier_left_out = earlier.len().saturating_sub(EARLIER_SHOWN);
            let earlier = earlier.into_iter().take(EARLIER_SHOWN).collect();
            (
                number,
                OnIssue {
                    in_hand,
                    earlier,
                    earlier_left_out,
                },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
