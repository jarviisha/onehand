//! What the transcript looks like on screen: the run layout the virtual list
//! draws, and the list's own scroll and measurement state.
//!
//! These two are one thing wearing two names. The list draws *runs*, not items,
//! so its item count is the run count — while everything that wants to be
//! *taken* somewhere names an item, and getting there means knowing which run
//! holds it. Kept apart, the pairing was implicit: a plan on the pane and a
//! scroll position on the session, made to line up by the order two calls
//! happened in, with nothing on either side able to turn an item into a row.

use super::transcript;
use gpui::{App, FollowMode, ListAlignment, ListOffset, ListState, Pixels, Window, px};
use onehand_core::chat::{
    ActivityGroup, Chat, ChatItem, Cluster, CycleSummary, Earlier, PromptPlace, RunOutcome,
    TranscriptItemId, cluster_summary, clusters, run_outcome,
};
use onehand_core::config::TranscriptView;

mod marks;
mod plan;
use plan::*;
pub use plan::{Opened, is_record, item};
use std::rc::Rc;

/// How far below a row's top still counts as resting on it: under a pixel is
/// the list's own rounding, not a reader's scroll.
const AT_REST_SLACK: Pixels = px(1.);
/// How far past the viewport the list lays rows out ahead of a scroll, so a
/// wheel notch lands on rows already measured.
///
/// At least what a block can lose as it closes, which is its ceiling, at the
/// largest zoom: what slides in from above must have been measured for the
/// words under the block to stay where they are. A list is made with this once
/// and the zoom changes after, so it is the largest from the start.
const OVERDRAW: Pixels = px(850.);
/// How much of the list the padding under the last run always leaves for rows,
/// so the list still paints them; any row is taller.
const ROW_SPACE: Pixels = px(1.);

/// One cluster of activity: the muted line, and what is under it once opened.
///
/// **Worked out at plan time, where the members are already in hand**, and not
/// at draw time — the sentence, the outcome and every child line are walks over
/// the same list, and a row asking for them per frame is that list walked once
/// per frame for an answer the plan was standing next to. The plan is rebuilt
/// only when the transcript or a fold actually changes.
#[derive(Clone)]
pub struct ActivityPlan {
    /// The one sentence the collapsed line says.
    ///
    /// **And the whole of what that line is drawn from.** The cluster used to
    /// carry a run outcome beside this, for a status mark at the head of the
    /// line -- and with the mark gone there was nothing left reading it: what
    /// went wrong is a count, and the count is in here.
    pub summary: onehand_core::chat::ClusterSummary,
    /// The rows inside the frame, grouped by the kind of work they were.
    pub sections: Vec<Section>,
    /// Whether it is still being added to: a step of it runs, or it is the
    /// last thing in a turn or a subagent that is still at work.
    pub going: bool,
}

/// A stretch of one cluster's members that were the same kind of work.
///
/// **Only the opened frame reads these.** The cluster's own line names kinds in
/// its sentence and carries the status in its mark, so it needs no grouping;
/// what still does is the list under it, which is read as a list of things the
/// agent did and groups the repetitive ones.
#[derive(Clone)]
pub struct Section {
    pub group: ActivityGroup,
    pub members: Vec<TranscriptItemId>,
    /// Counts, for the row standing for the section where it has more than one
    /// member.
    pub summary: String,
    pub outcome: RunOutcome,
}

/// What cadence a run asks of the run above it.
///
/// Decided here rather than at draw time because the space between two runs is
/// a property of the **boundary**, not of either side: to give one number to a
/// boundary, the lower run has to be able to see what the upper one was.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RunKind {
    /// A user prompt — the head of a turn.
    Prompt,
    /// An index entry: a folded activity strip, or a settled step nobody has
    /// opened.
    Compact,
    /// Prose, a card, an opened strip — anything read rather than scanned.
    #[default]
    Block,
}

/// One drawable run: either a single transcript item, or a folded stretch of
/// quiet steps.
#[derive(Default)]
pub struct RunPlan {
    pub members: Vec<TranscriptItemId>,
    /// `Some` when this run draws as one row standing for several steps.
    pub strip: Option<ActivityPlan>,
    /// `Some` on the row closing a finished turn, which stands for no item at
    /// all: it is what the turn *did*, read back out of the steps above it.
    pub changes: Option<ChangePlan>,
    /// `Some` when this run is a cycle's whole work in one block.
    pub block: Option<BlockPlan>,
    /// `Some` on the first row while messages before it are still on disk.
    pub earlier: Option<Earlier>,
    /// Whether it stands under such a block, whose line already says how long
    /// the cycle took.
    pub under_block: bool,
    pub open: bool,
    pub kind: RunKind,
}

/// A cycle's work as Compact draws it: a line, and under it while it is open
/// every row of what the agent did, in one box.
pub struct BlockPlan {
    /// What began the cycle, which its fold and its scroll are kept by; its
    /// first item where the transcript opens in the middle of one.
    pub anchor: TranscriptItemId,
    /// What it holds, planned as the conversation is. Empty while closed.
    pub runs: Vec<RunPlan>,
    pub summary: CycleSummary,
    /// Whether the agent is still at it.
    pub going: bool,
}

/// What a finished turn wrote, and the prompt it hangs off.
///
/// **Keyed by the prompt that began the turn**, and folded through the same
/// set an activity cluster is. A prompt is a run of its own and never a
/// cluster's anchor, so the two uses of that set cannot collide -- and a
/// fourth fold set for one row would be a fourth place to reconcile whenever
/// a conversation is rebuilt.
pub struct ChangePlan {
    pub anchor: TranscriptItemId,
    pub changes: onehand_core::chat::TurnChanges,
    /// What this block does if nobody has said otherwise -- true only for the
    /// last finished turn. Carried so the toggle knows which way "untouched"
    /// currently points, and so the renderer does not have to work it out
    /// again from a plan it cannot see the rest of.
    pub opens_itself: bool,
    /// The turn's own items, so a file row opened later can be diffed without
    /// the whole conversation being diffed now.
    pub body: Vec<TranscriptItemId>,
}

/// One turn's rows, and what they were planned from. `None` for the last turn,
/// which is planned anew whatever it holds.
struct Planned {
    from: Option<u64>,
    runs: Vec<Rc<RunPlan>>,
}

impl RunPlan {
    /// What this run *begins* with, which is what decides the space above it.
    ///
    /// **A run has two ends and they are not always the same kind.** An opened
    /// activity group is a block's worth of reading, so the run after it takes
    /// a block's gap — but it still *starts* with the index row it started with
    /// when it was closed, and the boundary above that row has not changed.
    /// Read from the whole run instead, opening a group tripled the gap over
    /// its own header: the row moved down under the pointer that had just
    /// clicked it, and the list shifted for a reason nothing on screen
    /// explained.
    pub fn head_kind(&self) -> RunKind {
        match self.strip.is_some() || self.block.is_some() {
            true => RunKind::Compact,
            false => self.kind,
        }
    }

    /// What this run *ends* with, which is what decides the space below it.
    pub fn tail_kind(&self) -> RunKind {
        self.kind
    }
}

