//! Forking a conversation from one of the person's prompts: a new session
//! whose history runs up to just before that prompt, the original untouched.
//!
//! **The point is the agent message just before the prompt, and nothing
//! else.** An agent forks after a message it names by id; when the turn before
//! the prompt did not end on an answer whose id is known (a tool step, an
//! interruption, a failure),
//! there is no message to name that ends where the person pointed, and a fork
//! that landed somewhere near it would be worse than none.

use super::{Chat, ChatItem, Replay, TranscriptItemId};
use crate::acp::client::FORK_FAILED;
use crate::attachment::AttachmentSnapshot;
use crate::chat::store::Prefs;
use std::path::Path;

/// Where a prompt forks from, and what the fork starts with.
#[derive(Debug, Clone)]
pub struct ForkPoint {
    /// The agent's session forked from, which the fork names to it.
    pub from: String,
    /// The folder the conversation forked from is kept in, by its key.
    pub archive: String,
    /// The id of the agent message the fork's history ends on.
    pub message: String,
    /// The prompt's text, to put in the fork's composer.
    pub text: String,
    /// The prompt's attachments, staged with its text.
    pub attachments: Vec<AttachmentSnapshot>,
    /// The fork's name until it is renamed.
    pub(crate) title: String,
}

/// What a fork's transcript starts as: the original's, cut at the point.
pub struct ForkSeed {
    items: Vec<ChatItem>,
    prefs: Prefs,
    title: String,
}

#[cfg(test)]
impl ForkSeed {
    /// A seed with nothing in it but a name, for a test that only needs a
    /// session to be a fork.
    pub(crate) fn of(kept: crate::chat::store::ConversationSnapshot) -> Self {
        Self {
            items: kept.items,
            ..Self::named("Fork")
        }
    }

    pub(crate) fn named(title: &str) -> Self {
        Self {
            items: Vec::new(),
            prefs: Prefs::default(),
            title: title.to_string(),
        }
    }
}

impl Chat {
    /// Where the prompt at `target` forks from; `None` when it cannot be
    /// forked from at all.
    pub fn fork_point(&self, target: TranscriptItemId) -> Option<ForkPoint> {
        if !self.forkable {
            return None;
        }
        let from = self.session_id.clone()?;
        let archive = self.conv_key()?.clone();
        let at = self.index_of(target);
        // Above a hand-off, the agent's session holds none of it.
        let whole = match target {
            TranscriptItemId::Live(_) => Some(self.history.len() + at),
            TranscriptItemId::History(_) => Some(at),
            TranscriptItemId::InCard { .. } => None,
        };
        if whole.is_some_and(|whole| whole < self.segment_start()) {
            return None;
        }
        let ChatItem::User(prompt) = self.list(target).get(at)? else {
            return None;
        };
        let mut before = self.list(target)[..at].iter().rev().chain(match target {
            TranscriptItemId::Live(_) => self.history.iter().rev(),
            TranscriptItemId::History(_) | TranscriptItemId::InCard { .. } => [].iter().rev(),
        });
        // The last message with a name: an adapter can put words of its own,
        // which have none, after the answer.
        let message = before
            .by_ref()
            .map_while(|item| match item {
                ChatItem::Agent(md) => Some(md.message.clone()),
                _ => None,
            })
            .flatten()
            .next()?;
        // The first prompt has nothing before it worth keeping: a new session
        // does the same.
        if !before.any(|item| matches!(item, ChatItem::User(_))) {
            return None;
        }
        let title = match self.conversation_title() {
            Some(title) => format!("Fork: {title}"),
            None => "Fork".to_string(),
        };
        Some(ForkPoint {
            archive,
            from,
            message,
            text: prompt.text.clone(),
            attachments: prompt.attachments.clone(),
            title,
        })
    }

    /// Start this conversation as a fork: its history is the seed, all of it
    /// still to be written, under the fork's own id once the agent names it.
    pub(crate) fn adopt_fork(&mut self, seed: ForkSeed) {
        self.custom_title = Some(seed.title);
        self.arm_prefs(
            seed.prefs
                .config
                .into_iter()
                .map(|c| (c.id, c.value))
                .collect(),
        );
        self.items.clear();
        self.terminals.clear();
        self.history = seed.items;
        self.unread = None;
        self.persisted = 0;
        self.replay = Replay::Settled;
        self.rewrite = false;
        self.forking = true;
        self.touch();
    }

    /// Why this conversation, started as a fork, never opened, as the reason
    /// alone: what to tell the person when the session goes.
    pub fn fork_failure(&self) -> Option<String> {
        let why = self.fork_failed.as_deref()?;
        let reason = why
            .strip_prefix(FORK_FAILED)
            .and_then(|rest| rest.strip_prefix(": "))
            .unwrap_or(why);
        Some(reason.to_string())
    }
}

/// The original's saved transcript, in `store`, cut just after the agent
/// message `point` names, looked for in its current segment, as another
/// agent's message ids before a hand-off may repeat; `None` when the saved
/// transcript does not hold it. Blocking: it reads the transcript.
pub fn fork_seed(store: &Path, point: &ForkPoint) -> Option<ForkSeed> {
    let snapshot =
        crate::chat::store::load_whole(&crate::chat::store::conv_dir(store, &point.archive))?;
    let mut items = snapshot.items;
    let start = super::switch::segment_start_of(items.iter());
    let end = start
        + items[start..].iter().position(|item| {
            matches!(item, ChatItem::Agent(md) if md.message.as_deref() == Some(point.message.as_str()))
        })?;
    items.truncate(end + 1);
    Some(ForkSeed {
        items,
        prefs: snapshot.prefs,
        title: point.title.clone(),
    })
}

#[cfg(test)]
mod tests;
