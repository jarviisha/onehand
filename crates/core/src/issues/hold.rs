//! Who works an issue: the one piece of work, a task's run or a session,
//! that an issue names as working it.
//!
//! **Decided on disk alone**, under the file's lock: two starts racing for one
//! issue each read the file the other may just have written, so only the
//! write's own read can say which came first. None of these changes is shown
//! before its write lands.
//!
//! **A report is guarded by the run it names.** A run's end is told late, and
//! a person may have closed the issue or handed it on meanwhile; a report
//! naming a run the issue no longer names is stale and changes nothing, so it
//! never overwrites the newer word.
//!
//! **Kept beside everything else, absent while free**, so a free issue is
//! written as it always was.

use super::drive::Applied;
use super::standing::{Standing, SESSION_AT_WORK};
use super::state::REOPENED;
use super::{Issues, LocalIssue, Note};
use crate::workflow::PrOpened;
use serde::{Deserialize, Serialize};

/// The work that holds an issue, and since when, in seconds since the epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub by: Holder,
    pub since: u64,
}

/// What holds an issue: a task's run, by the ids the tasks keep, a
/// person's session starting on it, by an id of that start's own until the
/// agent names its conversation, then that session, by its conversation. A
/// session naming none is a run taken over before its agent named one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Holder {
    Task { task: String, run: String },
    Starting { start: String },
    Session { conversation: Option<String> },
}

impl Holder {
    /// What a person calls it, after *from*.
    pub(super) fn words(&self) -> String {
        match self {
            Holder::Task { task, .. } => format!("task {task}"),
            Holder::Starting { .. } | Holder::Session { .. } => "a session".to_string(),
        }
    }

    /// Whether it and `other` are one task's, whatever their runs.
    pub(super) fn same_task(&self, other: &Holder) -> bool {
        match other {
            Holder::Task { task, .. } => self.task_is(task),
            Holder::Starting { .. } | Holder::Session { .. } => false,
        }
    }

    /// Whether it is task `id`'s.
    fn task_is(&self, id: &str) -> bool {
        match self {
            Holder::Task { task, .. } => task == id,
            Holder::Starting { .. } | Holder::Session { .. } => false,
        }
    }
}

/// How a run that holds an issue ended, as its report says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEnd {
    /// It ended done, of a task that `finishes` its issue or not.
    Done { finishes: bool },
    /// It failed, ran out of time, lost its agent or was stopped by a
    /// person: the work is not over, and keeps the issue.
    Kept,
    /// A person took it over, in the conversation so named, if named.
    TakenOver { conversation: Option<String> },
}

/// A pull request, by its number and address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRef {
    pub number: u64,
    pub url: String,
}

/// What the work that last ended done on an issue came to: a task's run and a
/// session alike. It says only which work and which pull request; how the run
/// went is the task's to say, what was said the session's, and whether it
/// merged the forge's. A result, never a state: only work ending writes it,
/// and it stands until other work has really begun, or the issue is closed or
/// opened again. A start on its way takes back only `close_on_merge`, so one
/// that comes to nothing loses no result, and no older merge closes an issue
/// somebody meant to work on again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finished {
    pub by: Holder,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<PullRef>,
    /// The merge of `pull` is to close the issue, unless a forge closes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub close_on_merge: bool,
}

/// The words refusing a release, or a mark that would release, while the
/// holding task is at work. A session's are its standing's.
pub(crate) const AT_WORK: &str = "It is at work: Stop it first";

/// The note a run's done end leaves, `pull` being the pull request it opened.
/// An older build wrote the same words, which is what a result is recalled by.
pub(super) fn done_note((task, run): (&str, &str), pull: Option<&PullRef>) -> String {
    format!("Task {task} (run {run}) ended done{}", said_pull(pull))
}

fn said_pull(pull: Option<&PullRef>) -> String {
    pull.map(|pull| format!(", pull request #{} {}", pull.number, pull.url))
        .unwrap_or_default()
}

impl LocalIssue {
    /// The work that holds it, if any.
    pub fn held(&self) -> Option<&Hold> {
        self.held.as_ref()
    }

    /// What the work that last ended done on it came to, until other work
    /// has begun. While other work than its own holds the issue, that work
    /// has not begun yet.
    pub fn finished(&self) -> Option<&Finished> {
        self.finished.as_ref()
    }

