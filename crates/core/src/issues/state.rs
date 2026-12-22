//! Where an issue stands: one of four states while open, one of two once
//! closed.
//!
//! **Kept beside the open bit, never in place of it.** A forge says open and
//! closed only, and a build before states reads `open` and drops what it does
//! not know; with the bit left as it was, both read every issue rightly. Each
//! side is kept in a field of its own, read only while the bit says that side,
//! and absent when it holds its default, so an issue nobody marked is written
//! as it always was.
//!
//! ***In progress* is the hold's, never kept.** An open issue some work holds
//! reads *In progress*, and what is kept beside the bit is where it stood
//! before: let go with its work unfinished, it stands there again, so none
//! reads *In progress* with nobody on it, and a start that came to nothing
//! never passes for an acceptance. *In review* is left by work that ended. A
//! person marks neither.

use super::{Issues, LocalIssue, Note};
use serde::{Deserialize, Serialize};

/// Where an open issue stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenAs {
    #[default]
    New,
    Ready,
    InProgress,
    InReview,
}

impl OpenAs {
    /// Every open state, in the order a person meets them.
    pub const ALL: [OpenAs; 4] = [
        OpenAs::New,
        OpenAs::Ready,
        OpenAs::InProgress,
        OpenAs::InReview,
    ];
}

/// How a closed issue ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClosedAs {
    #[default]
    Done,
    Dropped,
}

/// Where an issue stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open(OpenAs),
    Closed(ClosedAs),
}

impl State {
    /// Every state, in the order a person meets them.
    pub const ALL: [State; 6] = [
        State::Open(OpenAs::New),
        State::Open(OpenAs::Ready),
        State::Open(OpenAs::InProgress),
        State::Open(OpenAs::InReview),
        State::Closed(ClosedAs::Done),
        State::Closed(ClosedAs::Dropped),
    ];

    /// What a person calls it.
    pub fn words(self) -> &'static str {
        match self {
            State::Open(OpenAs::New) => "New",
            State::Open(OpenAs::Ready) => "Ready",
            State::Open(OpenAs::InProgress) => "In progress",
            State::Open(OpenAs::InReview) => "In review",
            State::Closed(ClosedAs::Done) => "Done",
            State::Closed(ClosedAs::Dropped) => "Dropped",
        }
    }

    /// Whether a person may mark it. Each lets the issue's hold go: *New* and
    /// *Ready* say no work holds it, and closing it ends the work. The other
    /// two are the work's to bring.
    pub fn by_hand(self) -> bool {
        match self {
            State::Open(OpenAs::New | OpenAs::Ready) | State::Closed(_) => true,
            State::Open(OpenAs::InProgress | OpenAs::InReview) => false,
        }
    }

    /// Why marking it is refused on an issue held as `held`, if it is: the
    /// mark lets the hold go, and its holder is at work.
    pub fn refused(self, held: crate::task::work::Held) -> Option<&'static str> {
        held.at_work().filter(|_| self.by_hand())
    }

    /// Whether it is one of the open states.
    pub fn open(self) -> bool {
        match self {
            State::Open(_) => true,
            State::Closed(_) => false,
        }
    }

    /// The note a move from `self` to `to` leaves, or `None` when it is no
    /// move at all.
    fn note_to(self, to: State) -> Option<String> {
        if self == to {
            return None;
        }
        let text = match (self, to) {
            (State::Closed(_), State::Open(OpenAs::New)) => "Reopened".to_string(),
            (State::Closed(_), State::Open(_)) => format!("Reopened as {}", to.words()),
            (State::Open(_), State::Closed(ClosedAs::Done)) => "Closed".to_string(),
            (State::Open(_) | State::Closed(_), State::Closed(ClosedAs::Dropped)) => {
                "Closed as dropped".to_string()
            }
            (State::Closed(_), State::Closed(ClosedAs::Done)) => "Closed as done".to_string(),
            (State::Open(_), State::Open(_)) => format!("Marked {}", to.words()),
        };
        Some(text)
    }
}

impl LocalIssue {
    /// Where it stands.
    pub fn state(&self) -> State {
        if !self.open {
            State::Closed(self.closed_as.unwrap_or_default())
        } else if self.held.is_some() {
            State::Open(OpenAs::InProgress)
        } else {
            State::Open(self.once_free())
        }
    }

    /// Where it stands, open, with nothing holding it. A file kept from when
    /// *In progress* was written says it of an issue nobody is known to have
    /// accepted: *New*.
    fn once_free(&self) -> OpenAs {
        match self.open_as.unwrap_or_default() {
            OpenAs::InProgress => OpenAs::New,
            kept @ (OpenAs::New | OpenAs::Ready | OpenAs::InReview) => kept,
        }
    }

    /// Whether a person accepted it to run and no work holds it.
    pub fn accepted(&self) -> bool {
        self.held.is_none() && self.accepted_once_free()
    }

    /// Whether it is accepted to run as soon as nothing holds it.
    pub fn accepted_once_free(&self) -> bool {
        self.open && self.once_free() == OpenAs::Ready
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
        // *Queue* is not why it stands at *New* now.
        let changed = (self.notes.iter().rev().map(|note| note.text.as_str()))
            .find(|text| {
                text.ends_with(UNACCEPTED)
                    || text.starts_with(ACCEPTED)
                    || text.starts_with("Marked Ready")
                    || text.starts_with("Marked New")
                    || text.starts_with("Reopened")
            })
            .is_some_and(|text| text.ends_with(UNACCEPTED));
        match self.state() {
            State::Open(OpenAs::New) if changed => Some(NOT_ACCEPTED_CHANGED),
            State::Open(OpenAs::New) => Some("Queue to run"),
            State::Open(OpenAs::InReview) => Some("in review"),
            State::Open(OpenAs::Ready | OpenAs::InProgress) | State::Closed(_) => None,
        }
    }

