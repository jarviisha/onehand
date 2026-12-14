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