/// The two edges a held prompt is measured against: where the transcript's
/// first row lands, and how much of its foot the floating composer covers.
///
/// Given by the pane because both are the pane's numbers — the list's own top
/// padding, and the height the composer overlay measured last frame — and the
/// hold has to end at the exact point the answer stops fitting between them.
#[derive(Clone, Copy)]
pub struct TopRoom {
    pub head: Pixels,
    pub floor: Pixels,
}

/// How much room the list leaves under its last row.
///
/// **The clip comes off once, and only off the answer that has not already had
/// it taken off.** `measured` is read from the list's own viewport, which *is*
/// the clipped box — so subtracting `cut` from it again left the list that much
/// short of the padding a scroll to the tail needs. It never came to rest, so
/// the prompt stayed held and the jump-to-latest pill appeared on every turn.
/// `floor` is a constant that has never heard of the clip, so there the
/// subtraction is right.
///
/// Split out from [`Viewport::tail_room`] because that reads a `ListState`,
/// which cannot be built without a window — and the arithmetic is the whole of
/// what went wrong.
fn room_for(floor: Pixels, cut: Pixels, measured: Option<Pixels>) -> Pixels {
    let bare = (floor - cut).max(Pixels::ZERO);
    measured.map_or(bare, |measured| measured.max(bare))
}

/// Past the last row of `state`.
fn tail(state: &ListState) -> ListOffset {
    ListOffset {
        item_ix: state.item_count(),
        offset_in_item: px(0.),
    }
}

/// The start of row `ix`.
fn start_of(ix: usize) -> ListOffset {
    ListOffset {
        item_ix: ix,
        offset_in_item: px(0.),
    }
}

/// The height from the top of row `ix` to the bottom of the lowest row the
/// list has measured, the list left at `ix`.
///
/// **The lowest measured one, not the last one.** A list measures the rows
/// around its viewport and nothing else, and it forgets every measurement it
/// holds whenever the run count changes -- which a turn does to itself, since
/// finished steps fold into one strip as they settle.
fn from_down(state: &ListState, ix: usize) -> Option<Pixels> {
    state.scroll_to(start_of(ix));
    let top = state.bounds_for_item(ix)?.top();
    let last = (ix..state.item_count())
        .rev()
        .find_map(|ix| state.bounds_for_item(ix))?;
    Some(last.bottom() - top)
}

/// How far down from the start `place` is, the list left there.
fn offset_of(state: &ListState, place: ListOffset) -> Pixels {
    state.scroll_to(place);
    -state.scroll_px_offset_for_scrollbar().y
}

/// The padding under the last run, kept short of filling the list.
///
/// **A list whose padding fills it paints no row at all**: it only draws its
/// items while its height exceeds the padding at both ends, so the room under
/// a held prompt is not merely empty space to scroll into. A whole panel's
/// worth of it — the room asked for before a turn has been measured — or a
/// measured room plus the cards pinned over the composer blanked the whole
/// transcript, a frame at a time while a turn's steps folded, and for good
/// when it settled that way. A pixel short of the panel still holds a prompt
/// at the top, since any row is taller than that.
///
/// A list that has not measured itself yet (`well` of zero) is left alone.
pub fn paintable_pad(pad: Pixels, well: Pixels, head: Pixels) -> Pixels {
    if well <= Pixels::ZERO {
        return pad;
    }
    pad.min((well - head - ROW_SPACE).max(Pixels::ZERO))
}

/// A row being kept where it stands: a prompt at the top of the panel while
/// its answer arrives, or the words under a block that closed by itself.
struct Hold {
    row: TranscriptItemId,
    /// How far down the panel it is kept; `None` for a prompt, at the top.
    ///
    /// Kept there by the room under it alone, which ends the transcript right
    /// where the row stands in its place: with more above it than the panel
    /// has room for, or with less, when empty room is left over it.
    at: Option<Pixels>,
    /// The list has not been told about this position yet.
    ///
    /// A prompt is spotted while the layout is being rebuilt, one call before
    /// the list has been told how many runs there now are — and a list asked to
    /// scroll to a row it does not know about clamps the request to the last
    /// row it does.
    pending: bool,
    /// The reader has taken the scroll position over.
    ///
    /// **What ends here is the scroll, not the layout.** The room under the turn
    /// stays exactly the size it was, because taking it away under somebody who
    /// has just scrolled is the one thing that moves the conversation while it
    /// is being read — and moving it is what they scrolled to stop.
    reading: bool,
    /// The room the turn is asking for, or a whole panel's worth until the turn
    /// has been measured once.
    ///
    /// Kept rather than worked out afresh each frame: it can only be measured
    /// on a frame the list is not chasing its own tail, and a frame that cannot
    /// measure has to leave the transcript exactly where it is instead of
    /// guessing.
    room: Option<Pixels>,
    /// The reader went to this prompt, rather than its being just sent: it
    /// stays at the top however much comes to stand under it, until they
    /// scroll.
    chosen: bool,
    /// What stands under a chosen prompt fills the panel, so its place is no
    /// longer the end of the conversation.
    filled: bool,
}

/// One session's view of its transcript.
#[derive(Default)]
pub struct Viewport {
    /// The run layout the list is currently drawing.
    ///
    /// `gpui::list` renders items lazily, *after* `render` has returned, so the
    /// closure it calls cannot borrow anything from this frame -- the plan has
    /// to be owned state it can read back through the entity.
    plan: Vec<Rc<RunPlan>>,
    /// The turns of that plan as they were planned, by what each was planned
    /// from: one nothing in has moved is not planned again.
    turns: Vec<Planned>,
    /// What the plan was built from, so a frame that changed none of it can
    /// keep the plan it already has.
    planned: Option<PlanKey>,
    /// Scroll + measurement state, and how many runs it was last told about.
    ///
    /// Beside the plan rather than a field away, because every use of one is a
    /// use of the other: the count the list is spliced or reset to is the
    /// plan's length, and a plan belonging to one session with a scroll
    /// position belonging to another draws the right rows in the wrong place.
    list: Option<(ListState, usize)>,
    /// The first run whose drawing changed in the last replan.
    ///
    /// A turn folds its settled steps into one strip as it goes, so the run
    /// count *shrinks* mid-turn — and a shrink used to reset the list whole.
    /// That throws away every measured row height and the scroll position on
    /// every tool that finishes: the transcript jumps, the frame hitches while
    /// the rows above are measured again, and the way-back pill flickers as the
    /// anchor lands at the tail for one frame. The fold happens at the tail, so
    /// naming where the plan actually diverged is what lets everything above it
    /// be left alone.
    changed_from: usize,
    /// Whether the list has been told to report its scrolling yet.
    ///
    /// The state is built lazily, on the first frame that draws a transcript,
    /// so the handler cannot be installed where the viewport is created -- and
    /// installing it every frame would replace the closure on each render.
    scroll_hooked: bool,
    /// The prompt held at the top of the panel, while one is.
    hold: Option<Hold>,
    /// A block that closed by itself in the last replan, and how much height
    /// it lost.
    closing: Option<(TranscriptItemId, Pixels)>,
    /// Room over the first row, where a block closed with less over the view
    /// than it lost: what is read under it stays, and the room goes with the
    /// next prompt.
    lift: Pixels,
    /// The room the list last laid that row out with.
    lift_told: Pixels,
    /// The list's padding, over and under its rows together.
    pad: Pixels,
    /// How much of the list's foot the composer and its cards lie over.
    covered: Pixels,
    /// The newest prompt the layout has drawn, which is how the next one is
    /// spotted.
    ///
    /// The prompt's identity rather than a count: a turn adds items on both
    /// sides of it, so "how many prompts are there" answers the question a beat
    /// late on a transcript that also loses rows -- a blocking card leaves the
    /// list while it waits for an answer and comes back once it has one.
    newest_prompt: Option<TranscriptItemId>,
    /// The prompts of that layout, oldest first.
    prompts: Vec<PromptPlace>,
    /// The block that closed by itself in the last replan, until its owner has
    /// said how much height that took: what its box is known by, and its first
    /// item.
    folded: Option<(TranscriptItemId, TranscriptItemId)>,
    /// Where the reader was at the first replan since the list was last told.
    reading: Option<Reading>,
    /// The view was switched, or earlier messages read in, since the list was
    /// last told, so every row may be
    /// another.
    switched: bool,
    /// The runs holding a working subagent card or a running step at the last
    /// replan.
    working_cards: Vec<usize>,
    /// Runs holding a subagent card or a running step, to measure again on
    /// the next frame.
    ///
    /// **Both change height in place, anywhere in the transcript**: a card's
    /// steps and a step's output arrive while the parent's own blocks follow
    /// them, and a card folds when it ends and opens on a press. Their run
    /// draws the same to the plan all the while, so nothing else would tell
    /// the list.
    card_remeasure: Vec<usize>,
}

