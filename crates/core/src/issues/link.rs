//! Where a session and an issues file meet: the note a session that took an
//! issue up by hand owes the issue, written once the session's agent has named its
//! conversation, which is what lets the issue open it again.
//!
//! **What the work owes its issue** is decided here too: the hold a start
//! takes, the report a run's end makes, the hold a failed start or a
//! dismissal gives back, and what a cut-off write left owed at boot. The
//! issues file learns nothing of tasks beyond the ids in the change.

use super::drive::{Change, Opened};
use super::hold::done_note;
use super::{Holder, Issues, LocalIssue, PullRef, RunEnd};
use crate::chat::Chat;
use crate::task::Task;
use crate::workflow::{Outcome, PrOpened, Stop};
use std::path::PathBuf;

/// What the note says, as a person reading the issue's history sees it.
const TAKEN_UP: &str = "Taken up by a session";

/// A session's start on issue `number` of `file`, and the note it owes it
/// until it is told. `start` is the id its hold names until the agent names
/// the conversation, so no other start's hold is ever named or freed by it.
pub struct TakenUp {
    file: PathBuf,
    number: u64,
    start: String,
    told: bool,
}

impl TakenUp {
    pub fn new(file: PathBuf, number: u64, start: String) -> Self {
        Self {
            file,
            number,
            start,
            told: false,
        }
    }

    /// What takes the issue for this start.
    pub fn take(&self) -> Holder {
        Holder::Starting {
            start: self.start.clone(),
        }
    }

    /// The session is as `chat` says: the file and the changes to write in
    /// it, in this order, the first time its conversation is named, and
    /// never again: the start's hold made that conversation's, then the
    /// note, which lands only if that naming did.
    #[must_use = "the changes are to be written"]
    pub fn heard(&mut self, chat: &Chat) -> Option<(PathBuf, Change, Change)> {
        let session = chat.session_id.clone().filter(|_| !self.told)?;
        self.told = true;
        let named = Change::NameStart {
            number: self.number,
            start: self.start.clone(),
            conversation: session.clone(),
        };
        let note = Change::TakenUp {
            number: self.number,
            text: TAKEN_UP.to_string(),
            session,
        };
        Some((self.file.clone(), named, note))
    }

    /// The session closed, or never came up: the file and the change giving
    /// the issue back. Owed whether or not the conversation was named, since
    /// the naming may not have been written: written, the hold is that
    /// conversation's and outlives the session, and this changes nothing.
    #[must_use = "the change is to be written"]
    pub fn gone(&self) -> (PathBuf, Change) {
        (self.file.clone(), give_back_start(self.number, &self.start))
    }
}

/// What a start of task `task`, its run `run`, takes its issue as.
pub fn take_for(task: &str, run: &str) -> Holder {
    Holder::Task {
        task: task.to_string(),
        run: run.to_string(),
    }
}

/// What run `run` of task `task`, on issue `number`, owes it once it went to
/// work: a start that never gets there owes nothing, so it costs the issue
/// no result.
pub fn owed_by_beginning(number: u64, task: &str, run: &str) -> Change {
    Change::Began {
        number,
        by: take_for(task, run),
    }
}

/// The report run `run` of task `task`, which `finishes` its issue or not,
/// owes issue `number` for ending as `outcome`, in the conversation
/// `session` when a person took it over, having opened `pull`, if it did.
/// Only done lets the issue go; taken over, it passes to that conversation;
/// any other end leaves the work unfinished, holding it.
pub fn owed_by_end(
    number: u64,
    task: &str,
    run: &str,
    outcome: &Outcome,
    finishes: bool,
    session: Option<String>,
    pull: Option<&PrOpened>,
) -> Change {
    let ended = match outcome {
        Outcome::Done => RunEnd::Done { finishes },
        Outcome::Stopped(Stop::TakenOver) => RunEnd::TakenOver {
            conversation: session,
        },
        Outcome::Stopped(Stop::ByPerson | Stop::TimedOut | Stop::LinkLost | Stop::Closed)
        | Outcome::Exhausted { .. }
        | Outcome::Failed(_) => RunEnd::Kept,
    };
    Change::Report {
        number,
        task: task.to_string(),
        run: run.to_string(),
        ended,
        pull: pull.map(pull_ref),
    }
}

/// Issue `number`'s hold given back by task `task`, a start that failed
/// before it was kept: it lets go only a hold of that task, and the issue
/// stays accepted if it was, since nothing ran.
pub fn give_back(number: u64, task: &str) -> Change {
    Change::GiveBack {
        number,
        task: task.to_string(),
        ran: false,
    }
}

/// Issue `number`'s hold let go with task `task`, dismissed or no longer
/// kept: as [`give_back`], but its acceptance goes too, so putting a task
/// away never has a board start another.
pub fn let_go(number: u64, task: &str) -> Change {
    Change::GiveBack {
        number,
        task: task.to_string(),
        ran: true,
    }
}