    /// The pull request it stands on: the one its result names, while nothing
    /// holds it.
    pub fn stands_on_pull(&self) -> Option<&PullRef> {
        (self.finished.as_ref())
            .filter(|_| self.held.is_none())
            .and_then(|finished| finished.pull.as_ref())
    }

    /// Its result kept, but no merge is to close it: somebody meant to work
    /// on it again, whatever came of that.
    pub(super) fn keep_open_on_merge(&mut self) {
        if let Some(finished) = &mut self.finished {
            finished.close_on_merge = false;
        }
    }

    /// The work its views speak of: what holds it, else what last ended done
    /// on it. Any other work on it is history.
    pub fn current(&self) -> Option<&Holder> {
        (self.held.as_ref().map(|hold| &hold.by))
            .or_else(|| self.finished.as_ref().map(|finished| &finished.by))
    }

    /// Let its hold go by a person's hand, `at_work` saying whether the
    /// holding task or session is: refused then, since the work would go on
    /// unheld. A task takes the acceptance with it, so stopping one and
    /// handing it on starts nothing; a session, which only stepped in,
    /// leaves it. What held it, in words, or `None` when it was free.
    pub(super) fn hand_on(&mut self, at_work: bool) -> Result<Option<String>, String> {
        let Some(hold) = &self.held else {
            return Ok(None);
        };
        let task = match hold.by {
            Holder::Task { .. } => true,
            Holder::Starting { .. } | Holder::Session { .. } => false,
        };
        if at_work {
            return Err(if task { AT_WORK } else { SESSION_AT_WORK }.to_string());
        }
        let words = hold.by.words();
        self.held = None;
        if task {
            self.unaccept();
        }
        Ok(Some(words))
    }

    /// Whether it stands where the end its history says in the words `said`
    /// left it, that end's result not kept: open, free, and nothing said since.
    pub(super) fn recalls(&self, said: &str) -> bool {
        self.open
            && self.held.is_none()
            && self.finished.is_none()
            && self.notes.last().is_some_and(|note| note.text == said)
    }

    /// Whether it was opened again since a run had `pull`, a retry carrying
    /// it on: what merges then is what was found wanting, so it closes
    /// nothing. One whose time is not known came before any reopen.
    pub(super) fn reopened_since(&self, pull: &PrOpened) -> bool {
        (self.notes.iter()).any(|note| note.text.starts_with(REOPENED) && note.at >= pull.at)
    }

    /// Let its hold go if `by` holds it, and say whether it is free now:
    /// held by other work, a later run of the same task included, it stays
    /// held.
    pub(super) fn let_go_of(&mut self, by: Option<&Holder>) -> bool {
        if self.held.as_ref().is_some_and(|hold| Some(&hold.by) != by) {
            return false;
        }
        self.held = None;
        true
    }
}

impl Issues {
    /// Refused once other work than `seen` holds issue `number`: a person's
    /// act waits its turn to be written, and speaks only for the holder they
    /// saw. One let go meanwhile refuses nothing.
    pub(super) fn still_held_by(&self, number: u64, seen: Option<&Holder>) -> Result<(), String> {
        match self.get(number).and_then(LocalIssue::held) {
            Some(hold) if Some(&hold.by) != seen => {
                Err(format!("#{number} was taken by other work meanwhile"))
            }
            Some(_) | None => Ok(()),
        }
    }

    /// Issue `number` admitted to run by `by` at `now`, then taken as
    /// [`Self::take`] takes it: see [`super::drive::Change::Admit`]. Held by
    /// `by`'s own task, it is that task's again; unheld, with `if_accepted`
    /// it must be accepted.
    pub(super) fn admit(
        &mut self,
        number: u64,
        by: Holder,
        if_accepted: bool,
        now: u64,
    ) -> Result<Applied, String> {
        let issue = self.find_mut(number)?;
        if issue.open && issue.held.is_none() && if_accepted && !issue.accepted() {
            return Err(format!("#{number} is not accepted to run"));
        }
        self.take(number, by, now)
    }

