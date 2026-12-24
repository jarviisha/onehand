//! How the transcript's items are planned into rows: turns closed, runs grouped.

use super::*;

/// What the reader has open: asked with what a thing does by itself, and
/// answered with their own choice once they made one.
pub trait Opened {
    /// A cluster's steps, by its first.
    fn cluster(&self, _anchor: TranscriptItemId, itself: bool) -> bool {
        itself
    }
    fn item(&self, _at: TranscriptItemId, itself: bool) -> bool {
        itself
    }
    /// The files a turn changed, by its prompt.
    fn turn(&self, _anchor: TranscriptItemId, itself: bool) -> bool {
        itself
    }
    /// A cycle's work, by what began the cycle.
    fn block(&self, _anchor: TranscriptItemId, itself: bool) -> bool {
        itself
    }
}

/// The rows of a turn's `items` in Compact: each cycle's work as one block,
/// and what it left to read under it.
///
/// A block is open while the agent works, and closes once it has answered.
/// One whose end nothing tells stays open, since nothing says it is over; and
/// so does one that ended without an answer, there being nothing under it to
/// read instead, until the next prompt goes out: `newest` while none has.
pub(super) fn plan_blocks(
    chat: &Chat,
    items: &[(TranscriptItemId, &ChatItem)],
    newest: bool,
    opened: &impl Opened,
) -> Vec<RunPlan> {
    use onehand_core::chat::{CycleState, Reply};
    let (Some((first, _)), Some((last, _))) = (items.first(), items.last()) else {
        return Vec::new();
    };
    let shown = |ids: &[TranscriptItemId]| -> Vec<(TranscriptItemId, &ChatItem)> {
        ids.iter()
            .filter_map(|&at| Some((at, item(chat, at)?)))
            .filter(|(_, item)| !is_pinned(item))
            .collect()
    };
    let mut out = Vec::new();
    for cycle in chat.cycles(*first, *last) {
        out.extend(plan_clusters(
            chat,
            &shown(cycle.began.as_slice()),
            false,
            opened,
        ));
        let (work, rest) = (shown(&cycle.work), shown(&cycle.rest));
        let blocked = !work.is_empty();
        if let Some((at, _)) = work.first() {
            let anchor = cycle.began.unwrap_or(*at);
            let going = cycle.state == CycleState::Running;
            let itself = going
                || cycle.state == CycleState::Unknown
                || (newest && cycle.reply != Reply::Answer);
            let open = opened.block(anchor, itself);
            out.push(RunPlan {
                members: work.iter().map(|(at, _)| *at).collect(),
                block: Some(BlockPlan {
                    anchor,
                    // Closed, it is a line, and nothing in it is worked out.
                    runs: match open {
                        true => plan_clusters(chat, &work, !rest.is_empty(), opened),
                        false => Vec::new(),
                    },
                    summary: cycle.summary,
                    going,
                }),
                open,
                kind: match open {
                    true => RunKind::Block,
                    false => RunKind::Compact,
                },
                ..RunPlan::default()
            });
        }
        out.extend(
            plan_clusters(chat, &rest, false, opened)
                .into_iter()
                .map(|run| RunPlan {
                    under_block: blocked,
                    ..run
                }),
        );
    }
    out
}

/// `addressed` split into its turns, a prompt opening each; what stands before
/// the first prompt is one too.
pub(super) fn turns_of(addressed: &[(TranscriptItemId, &ChatItem)]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut from = 0;
    for (at, (_, item)) in addressed.iter().enumerate() {
        if at > from && matches!(item, ChatItem::User(_)) {
            out.push(from..at);
            from = at;
        }
    }
    if from < addressed.len() {
        out.push(from..addressed.len());
    }
    out
}

