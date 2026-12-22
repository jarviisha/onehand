//! Where the session holding an issue stands, as the issue says it.
//!
//! **The holder's, never the history's**: a conversation that worked the
//! issue before and is still open says nothing about who works it now.

use super::{Holder, Issues, LocalIssue};
use crate::chat::attention::SessionSignal;
use crate::chat::Link;
use std::collections::BTreeMap;

/// Why what a session at work holds is not let go or called finished.
pub(crate) const SESSION_AT_WORK: &str = "Its session is still working";

/// Where the session holding an issue stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Its conversation is not named yet, or its agent is on its way: up for
    /// the first time, or back once its host is.
    Starting,
    /// Its agent was lost, or its last turn failed with nothing left running.
    Failed,
    /// It waits for a person's answer.
    Waiting,
    /// A turn or background work runs.
    Working,
    /// It is up with nothing running, or listed and not started yet.
    Stopped,
    /// No window has its conversation open.
    Closed,
}

/// What a session has on its hands, whatever its last turn came to.
#[derive(Debug, Clone, Copy, Default)]
pub struct Doing {
    /// It waits for a person's answer.
    pub asks: bool,
    /// A turn or background work runs.
    pub runs: bool,
}

impl Standing {
    /// Where a session in a window stands, by its link, what it signals and
    /// what it is doing: never [`Self::Closed`]. A turn that failed says so
    /// once nothing it started goes on: until then the session is at work,
    /// and cannot be called finished.
    pub fn of_live(link: Link, signal: Option<SessionSignal>, doing: Doing) -> Self {
        match (link, signal) {
            (Link::Connecting, _) => Self::Starting,
            // Out of reach of its host, it comes back by itself, and what it
            // last said is not news.
            (_, Some(SessionSignal::HostWait | SessionSignal::HostLost)) => Self::Starting,
            (Link::Connected, Some(SessionSignal::Failed)) if doing.asks => Self::Waiting,
            (Link::Connected, Some(SessionSignal::Failed)) if doing.runs => Self::Working,
            (Link::Lost, _) | (_, Some(SessionSignal::Lost | SessionSignal::Failed)) => {
                Self::Failed
            }
            (Link::Connected, Some(SessionSignal::AwaitingUser)) => Self::Waiting,
            (Link::Connected, Some(SessionSignal::Busy)) => Self::Working,
            (Link::Connected, Some(SessionSignal::UnseenTurn) | None) => Self::Stopped,
        }
    }

    /// The sentence an issue it holds says.
    pub fn said(self) -> &'static str {
        match self {
            Self::Starting => "A session is starting on it",
            Self::Failed => "Its session failed",
            Self::Waiting => "Its session needs you",
            Self::Working => "A session is working on it",
            Self::Stopped => "Its session has stopped",
            Self::Closed => "Its session is closed",
        }
    }

    /// Which of two sessions on one conversation speaks for it, highest
    /// first: the one with the most still going on.
    fn rank(self) -> u8 {
        match self {
            Self::Working => 5,
            Self::Waiting => 4,
            Self::Starting => 3,
            Self::Stopped => 2,
            Self::Failed => 1,
            Self::Closed => 0,
        }
    }

    /// Whether nothing moves until a person looks.
    pub fn needs_person(self) -> bool {
        match self {
            Self::Failed | Self::Waiting => true,
            Self::Starting | Self::Working | Self::Stopped | Self::Closed => false,
        }
    }

    /// Why its work cannot be called finished, nor its issue let go, now, if
    /// it cannot.
    pub fn unfinished(self) -> Option<&'static str> {
        match self {
            Self::Starting | Self::Waiting | Self::Working => Some(SESSION_AT_WORK),
            Self::Failed | Self::Stopped | Self::Closed => None,
        }
    }
}

/// The conversations open in the windows, each with where its session stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Live(BTreeMap<String, Standing>);

impl Live {
    /// `conversation` is open in a session that stands at `standing`. Open in
    /// two, the busier speaks for it, so neither's work is called finished
    /// under the other.
    pub fn add(&mut self, conversation: String, standing: Standing) {
        let kept = self.0.entry(conversation).or_insert(standing);
        if standing.rank() > kept.rank() {
            *kept = standing;
        }
    }

    /// `conversation` is what a session listed and not started yet goes on
    /// with: open, with nothing running.
    pub fn add_not_started(&mut self, conversation: String) {
        self.add(conversation, Standing::Stopped);
    }

    /// Those of `other`, another window's, too.
    pub fn merge(&mut self, other: &Live) {
        for (conversation, standing) in &other.0 {
            self.add(conversation.clone(), *standing);
        }
    }

    /// Where the session on `conversation` stands.
    pub fn of(&self, conversation: &str) -> Standing {
        self.0
            .get(conversation)
            .copied()
            .unwrap_or(Standing::Closed)
    }
}

impl Holder {
    /// Where the session holding the issue stands: none for a task's hold,
    /// and for a session that names no conversation to look for.
    pub fn standing(&self, live: &Live) -> Option<Standing> {
        match self {
            Holder::Task { .. } | Holder::Session { conversation: None } => None,
            Holder::Starting { .. } => Some(Standing::Starting),
            Holder::Session {
                conversation: Some(conversation),
            } => Some(live.of(conversation)),
        }
    }

    /// The conversation of the session holding the issue, once named.
    pub fn conversation(&self) -> Option<&str> {
        match self {
            Holder::Session { conversation } => conversation.as_deref(),
            Holder::Task { .. } | Holder::Starting { .. } => None,
        }
    }
}

impl Issues {
    /// The issue the session on `conversation` holds, if it holds one.
    pub fn held_by_conversation(&self, conversation: &str) -> Option<&LocalIssue> {
        self.issues.iter().find(|issue| {
            (issue.held()).is_some_and(|hold| hold.by.conversation() == Some(conversation))
        })
    }
}

#[cfg(test)]
mod tests;
