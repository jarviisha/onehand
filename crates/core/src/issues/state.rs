//! Whether an issue is open or closed, and whether a person accepted it to
//! run: the two things kept about where it stands.
//!
//! **An issue is open or closed, and nothing else.** What is happening to it
//! is its work's to say: who holds it ([`super::Hold`]) and what was last
//! delivered on it ([`super::Finished`]), each kept as a fact of its own and
//! none worked out from another.
//!
//! **Acceptance is permission, not progress.** It is checked in the same write
//! as the text it accepts. Closing, reopening, work ending, a task going
//! without finishing and a changed text on the forge each take it back, so
//! nothing but a person's word ever has a board start an issue.
//!
//! It is written as `open_as: "ready"`, the word a build that kept more states
//! reads it by; that build's other words read as not accepted, and go when
//! the issue is next written.

use super::drive::Opened;
use super::{Finished, Holder, Issues, LocalIssue, Note, PullRef};
use serde::{Deserialize, Deserializer, Serializer};

/// How an accepted issue is written.
const READY: &str = "ready";

pub(super) fn write_accepted<S: Serializer>(_: &bool, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str(READY)
}

pub(super) fn read_accepted<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    Ok(Option::<String>::deserialize(from)?.as_deref() == Some(READY))
}

impl LocalIssue {
    /// Whether a person accepted it to run and no work holds it.
    pub fn accepted(&self) -> bool {
        self.held.is_none() && self.accepted_once_free()
    }

    /// Whether it is accepted to run as soon as nothing holds it.
    pub(super) fn accepted_once_free(&self) -> bool {
        self.open && self.accepted
    }

    /// Whether, let go by a person, it is left accepted to run: a session
    /// that stepped in leaves it so, a task takes the acceptance with it.
    pub fn accepted_once_let_go(&self) -> bool {
        let by_task = match self.held().map(|hold| &hold.by) {
            Some(Holder::Task { .. }) => true,
            Some(Holder::Starting { .. } | Holder::Session { .. }) | None => false,
        };
        self.accepted_once_free() && !by_task
    }

    /// Why a board would not start it, if it would not: the words a row says
    /// after *Not accepted:*. None for one accepted, or closed.
    pub fn not_accepted(&self) -> Option<&'static str> {
        if !self.open || self.accepted() {
            return None;
        }
        if self.held.is_some() {
            return Some(NOT_ACCEPTED_HELD);
        }
        // What last gave or took its acceptance: a change before a later
        // *Queue* is not why it is not accepted now. *Marked* is what an
        // older build wrote.
        let changed = (self.notes.iter().rev().map(|note| note.text.as_str()))
            .find(|text| {
                text.ends_with(UNACCEPTED)
                    || text.starts_with(ACCEPTED)
                    || text.starts_with("Marked Ready")
                    || text.starts_with("Marked New")
                    || text.starts_with("Reopened")
            })
            .is_some_and(|text| text.ends_with(UNACCEPTED));
        Some(match changed {
            true => NOT_ACCEPTED_CHANGED,
            false => "Queue to run",
        })
    }

    /// Why a person's *Queue* would be refused by the issue itself: closed,
    /// or held by other work.
    pub fn queue_refused(&self) -> Option<&'static str> {
        if !self.open {
            Some("It is closed")
        } else if self.held.is_some() {
            Some("It is being worked")
        } else {
            None
        }
    }

    /// Its acceptance to run taken back, if it has one.
    pub(super) fn unaccept(&mut self) {
        self.accepted = false;
    }

    /// Closed, or opened again: a new decision either way, so neither what
    /// was accepted nor what was delivered before it stands.
    fn turn(&mut self, open: bool) {
        self.open = open;
        self.accepted = false;
        self.finished = None;
    }

    /// Closed with a note saying `text`.
    pub(super) fn close(&mut self, text: String, now: u64) {
        self.turn(false);
        self.noted(text, now);
    }

    /// The open bit turned to `open` on the forge named `from`, which the
    /// history says. What holds it is kept: its work may still run.
    pub(super) fn landed(&mut self, open: bool, from: &str, now: u64) {
        self.turn(open);
        let did = if open { REOPENED } else { "Closed" };
        self.notes.push(Note {
            at: now,
            text: format!("{did} on {from}"),
            session: None,
        });
    }

    /// A change made at `now`: the stamp, and a note saying `text`.
    pub(super) fn noted(&mut self, text: String, now: u64) {
        self.updated = now;
        self.notes.push(Note {
            at: now,
            text,
            session: None,
        });
    }
}

