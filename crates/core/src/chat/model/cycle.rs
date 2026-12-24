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
//!
//! **How a cycle ended and whether it answered are two facts**, and both are
//! decided here: see [`End`] and [`reply`].

use super::{Chat, ChatItem, Link, NoticeLevel, Replay, Reply, UserMsg};
use crate::acp::{AcpEvent, Phase};
use std::ops::Range;

mod parts;
pub use parts::{CycleParts, CycleState, CycleSummary, LastTest};

/// Where the agent started writing with no turn open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Woke {
    /// When it began, in epoch seconds.
    pub(crate) at: u64,
    /// How long it ran. `None` until the agent says it is over, and for good
    /// where it never said: a silence is only a guess at an end.
    pub(crate) secs: Option<u64>,
    /// The link was lost while it was still writing.
    pub(crate) cut: bool,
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
            cut: false,
        }));
        self.woken = true;
    }

    /// The agent said its own cycle is over: how long it ran is known now.
    pub(super) fn end_own_cycle(&mut self) {
        if !std::mem::take(&mut self.woken) {
            return;
        }
        let now = self.event_time();
        if let Some(woke) = self.last_mark() {
            woke.secs = Some(now.saturating_sub(woke.at));
            self.touch();
        }
    }

    /// The link is gone: a cycle the agent was still writing never got to its
    /// end, which nothing after this would tell from one that fell silent.
    pub(super) fn cut_own_cycle(&mut self) {
        if !std::mem::take(&mut self.woken) || !self.writing_by_itself() {
            return;
        }
        if let Some(woke) = self.last_mark() {
            woke.cut = true;
            self.touch();
        }
    }

    fn last_mark(&mut self) -> Option<&mut Woke> {
        self.items.iter_mut().rev().find_map(|item| match item {
            ChatItem::Woke(woke) => Some(woke),
            _ => None,
        })
    }
}

/// How a cycle ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    Running,
    Finished,
    /// It failed, was stopped or was cut short, or its prompt went out and was
    /// never seen to end: the link was lost, or the app was closed on it.
    Broken,
    /// Nothing says: a transcript from before ends were kept, a replay of one,
    /// or a cycle of the agent's own that only fell silent.
    Unknown,
}

/// How the cycle at `cycle` in `list`, which starts right after what began it,
/// ended.
pub(super) fn end(list: &[ChatItem], cycle: Range<usize>, running: bool) -> End {
    if running {
        return End::Running;
    }
    let began = cycle.start.checked_sub(1);
    let broke = list[cycle].iter().any(|item| match item {
        ChatItem::Notice { level, .. } => match level {
            NoticeLevel::Failed | NoticeLevel::Stopped | NoticeLevel::CutShort(_) => true,
            NoticeLevel::Info | NoticeLevel::Error => false,
        },
        _ => false,
    });
    if broke {
        return End::Broken;
    }
    match began.map(|at| (at, &list[at])) {
        Some((at, ChatItem::User(user))) => match (user.sent_at, user.completed_at) {
            (_, Some(_)) => End::Finished,
            (Some(_), None) => End::Broken,
            // The agent can put a prompt of its own inside a turn: that turn's
            // end is this one's.
            (None, None) => match list[..at].iter().rev().find_map(sent) {
                Some(UserMsg {
                    completed_at: None, ..
                }) => End::Broken,
                _ => End::Unknown,
            },
        },
        Some((_, ChatItem::Woke(woke))) if woke.cut => End::Broken,
        Some((_, ChatItem::Woke(woke))) if woke.secs.is_some() => End::Finished,
        _ => End::Unknown,
    }
}

/// The prompt `item` is, if onehand sent it.
fn sent(item: &ChatItem) -> Option<&UserMsg> {
    match item {
        ChatItem::User(user) if user.sent_at.is_some() => Some(user),
        _ => None,
    }
}

/// Whether `item` is no act of the agent's own: onehand's lines, and what a
/// background subagent asks, which can land after a turn is over.
fn aside(item: &ChatItem) -> bool {
    match item {
        ChatItem::Notice { .. } | ChatItem::Switched(_) => true,
        ChatItem::Permission(card) => card.req.child.is_some(),
        ChatItem::Ask(card) => card.req.child.is_some(),
        _ => false,
    }
}

