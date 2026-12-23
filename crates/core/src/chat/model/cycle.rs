//! What the agent does by itself after a turn, kept apart from the turn.
//!
//! **A cycle is one unbroken run of the agent.** A prompt starts one; so does
//! the agent, when it writes with no turn open: a background command ended and
//! it has something to say. Its words then used to join the turn before them,
//! taking the foot off an answer already read and putting their own length
//! and Copy on it.
//!
//! So where such a cycle starts, a [`Woke`] stands in the transcript. It draws
//! nothing and is saved as any item is. A prompted cycle has none: the prompt
//! already says when it was sent and when its answer was in.

use super::{Chat, ChatItem, Link, Replay};
use crate::acp::AcpEvent;

/// Where the agent started writing with no turn open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Woke {
    /// When it began, in epoch seconds.
    pub(crate) at: u64,
    /// How long it ran. `None` until the agent says it is over, and for good
    /// where it never said: a silence is only a guess at an end.
    pub(crate) secs: Option<u64>,
}

/// Whether `item` is where a cycle starts.
pub(super) fn starts(item: &ChatItem) -> bool {
    matches!(item, ChatItem::User(_) | ChatItem::Woke(_))
}

impl Chat {
    /// Put a [`Woke`] ahead of what `event` is about to add, when it is the
    /// agent starting to write by itself.
    ///
    /// Before the event is applied, since words go into the block they follow:
    /// put after, the mark would find them already in the answer above it.
    pub(super) fn mark_waking(&mut self, event: &AcpEvent) {
        // A resume still settling re-delivers what was written long ago.
        let replaying = !matches!(self.replay, Replay::Settled) || self.rewrite;
        if self.busy || self.woken || replaying {
            return;
        }
        let hears = match self.link {
            Link::Connected => true,
            // A host session's journal, which says its own times, is told
            // before the link is up: its marks are kept nowhere else.
            Link::Connecting => self.clock.is_some(),
            Link::Lost => false,
        };
        if !hears {
            return;
        }
        let drawn = |id: &str| {
            self.items
                .iter()
                .any(|item| matches!(item, ChatItem::Tool(tool) if tool.call.id == id))
        };
        let adds = match event {
            AcpEvent::AgentChunk { .. } | AcpEvent::ThoughtChunk(_) | AcpEvent::Plan(_) => true,
            // News of a step already drawn, a background command's mostly,
            // changes its card and starts nothing.
            AcpEvent::ToolCall(call) => !drawn(&call.id),
            AcpEvent::ToolUpdate(update) => update.draws() && !drawn(&update.id),
            AcpEvent::SubagentSpawned { id, .. } => self.subagent(id).is_none(),
            // A background subagent's card is that subagent's, not the agent's.
            AcpEvent::Permission(ask) => ask.child.is_none(),
            AcpEvent::Elicitation(ask) => ask.child.is_none(),
            _ => false,
        };
        if !adds {
            return;
        }
        // Before any prompt there is no answer to keep apart.
        let prompted = |item: &ChatItem| matches!(item, ChatItem::User(_));
        if !self.items.iter().rev().any(prompted) && !self.history.iter().rev().any(prompted) {
            return;
        }
        self.finalize_thought();
        self.items.push(ChatItem::Woke(Woke {
            at: self.event_time(),
            secs: None,
        }));
        self.woken = true;
    }

    /// The agent said its own cycle is over: how long it ran is known now.
    pub(super) fn end_own_cycle(&mut self) {
        if !std::mem::take(&mut self.woken) {
            return;
        }
        let now = self.event_time();
        let woke = self.items.iter_mut().rev().find_map(|item| match item {
            ChatItem::Woke(woke) => Some(woke),
            _ => None,
        });
        if let Some(woke) = woke {
            woke.secs = Some(now.saturating_sub(woke.at));
            self.touch();
        }
    }
}

/// What a replay names an item by.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Name<'a> {
    Message(&'a str),
    Step(&'a str),
}

fn name(item: &ChatItem) -> Option<Name<'_>> {
    match item {
        ChatItem::Agent(md) => md.message.as_deref().map(Name::Message),
        ChatItem::Tool(tool) => Some(Name::Step(&tool.call.id)),
        _ => None,
    }
}

/// What stands before the mark at `at` in `items`, onehand's own lines aside.
fn before(items: &[ChatItem], at: usize) -> Option<&ChatItem> {
    items[..at]
        .iter()
        .rev()
        .find(|item| !matches!(item, ChatItem::Notice { .. }))
}

/// What the mark at `at` in `items` stands before, past the thoughts its cycle
/// opens on, and how many those are.
fn after(items: &[ChatItem], at: usize) -> (usize, Option<&ChatItem>) {
    let thoughts = items[at + 1..]
        .iter()
        .take_while(|item| matches!(item, ChatItem::Thought(_)))
        .count();
    (thoughts, items.get(at + 1 + thoughts))
}

fn marks(items: &[ChatItem]) -> impl Iterator<Item = (usize, Woke)> + '_ {
    items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            ChatItem::Woke(woke) => Some((at, *woke)),
            _ => None,
        })
}

/// Whether a mark in `file` stood between message `last` and message `next`,
/// which a replay delivers as one stream.
pub(super) fn parted(file: &[ChatItem], last: Option<&str>, next: Option<&str>) -> bool {
    if last == next {
        return false;
    }
    let is = |item: Option<&ChatItem>, id: Option<&str>| {
        id.is_some_and(|id| item.and_then(name) == Some(Name::Message(id)))
    };
    marks(file).any(|(at, _)| {
        is(before(file, at), last) || matches!(after(file, at), (0, item) if is(item, next))
    })
}

/// `replay` with the marks of `file`, the same conversation as it was saved,
/// put back: a replay carries what was said and never where a cycle began.
///
/// `Err` hands the replay back untouched when a mark has no place in it, unless
/// it is `longer` than the file: it then holds what the file never saw, which
/// is worth more than the mark, and that turn reads as one cycle.
pub(super) fn put_back(
    file: &[ChatItem],
    replay: Vec<ChatItem>,
    longer: bool,
) -> Result<Vec<ChatItem>, Vec<ChatItem>> {
    let mut places: Vec<(usize, Woke)> = Vec::new();
    for (at, woke) in marks(file) {
        let from = places.last().map_or(0, |(place, _)| *place);
        let find = |wanted: Option<&ChatItem>| {
            let wanted = wanted.and_then(name)?;
            (from..replay.len()).find(|&i| name(&replay[i]) == Some(wanted))
        };
        let (thoughts, next) = after(file, at);
        let place = find(next)
            .map(|found| {
                let lead = replay[from..found]
                    .iter()
                    .rev()
                    .take(thoughts)
                    .take_while(|item| matches!(item, ChatItem::Thought(_)))
                    .count();
                found - lead
            })
            .or_else(|| find(before(file, at)).map(|found| found + 1));
        match place {
            Some(place) => places.push((place, woke)),
            None if longer => {}
            None => return Err(replay),
        }
    }
    let mut out = replay;
    for (place, woke) in places.into_iter().rev() {
        out.insert(place, ChatItem::Woke(woke));
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
