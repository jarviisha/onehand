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

    /// Let go of the adapter for a switch: no channel to it, a turn running
    /// lost, its cards that ask a question gone, as nobody would hear the
    /// answer. The next agent's handshake connects it again.
    pub(crate) fn detach_for_switch(&mut self) {
        self.tx = None;
        self.busy = false;
        self.link = super::Link::Connecting;
        self.settle_lost_link();
        let before = self.persisted.saturating_sub(self.history.len());
        let mut dropped_before = 0;
        let mut at = 0;
        self.items.retain(|item| {
            let question = matches!(item, ChatItem::Permission(_) | ChatItem::Ask(_));
            if question && at < before {
                dropped_before += 1;
            }
            at += 1;
            !question
        });
        self.persisted -= dropped_before;
        self.touch();
    }

    /// The prompts of the current segment, which anchor a native divider.
    pub(crate) fn segment_prompts(&self) -> usize {
        self.history
            .iter()
            .chain(&self.items)
            .skip(self.segment_start())
            .filter(|item| matches!(item, ChatItem::User(_)))
            .count()
    }

    /// Whether the last turn's prompt reached the agent: it finished or was
    /// stopped, rather than failed, which is how a refused prompt ends.
    pub(crate) fn last_turn_accepted(&self) -> bool {
        let start = self
            .items
            .iter()
            .rposition(|item| matches!(item, ChatItem::User(_)))
            .map_or(0, |at| at + 1);
        super::turn::ending(&self.items[start..]) != super::TurnEnding::Failed
    }

    /// Whether this chat opens as a fork, whose agent holds its history.
    pub(crate) fn opens_as_fork(&self) -> bool {
        self.forking
    }

    /// The agent opened a session of its own over a conversation it does not
    /// hold: a divider starts its segment, and the next prompt owes it the
    /// conversation. Once, while the debt stands.
    pub(crate) fn owe_handoff(&mut self) {
        if self.handoff_owed {
            return;
        }
        let note = SwitchNote {
            n: self.next_switch(),
            from: self.agent.clone(),
            to: self.agent.clone(),
            kind: SwitchKind::Handoff,
            anchor: 0,
        };
        self.items.push(ChatItem::Switched(note.clone()));
        self.switched = Some(note);
        self.handoff_owed = true;
        self.touch();
    }

    /// The number the next switch of this conversation takes.
    pub(crate) fn next_switch(&self) -> u32 {
        self.switched.as_ref().map_or(1, |note| note.n + 1)
    }

    /// The switch `note` committed: the conversation is the new agent's, its
    /// divider already on disk.
    pub(crate) fn adopt_switch(
        &mut self,
        note: SwitchNote,
        native: Option<&'static crate::config::Native>,
        login_hint: Option<String>,
        handoff_owed: bool,
        line: bool,
    ) {
        self.rebind(&note.to, native, login_hint);
        // The commit wrote the divider's line; with nothing else unwritten,
        // the mark takes it in, or the next save would write it again. A
        // line the commit could not write goes with that save.
        let whole = self.persisted == self.history.len() + self.items.len();
        self.items.push(ChatItem::Switched(note.clone()));
        if whole && line {
            self.persisted += 1;
        }
        self.switched = Some(note);
        self.handoff_owed |= handoff_owed;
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