/// Whether what follows the words at `at` shows their message was over: work,
/// or another message. Words of no message do not, since an adapter can put
/// its own error there, nor does more of the same message.
fn went_on(items: &[ChatItem], at: usize) -> bool {
    let message = |item: &ChatItem| match item {
        ChatItem::Agent(md) => md.message.clone(),
        _ => None,
    };
    let this = message(&items[at]);
    let last = items
        .iter()
        .rposition(|item| this.is_some() && message(item) == this)
        .unwrap_or(at);
    items[last + 1..].iter().any(|item| match item {
        ChatItem::Agent(md) => md.message.is_some(),
        other => !aside(other),
    })
}

/// What the cycle holding `items` left to read, and which of them hold it.
///
/// 1. Words the agent called its answer are the answer, however the cycle
///    ended and whatever came after them, once they are whole: the cycle
///    finished, or the agent went on to something else.
/// 2. Else, where the cycle finished, the words it ended on, if the agent did
///    not call them commentary and **no work follows them**. An agent's loop is
///    over when it replies without asking for a tool, so these are its reply.
/// 3. Else, where it broke off, those same words are what it was still writing.
///
/// Words that work followed are what it said on the way, however well the cycle
/// ended. None of this reads what the words say.
pub(super) fn reply(items: &[ChatItem], end: End) -> (Reply, Vec<usize>) {
    if end == End::Running {
        return (Reply::None, Vec::new());
    }
    let ended = matches!(end, End::Finished | End::Unknown);
    let spoken = |item: &ChatItem| match item {
        ChatItem::Agent(md) if !md.source.trim().is_empty() => Some(md.phase),
        _ => None,
    };
    let stated: Vec<usize> = (0..items.len())
        .filter(|&at| {
            spoken(&items[at]) == Some(Some(Phase::FinalAnswer)) && (ended || went_on(items, at))
        })
        .collect();
    if !stated.is_empty() {
        return (Reply::Answer, stated);
    }
    let named = names(items);
    let mut last: Vec<usize> = (0..items.len())
        .rev()
        .filter(|&at| !aside(&items[at]) && !unnamed(&items[at], named))
        .take_while(|&at| spoken(&items[at]).is_some_and(|phase| phase != Some(Phase::Commentary)))
        .collect();
    last.reverse();
    match (last.is_empty(), ended) {
        (true, _) => (Reply::None, last),
        (false, true) => (Reply::Answer, last),
        (false, false) => (Reply::Unfinished, last),
    }
}

/// Whether the agent names its messages in `items`.
fn names(items: &[ChatItem]) -> bool {
    items
        .iter()
        .any(|item| matches!(item, ChatItem::Agent(md) if md.message.is_some()))
}

/// Whether `item` is words with no name where the agent's own are `named`:
/// its adapter's, a warning or a hook's refusal.
fn unnamed(item: &ChatItem, named: bool) -> bool {
    named && matches!(item, ChatItem::Agent(md) if md.message.is_none())
}