/// What a turn's rows are a function of, as one number: every item's place,
/// kind and standing, and how much it holds, under the folds as they are.
///
/// Sizes stand for words and output. Those only ever grow, and the rows are
/// planned from what a step is and how it ended, never from what it printed.
pub(super) fn marked(turn: &[(TranscriptItemId, &ChatItem)], folds: u64) -> u64 {
    use onehand_core::acp::ToolContent;
    use std::hash::{Hash as _, Hasher as _};
    fn mark(item: &ChatItem, to: &mut std::hash::DefaultHasher) {
        std::mem::discriminant(item).hash(to);
        match item {
            ChatItem::User(user) => user.took().hash(to),
            ChatItem::Agent(md) => md.source.len().hash(to),
            ChatItem::Thought(thought) => (
                thought.is_running(),
                thought.elapsed_secs,
                thought.md.source.len(),
            )
                .hash(to),
            ChatItem::Tool(tool) => {
                std::mem::discriminant(&tool.call.kind).hash(to);
                std::mem::discriminant(&tool.call.status).hash(to);
                (&tool.call.title, &tool.call.description).hash(to);
                (tool.elapsed_secs, tool.exit_code, tool.opens_by_itself()).hash(to);
                tool.diff_summary.hash(to);
                for part in &tool.call.content {
                    match part {
                        ToolContent::Text(text) => text.len().hash(to),
                        ToolContent::Diff { path, old, new } => {
                            (path, old.as_ref().map(String::len), new.len()).hash(to)
                        }
                        ToolContent::Terminal(id) => id.hash(to),
                        ToolContent::Image(bytes) => bytes.len().hash(to),
                    }
                }
            }
            ChatItem::Plan(plan) => plan.entries.len().hash(to),
            ChatItem::Permission(card) => card.resolved.is_some().hash(to),
            ChatItem::Ask(card) => card.resolved.is_some().hash(to),
            ChatItem::Subagent(card) => {
                std::mem::discriminant(&card.state).hash(to);
                card.items.iter().for_each(|item| mark(item, to));
            }
            ChatItem::Notice { text, .. } => text.len().hash(to),
            ChatItem::Switched(_) | ChatItem::Woke(_) => {}
        }
    }
    let mut to = std::hash::DefaultHasher::new();
    folds.hash(&mut to);
    for (at, item) in turn {
        at.hash(&mut to);
        mark(item, &mut to);
    }
    to.finish()
}

/// The row closing a finished turn, if it wrote anything.
///
/// **Derived here and never stored.** The diffs it adds up are already in the
/// transcript and in the archive, so a summary written down beside them is a
/// second copy that can disagree with the first -- and `items.jsonl` is
/// appended to and never revisited, so a copy written at the end of a turn
/// could not be corrected if it ever did. Recomputing it is a walk of the
/// turn's own steps, which is work the cluster lines above it are already
/// doing.
///
/// **A cancelled turn still gets one.** What was written before the stop is on
/// disk exactly as if the turn had run to the end, and that is the moment a
/// reader most needs to be told which files those were.
///
/// **The last finished turn opens itself; every older one is a line.** The
/// block answers "what did that do to my tree", which is a question about the
/// turn that just ended -- and a conversation that kept every one of them open
/// would be a column of tables with the reading between them. Sending the next
/// prompt is what puts the one above away, which is the moment the reader
/// stopped asking.
///
/// **Which is why the fold is asked with its default in hand.** A reader who
/// decided about this block keeps that decision; one who never touched it
/// follows the rule above. Recorded the other way round -- a set of exceptions
/// to whatever the default happens to be -- the recorded fact changes meaning
/// when the default moves under it, and a block closed while it was newest
/// sprang open the moment the next prompt went out.
pub(super) fn closing(
    chat: &Chat,
    turn: &[(TranscriptItemId, &ChatItem)],
    newest: bool,
    opened: &impl Opened,
) -> Option<RunPlan> {
    let anchor = turn
        .first()
        .filter(|(_, item)| matches!(item, ChatItem::User(_)))
        .map(|(at, _)| *at)?;
    // Where the agent woke draws nothing, and is in no row's members.
    let body: Vec<TranscriptItemId> = turn
        .iter()
        .filter(|(_, item)| !matches!(item, ChatItem::Woke(_)))
        .map(|(at, _)| *at)
        .collect();
    let items: Vec<&ChatItem> = body.iter().filter_map(|&at| item(chat, at)).collect();
    onehand_core::chat::turn_changes(&items).map(|changes| RunPlan {
        changes: Some(ChangePlan {
            anchor,
            changes,
            body,
            opens_itself: newest,
        }),
        open: opened.turn(anchor, newest),
        kind: RunKind::Compact,
        ..RunPlan::default()
    })
}

