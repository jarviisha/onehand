//! A conversation whose session moved between agents: its segments, and the
//! dividers a replay has to keep.
//!
//! A **segment** is the part of a conversation one agent session holds. A
//! hand-off starts one, as the new agent opens a session of its own; a native
//! resume does not, as the agent's own session spans it. Only the current
//! segment is the agent's to replay: everything before it is kept as it is.

use super::{Chat, ChatItem, SwitchKind, SwitchNote};

impl Chat {
    /// Where the current segment starts in `history ⧺ items`: just after the
    /// last hand-off divider, else at the beginning.
    pub fn segment_start(&self) -> usize {
        segment_start_of(self.history.iter().chain(&self.items))
    }

    /// Hand the conversation to the agent entry `agent`: what the old agent
    /// offered or reported goes, the transcript, the folder key, the
    /// permission level, the plan switch and the titles stay. It forks only
    /// once its own handshake says so.
    pub(crate) fn rebind(
        &mut self,
        agent: &str,
        native: Option<&'static crate::config::Native>,
        login_hint: Option<String>,
    ) {
        self.agent = agent.to_string();
        self.native = native;
        self.login_hint = login_hint;
        self.commands.clear();
        self.modes.clear();
        self.current_mode = None;
        self.config_options.clear();
        self.confirmed.clear();
        self.picks_out.clear();
        self.pending_config.clear();
        self.start_picks.clear();
        self.limits.clear();
        self.context = None;
        self.background.clear();
        self.refused_modes.clear();
        self.native_sent = None;
        self.forkable = false;
        self.touch();
    }

    /// End what the adapter being let go of left working, as interrupted, so
    /// the whole transcript can be saved before the next agent starts.
    pub(crate) fn settle_interrupted(&mut self) {
        self.forget_activity();
    }
}

/// [`Chat::segment_start`] of `items`.
pub(super) fn segment_start_of<'a>(items: impl Iterator<Item = &'a ChatItem>) -> usize {
    let mut start = 0;
    for (at, item) in items.enumerate() {
        if let ChatItem::Switched(note) = item {
            if note.kind == SwitchKind::Handoff {
                start = at + 1;
            }
        }
    }
    start
}

/// The native-resume dividers among `items`, in order.
pub(super) fn native_dividers(items: &[ChatItem]) -> Vec<SwitchNote> {
    items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Switched(note) if note.kind == SwitchKind::Resume => Some(note.clone()),
            _ => None,
        })
        .collect()
}

/// `segment` with each of `dividers` put back just before the prompt
/// numbered `anchor + 1`, or at the end when it holds fewer prompts: a replay
/// carries only what was said, never onehand's own dividers.
pub(super) fn place_native_dividers(
    mut segment: Vec<ChatItem>,
    dividers: Vec<SwitchNote>,
) -> Vec<ChatItem> {
    for note in dividers {
        let at = segment
            .iter()
            .enumerate()
            .filter(|(_, item)| matches!(item, ChatItem::User(_)))
            .nth(note.anchor)
            .map_or(segment.len(), |(at, _)| at);
        segment.insert(at, ChatItem::Switched(note));
    }
    segment
}

#[cfg(test)]
mod tests;