/// A person asked for issue `number` to be worked again, whatever comes of
/// it: what was delivered stands, and its merge no longer closes the issue.
pub fn asked_again(number: u64) -> Change {
    Change::KeepOpen { number }
}

/// Issue `number`'s board entry entered Done, the project's connector being
/// the one named `forge`, if any: `entry` is the task its entry named, and
/// whether that is at work, whose hold is then not to be let go for it. The
/// pull request of an earlier run is not named: after a reopen it is the one
/// merged already.
pub fn entered_done(number: u64, forge: Option<String>, entry: Option<(&Task, bool)>) -> Change {
    let task = entry.filter(|(_, at_work)| !at_work).map(|(task, _)| task);
    let last = task.and_then(|task| Some((task, task.runs.last()?)));
    Change::BoardDone {
        number,
        forge,
        by: last.map(|(task, run)| take_for(&task.id, &run.id)),
        opened: match last {
            Some((task, run)) => match &run.pull_request {
                Some(pull) => Opened::Named(pull_ref(pull)),
                None if task.pull_request_unread() => Opened::Unread,
                None if task.opened_pull_request() => Opened::Earlier,
                None => Opened::None,
            },
            None => Opened::None,
        },
    }
}

/// The pull request a run opened, as an issue names it.
fn pull_ref(pull: &PrOpened) -> PullRef {
    PullRef {
        number: pull.number,
        url: pull.url.clone(),
    }
}

/// Issue `number`'s hold given back by the session start `start`: it lets go
/// only that start's hold.
fn give_back_start(number: u64, start: &str) -> Change {
    Change::GiveBackStart {
        number,
        start: start.to_string(),
    }
}

/// What a cut-off write left owed to `issues`, the tasks `kept` as read at
/// boot: the report of each holding task's last run that ended done or
/// taken over, and the hold given back of each task no longer kept, or
/// dismissed, and of each session's start cut off before its conversation
/// was named, which nothing will name now. Each of those changes the hold,
/// so once written it is owed no more; an end that keeps the issue is not
/// reported here, since it would be owed again at every boot. Nothing is
/// ever taken here: a hold is only a start's, so one a person let go stays
/// let go. A hold taken at or after `booted`, the second the boot began, is
/// a start's racing it, its task perhaps not kept yet or its session
/// starting: never given back here.
///
/// A free issue an older build left without the result of its last work is
/// owed that too, once ([`recalled`]).
pub fn owed_at_boot(issues: &Issues, kept: &[&Task], booted: u64) -> Vec<Change> {
    let mut owed = Vec::new();
    for issue in &issues.issues {
        let Some(hold) = issue.held() else {
            owed.extend(recalled(issue, kept));
            continue;
        };
        let (task, run) = match &hold.by {
            Holder::Task { task, run } => (task, run),
            Holder::Starting { start } => {
                if hold.since < booted {
                    owed.push(give_back_start(issue.number, start));
                }
                continue;
            }
            Holder::Session { .. } => continue,
        };
        let Some(held_by) = kept.iter().find(|t| t.id == *task && !t.dismissed) else {
            if hold.since < booted {
                owed.push(let_go(issue.number, task));
            }
            continue;
        };
        let Some(last) = held_by.runs.last().filter(|r| r.id == *run) else {
            continue;
        };
        let lets_go = match &last.outcome {
            Some(Outcome::Done | Outcome::Stopped(Stop::TakenOver)) => true,
            Some(
                Outcome::Stopped(Stop::ByPerson | Stop::TimedOut | Stop::LinkLost | Stop::Closed)
                | Outcome::Exhausted { .. }
                | Outcome::Failed(_),
            )
            | None => false,
        };
        if let Some(outcome) = last.outcome.as_ref().filter(|_| lets_go) {
            let session = last.session.clone();
            let pull = last.pull_request.as_ref();
            let finishes = held_by.closes_its_issue();
            owed.push(owed_by_end(
                issue.number,
                task,
                run,
                outcome,
                finishes,
                session,
                pull,
            ));
        }
    }
    owed
}

/// The result `issue` stands on with none kept, as an older build left one in
/// review: that of the task among `kept` whose last run ended done, when that
/// end, its pull request included, is the last thing the issue's history says.
/// Anything said since, or a task or run gone, leaves the issue as it is.
fn recalled(issue: &LocalIssue, kept: &[&Task]) -> Option<Change> {
    kept.iter().find_map(|task| {
        let run = (task.runs.last()).filter(|run| run.outcome == Some(Outcome::Done))?;
        let pull = run.pull_request.as_ref().map(pull_ref);
        let said = done_note((&task.id, &run.id), pull.as_ref());
        issue.recalls(&said).then(|| Change::Recall {
            number: issue.number,
            task: task.id.clone(),
            run: run.id.clone(),
            pull,
        })
    })
}

#[cfg(test)]
mod tests;