/// The transcript as one addressed sequence: read-only history first, then the
/// live tail — minus whatever is currently pinned above the composer.
///
/// A card the agent is parked on is drawn once, where it can be answered
/// without scrolling to it. Filtering *after* the positions are handed out is
/// what keeps the ids stable: the answered card reappears at the place it
/// always had, rather than at the place it would have if it had never been
/// away.
pub(super) fn addressed(chat: &Chat) -> impl Iterator<Item = (TranscriptItemId, &ChatItem)> {
    chat.history
        .iter()
        .enumerate()
        .map(|(i, item)| (TranscriptItemId::History(i), item))
        .chain(
            chat.items
                .iter()
                .enumerate()
                .map(|(i, item)| (TranscriptItemId::Live(i), item)),
        )
        .filter(|(_, item)| !is_pinned(item))
}

/// Whether two runs at the same position draw the same row.
///
/// Everything that decides what the row *is*, which is what the list's cached
/// height is a measurement of. The group is left out because it is a function
/// of the members, and the summary is a function of their contents -- so a step
/// that settles inside a strip changes the summary and is caught there.
pub(super) fn draws_the_same(was: &RunPlan, now: &RunPlan) -> bool {
    was.members == now.members
        && was.open == now.open
        && was.kind == now.kind
        && was.strip.as_ref().map(|s| &s.summary) == now.strip.as_ref().map(|s| &s.summary)
        // **Compared in full, unlike a cluster's.** The two rows that carry no
        // members at all -- the line saying a turn is running and the line
        // saying what it wrote -- are otherwise indistinguishable from each
        // other and from every other empty run, so without this the list keeps
        // a one-line height for a row that has become a list of files.
        && was.changes.as_ref().map(|c| (c.anchor, &c.changes))
            == now.changes.as_ref().map(|c| (c.anchor, &c.changes))
        && was.block.as_ref().map(|b| (b.going, &b.summary))
            == now.block.as_ref().map(|b| (b.going, &b.summary))
}

/// Split a cluster into the stretches of one kind of work the frame lists.
pub(super) fn sections(chat: &Chat, members: &[TranscriptItemId]) -> Vec<Section> {
    let mut out: Vec<Vec<TranscriptItemId>> = Vec::new();
    let mut last: Option<ActivityGroup> = None;
    for &target in members {
        let group = item(chat, target).and_then(transcript::section_group);
        // `None` never extends: a step that stands on its own does so however
        // many of its kind are beside it, so two of them are two sections.
        match (group.is_some() && group == last, out.last_mut()) {
            (true, Some(run)) => run.push(target),
            _ => out.push(vec![target]),
        }
        last = group;
    }
    out.into_iter()
        .map(|members| {
            let bodies: Vec<&ChatItem> = members
                .iter()
                .copied()
                .filter_map(|t| item(chat, t))
                .collect();
            Section {
                group: bodies
                    .first()
                    .and_then(|item| transcript::section_group(item))
                    .unwrap_or(ActivityGroup::Other),
                summary: onehand_core::chat::section_summary(&bodies),
                outcome: run_outcome(&bodies),
                members,
            }
        })
        .collect()
}

/// Whether an item is a blocking card still waiting on the user, and so is
/// drawn above the composer rather than in the transcript.
pub fn is_pinned(item: &ChatItem) -> bool {
    match item {
        ChatItem::Permission(p) => p.resolved.is_none(),
        ChatItem::Ask(a) => a.resolved.is_none(),
        _ => false,
    }
}

