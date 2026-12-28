//! A cycle told apart into what the agent did and what it left to read, and
//! the one line that stands for the first once it is folded away.
//!
//! What the facts are is said here; whether anything is open is the front
//! end's.

use super::{aside, left_behind, reply, sent, starts, End};
use crate::acp::ToolStatus;
use crate::chat::activity::{self, ActivityKind};
use crate::chat::model::{
    Chat, ChatItem, Reply, SubagentState, ToolItem, TranscriptItemId, TurnEnding,
};
use std::ops::Range;

/// One cycle, its items told apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CycleParts {
    /// What began it: its prompt, or the mark of the agent writing by itself.
    /// `None` where the transcript opens in the middle of one.
    pub began: Option<TranscriptItemId>,
    /// What the agent did and said on the way, in order.
    pub work: Vec<TranscriptItemId>,
    /// What is left to read under it, in order: its answer, or while it runs
    /// its latest words; then how it ended and what onehand said since.
    pub rest: Vec<TranscriptItemId>,
    pub state: CycleState,
    /// Whether it gave an answer, or was still writing one as it broke off.
    pub reply: Reply,
    pub summary: CycleSummary,
}

/// Whether a cycle is over, as far as anything says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleState {
    Running,
    /// It finished, failed, was stopped, or was cut off.
    Over,
    /// Nothing says: a cycle of the agent's own that only fell silent, or a
    /// transcript from before ends were kept.
    Unknown,
}

/// What a folded cycle says of itself.
///
/// Only what was counted, never what it is worth: a test command that exited 0
/// is said to have, and never that the tests pass.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CycleSummary {
    /// How long it ran, where that is known.
    pub secs: Option<u64>,
    /// How it ended, where that has to be said.
    pub ended: Option<&'static str>,
    pub steps: usize,
    /// How many files it left written, a subagent's among them.
    pub files: usize,
    pub tests: Option<LastTest>,
    pub subagents: usize,
    pub failed_subagents: usize,
}

/// What the last test command of a cycle came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastTest {
    Failed,
    /// It exited 0, every other that failed was run again word for word and
    /// exited 0 after it, and nothing was edited since.
    ExitedZero,
}

/// The most facts said beside the length.
const FACTS: usize = 2;