/// Everything the run layout is a function of.
///
/// The revision alone would do, and the two lengths are here anyway. They cost
/// two comparisons and they are the backstop: the revision is bumped by hand in
/// the model, and the failure mode of forgetting one is a row that never
/// appears. Anything that *adds* an item moves a length too, so the two of them
/// together fail safe.
#[derive(Clone, Copy, PartialEq, Eq)]
struct PlanKey {
    revision: u64,
    history: usize,
    /// Where the conversation is loaded from.
    first: usize,
    items: usize,
    /// Every fold toggled, an item's or a group's: one counter, since the
    /// plan reads both.
    folds: u64,
    view: TranscriptView,
    /// Whether a turn is in flight. It is also a cheap invalidation boundary:
    /// integrations can settle their final tool status immediately before
    /// clearing `busy`, without adding another transcript item.
    busy: bool,
    /// Whether the agent is writing with no turn open, for the same reason:
    /// silence alone ends that.
    by_itself: bool,
}

/// Group `addressed` into the runs the transcript draws: a cluster of steps as
/// one strip, everything else a run of its own. The conversation's and a
/// subagent's float are planned by this one rule.
fn plan_clusters(
    chat: &Chat,
    addressed: &[(TranscriptItemId, &ChatItem)],
    // Whether the agent has written on after the last of these.
    followed: bool,
    opened: &impl Opened,
) -> Vec<RunPlan> {
    clusters(addressed)
        .into_iter()
        .map(|run| match run {
            Cluster::Single(target) => RunPlan {
                members: vec![target],
                open: true,
                kind: item(chat, target)
                    .map_or(RunKind::Block, |it| single_kind(target, it, opened)),
                ..RunPlan::default()
            },
            Cluster::Activity { members } => {
                let anchor = members[0];
                let bodies: Vec<&ChatItem> = members
                    .iter()
                    .copied()
                    .filter_map(|t| item(chat, t))
                    .collect();

                let summary = cluster_summary(&bodies, &chat.root);
                // **Open while it is worked on, closed once the agent writes
                // on or stops**, until the reader opens or closes it
                // themselves. Not only while a step runs: between two of them
                // the next one lands here, and a block that closed for that
                // moment took what was being read with it.
                let last = addressed.last().map(|(last, _)| last);
                let going = summary.running.is_some()
                    || (!followed && members.last() == last && chat.worked_on_now(anchor));
                let open = opened.cluster(anchor, going);
                RunPlan {
                    strip: Some(ActivityPlan {
                        summary,
                        sections: sections(chat, &members),
                        going,
                    }),
                    open,
                    members,
                    // Folded it is one muted line; opened it is a frame with
                    // every step it holds in it.
                    kind: if open {
                        RunKind::Block
                    } else {
                        RunKind::Compact
                    },
                    ..RunPlan::default()
                }
            }
        })
        .collect()
}

/// The runs of subagent card `key`'s own items, planned as the conversation's
/// are, for the float that shows it. Empty when the card is gone.
pub fn card_runs(chat: &Chat, key: u64, opened: &impl Opened) -> Vec<RunPlan> {
    let Some(card) = chat.card(key) else {
        return Vec::new();
    };
    let addressed: Vec<(TranscriptItemId, &ChatItem)> = card
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| (TranscriptItemId::InCard { card: key, index }, item))
        .collect();
    plan_clusters(chat, &addressed, false, opened)
}

/// What one row of a box of steps is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RowPart {
    /// A run: a cluster's line, or the item that is one by itself.
    Run,
    /// A section of the run's cluster, by its count: the one step it is, or
    /// the line standing for several.
    Section(usize),
    /// A step of an open section of several: the section's count, then its
    /// own in it.
    Step(usize, usize),
}

/// The rows a box of steps scrolls through. Each step an open section holds
/// is one, so a box that bounds its rows bounds all it draws.
#[derive(Default)]
pub struct StepRows {
    /// Each row's run, by its count, and which part of it the row is.
    pub rows: Vec<(usize, RowPart)>,
    /// Each row's place, rising: where its item stands in the transcript. It
    /// stays the row's own as clusters and sections open, close and merge
    /// around it.
    pub places: Vec<usize>,
    /// The place of what arrives next.
    pub end: usize,
}

impl StepRows {
    /// A cluster's line, a section's row and a step may start on one item,
    /// and stand in that order.
    const DEPTHS: usize = 3;

    fn place(target: TranscriptItemId, depth: usize) -> usize {
        // What is read back comes before all that is live.
        let from = match target {
            TranscriptItemId::Live(_) => usize::MAX / 2,
            TranscriptItemId::History(_) | TranscriptItemId::InCard { .. } => 0,
        };
        from + target.index() * Self::DEPTHS + depth
    }

    fn push(&mut self, run: usize, part: RowPart, at: TranscriptItemId) {
        let depth = match part {
            RowPart::Run => 0,
            RowPart::Section(_) => 1,
            RowPart::Step(..) => 2,
        };
        self.rows.push((run, part));
        self.places.push(Self::place(at, depth));
    }