    /// Why a person's *Queue* would be refused by the issue itself: closed,
    /// held by other work, or in review.
    pub fn queue_refused(&self) -> Option<&'static str> {
        if !self.open {
            Some("It is closed")
        } else if self.held.is_some() {
            Some("It is being worked")
        } else if self.state() == State::Open(OpenAs::InReview) {
            Some("It is in review")
        } else {
            None
        }
    }

    /// Whether it stands at the open state `only`, or anywhere when none is
    /// named: what a list narrowed to one open state keeps.
    pub fn in_open_state(&self, only: Option<OpenAs>) -> bool {
        only.is_none_or(|open_as| self.state() == State::Open(open_as))
    }

    /// Put it at `state`: the bit, and the field of the side it lands on.
    /// The other side's field is left as it was; it is not read. *In
    /// progress* keeps where it stood, for when its hold goes.
    pub(super) fn put(&mut self, state: State) {
        match state {
            State::Open(how) => {
                self.open = true;
                if how == OpenAs::InProgress {
                    return;
                }
                self.open_as = (how != OpenAs::default()).then_some(how);
            }
            State::Closed(how) => {
                self.open = false;
                self.closed_as = (how != ClosedAs::default()).then_some(how);
            }
        }
    }

    /// Its acceptance to run taken back, if it has one.
    pub(super) fn unaccept(&mut self) {
        if self.accepted_once_free() {
            self.open_as = None;
        }
    }

    /// The open bit turned to `open` on the forge named `from`: the side it
    /// lands on takes its default, since a forge says open or closed and
    /// nothing more, and the history says where it happened.
    pub(super) fn landed(&mut self, open: bool, from: &str, now: u64) {
        let (state, did) = if open {
            (State::Open(OpenAs::default()), "Reopened")
        } else {
            (State::Closed(ClosedAs::default()), "Closed")
        };
        self.put(state);
        self.notes.push(Note {
            at: now,
            text: format!("{did} on {from}"),
            session: None,
        });
    }

    /// Move it to `to` as a mark made at `now`: the state, the stamp, and a
    /// note saying `text`.
    pub(super) fn mark(&mut self, to: State, text: String, now: u64) {
        self.put(to);
        self.updated = now;
        self.notes.push(Note {
            at: now,
            text,
            session: None,
        });
    }
}

impl Issues {
    /// Mark issue `number` as standing at `state`, and say whether that
    /// changed anything: marking the state it has writes neither a note nor
    /// a stamp. A mark says the work that held it no longer does, so what it
    /// reports later is stale: the hold goes too, refused while `at_work`
    /// says its holder is at work. *In progress* and *In review* are
    /// refused: only work brings them.
    pub(crate) fn set_state(
        &mut self,
        number: u64,
        state: State,
        at_work: bool,
        now: u64,
    ) -> Result<bool, String> {
        let issue = self.find_mut(number)?;
        let note = issue.state().note_to(state);
        if !state.by_hand() {
            return match note {
                None => Ok(false),
                Some(_) => Err(format!("Only work on it moves it to {}", state.words())),
            };
        }
        let from = issue.hand_on(at_work)?;
        let text = match (note, from) {
            (None, None) => return Ok(false),
            (Some(note), None) => note,
            (None, Some(from)) => format!("Handed on from {from}"),
            (Some(note), Some(from)) => format!("{note}, handed on from {from}"),
        };
        issue.mark(state, text, now);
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
    /// entered Done, the project's connector being the one named `forge`,
    /// if any; and whether that changed anything. Held by other work, a
    /// later run included, it is left alone; held by that run, the hold goes. An open one is closed
    /// as *Done*, unless the file is kept in step with that forge and the
    /// issue is linked to it: then it is left open at *In review*, for the
    /// forge's own close, which merging its work makes, to bring *Done*. One
    /// never published has no close to wait for.
    /// Later than any mark a person made on its way there, it stands over
    /// it; one closed already, or gone, is left alone.
    pub(crate) fn board_done(
        &mut self,
        number: u64,
        forge: Option<&str>,
        by: Option<&super::Holder>,
        now: u64,
    ) -> bool {
        let forge_closes = self.forge_closes(number, forge);
        let Some(issue) = self.find_mut(number).ok().filter(|issue| issue.open) else {
            return false;
        };
        let stood = issue.state();
        if !issue.let_go_of(by) {
            return false;
        }
        let to = match forge_closes {
            true => State::Open(OpenAs::InReview),
            false => State::Closed(ClosedAs::Done),
        };
        let Some(text) = stood.note_to(to) else {
            return false;
        };
        issue.mark(to, format!("{text} on entering Done"), now);
        true
    }
}

impl Issues {
    /// Issue `number` accepted to run as a person saw it, `seen` its title
    /// and body if they are known: *New* goes to *Ready*. Refused while it is
    /// closed, held, in review, or says something other than `seen` now; one
    /// at *Ready* already is.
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
            Some(super::Holder::Task { .. }) => return Ok(super::drive::Applied::Already(number)),
            Some(super::Holder::Starting { .. } | super::Holder::Session { .. }) => {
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
        match issue.state() {
            State::Open(OpenAs::New) => {
                issue.mark(State::Open(OpenAs::Ready), ACCEPTED.into(), now);
                Ok(super::drive::Applied::Named(number))
            }
            State::Open(OpenAs::Ready | OpenAs::InProgress) => {
                Ok(super::drive::Applied::Already(number))
            }
            State::Open(OpenAs::InReview) => Err(format!("#{number} is in review")),
            State::Closed(_) => Err(format!("#{number} is closed")),
        }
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