impl CycleSummary {
    /// The line: *Worked for 3m 12s · last test run exited 0 · edited 2 files*.
    pub fn line(&self) -> String {
        let count = |n: usize, one: &str, many: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        let mut facts: Vec<String> = Vec::new();
        facts.extend(self.tests.map(|last| match last {
            LastTest::Failed => "last test run failed".to_string(),
            LastTest::ExitedZero => "last test run exited 0".to_string(),
        }));
        if self.files > 0 {
            facts.push(format!("edited {}", count(self.files, "file", "files")));
        }
        if self.subagents > 0 {
            let subagents = count(self.subagents, "subagent", "subagents");
            facts.push(match self.failed_subagents {
                0 => subagents,
                n => format!("{subagents}, {n} failed"),
            });
        }
        match self.ended {
            Some(ended) => {
                facts.truncate(FACTS - 1);
                facts.push(ended.to_string());
            }
            None if facts.is_empty() && self.steps > 0 => {
                facts.push(count(self.steps, "step", "steps"));
            }
            None => facts.truncate(FACTS),
        }
        let worked = match self.secs {
            Some(secs) => format!("Worked for {}", crate::duration(secs)),
            None => "Worked".to_string(),
        };
        std::iter::once(worked)
            .chain(facts)
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

impl Chat {
    /// The cycles from the one that starts at `first` to the one holding
    /// `last`, history first, their items told apart.
    ///
    /// Where a cycle carries over from history into what is live, each list
    /// holds its own part.
    pub fn cycles(&self, first: TranscriptItemId, last: TranscriptItemId) -> Vec<CycleParts> {
        use TranscriptItemId::{History, InCard, Live};
        let index = |at| self.index_of(at);
        let (history, live) = match (first, last) {
            (History(_), History(_)) => (index(first)..index(last).saturating_add(1), 0..0),
            (History(_), Live(to)) => (index(first)..self.history.len(), 0..to + 1),
            (Live(from), Live(to)) => (0..0, from..to + 1),
            (Live(_), History(_)) | (InCard { .. }, _) | (_, InCard { .. }) => (0..0, 0..0),
        };
        let mut out = Vec::new();
        type At = fn(usize) -> TranscriptItemId;
        for (items, range, at, first) in [
            (&self.history, history, History as At, self.first()),
            (&self.items, live, Live as At, 0),
        ] {
            let mut from = range.start;
            while from < range.end.min(items.len()) {
                let began = starts(&items[from]).then_some(from);
                let start = from + usize::from(began.is_some());
                let end = items[start..]
                    .iter()
                    .position(starts)
                    .map_or(items.len(), |next| start + next);
                out.push(self.cycle_parts(items, began, start..end, &|ix| at(first + ix)));
                from = end;
            }
        }
        out
    }

    /// What began the cycle that holds `at`; `None` for a subagent's row, or
    /// where the transcript opens in the middle of the cycle.
    pub fn cycle_began(&self, at: TranscriptItemId) -> Option<TranscriptItemId> {
        let index = self.index_of(at);
        let began = self.list(at).get(..=index)?.iter().rposition(starts)?;
        match at {
            TranscriptItemId::History(_) => Some(TranscriptItemId::History(self.first() + began)),
            TranscriptItemId::Live(_) => Some(TranscriptItemId::Live(began)),
            TranscriptItemId::InCard { .. } => None,
        }
    }

    /// Whether the cycle that starts at `at`, `cycle` in its list, is of the
    /// turn the agent is at work on: nothing sent since, and no end told.
    fn in_open_turn(&self, at: TranscriptItemId, cycle: &Range<usize>) -> bool {
        let sent = self.items.iter().rposition(|item| sent(item).is_some());
        let open = sent.is_some_and(|sent| {
            cycle.start > sent
                && matches!(&self.items[sent], ChatItem::User(user) if user.completed_at.is_none())
        });
        self.busy
            && matches!(at, TranscriptItemId::Live(_))
            && open
            // A failure or a stop told inside it is the end of its part.
            && super::super::turn::ending(&self.items[cycle.clone()]) == TurnEnding::Finished
    }

    fn cycle_parts(
        &self,
        list: &[ChatItem],
        began: Option<usize>,
        cycle: Range<usize>,
        at: &dyn Fn(usize) -> TranscriptItemId,
    ) -> CycleParts {
        let end = match self.cycle_end(at(cycle.start), &cycle) {
            // A prompt the agent put inside its own turn ends nothing.
            End::Broken if self.in_open_turn(at(cycle.start), &cycle) => End::Running,
            end => end,
        };
        let items = &list[cycle.clone()];
        let (reply, held) = reply(items, end);
        let running = end == End::Running;
        // Words the agent has not gone on from are its latest, and stand to be
        // read until it does.
        let read = |ix: usize| match running {
            true => matches!(items[ix], ChatItem::Agent(_)) && !left_behind(items, ix),
            false => held.contains(&ix),
        };
        let worked = (0..items.len())
            .rev()
            .find(|&ix| !aside(&items[ix]) && !read(ix));
        let (work, rest): (Vec<usize>, Vec<usize>) =
            (0..items.len()).partition(|&ix| !read(ix) && worked.is_some_and(|last| ix <= last));
        let id = |ix: usize| at(cycle.start + ix);
        CycleParts {
            began: began.map(at),
            work: work.into_iter().map(id).collect(),
            rest: rest.into_iter().map(id).collect(),
            state: match end {
                End::Running => CycleState::Running,
                End::Finished | End::Broken => CycleState::Over,
                End::Unknown => CycleState::Unknown,
            },
            // Counted once it is over: until then nothing says it.
            summary: match running {
                true => CycleSummary::default(),
                false => summary(began.map(|ix| &list[ix]), items, end, reply),
            },
            reply,
        }
    }
}

fn summary(began: Option<&ChatItem>, items: &[ChatItem], end: End, reply: Reply) -> CycleSummary {
    let ended = match (end, super::super::turn::ending(items)) {
        (End::Running, _) => None,
        (_, TurnEnding::Failed) => Some("failed"),
        (_, TurnEnding::Stopped) => Some("stopped"),
        (End::Broken, TurnEnding::Finished) => Some("cut off"),
        (End::Finished, _) if reply == Reply::None => Some("no final answer"),
        (End::Finished | End::Unknown, _) => None,
    };
    let all: Vec<&ChatItem> = items.iter().collect();
    let cards = || {
        items.iter().filter_map(|item| match item {
            ChatItem::Subagent(card) => Some(card.state),
            _ => None,
        })
    };
    CycleSummary {
        secs: match began {
            Some(ChatItem::User(user)) => user
                .sent_at
                .zip(user.completed_at)
                .map(|(sent, done)| done.saturating_sub(sent)),
            Some(ChatItem::Woke(woke)) => woke.secs,
            _ => None,
        },
        ended,
        steps: items
            .iter()
            .filter(|item| matches!(item, ChatItem::Tool(_)))
            .count(),
        files: crate::chat::steps::turn_changes(&all).map_or(0, |changes| changes.files.len()),
        tests: last_test(items),
        subagents: cards().count(),
        failed_subagents: cards()
            .filter(|state| *state == SubagentState::Failed)
            .count(),
    }
}

/// What can be said of the last test command among `items`, if anything can.
fn last_test(items: &[ChatItem]) -> Option<LastTest> {
    let test = |item: &ChatItem| match item {
        ChatItem::Tool(tool) => activity::presentation(tool).kind == ActivityKind::Test,
        _ => false,
    };
    let helped = |items: &[ChatItem]| {
        items
            .iter()
            .any(|item| matches!(item, ChatItem::Subagent(_)))
    };
    // It can have run them again since, or mended what they found.
    if helped(&items[items.iter().rposition(test)?..]) {
        return None;
    }
    let steps: Vec<&ToolItem> = items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Tool(tool) => Some(tool),
            _ => None,
        })
        .collect();
    let failed = |tool: &ToolItem| {
        tool.exit_code.is_some_and(|code| code != 0) || tool.call.status == ToolStatus::Failed
    };
    let passed = |tool: &ToolItem| tool.exit_code == Some(0);
    let tests: Vec<(usize, &ToolItem)> = steps
        .iter()
        .enumerate()
        .filter(|(_, tool)| activity::presentation(tool).kind == ActivityKind::Test)
        .map(|(at, tool)| (at, *tool))
        .collect();
    let &(last, tool) = tests.last()?;
    if failed(tool) {
        return Some(LastTest::Failed);
    }
    let made_good = |at: usize, broke: &ToolItem| {
        tests
            .iter()
            .any(|(later, tool)| *later > at && tool.call.title == broke.call.title && passed(tool))
    };
    let clean = passed(tool)
        && tests
            .iter()
            .all(|&(at, tool)| passed(tool) || (failed(tool) && made_good(at, tool)))
        // A subagent edits beside these steps, so one of them says nothing.
        && !helped(items)
        && !steps[last + 1..].iter().any(|tool| {
            activity::presentation(tool).kind == ActivityKind::Change
                || !tool.diff_summary.is_empty()
        });
    clean.then_some(LastTest::ExitedZero)
}

#[cfg(test)]
mod tests;