    fn sections(
        &mut self,
        run: usize,
        strip: &ActivityPlan,
        section_open: &impl Fn(TranscriptItemId) -> bool,
    ) {
        for (ix, section) in strip.sections.iter().enumerate() {
            let anchor = section.members[0];
            self.push(run, RowPart::Section(ix), anchor);
            if section.members.len() > 1 && section_open(anchor) {
                for (step, at) in section.members.iter().enumerate() {
                    self.push(run, RowPart::Step(ix, step), *at);
                }
            }
        }
    }

    /// The rows under a cluster's line, in a box of its own.
    pub fn of_cluster(
        strip: &ActivityPlan,
        section_open: impl Fn(TranscriptItemId) -> bool,
    ) -> Self {
        let mut rows = Self::default();
        rows.sections(0, strip, &section_open);
        let last = strip.sections.last().and_then(|last| last.members.last());
        rows.end = last.map_or(0, |last| Self::place(*last, Self::DEPTHS));
        rows
    }

    /// The rows of subagent card `card`, of `items` items: its `runs`, an open
    /// cluster's rows under its line.
    pub fn of_card(
        card: u64,
        items: usize,
        runs: &[RunPlan],
        section_open: impl Fn(TranscriptItemId) -> bool,
    ) -> Self {
        let end = Self::place(TranscriptItemId::InCard { card, index: items }, 0);
        Self::of_runs(end, runs, section_open)
    }

    /// The rows of `block`, whose items are `members`.
    pub fn of_block(
        block: &BlockPlan,
        members: &[TranscriptItemId],
        section_open: impl Fn(TranscriptItemId) -> bool,
    ) -> Self {
        let last = members.last();
        let end = last.map_or(0, |last| Self::place(*last, Self::DEPTHS));
        Self::of_runs(end, &block.runs, section_open)
    }

    fn of_runs(
        end: usize,
        runs: &[RunPlan],
        section_open: impl Fn(TranscriptItemId) -> bool,
    ) -> Self {
        let mut rows = Self {
            end,
            ..Self::default()
        };
        for (ix, run) in runs.iter().enumerate() {
            rows.push(ix, RowPart::Run, run.members[0]);
            if let Some(strip) = run.strip.as_ref().filter(|_| run.open) {
                rows.sections(ix, strip, &section_open);
            }
        }
        rows
    }
}

/// What a row is known by from one plan to the next.
#[derive(Clone, Copy, PartialEq)]
enum RowKey {
    /// By its first item.
    Items(TranscriptItemId),
    Block(TranscriptItemId),
    Changes(TranscriptItemId),
}

impl RowKey {
    /// None for the line that says a turn is running.
    fn of(run: &RunPlan) -> Option<Self> {
        match (&run.block, &run.changes) {
            (Some(block), _) => Some(Self::Block(block.anchor)),
            (_, Some(changes)) => Some(Self::Changes(changes.anchor)),
            _ => run.members.first().copied().map(Self::Items),
        }
    }
}

/// Where a reader is: the row the view starts in, and how far into it.
#[derive(Clone, Copy)]
struct Reading {
    row: RowKey,
    /// An item to be found by where the row itself is gone.
    item: TranscriptItemId,
    offset: Pixels,
}

/// The block open in `was` and closed in `now`, by its anchor and its first
/// item.
fn folded(
    was: &[Rc<RunPlan>],
    now: &[Rc<RunPlan>],
) -> Option<(TranscriptItemId, TranscriptItemId)> {
    fn blocks(
        plan: &[Rc<RunPlan>],
        open: bool,
    ) -> impl Iterator<Item = (&RunPlan, TranscriptItemId)> {
        plan.iter()
            .rev()
            .filter(move |run| run.open == open)
            .filter_map(|run| Some((run.as_ref(), run.block.as_ref()?.anchor)))
    }
    // Not the last one open: a turn split by a prompt of the agent's own can
    // leave its last part open as an earlier one closes.
    let open: Vec<_> = blocks(was, true).map(|(_, anchor)| anchor).collect();
    let (run, anchor) = blocks(now, false).find(|(_, anchor)| open.contains(anchor))?;
    Some((anchor, *run.members.first()?))
}