    /// Issue `number` taken by `by` at `now`: see [`super::drive::Change::Take`].
    pub(super) fn take(&mut self, number: u64, by: Holder, now: u64) -> Result<Applied, String> {
        let issue = self.find_mut(number)?;
        if !issue.open {
            return Err(format!("#{number} is closed"));
        }
        let held = issue.held.as_ref().map(|hold| &hold.by);
        let by = match (held, by) {
            (None, by) => by,
            (Some(Holder::Task { task: held, .. }), Holder::Task { task, run })
                if *held == task =>
            {
                Holder::Task { task, run }
            }
            (Some(Holder::Starting { start: held }), Holder::Starting { start })
                if *held == start =>
            {
                Holder::Starting { start }
            }
            // The same conversation: one not named is no other's.
            (Some(Holder::Session { conversation: held }), Holder::Session { conversation })
                if held.is_some() && *held == conversation =>
            {
                Holder::Session { conversation }
            }
            (Some(other), _) => {
                let other = match other {
                    Holder::Task { .. } => "another task",
                    Holder::Starting { .. } | Holder::Session { .. } => "a session",
                };
                return Err(format!("#{number} is being worked by {other}"));
            }
        };
        if held == Some(&by) {
            return Ok(Applied::Already(number));
        }
        // Only a start on its way: what was delivered stands until the work
        // begins, but its merge no longer closes the issue.
        issue.keep_open_on_merge();
        issue.held = Some(Hold {
            by: by.clone(),
            since: now,
        });
        let text = match &by {
            Holder::Task { task, run } => format!("Taken by task {task} (run {run})"),
            Holder::Starting { .. } | Holder::Session { .. } => "Taken by a session".to_string(),
        };
        issue.noted(text, now);
        Ok(Applied::Named(number))
    }

    /// How run `run` of task `task`, holding issue `number`, ended: see
    /// [`super::drive::Change::Report`]. One the issue no longer names,
    /// gone with it, is stale.
    pub(super) fn report(
        &mut self,
        number: u64,
        (task, run): (&str, &str),
        ended: RunEnd,
        pull: Option<PrOpened>,
        now: u64,
    ) -> Applied {
        let names = |hold: &Hold| {
            hold.by
                == Holder::Task {
                    task: task.to_string(),
                    run: run.to_string(),
                }
        };
        let forge_closes = self.forge_closes(number, self.synced_with());
        let Some(issue) =
            (self.find_mut(number).ok()).filter(|i| i.held.as_ref().is_some_and(names))
        else {
            return Applied::Stale(number);
        };
        let earlier = pull.as_ref().is_some_and(|pull| issue.reopened_since(pull));
        let pull = pull.as_ref().map(PrOpened::named);
        let said_pull = said_pull(pull.as_ref());
        let done = done_note((task, run), None);
        let text = match ended {
            // Closed meanwhile, on the forge: only the hold goes, so opened
            // again it owes nothing to this run.
            RunEnd::Done { .. } if !issue.open => {
                issue.held = None;
                done
            }
            RunEnd::Done { finishes } => {
                let by = Holder::Task {
                    task: task.to_string(),
                    run: run.to_string(),
                };
                issue.finish(by, pull, finishes && !earlier);
                // With a pull request, the work is over once it merges, not
                // before anyone read it; a forge closes its own.
                let closes = !forge_closes
                    && (issue.finished.as_ref())
                        .is_some_and(|f| f.close_on_merge && f.pull.is_none());
                if closes {
                    issue.close(format!("Closed: task {task} (run {run}) succeeded"), now);
                    return Applied::Named(number);
                }
                done
            }
            // Whatever ended it, a Stop included, only a person starts it
            // again: once let go, no board may take it for accepted.
            RunEnd::Kept => {
                issue.unaccept();
                format!("Task {task} (run {run}) ended unfinished")
            }
            RunEnd::TakenOver { conversation } => {
                issue.finished = None;
                issue.held = Some(Hold {
                    by: Holder::Session { conversation },
                    since: now,
                });
                format!("Task {task} (run {run}) taken over by a session")
            }
        };
        issue.noted(text + &said_pull, now);
        Applied::Named(number)
    }

    /// What run `run` of task `task` delivered on issue `number` taken up
    /// again: see [`super::drive::Change::Recall`]. Not said, the history
    /// saying it already.
    pub(super) fn recall(
        &mut self,
        number: u64,
        (task, run): (&str, &str),
        pull: Option<PullRef>,
    ) -> Applied {
        let said = done_note((task, run), pull.as_ref());
        let Some(issue) = (self.find_mut(number).ok()).filter(|i| i.recalls(&said)) else {
            return Applied::Stale(number);
        };
        issue.finished = Some(Finished {
            by: Holder::Task {
                task: task.to_string(),
                run: run.to_string(),
            },
            pull,
            close_on_merge: false,
        });
        Applied::Named(number)
    }

