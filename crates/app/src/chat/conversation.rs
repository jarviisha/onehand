//! Everything the pane knows about one session, in one place.
//!
//! **This exists to make an illegal state unrepresentable.** The same facts
//! used to live in six parallel maps keyed by the session's uid — the live
//! entity, the resume picker's choices, the root and spec to connect with, the
//! unseen badge, the scroll position, the event subscription. Nothing tied them
//! together, so "is this session connected?" was three `contains_key` calls in
//! a row, opening one meant remembering to write two maps, and closing one
//! meant remembering to clear six. A uid could sit in the picker map *and* the
//! connected map at once; only the order of the reads decided what the user
//! saw.
//!
//! Here the same question is one `match`, and a session that moves on cannot
//! leave half of itself behind because there is no half to leave.
//!
//! Not named `Session` — the workspace tree already has one of those, and it is
//! the *description* of a session (uid, root, agent) rather than its running
//! state. Not named `Chat` either: that is the model in core, and this owns one
//! at most.

use super::composer::Draft;
use super::session::ChatSession;
use super::viewport::Viewport;
use gpui::{Entity, Subscription};
use onehand_core::chat::ConvMeta;
use onehand_core::config::AgentSpec;
use onehand_core::workspace::HostName;
use std::path::PathBuf;

/// A host and the folder there a project's sessions run in: the project's
/// own for a host project, and its mirror for an offloaded one, whose
/// project is still known here by its folder here.
pub(crate) type HostAt = (HostName, PathBuf);

pub struct Conversation {
    /// The project root this session's agent runs in, and the agent it runs.
    ///
    /// Held for the session's whole life rather than only until it connects: a
    /// restart respawns from exactly these, so throwing them away at connect
    /// would make the first restart the last one.
    pub root: PathBuf,
    pub spec: AgentSpec,
    /// Folders beyond `root` its agent may write, held for the same reason:
    /// a restart that dropped them would leave a worker unable to commit.
    pub dirs: Vec<PathBuf>,
    /// The host its agent runs on and the folder there. Which host session it
    /// watches is the workspace's, handed to a restart.
    pub host: Option<HostAt>,
    pub phase: SessionPhase,
    /// How this session's transcript is laid out and where it is scrolled, so
    /// coming back to it finds the conversation where it was left rather than
    /// snapped to the tail.
    pub viewport: Viewport,
    /// What was typed here and not sent.
    ///
    /// One composer serves the whole pane, so what it holds belongs to whatever
    /// was on screen at the time and has to come back here when the user moves
    /// away. Only a non-empty draft is kept, so a session never touched costs
    /// nothing.
    pub draft: Option<Draft>,
    /// Whether this conversation has ever had a live adapter in this pane.
    ///
    /// **What separates a first connect from a reconnect**, which want opposite
    /// things from the pane. Coming up for the first time there is nothing to
    /// look at yet and a transcript that is not live is a transcript that lies,
    /// so the pane waits out loud. Coming *back* up -- a restart, an adapter
    /// respawned after it died -- the conversation is right there on screen and
    /// hiding it for the seconds a spawn takes reads as data loss.
    ///
    /// One flag rather than a kind of connect passed in at each call site: the
    /// question is about the conversation's own history, and a caller that
    /// forgot to say which kind it was would blank a transcript the user was
    /// reading.
    pub was_live: bool,
}

/// Where a session is between "the user asked for it" and "it is talking".
///
/// The three are exclusive **by construction**, which is the point: the middle
/// one used to be a separate map, and a session could be in it and connected at
/// the same time.
pub enum SessionPhase {
    /// Nothing is connected. Either the scan for past conversations is still
    /// running, or a restart has just dropped the old adapter and the new one
    /// is a line away.
    ///
    /// Deliberately not "connecting": no adapter exists in this state, which is
    /// exactly why a resume can still be chosen from it. Spawning first would
    /// start a fresh conversation and archive it before the user got to say
    /// which one they meant.
    Opening,
    /// The person asked to go back to a past conversation, and chooses one.
    /// The session that was live is held, out of sight, until a choice is
    /// made: a turn it runs is not thrown away by opening a list, and the
    /// choice's connect drops it before spawning the replacement.
    ChoosingHistory {
        past: Vec<ConvMeta>,
        _held: Option<Held>,
    },
    /// Connected, and the transcript is live.
    ///
    /// The subscription is held rather than detached for the same reason the
    /// session's own pump is: dropping this phase drops the subscription *and*
    /// the session, which drops the pump, which kills the adapter. Nothing has
    /// to remember to shut an agent down.
    Live {
        session: Entity<ChatSession>,
        _watch: Subscription,
    },
}

/// A live session held while its conversation's past ones are chosen from.
pub struct Held {
    pub session: Entity<ChatSession>,
    pub _watch: Subscription,
}