impl Viewport {
    /// Rebuild the run layout for `chat`, unless nothing it depends on has
    /// moved.
    ///
    /// Worth the bookkeeping because `render` runs for reasons that have
    /// nothing to do with the conversation -- a hover, a keystroke in the
    /// composer, a panel resize -- and each of those used to walk the whole
    /// transcript, group it into runs and build a summary string per run.
    ///
    /// The fold state arrives as a question rather than as the session that
    /// holds it: the projection needs one bit per activity run and nothing else
    /// about a session, and taking only what it needs is what lets the run
    /// layout be tested without opening a window.
    pub fn replan(&mut self, chat: &Chat, view: TranscriptView, folds: u64, opened: &impl Opened) {
        let key = PlanKey {
            revision: chat.revision(),
            history: chat.history.len(),
            first: chat.first(),
            items: chat.items.len(),
            folds,
            view,
            busy: chat.busy,
            by_itself: chat.writing_by_itself(),
        };
        if self.planned == Some(key) {
            return;
        }
        let refold = self.planned.is_some_and(|was| was.folds != folds);
        // Earlier messages read in move every row, as another view does.
        let switched = (self.planned).is_some_and(|was| was.view != view || was.first != key.first);
        if self.reading.is_none() {
            self.reading = self.place_read();
        }
        if switched {
            self.turns.clear();
            // The first row holds the room, which goes.
            let first = self.list_top_row() == Some(0);
            if let Some(reading) = self.reading.as_mut().filter(|_| first) {
                reading.offset = (reading.offset - self.lift).max(px(0.));
            }
            self.lift = px(0.);
            self.switched = true;
        }
        // Whether this session has ever been laid out. A transcript adopted
        // from an archive arrives whole, and its last question is not a
        // question just asked: opening a conversation belongs at its end.
        let first = self.planned.is_none();
        self.planned = Some(key);
        self.prompts = chat.prompts();
        let addressed: Vec<(TranscriptItemId, &ChatItem)> = addressed(chat).collect();

        // **A turn that is still going gets a row of its own, at the end.**
        // Empty members and no strip is what marks it: the renderer draws its
        // own line there rather than any transcript item, because there is no
        // item -- the thing being reported is the turn itself. It is a row
        // rather than something floating over the composer so that it sits
        // where the next block will appear, in the same reading column; the
        // cost is that scrolling up takes it off screen, which is the trade
        // taken deliberately. `busy` is already part of the key above, so the
        // row arrives and leaves with the turn and nothing else invalidates
        // for it.
        let going = || {
            Rc::new(RunPlan {
                open: true,
                kind: RunKind::Compact,
                ..RunPlan::default()
            })
        };
        // Turn by turn, the last always anew: it is the one written into, and
        // what opens by itself in it is decided by its being the last. So is
        // every one since the prompt being worked on, which the agent can have
        // split with prompts of its own: they end together.
        let mut before = std::mem::take(&mut self.turns).into_iter();
        let turns = turns_of(&addressed);
        let last = turns.len().saturating_sub(1);
        let sent = |turn: &std::ops::Range<usize>| match addressed[turn.start].1 {
            ChatItem::User(user) => user.is_sent(),
            _ => false,
        };
        let worked_on = match chat.busy {
            true => turns.iter().rposition(sent).unwrap_or(last),
            false => last,
        };
        let mut plan: Vec<Rc<RunPlan>> = Vec::new();
        plan.extend(chat.earlier().map(|earlier| {
            Rc::new(RunPlan {
                earlier: Some(earlier),
                kind: RunKind::Compact,
                ..RunPlan::default()
            })
        }));
        for (at, turn) in turns.into_iter().enumerate() {
            let turn = &addressed[turn];
            let from = (at < worked_on).then(|| marked(turn, folds));
            let was = before.next();
            let planned = match was.filter(|was| from.is_some() && was.from == from) {
                Some(was) => was,
                None => {
                    let newest = at == last;
                    let mut runs = match view {
                        TranscriptView::Compact => plan_blocks(chat, turn, newest, opened),
                        TranscriptView::Detailed => plan_clusters(chat, turn, false, opened),
                    };
                    runs.extend(match newest && chat.busy {
                        true => None,
                        false => closing(chat, turn, newest, opened),
                    });
                    Planned {
                        from,
                        runs: runs.into_iter().map(Rc::new).collect(),
                    }
                }
            };
            plan.extend(planned.runs.iter().cloned());
            self.turns.push(planned);
        }
        if chat.busy {
            plan.push(going());
        }

        // **Accumulated, never overwritten.** A replan can find a divergence the
        // list is not told about in the same breath -- a lone step settling
        // turns its run from a card into an index row without changing how many
        // runs there are -- and that row stays stale until something else moves
        // the count. Written fresh each time, the later replan's answer painted
        // over the earlier one and the splice began past the row that had
        // actually changed, leaving the list holding a tall card's height for a
        // row now one line high.
        let diverged = self
            .plan
            .iter()
            .zip(plan.iter())
            .position(|(was, now)| !Rc::ptr_eq(was, now) && !draws_the_same(was, now))
            .unwrap_or_else(|| self.plan.len().min(plan.len()));
        let diverged = with_record_above(chat, &plan, diverged);
        self.changed_from = self.changed_from.min(diverged);
        let before = std::mem::replace(&mut self.plan, plan);

        // A card that ends is measured once more, folded, so the runs working
        // last time are taken too; a fold toggled may have been a card's.
        let working = plan::card_runs(chat, &self.plan, false);
        self.card_remeasure.extend(match refold {
            true => plan::card_runs(chat, &self.plan, true),
            false => working.clone(),
        });
        self.card_remeasure
            .extend(std::mem::replace(&mut self.working_cards, working));

        let newest = self
            .plan
            .iter()
            .rev()
            .find(|run| run.kind == RunKind::Prompt)
            .map(|run| run.members[0]);
        // A new prompt takes the top, and a fold or another view is the
        // reader's own doing: only what closed under them is made up for.
        if newest == self.newest_prompt && !refold && !switched {
            self.folded = folded(&before, &self.plan);
        }
        if newest != self.newest_prompt {
            self.newest_prompt = newest;
            if let Some(prompt) = newest.filter(|_| !first) {
                self.reading = None;
                self.lift = px(0.);
                self.hold = Some(Hold {
                    row: prompt,
                    at: None,
                    pending: true,
                    reading: false,
                    room: None,
                    chosen: false,
                    filled: false,
                });
            }
        }
    }

    /// Have the list report its scrolling, once.
    ///
    /// **Scrolling is the one change to the transcript that comes from outside
    /// the entity.** A `gpui::list` owns its own scroll offset and changes it
    /// without telling anybody, so nothing derived from where the list is
    /// sitting can be drawn correctly without asking it to say so — the
    /// jump-to-the-latest pill is exactly that, and it only appeared once some
    /// *other* change happened to redraw the pane. A keystroke, an arriving
    /// event, anything at all; scrolling alone was the one thing that did not
    /// bring it back.
    pub fn hook_scroll(
        &mut self,
        handler: impl FnMut(&gpui::ListScrollEvent, &mut Window, &mut App) + 'static,
    ) {
        let Some((state, _)) = &self.list else {
            return;
        };
        if self.scroll_hooked {
            return;
        }
        state.set_scroll_handler(handler);
        self.scroll_hooked = true;
    }

    pub fn run(&self, ix: usize) -> Option<&RunPlan> {
        self.plan.get(ix).map(Rc::as_ref)
    }

    /// The cadence of the run above `ix`, or `None` at the top of the
    /// transcript.
    pub fn kind_before(&self, ix: usize) -> Option<RunKind> {
        self.plan.get(ix.checked_sub(1)?).map(|run| run.tail_kind())
    }

    /// Whether a prompt is being held at the top of the panel *and* the view is
    /// resting on it.
    ///
    /// The second half is what the jump-to-the-latest control asks: a reader
    /// sitting on the held question has not scrolled anywhere and needs no way
    /// back, but one who has scrolled off it does — and it takes them to the
    /// held question, which is where the latest activity is arriving.
    pub fn holding(&self) -> bool {
        self.hold.as_ref().is_some_and(|hold| !hold.reading)
    }

    /// Whether the held row is where the latest activity is: not once a prompt
    /// gone back to has more under it than the panel shows.
    pub fn holding_latest(&self) -> bool {
        self.hold
            .as_ref()
            .is_some_and(|hold| !hold.reading && !hold.filled)
    }

    /// The empty space the transcript keeps under its last run.
    ///
    /// Ordinarily the composer's floor, so the final row rests clear of a card
    /// floating over it. While a prompt is held at the top it is a whole
    /// panel's worth, and **that is what makes the hold possible at all**: a
    /// list aligned to its bottom pulls its content back down the moment that
    /// content stops filling the view, so a question with nothing under it yet
    /// can only sit at the top of the panel if something scrollable is standing
    /// under it. Padding draws nothing, so the room costs the reader nothing to
    /// look at, and it is gone the frame the answer is long enough to hold the
    /// position by itself.
    /// `cut` is what the transcript is already clipped by at its foot, and it
    /// is taken off here rather than by the caller because **only this knows
    /// which of the two answers below it gave**. The held answer is measured
    /// from the list's own viewport, which is the clipped box — so the clip is
    /// inside it already, and subtracting it again outside left the list that
    /// much short of the padding `scroll_to` needs to reach the tail. It never
    /// came to rest, so the prompt stayed "held" and the jump-to-latest pill
    /// appeared on every turn. The bare answer is a constant and knows nothing
    /// about the clip, so there it is the caller's subtraction that was right.
    pub fn tail_room(&self, floor: Pixels, cut: Pixels) -> Pixels {
        let (Some(hold), Some((state, _))) = (&self.hold, &self.list) else {
            return room_for(floor, cut, None);
        };
        // **A list chasing its tail must never be given this room.** Following
        // puts the bottom of the *padding* at the bottom of the panel, so a
        // panel's worth of it there is a panel's worth of nothing: the
        // conversation is pushed off the top edge and the transcript draws
        // empty, with no row on screen to say what happened. The room and the
        // tail are already exclusive by construction; this is the second lock
        // on it, because the failure has no symptom to debug from.
        if state.is_following_tail() {
            return room_for(floor, cut, None);
        }
        let measured = hold
            .room
            .unwrap_or_else(|| state.viewport_bounds().size.height);
        room_for(floor, cut, Some(measured))
    }