/// Whether the agent went on from the words at `at`: work followed them, or
/// words of another kind did. Until then they are its latest.
///
/// The cycle's end is not asked, so words change their look when something
/// follows them and never for a cycle being over. Words the agent called its
/// answer are never left behind.
pub(super) fn left_behind(items: &[ChatItem], at: usize) -> bool {
    let named = names(items);
    let phase = |item: &ChatItem| match item {
        ChatItem::Agent(md) => Some(md.phase),
        _ => None,
    };
    let this = phase(&items[at]);
    if this == Some(Some(Phase::FinalAnswer)) {
        return false;
    }
    unnamed(&items[at], named)
        || items[at + 1..]
            .iter()
            .any(|item| !aside(item) && !unnamed(item, named) && phase(item) != this)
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

/// Put back into `replay` what only onehand knew of each turn in `file`: when
/// its prompt went out and was answered, whether the prompt was a note of its
/// own, and the line it ended on. A replay says none of it, and without it a
/// turn that broke off would read as one that answered.
///
/// Only where a prompt reads the same in both: one the agent words another way
/// leaves its turn's end not known.
pub(super) fn put_ends_back(file: &[ChatItem], replay: &mut Vec<ChatItem>) {
    // A failure somebody had gone on from must not come back as the one the
    // conversation stands on, which is what it is with no sent prompt after it.
    let stands = super::turn::standing_failure(file.iter().rev()).is_some();
    let mut gone_on = false;
    // Backwards, so a line put in moves no prompt still to be looked at.
    for (from, to) in same_prompts(file, replay).into_iter().rev() {
        let ended_on = last_line(turn(file, from));
        let fails = matches!(&ended_on, Some(ChatItem::Notice { level, .. }) if level.fails_turn());
        if fails && !gone_on && !stands {
            continue;
        }
        let (ChatItem::User(known), ChatItem::User(prompt)) = (&file[from], &mut replay[to]) else {
            continue;
        };
        if prompt.sent_at.is_none() {
            prompt.sent_at = known.sent_at;
            prompt.completed_at = known.completed_at;
        }
        prompt.note |= known.note;
        gone_on |= prompt.sent_at.is_some();
        let there = turn(replay, to);
        if let (Some(line), None) = (ended_on, last_line(there)) {
            let at = to + 1 + there.len();
            replay.insert(at, line);
        }
    }
}

/// The prompts `file` and `replay` both hold, as places in each: the longest
/// run in order that reads the same, so one prompt more or reworded on either
/// side does not put every later one against its neighbour.
fn same_prompts(file: &[ChatItem], replay: &[ChatItem]) -> Vec<(usize, usize)> {
    fn prompts(items: &[ChatItem]) -> Vec<(usize, &str)> {
        items
            .iter()
            .enumerate()
            .filter_map(|(at, item)| match item {
                ChatItem::User(user) => Some((at, user.text.trim())),
                _ => None,
            })
            .collect()
    }
    let (kept, told) = (prompts(file), prompts(replay));
    // The longest run from each pair of places on.
    let mut run = vec![vec![0usize; told.len() + 1]; kept.len() + 1];
    for i in (0..kept.len()).rev() {
        for j in (0..told.len()).rev() {
            run[i][j] = match kept[i].1 == told[j].1 {
                true => run[i + 1][j + 1] + 1,
                false => run[i + 1][j].max(run[i][j + 1]),
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut same = Vec::new();
    while i < kept.len() && j < told.len() {
        if kept[i].1 == told[j].1 {
            same.push((kept[i].0, told[j].0));
            (i, j) = (i + 1, j + 1);
        } else if run[i + 1][j] >= run[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    same
}

/// How many of `items` count by `counts`, two kinds of message in a row being
/// one: a file from before they were told apart holds them as one block, and a
/// replay must not look longer than it for that.
pub(super) fn count(items: &[ChatItem], counts: impl Fn(&ChatItem) -> bool) -> usize {
    let one = |at: usize| match (at.checked_sub(1).map(|at| &items[at]), &items[at]) {
        (Some(ChatItem::Agent(before)), ChatItem::Agent(md)) => before.phase != md.phase,
        _ => false,
    };
    (0..items.len())
        .filter(|&at| counts(&items[at]) && !one(at))
        .count()
}

/// The items of the cycle that starts at `at`.
fn turn(items: &[ChatItem], at: usize) -> &[ChatItem] {
    let rest = &items[at + 1..];
    &rest[..rest.iter().position(starts).unwrap_or(rest.len())]
}

/// The line a turn that broke off ended on.
fn last_line(items: &[ChatItem]) -> Option<ChatItem> {
    items.iter().rev().find_map(|item| match item {
        ChatItem::Notice {
            text,
            level: level @ (NoticeLevel::Failed | NoticeLevel::Stopped | NoticeLevel::CutShort(_)),
            detail,
        } => Some(ChatItem::failure(text.clone(), *level, detail.clone())),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