/// Whether a run is the one-line record an answered permission or question
/// leaves, which the transcript gathers with its neighbours into one box.
pub fn is_record(chat: &Chat, run: &RunPlan) -> bool {
    run.strip.is_none()
        && run.changes.is_none()
        && run.block.is_none()
        && matches!(run.members.as_slice(), [target] if matches!(
            item(chat, *target),
            Some(ChatItem::Permission(p)) if p.resolved.is_some()
        ) || matches!(
            item(chat, *target),
            Some(ChatItem::Ask(a)) if a.resolved.is_some()
        ))
}

/// Where the list must redraw from, given the first run that changed: a
/// record draws its share of a box its neighbours decide the ends of, so the
/// record just above a divergence changes too, a record arriving under it
/// moving that box's foot.
pub(super) fn with_record_above(chat: &Chat, plan: &[Rc<RunPlan>], diverged: usize) -> usize {
    match diverged.checked_sub(1) {
        Some(above) if plan.get(above).is_some_and(|run| is_record(chat, run)) => above,
        _ => diverged,
    }
}

/// The cadence one un-folded item asks for.
///
/// A settled step nobody has opened is the same index entry a folded strip is —
/// it just happened to have no neighbour to fold with, and so is a closed
/// thought or the one line a settled question or grant leaves. Everything else
/// is read rather than scanned, including a failed tool: its status is the
/// reason to stop at it.
pub(super) fn single_kind(
    target: TranscriptItemId,
    item: &ChatItem,
    opened: &impl Opened,
) -> RunKind {
    let open = |at, itself| opened.item(at, itself);
    match item {
        ChatItem::User(_) => RunKind::Prompt,
        ChatItem::Tool(tool) => {
            let settled = !tool.call.status.is_running();
            if settled && !open(target, tool.opens_by_itself()) {
                RunKind::Compact
            } else {
                RunKind::Block
            }
        }
        ChatItem::Thought(thought) if !open(target, thought.is_running()) => RunKind::Compact,
        ChatItem::Permission(p) if p.resolved.is_some() && !open(target, false) => RunKind::Compact,
        ChatItem::Ask(a) if a.resolved.is_some() && !open(target, false) => RunKind::Compact,
        _ => RunKind::Block,
    }
}

/// The runs that change height where they stand: those holding a subagent
/// card (every one when `all`, else only a card still working), and those
/// holding a step still running.
///
/// **A running step is one of them, wherever it sits.** It is open while it
/// runs and its output arrives into it, and an agent that hands work off
/// writes on below it meanwhile, so it is not the tail and nothing about its
/// run's plan moves as it grows. So is an open block still worked in, which
/// takes thoughts and steps in place.
pub(super) fn card_runs(chat: &Chat, plan: &[Rc<RunPlan>], all: bool) -> Vec<usize> {
    use onehand_core::acp::ToolStatus;
    plan.iter()
        .enumerate()
        .filter(|(_, run)| {
            let block = run.block.as_ref();
            if block.is_some_and(|block| run.open && (all || block.going)) {
                return true;
            }
            // A closed block is one line, whatever goes on in it.
            block.is_none()
                && run.members.iter().any(|t| match item(chat, *t) {
                    Some(ChatItem::Subagent(card)) => {
                        all || card.state == onehand_core::chat::SubagentState::Working
                    }
                    Some(ChatItem::Tool(step)) => matches!(
                        step.call.status,
                        ToolStatus::Pending | ToolStatus::InProgress
                    ),
                    _ => false,
                })
        })
        .map(|(ix, _)| ix)
        .collect()
}

/// The item an id addresses.
///
/// A direct index into whichever of the two collections the id names. It used
/// to be a linear search through the whole addressed sequence, run once per
/// member of every activity run and once per frame -- quadratic in the length
/// of the conversation, for a lookup the id already answers.
pub fn item(chat: &Chat, target: TranscriptItemId) -> Option<&ChatItem> {
    match target {
        TranscriptItemId::History(i) => chat.history.get(i),
        TranscriptItemId::Live(i) => chat.items.get(i),
        TranscriptItemId::InCard { .. } => chat.item_at(target),
    }
}