    /// Let go of a held prompt, putting tail-following back.
    ///
    /// `keep` is a position to hand straight back afterwards. Asking for the
    /// tail is the only way to start following again and it *moves* the list to
    /// the tail, so a reader who is somewhere else has to be put back — which
    /// leaves the list following but paused, exactly what an ordinary scroll up
    /// leaves behind, so it picks up again on its own when they come back down.
    fn release(&mut self, state: &ListState, keep: Option<ListOffset>) {
        self.hold = None;
        state.set_follow_mode(FollowMode::Tail);
        if let Some(top) = keep {
            state.scroll_to(top);
        }
    }

    /// Work out how much room the held turn still wants, and let go once it
    /// wants none.
    ///
    /// **The room shrinks by exactly what the turn grows**, so the question
    /// stays where it was put and the answer drifts down into the space under
    /// it rather than the whole column sliding. When the turn finally reaches
    /// the composer the room has reached the ordinary floor, and at that one
    /// height *the question at the top* and *the last line above the composer*
    /// are the same picture — so handing the list back to its tail there cannot
    /// be seen, and from then on the transcript scrolls with the stream.
    ///
    /// **Read before anything is spliced.** The run being written into is
    /// re-spliced on every frame of a turn so its height cannot freeze at the
    /// first chunk's, and a spliced run is an unmeasured one -- so asked after,
    /// the growth this watches for is the one thing missing from the answer.
    fn settle_hold(&mut self, room: TopRoom) {
        let Some(held) = self
            .hold
            .as_ref()
            .filter(|hold| !hold.pending)
            .map(|hold| hold.row)
        else {
            return;
        };
        let Some((state, _)) = &self.list else {
            return;
        };
        let state = state.clone();
        let count = state.item_count();
        let Some(run) = self.run_of(held) else {
            // The question is no longer drawn at all, so there is nothing left
            // to hold and no position worth keeping either.
            self.release(&state, None);
            return;
        };

        let top = state.logical_scroll_top();
        let Some(hold) = self.hold.as_mut() else {
            return;
        };
        // **The held position is also the furthest this transcript can be
        // scrolled**, and both of the list's ways of saying so have to be read
        // as the same answer. The room under the turn is the panel minus the
        // turn, so the whole conversation ends exactly where the question meets
        // the top edge: there is nothing under it to scroll into. A list asked
        // to go past that comes to rest with no position of its own and reports
        // the bottom instead of the row it is resting on -- which, read as a
        // row, looks like the reader having walked off the end of the
        // conversation. It cost the room its whole reason to exist: one notch
        // of the wheel and a short answer dropped back onto the composer.
        //
        // So this is not a latch. A wheel or a drag takes the position over,
        // and coming back to the question takes it back --
        // and either way the room stays exactly as it is, see [`Hold::reading`].
        let at_rest = (top.item_ix >= count && !hold.filled)
            || match hold.at {
                None => top.item_ix == run && top.offset_in_item <= AT_REST_SLACK,
                Some(at) => {
                    let row = offset_of(&state, start_of(run));
                    let stands = room.head + row - offset_of(&state, top);
                    (stands - at).abs() <= AT_REST_SLACK
                }
            };
        hold.reading = !at_rest;
        let reading = hold.reading;
        if reading && (hold.filled || (hold.chosen && hold.room.is_none())) {
            // Scrolled off it with more below, or before what stands under it
            // was measured: no room is wanted, and the place is theirs.
            self.release(&state, (top.item_ix < count).then_some(top));
            return;
        }

        // How tall the turn is: from the top of the held question to the bottom
        // of the lowest row the list has actually measured.
        //
        // An unmeasured row is not a row below the fold, so asking the last row
        // alone answered "off the bottom of the screen" every time a turn
        // tidied up after itself. Walking back stops at the question, so the
        // search is the length of one turn rather than of the conversation, and
        // a turn with nothing measured in it yet is a turn that has not moved:
        // the room it already has stands. So it does while a question is above
        // the view, being read past.
        let well = state.viewport_bounds().size.height;
        let height = match hold.at.is_some() || top.item_ix <= run {
            true => from_down(&state, run),
            false => None,
        };
        state.scroll_to(top);
        let Some(height) = height.filter(|_| well > px(0.)) else {
            return;
        };

        let at = hold.at.unwrap_or(room.head);
        let wanted = well - at - height;
        let chosen = hold.chosen && !reading;
        if wanted <= room.floor && !chosen {
            self.release(&state, reading.then_some(top));
            return;
        }
        // Short of a pixel over, the prompt and the end are still one place.
        let filled = chosen && wanted < room.floor - AT_REST_SLACK;
        if filled {
            // The end was as good a name for its place until now.
            state.scroll_to(start_of(run));
        }
        if let Some(hold) = self.hold.as_mut() {
            hold.filled = filled;
            hold.room = Some(wanted.max(room.floor));
        }
    }

    /// The block that closed by itself in the replan just made: what its box
    /// is known by, and its first item.
    pub fn take_folded(&mut self) -> Option<(TranscriptItemId, TranscriptItemId)> {
        self.folded.take()
    }

    /// The row the list starts at.
    fn list_top_row(&self) -> Option<usize> {
        Some(self.list.as_ref()?.0.logical_scroll_top().item_ix)
    }

    /// Where the reader is; none where the view is not theirs: the end is
    /// followed, or a prompt held.
    fn place_read(&self) -> Option<Reading> {
        let (state, _) = self.list.as_ref()?;
        if state.is_following_tail() || self.holding() {
            return None;
        }
        let top = state.logical_scroll_top();
        let first = self.plan.get(top.item_ix)?;
        // From the row over the first message, that message.
        let (run, offset) = match first.earlier {
            Some(_) => (self.plan.get(top.item_ix + 1)?, px(0.)),
            None => (first, top.offset_in_item),
        };
        let row = RowKey::of(run)?;
        let (RowKey::Items(item) | RowKey::Block(item) | RowKey::Changes(item)) = row;
        Some(Reading {
            row,
            item: run.members.first().copied().unwrap_or(item),
            offset,
        })
    }

    /// Where `reading` is in the plan as it is now: in the same row, or at the
    /// start of the one that took what it held.
    fn place_of(&self, reading: Reading) -> Option<ListOffset> {
        let same = |run: &Rc<RunPlan>| RowKey::of(run) == Some(reading.row);
        let (item_ix, offset_in_item) = match self.plan.iter().position(same) {
            Some(run) => (run, reading.offset),
            None => (self.run_of(reading.item)?, px(0.)),
        };
        Some(ListOffset {
            item_ix,
            offset_in_item,
        })
    }

    /// The item the view starts in, for a test.
    #[cfg(test)]
    pub fn item_at_top(&self) -> Option<TranscriptItemId> {
        self.place_read().map(|reading| reading.item)
    }