    /// Issue `number`'s hold let go by a person: see
    /// [`super::drive::Change::Release`].
    pub(super) fn release(
        &mut self,
        number: u64,
        at_work: bool,
        now: u64,
    ) -> Result<Applied, String> {
        let issue = self.find_mut(number)?;
        let Some(from) = issue.hand_on(at_work)? else {
            return Ok(Applied::Already(number));
        };
        issue.keep_open_on_merge();
        issue.noted(format!("Handed on from {from}"), now);
        Ok(Applied::Named(number))
    }

    /// Issue `number`'s hold given back by task `task`: see
    /// [`super::drive::Change::GiveBack`]. Said nowhere, since the task says
    /// it.
    pub(super) fn give_back(&mut self, number: u64, task: &str, ran: bool) -> Applied {
        let Ok(issue) = self.find_mut(number) else {
            return Applied::Stale(number);
        };
        match &issue.held {
            None => Applied::Already(number),
            Some(hold) if hold.by.task_is(task) => {
                issue.held = None;
                if ran {
                    issue.unaccept();
                }
                Applied::Named(number)
            }
            Some(_) => Applied::Stale(number),
        }
    }

    /// The work of `by`, holding issue `number`, has begun: see
    /// [`super::drive::Change::Began`]. A task's own earlier result stands
    /// while it goes on; any other work's is history, which the notes keep.
    pub(super) fn began(&mut self, number: u64, by: &Holder) -> Applied {
        let Some(issue) = (self.find_mut(number).ok())
            .filter(|issue| issue.held.as_ref().is_some_and(|hold| hold.by == *by))
        else {
            return Applied::Stale(number);
        };
        match issue
            .finished
            .take_if(|finished| !finished.by.same_task(by))
        {
            Some(_) => Applied::Named(number),
            None => Applied::Already(number),
        }
    }

    /// Issue `number`'s hold, if it is start `start`'s, made its
    /// `conversation`'s: see [`super::drive::Change::NameStart`]. The same
    /// work, held as long, and begun now that its agent is up.
    pub(super) fn name_start(&mut self, number: u64, start: &str, conversation: String) -> Applied {
        match self.held_by_start(number, start) {
            Some(Hold { by, .. }) => {
                *by = Holder::Session {
                    conversation: Some(conversation),
                };
                if let Ok(issue) = self.find_mut(number) {
                    issue.finished = None;
                }
                Applied::Named(number)
            }
            None => Applied::Stale(number),
        }
    }

    /// Issue `number`'s hold let go if it is start `start`'s: see
    /// [`super::drive::Change::GiveBackStart`]. Said nowhere, as a failed
    /// task start's give-back is.
    pub(super) fn give_back_start(&mut self, number: u64, start: &str) -> Applied {
        if self.held_by_start(number, start).is_none() {
            return Applied::Stale(number);
        }
        if let Ok(issue) = self.find_mut(number) {
            issue.held = None;
        }
        Applied::Named(number)
    }

    /// Issue `number`'s work finished by the session on `conversation`, which
    /// stands at `standing`, and the issue let go: see
    /// [`super::drive::Change::FinishBySession`]. Its note names the
    /// conversation, so the history still opens it.
    pub(super) fn finish_by_session(
        &mut self,
        number: u64,
        conversation: String,
        standing: Standing,
        now: u64,
    ) -> Result<Applied, String> {
        let holds = |hold: &Hold| hold.by.conversation() == Some(conversation.as_str());
        let Some(issue) = (self.find_mut(number).ok())
            .filter(|issue| issue.open && issue.held.as_ref().is_some_and(holds))
        else {
            return Ok(Applied::Stale(number));
        };
        if let Some(why) = standing.unfinished() {
            return Err(why.to_string());
        }
        let by = Holder::Session {
            conversation: Some(conversation.clone()),
        };
        issue.finish(by, None, false);
        issue.updated = now;
        issue.notes.push(Note {
            at: now,
            text: "Work finished by its session".to_string(),
            session: Some(conversation),
        });
        Ok(Applied::Named(number))
    }

    /// Issue `number`'s hold, where start `start` holds it.
    fn held_by_start(&mut self, number: u64, start: &str) -> Option<&mut Hold> {
        let held = self.find_mut(number).ok()?.held.as_mut();
        held.filter(|hold| match &hold.by {
            Holder::Starting { start: held } => held == start,
            Holder::Task { .. } | Holder::Session { .. } => false,
        })
    }
}

#[cfg(test)]
mod tests;