/// How a note saying the issue was opened again starts.
pub(super) const REOPENED: &str = "Reopened";

impl Issues {
    /// Issue `number` closed by a person, or with `open` opened again, and
    /// whether that changed anything. Its hold goes too, so what the work
    /// that held it reports later is stale: refused while `at_work` says its
    /// holder is at work.
    pub(super) fn set_open(
        &mut self,
        number: u64,
        open: bool,
        at_work: bool,
        now: u64,
    ) -> Result<bool, String> {
        let issue = self.find_mut(number)?;
        if issue.open == open {
            return Ok(false);
        }
        let from = issue.hand_on(at_work)?;
        let did = if open { REOPENED } else { "Closed by you" };
        let text = match from {
            None => did.to_string(),
            Some(from) => format!("{did}, handed on from {from}"),
        };
        issue.turn(open);
        issue.noted(text, now);
        Ok(true)
    }

    /// Whether issue `number` is one the forge named `forge` closes: the
    /// file is kept in step with it and the issue linked to it. One never
    /// published has no close to wait for.
    pub(crate) fn forge_closes(&self, number: u64, forge: Option<&str>) -> bool {
        forge.is_some_and(|forge| {
            self.in_step_with(forge)
                && (self.get(number)).is_some_and(|issue| issue.link_on(forge).is_some())
        })
    }

    /// Issue `number`'s board entry, last worked by the run `by` if by any,
    /// whose task `opened` a pull request or not, entered Done, the project's
    /// connector being the one named `forge`, if any; and whether that changed
    /// anything.
    ///
    /// Held by other work, a later run included, it is left alone; held by
    /// that run, the hold goes and what it delivered is kept. Entering Done
    /// asks for the close: with a pull request to wait for, its merge is to
    /// make it; with none the issue closes here. One the forge closes stays
    /// open for it. One closed already, or gone, is left alone.
    pub(super) fn board_done(
        &mut self,
        number: u64,
        forge: Option<&str>,
        by: Option<Holder>,
        opened: Opened,
        now: u64,
    ) -> bool {
        let forge_closes = self.forge_closes(number, forge);
        let Some(issue) = self.find_mut(number).ok().filter(|issue| issue.open) else {
            return false;
        };
        let held = issue.held.is_some();
        if !issue.let_go_of(by.as_ref()) {
            return false;
        }
        // Opened again since each time the task had it, the pull request the
        // result names, kept from an earlier run too, is waited for no more.
        let had = match &opened {
            Opened::Named(pull) => std::slice::from_ref(pull),
            Opened::Earlier(pulls) => pulls,
            Opened::None | Opened::Unread => &[],
        };
        let (since, before): (Vec<_>, Vec<_>) = (had.iter())
            .map(|pull| (pull.named(), issue.reopened_since(pull)))
            .partition(|(_, reopened)| !reopened);
        let outlived = |finished: &Finished| {
            let names = |(pull, _): &(PullRef, bool)| finished.pull.as_ref() == Some(pull);
            before.iter().any(names) && !since.iter().any(names)
        };
        let mut changed = held || issue.accepted;
        issue.unaccept();
        // Held by work that never began, the result before it stands.
        let owed = held
            && match (&issue.finished, &by) {
                (Some(finished), Some(by)) => finished.by.same_task(by),
                (None, _) => true,
                (Some(_), None) => false,
            };
        // Free with no result, its entry's run is one other work came after,
        // or an older build's: its pull request is no result to stand on, nor
        // is the issue closed over it.
        if issue.finished.is_none() && !held && opened != Opened::None {
            if changed {
                issue.noted("Entered Done on the board".into(), now);
            }
            return changed;
        }
        // One not read back is waited for only by its own task's result.
        let unread = opened == Opened::Unread;
        let waits = |f: &Finished| {
            f.pull.is_some() || (unread && by.as_ref().is_some_and(|by| f.by.same_task(by)))
        };
        // With no result to say that an earlier run's is settled, the issue is
        // neither closed over it nor made to wait for it.
        let in_doubt = matches!(opened, Opened::Earlier(_)) && issue.finished.is_none();
        if let Some(by) = by.clone().filter(|_| owed) {
            let pull = match opened {
                Opened::Named(pull) => Some(pull.named()),
                Opened::None | Opened::Unread | Opened::Earlier(_) => None,
            };
            issue.finish(by, pull, false);
        }
        if !forge_closes {
            match issue.finished.as_mut().filter(|f| waits(f)) {
                None if in_doubt => {}
                None => {
                    issue.close("Closed by the board, on entering Done".into(), now);
                    return true;
                }
                Some(finished) if outlived(finished) => {}
                Some(finished) => {
                    changed |= !finished.close_on_merge;
                    finished.close_on_merge = true;
                }
            }
        }
        if changed {
            issue.noted("Entered Done on the board".into(), now);
        }
        changed
    }