    /// The block holding `block` has closed by itself, losing `lost` of
    /// its height: what stands under it is to stay where it is.
    ///
    /// Told with the replan that closes it, before the list is; which one that
    /// was, [`Self::take_folded`] says.
    pub fn closed_by_itself(&mut self, block: TranscriptItemId, lost: Pixels) {
        self.closing = Some((block, lost));
    }

    /// Where the conversation has to stand for the words under the block that
    /// just closed to stay put, taking up what keeps them there. `None` where
    /// they do by themselves: the tail is followed, or the view starts under
    /// the block.
    fn settle_closing(&mut self, state: &ListState, room: TopRoom) -> Option<ListOffset> {
        let (block, lost) = self.closing.take()?;
        if state.is_following_tail() {
            return None;
        }
        let run = self.run_of(block)?;
        let view = state.viewport_bounds().size.height;
        let top = state.logical_scroll_top();
        // The rows as last laid out: the block is closed in the plan alone.
        let now = self.stands_at(state, top);
        let under = offset_of(state, start_of(run + 1));
        let below = from_down(state, run + 1);
        state.scroll_to(top);
        let below = below?;
        let at = room.head + under - now;
        if at >= view || now >= under {
            return None;
        }
        let place = self.place_at(state, (now - lost).max(px(0.)));
        self.lift += (lost - now).max(px(0.));
        if view - at - below > room.floor {
            state.set_follow_mode(FollowMode::Normal);
            self.hold = Some(Hold {
                row: self.plan.get(run + 1)?.members.first().copied()?,
                at: Some(at),
                pending: false,
                reading: false,
                // As if nothing stood under them, until the next frame has
                // measured what does: a turn ending changes its last rows as
                // it closes the block, and room short of what they leave lets
                // the words down, where room past it is never seen.
                room: Some(view - at),
                chosen: false,
                filled: false,
            });
        } else if self.hold.is_some() {
            self.release(state, None);
        }
        Some(place)
    }

    /// How far down from the start the list stands at `top`, its end counting
    /// the padding, which its own rows do not. The list is left somewhere else.
    fn stands_at(&self, state: &ListState, top: ListOffset) -> Pixels {
        if top.item_ix < state.item_count() {
            return offset_of(state, top);
        }
        let view = state.viewport_bounds().size.height;
        (offset_of(state, tail(state)) + self.pad - view).max(px(0.))
    }

    /// The row and the way into it that `offset` down from the start is, with
    /// the list left there.
    fn place_at(&self, state: &ListState, offset: Pixels) -> ListOffset {
        let height = offset_of(state, tail(state));
        state.scroll_by(offset - height);
        state.logical_scroll_top()
    }

    /// The list state, brought back into step with the plan.
    pub fn list_state(&mut self, busy: bool, room: TopRoom) -> ListState {
        let count = self.plan.len();
        // The rows the list knows are the other view's: nothing to measure by.
        if !self.switched {
            self.settle_hold(room);
        }
        let state = self.list.as_ref().map(|(state, _)| state.clone());
        let place = state.and_then(|state| self.settle_closing(&state, room));
        let held = self
            .hold
            .as_ref()
            .filter(|hold| hold.at.is_none())
            .and_then(|hold| self.run_of(hold.row));
        let (state, known) = self.list.get_or_insert_with(|| {
            // `Bottom`: a transcript follows its tail, and the list's own
            // documentation names this the chat-log case.
            let state = ListState::new(count, ListAlignment::Bottom, OVERDRAW);
            // A transcript follows its tail, and saying so is what makes the
            // list track *whether* it still is. Left in the default mode the
            // question could only be answered by measuring the whole
            // conversation, which a lazily-measured list has no reason to have
            // done -- and following also survives being scrolled away from and
            // back, where a bottom alignment alone stops following the first
            // time the reader scrolls at all.
            state.set_follow_mode(FollowMode::Tail);
            (state, count)
        });

        let mut lost_position = false;
        let from = self.changed_from.min(count).min(*known);
        if count != *known {
            // **Spliced from where the plan actually diverged, never reset.** A
            // turn shrinks its own layout as it goes -- each step that settles
            // folds into the strip beside it -- so a shrink is the ordinary
            // mid-turn case rather than the exceptional one. Reset whole, every
            // finished tool cost the list every row height it had measured and
            // the reader their place: the transcript jumped, the frame hitched
            // re-measuring the conversation above, and the way back to the
            // latest blinked on as the anchor landed past the tail for a frame.
            // The fold is at the tail and everything above it is the same row
            // it was, so naming the first run that changed is what leaves it
            // alone. Growth is a special case of this: a pure append diverges
            // at the old end, which is the empty splice it already did.
            let anchor = state.logical_scroll_top().item_ix;
            state.splice(from..*known, count - from);
            // Only a reader sitting *inside* the replaced range has lost
            // anything; one above it is still on the row they were on.
            lost_position = anchor >= from;
        } else if from < count {
            // The same rows, one of them a different shape: a settled step that
            // became an index row, a group opened. **Measured again rather than
            // spliced** -- a splice says these are different rows and costs the
            // reader whatever offset they held inside them, which is the same
            // reason the streaming tail below is re-measured and not replaced.
            state.remeasure_items(from..count);
        }
        // Whatever diverged has now been told to the list, so the next replan
        // starts its accumulation from nothing.
        self.changed_from = count;
        *known = count;

        // The tail is the only run that changes shape in place, and only while
        // a turn streams into it. Ask for just that one to be measured again so
        // its cached height does not freeze at the first chunk's.
        //
        // **Re-measured, not spliced.** A splice says the rows in the range are
        // different rows, so the list gives up whatever position it held inside
        // them: a reader partway down an answer taller than the panel is put
        // back at that answer's first line, once per arriving chunk, which is
        // every long answer being unreadable while it is written. Asking for a
        // measurement says the row is the same row and is only a different
        // height, which is exactly what a streamed chunk did to it -- and the
        // list puts the reader back where they were once it knows the new
        // height.
        //
        // **Two rows while a turn is live, not one.** The last row is then the
        // status line the plan appends, and the run growing under the arriving
        // chunks is the one before it -- asking for the last alone left the
        // streaming answer frozen at its first chunk's height.
        if busy && count > 0 {
            state.remeasure_items(count.saturating_sub(2)..count);
        }
        for ix in self.card_remeasure.drain(..).filter(|ix| *ix < count) {
            state.remeasure_items(ix..ix + 1);
        }
        if self.lift != self.lift_told && count > 0 {
            state.remeasure_items(0..1);
            self.lift_told = self.lift;
        }
        let state = state.clone();
        // A row told of anew takes the place in it away, whether or not it is
        // another row, and another view takes away what stood over the words
        // that were held.
        lost_position |= std::mem::take(&mut self.switched);
        let reading = self.reading.take().filter(|_| lost_position);
        let read = reading.and_then(|reading| self.place_of(reading));
        if let Some(place) = place.or(read) {
            // After the rows are told of, which can take the place away.
            state.scroll_to(place);
            return state;
        }

        // Now that the list knows how many runs there are, and with the room
        // under the last one already asked for this frame, the held prompt can
        // be put at the top. A reset throws the scroll position away, so a hold
        // that had already been placed has to be placed again -- but never over
        // a reader who has scrolled, whose position is theirs to keep.
        //
        // The third case is a list resting past its last row, which is where a
        // scroll that came to rest at the very bottom leaves one. That is an
        // ordinary place to be while a question is held -- the room under the
        // turn ends the transcript exactly where the question meets the top
        // edge, so the bottom and the question are one place -- but it is a
        // place with no row beneath it to measure from, and a room that has
        // never been measured asks for a whole panel of padding. The two
        // together draw an empty panel that cannot measure its way back out.
        // Naming the question's own row is the same picture wherever those two
        // places agree, and the only one that can be measured where they do
        // not.
        let adrift = state.logical_scroll_top().item_ix >= count;
        let placing = self
            .hold
            .as_ref()
            .is_some_and(|hold| !hold.reading && (hold.pending || lost_position || adrift));
        if let Some(run) = held
            && placing
            && state.viewport_bounds().size.height > px(0.)
        {
            // **Stop following outright rather than pausing.** A merely paused
            // tail decides for itself when the view has come back to the bottom
            // and resumes -- and it decides that against the padding the list
            // was drawn with *last* frame, which is the frame before the room
            // under the held run was asked for. Measured against the old
            // padding the answer is always yes, so following resumed inside the
            // very prepaint that placed the hold and the next frame snapped
            // straight back to the tail: the transcript never moved, and
            // nothing about it looked wrong enough to point at why.
            state.set_follow_mode(FollowMode::Normal);
            state.scroll_to(ListOffset {
                item_ix: run,
                offset_in_item: px(0.),
            });
            if let Some(hold) = &mut self.hold {
                hold.pending = false;
                if lost_position {
                    // Every measurement went with the position, and the room
                    // worked out from the old ones can be too small for the
                    // rebuilt layout -- a turn shrinks as its finished steps
                    // fold into one strip. Too small, and the list quietly
                    // pulls the conversation back down to fill the panel,
                    // which is the hold being lost with nothing to see. Ask
                    // for a whole panel again and let the next frame, which
                    // can measure, cut it back down.
                    hold.room = None;
                    hold.filled = false;
                }
            }
        }
        // Kept where it stands by the room under it, its place is the end.
        if lost_position
            && self
                .hold
                .as_ref()
                .is_some_and(|hold| hold.at.is_some() && !hold.reading)
        {
            state.scroll_to(tail(&state));
        }
        state
    }