impl Conversation {
    /// A session the user has just asked for, with nothing connected yet.
    pub fn opening(root: PathBuf, spec: AgentSpec) -> Self {
        Self {
            root,
            spec,
            dirs: Vec::new(),
            host: None,
            phase: SessionPhase::Opening,
            viewport: Viewport::default(),
            draft: None,
            was_live: false,
        }
    }

    /// The live session, if there is one.
    pub fn session(&self) -> Option<&Entity<ChatSession>> {
        match &self.phase {
            SessionPhase::Live { session, .. } => Some(session),
            SessionPhase::Opening | SessionPhase::ChoosingHistory { .. } => None,
        }
    }

    /// The session held live while a past conversation is chosen, if one is.
    pub fn held(&self) -> Option<&Entity<ChatSession>> {
        match &self.phase {
            SessionPhase::ChoosingHistory {
                _held: Some(held), ..
            } => Some(&held.session),
            SessionPhase::ChoosingHistory { _held: None, .. }
            | SessionPhase::Opening
            | SessionPhase::Live { .. } => None,
        }
    }

    /// The session whose agent is up, on screen or held out of sight.
    pub fn up(&self) -> Option<&Entity<ChatSession>> {
        self.session().or_else(|| self.held())
    }

    /// The past conversations to choose from, while that is what is showing.
    pub fn choices(&self) -> Option<&[ConvMeta]> {
        match &self.phase {
            SessionPhase::ChoosingHistory { past, .. } => Some(past),
            SessionPhase::Opening | SessionPhase::Live { .. } => None,
        }
    }

    /// Whether nothing has connected yet, so a scan's result is still wanted.
    ///
    /// Asked before adopting a finished scan: the session may have been closed
    /// and reopened, or connected by hand, while the directory was being read.
    pub fn is_opening(&self) -> bool {
        matches!(self.phase, SessionPhase::Opening)
    }

    /// Put the session back to having no adapter, dropping the one it had.
    ///
    /// A restart goes through here rather than assigning the new phase over the
    /// old: the old adapter dies when its subscription and session drop, and
    /// doing that *after* spawning the replacement would briefly leave two
    /// processes on one conversation.
    pub fn disconnect(&mut self) {
        self.phase = SessionPhase::Opening;
    }
}

#[cfg(test)]
mod tests {
    use super::{Conversation, SessionPhase};
    use onehand_core::chat::ConvMeta;
    use onehand_core::config::AgentSpec;
    use std::path::PathBuf;

    fn conversation() -> Conversation {
        Conversation::opening(
            PathBuf::from("/tmp/project"),
            AgentSpec {
                name: "claude".to_string(),
                command: "npx".to_string(),
                args: Vec::new(),
                ..Default::default()
            },
        )
    }

    fn meta() -> ConvMeta {
        ConvMeta {
            dir: PathBuf::from("/tmp/conversations/one"),
            session_id: "one".to_string(),
            current_id: "one".to_string(),
            root: PathBuf::from("/tmp"),
            agent: "claude".to_string(),
            updated: 0,
            title: "a past conversation".to_string(),
            item_count: 4,
            continued: None,
        }
    }

    /// Asking for a session is not connecting one. The scan for past
    /// conversations has to finish first, because connecting would start a
    /// fresh conversation and archive it before the user got to say they meant
    /// to resume an old one.
    #[test]
    fn a_new_conversation_has_nothing_connected() {
        let conv = conversation();
        assert!(conv.is_opening());
        assert!(conv.session().is_none());
        assert!(conv.choices().is_none());
    }

    /// The property the resume picker rests on: while the choice is open no
    /// session is shown. As two maps this was expressible the other way -- a
    /// uid could be in the picker map and the connected map at once, and which
    /// one the user saw came down to the order of the reads.
    #[test]
    fn choosing_a_conversation_shows_no_session() {
        let mut conv = conversation();
        conv.phase = SessionPhase::ChoosingHistory {
            past: vec![meta()],
            _held: None,
        };

        assert!(conv.session().is_none());
        assert_eq!(conv.choices().map(<[_]>::len), Some(1));
        assert!(
            !conv.is_opening(),
            "a finished scan must not be adopted over a choice already on screen"
        );
    }

    /// Dropping the adapter drops the choice with it, so a restart cannot land
    /// back on a picker the user answered a moment ago.
    #[test]
    fn disconnecting_returns_to_opening() {
        let mut conv = conversation();
        conv.phase = SessionPhase::ChoosingHistory {
            past: vec![meta()],
            _held: None,
        };
        conv.disconnect();

        assert!(conv.is_opening());
        assert!(conv.choices().is_none());
        assert!(conv.session().is_none());
    }
}