    /// Issue `number` is to be worked again, or taken back out of Done: see
    /// [`super::drive::Change::KeepOpen`].
    pub(super) fn keep_open(&mut self, number: u64) -> bool {
        let Ok(issue) = self.find_mut(number) else {
            return false;
        };
        let asked = issue.finished().is_some_and(|f| f.close_on_merge);
        issue.keep_open_on_merge();
        asked
    }

    /// Issue `number` accepted to run as a person saw it, `seen` its title
    /// and body if they are known. What was delivered stands until work
    /// begins, but its merge no longer closes the issue. Refused while it is closed, held by a
    /// session, or says something other than `seen` now.
    pub(crate) fn accept(
        &mut self,
        number: u64,
        seen: Option<(String, String)>,
        now: u64,
    ) -> Result<super::drive::Applied, String> {
        let issue = self.find_mut(number)?;
        if !issue.open {
            return Err(format!("#{number} is closed"));
        }
        // A task's hold took it to run, a board's own start among them, so
        // an accept landing after that start has nothing to do; a session's
        // is other work.
        match issue.held.as_ref().map(|hold| &hold.by) {
            Some(Holder::Task { .. }) => return Ok(super::drive::Applied::Already(number)),
            Some(Holder::Starting { .. } | Holder::Session { .. }) => {
                return Err(NOT_ACCEPTED_HELD.to_string())
            }
            None => {}
        }
        let text = |title: String, body: String| {
            let said = super::Snapshot {
                title,
                body,
                ..super::Snapshot::default()
            }
            .normalized();
            (said.title, said.body)
        };
        let stands = text(issue.title.clone(), issue.body.clone());
        if seen.is_some_and(|(title, body)| stands != text(title, body)) {
            return Err(NOT_ACCEPTED_CHANGED.to_string());
        }
        if issue.accepted {
            return Ok(super::drive::Applied::Already(number));
        }
        issue.accepted = true;
        issue.keep_open_on_merge();
        issue.noted(ACCEPTED.into(), now);
        Ok(super::drive::Applied::Named(number))
    }
}

impl LocalIssue {
    /// `by` let it go, its work done, having opened `pull` if it did, whose
    /// merge is to close the issue if it `asks`. With none, the pull request
    /// the same task recorded before stands; no other work's does.
    pub(super) fn finish(&mut self, by: Holder, pull: Option<PullRef>, asks: bool) {
        self.held = None;
        self.accepted = false;
        let kept = (self.finished.take()).filter(|kept| kept.by.same_task(&by));
        self.finished = Some(Finished {
            by,
            close_on_merge: asks,
            pull: pull.or_else(|| kept?.pull),
        });
    }
}

/// The note an acceptance leaves.
const ACCEPTED: &str = "Accepted to run";

/// How the note that takes an issue's acceptance back ends.
pub(super) const UNACCEPTED: &str = "after it was accepted";

/// Why an issue other work holds is not accepted.
const NOT_ACCEPTED_HELD: &str = "being worked";

/// Why an issue that says something other than what was queued is not
/// accepted.
const NOT_ACCEPTED_CHANGED: &str = "changed since you queued it";

/// Whether issue `number` of `issues` closes by itself, on the forge the
/// file is kept in step with, so no run of a task closes it.
pub fn closes_itself(issues: &Issues, number: u64) -> bool {
    issues.forge_closes(number, issues.synced_with())
}

#[cfg(test)]
mod tests;