    /// Take the transcript back to where the latest activity is arriving.
    ///
    /// **Which is the held question, while there is one**, and not the end of
    /// the transcript. With a room under the turn those are ordinarily the same
    /// place, so asking the list for its end looks right — but only once the
    /// room has been measured against a turn. Until then it is a whole panel of
    /// padding, the end of the transcript is the end of *that*, and landing
    /// there draws nothing but the padding: no row on screen, and none measured
    /// either, so the room has nothing left to shrink against and nothing takes
    /// the reader off the empty panel again. The question's own row is a place
    /// that always exists.
    ///
    /// With no question held, the latest activity really is the tail, and the
    /// list is handed back to following it.
    pub fn jump_to_latest(&mut self) {
        let Some((state, _)) = &self.list else {
            return;
        };
        let state = state.clone();
        if let Some(hold) = self.hold.as_mut().filter(|hold| hold.at.is_some()) {
            hold.reading = false;
            state.scroll_to(tail(&state));
            return;
        }
        let held = self.hold.as_ref().filter(|hold| !hold.filled);
        let held = held.map(|hold| hold.row);
        if let Some(run) = held.and_then(|prompt| self.run_of(prompt)) {
            state.scroll_to(ListOffset {
                item_ix: run,
                offset_in_item: px(0.),
            });
            // The reader asked to come back, so the hold is resting on its
            // question again -- which is also what takes this control off the
            // screen, in the same frame as the press rather than the next one.
            if let Some(hold) = &mut self.hold {
                hold.reading = false;
            }
            return;
        }
        self.release(&state, None);
    }

    #[cfg(test)]
    pub fn top(&self) -> ListOffset {
        let (state, _) = self.list.as_ref().expect("drawn");
        state.logical_scroll_top()
    }

    /// The room over the first row, and the height the list knows it by.
    #[cfg(test)]
    pub fn first_row(&self) -> (Pixels, Pixels) {
        let (state, _) = self.list.as_ref().expect("drawn");
        let top = state.logical_scroll_top();
        let height = offset_of(state, start_of(1));
        state.scroll_to(top);
        (self.lift, height)
    }

    /// The room to draw over the first row.
    pub fn lift(&self) -> Pixels {
        self.lift
    }

    /// What the list is being drawn with: the padding over and under its
    /// rows, and how much of its foot is covered.
    pub fn drawn_with(&mut self, pad: Pixels, covered: Pixels) {
        self.pad = pad;
        self.covered = covered;
    }

    /// Scroll where a key says, by lines `line` apart.
    ///
    /// The end is worked out here, as the list's wheel does it: what it tells
    /// its bar of its length leaves out the padding, which under a held
    /// question is most of a panel.
    pub fn travel(&mut self, to: onehand_ui::Travel, line: Pixels) {
        let Some((state, _)) = &self.list else {
            return;
        };
        let state = state.clone();
        let view = state.viewport_bounds().size.height;
        if view <= px(0.) {
            return;
        }
        let Some(by) = to.distance(view - self.covered, line) else {
            match to {
                onehand_ui::Travel::Start => state.scroll_to(ListOffset::default()),
                _ => self.jump_to_latest(),
            }
            return;
        };
        // Only this much is sure to have been measured over the view, and a row
        // that has not counts for nothing: further up in one go would be past
        // all of those at once.
        let by = by.max(-OVERDRAW);
        let count = state.item_count();
        let top = state.logical_scroll_top();
        let resting = top.item_ix >= count;
        // A row further down than the list has measured counts for nothing in
        // its height, so the end is known only with the last of them.
        let known = resting || count == 0 || state.bounds_for_item(count - 1).is_some();
        let height = offset_of(&state, tail(&state));
        let end = (height + self.pad - view).max(px(0.));
        let now = match resting {
            true => end,
            false => offset_of(&state, top),
        };
        let wanted = (now + by).max(px(0.));
        state.scroll_to(tail(&state));
        if !(known && wanted >= end - AT_REST_SLACK) {
            state.scroll_by(wanted - height);
        } else if self.hold.is_none() {
            // Follows on from there, as a wheel that reaches it does.
            self.release(&state, None);
        }
    }

    /// Which run draws `target`.
    ///
    /// The list scrolls to a row, and a row is a run -- while the thing being
    /// scrolled to is named as an item. This is the translation between the
    /// two, and the held prompt is what asks for it: keeping a question at the
    /// top of the frame means knowing which row that question is drawn in.
    fn run_of(&self, target: TranscriptItemId) -> Option<usize> {
        self.plan
            .iter()
            .position(|run| run.members.contains(&target))
    }
}

#[cfg(test)]
mod tests;
