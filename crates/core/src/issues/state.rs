//! Where an issue stands: one of four states while open, one of two once
//! closed.
//!
//! **Kept beside the open bit, never in place of it.** A forge says open and
//! closed only, and a build before states reads `open` and drops what it does
//! not know; with the bit left as it was, both read every issue rightly. Each
//! side is kept in a field of its own, read only while the bit says that side,
//! and absent when it holds its default, so an issue nobody marked is written
//! as it always was.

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

    /// Whether marking it lets the issue's hold go: *New* and *Ready* say no
    /// work holds it, and closing it ends the work.
    fn releases(self) -> bool {
        match self {
            State::Open(OpenAs::New | OpenAs::Ready) | State::Closed(_) => true,
            State::Open(OpenAs::InProgress | OpenAs::InReview) => false,
        }
    }

    /// Why marking it is refused on an issue held as `held`, if it is: one
    /// that lets the hold go, while the holding task is at work.
    pub fn refused(self, held: crate::task::work::Held) -> Option<&'static str> {
        let at_work = held == crate::task::work::Held::Task { at_work: true };
        (at_work && self.releases()).then_some(super::AT_WORK)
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
        if self.open {
            State::Open(self.open_as.unwrap_or_default())
        } else {
            State::Closed(self.closed_as.unwrap_or_default())
        }
    }

    /// Whether it stands at the open state `only`, or anywhere when none is
    /// named: what a list narrowed to one open state keeps.
    pub fn in_open_state(&self, only: Option<OpenAs>) -> bool {
        only.is_none_or(|open_as| self.state() == State::Open(open_as))
    }

    /// Put it at `state`: the bit, and the field of the side it lands on.
    /// The other side's field is left as it was; it is not read.
    fn put(&mut self, state: State) {
        match state {
            State::Open(how) => {
                self.open = true;
                self.open_as = (how != OpenAs::default()).then_some(how);
            }
            State::Closed(how) => {
                self.open = false;
                self.closed_as = (how != ClosedAs::default()).then_some(how);
            }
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
    /// a stamp. Marking *New* or *Ready*, or closing, says the work that
    /// held it no longer does, so what it reports later is stale: the hold
    /// goes too, refused while `at_work` says the holding task is at work.
    pub(crate) fn set_state(
        &mut self,
        number: u64,
        state: State,
        at_work: bool,
        now: u64,
    ) -> Result<bool, String> {
        let issue = self.find_mut(number)?;
        let note = issue.state().note_to(state);
        let from = match state.releases() {
            true => issue.hand_on(at_work)?,
            false => None,
        };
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

    /// Issue `number`'s board entry, worked by task `task` if by any,
    /// entered Done, the project's connector being the one named `forge`,
    /// if any; and whether that changed anything. Held by other work, it is
    /// left alone; held by that task, the hold goes. An open one is closed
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
        task: Option<&str>,
        now: u64,
    ) -> bool {
        let forge_closes = self.forge_closes(number, forge);
        let Some(issue) = self.find_mut(number).ok().filter(|issue| issue.open) else {
            return false;
        };
        let was = issue.held.clone();
        if !issue.let_go_of(task) {
            return false;
        }
        let to = match forge_closes {
            true => State::Open(OpenAs::InReview),
            false => State::Closed(ClosedAs::Done),
        };
        let text = match (issue.state().note_to(to), was) {
            (Some(text), _) => format!("{text} on entering Done"),
            (None, Some(was)) => format!("Handed on from {} on entering Done", was.by.words()),
            (None, None) => return false,
        };
        issue.mark(to, text, now);
        true
    }
}

/// Whether issue `number` of `issues` closes by itself, on the forge the
/// file is kept in step with, so no run of a task closes it.
pub fn closes_itself(issues: &Issues, number: u64) -> bool {
    issues.forge_closes(number, issues.synced_with())
}

#[cfg(test)]
mod tests;
