use crate::acp::{
    ElicitKind, ElicitValue, Elicitation, PermissionRequest, Phase, PlanEntry, ToolCall,
    ToolContent, ToolStatus,
};
use crate::attachment::AttachmentSnapshot;
use crate::Now;
use std::collections::HashMap;
use std::time::Instant;

/// Max bytes of terminal output retained per terminal (tail kept).
pub const MAX_TERM_BYTES: usize = 64 * 1024;

/// Stable identity of one transcript item across the read-only resumed history
/// and the live tail. Keeping the source in the type removes the old
/// `usize::MAX` sentinel and prevents fold/search actions from addressing the
/// wrong collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TranscriptItemId {
    /// By its position in the conversation as it is kept, those before it
    /// still on disk counted: reading them in moves nobody's.
    History(usize),
    Live(usize),
    /// An item inside a subagent's card, wherever the card is: the card by
    /// its key, the item by its place among the card's own.
    InCard {
        card: u64,
        index: usize,
    },
}

impl TranscriptItemId {
    pub const fn index(self) -> usize {
        match self {
            Self::History(index) | Self::Live(index) | Self::InCard { index, .. } => index,
        }
    }
}

/// A permission request rendered as a card with option buttons.
pub struct PermItem {
    pub req: PermissionRequest,
    /// The chosen option's name once answered (buttons then disable).
    pub resolved: Option<String>,
    /// The subagent that asks, by name; `None` when it is the agent itself.
    pub asker: Option<String>,
}

impl PermItem {
    /// The card records an option's *name*; the wire carries its id.
    pub(crate) fn option_name(&self, option_id: &str) -> String {
        self.req
            .options
            .iter()
            .find(|option| option.id == option_id)
            .map_or_else(|| option_id.to_string(), |option| option.name.clone())
    }

    /// The exact command, whatever the box is showing of it.
    ///
    /// **Never the visible part.** Reading a long command elsewhere is the
    /// reason somebody reaches for Copy, so a copy that stopped where the box
    /// does would hand back a script that runs to a different end than the one
    /// approved.
    ///
    /// It is also the one place that says *which field of the request is the
    /// command*. The protocol calls it a title, which is a word for a heading
    /// and not for a script somebody is about to approve; every rule below
    /// reads it through here rather than reaching past to the field, so the
    /// three of them cannot come to disagree about what they are measuring.
    pub fn command(&self) -> &str {
        &self.req.title
    }

    /// The command's own lines, in the agent's order and wording.
    pub fn command_lines(&self) -> Vec<&str> {
        self.command().lines().collect()
    }
}

/// An elicitation — the agent's *question* (`AskUserQuestion`) — rendered as a
/// card of option buttons, plus the answer the user is building up.
pub struct AskItem {
    pub req: Elicitation,
    /// The subagent that asks, by name; `None` when it is the agent itself.
    pub asker: Option<String>,
    /// Per field, the picked choice indices. A single-select keeps at most one.
    pub picked: Vec<Vec<usize>>,
    /// Per field, the typed free-text answer (its "Other" box, or the field
    /// itself when it's a text field). Overrides that field's picks.
    pub custom: Vec<String>,
    /// A one-line summary of the answer once settled (controls then disable).
    pub resolved: Option<String>,
    /// Whether the answers were sent. A form skipped or cancelled keeps
    /// whatever was picked on it, none of which reached the agent.
    pub(crate) accepted: bool,
    /// Per field, whether the person moved on from a multi-select with
    /// nothing picked. "Pick as many as you want, or none" makes none an
    /// answer of its own, sent as an empty list; a skip is not one.
    pub(crate) none: Vec<bool>,
}

/// One row of the question showing on the card: the agent's choices, then the
/// free-text box where the form offers one.
///
/// **One list, because the keyboard walks them as one.** The typed answer is
/// the last option and not a control beside the options — it is what the user
/// picks when none of the agent's wording fits — so it takes the next number
/// after the last choice and ↑/↓ reach it without leaving the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskRow {
    Choice(usize),
    Custom,
}

/// Where a reader is on an open question card: which question it shows, and
/// which row of it the keyboard is on.
///
/// **View state, with its rules here.** A front end keeps one per card, since
/// two readers may look at different questions of one form; how it moves
/// (clamped to the form, wrapping at the ends, back to the top on another
/// question) is the same for every front end, so it is written once.
///
/// A multi-question form shows one question at a time behind a strip of tabs:
/// stacking them all made a form taller than the pane.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AskPlace {
    tab: usize,
    cursor: usize,
}

impl AskPlace {
    /// The showing question of `ask`, clamped: a form is never empty (an
    /// empty schema is declined before it becomes a card).
    pub fn active_field(&self, ask: &AskItem) -> usize {
        self.tab.min(ask.req.fields.len().saturating_sub(1))
    }

    /// Show `field`, from its first row.
    ///
    /// The cursor goes back to the top rather than being carried over: it is a
    /// place in *this* question's list, and a question with two choices
    /// followed by one with five would otherwise open on whichever row the last
    /// one was left on.
    pub fn go_to(&mut self, field: usize) {
        self.tab = field;
        self.cursor = 0;
    }

    /// Put the keyboard on row `n` of the showing question.
    pub fn point_at(&mut self, n: usize) {
        self.cursor = n;
    }

    /// The row the keyboard is on, clamped: a cursor left past the end of a
    /// shorter question lands on its last row rather than on nothing.
    pub fn cursor_row(&self, ask: &AskItem, field: usize) -> Option<AskRow> {
        ask.row(
            field,
            self.cursor.min(ask.row_count(field).saturating_sub(1)),
        )
    }

    /// Walk the cursor, wrapping at both ends: a list this short is one the eye
    /// holds whole, so stopping at the bottom only costs presses.
    pub fn move_cursor(&mut self, ask: &AskItem, field: usize, delta: isize) {
        let rows = ask.row_count(field);
        if rows == 0 {
            return;
        }
        let at = self.cursor.min(rows - 1) as isize;
        self.cursor = (at + delta).rem_euclid(rows as isize) as usize;
    }
}

impl AskItem {
    /// Record how the question ended.
    pub(crate) fn settle(&mut self, resolved: String, accepted: bool) {
        self.resolved = Some(resolved);
        self.accepted = accepted;
    }

    pub fn new(req: Elicitation) -> Self {
        let n = req.fields.len();
        Self {
            req,
            asker: None,
            picked: vec![Vec::new(); n],
            custom: vec![String::new(); n],
            resolved: None,
            accepted: false,
            none: vec![false; n],
        }
    }

    /// Whether `field` carries an answer yet — drives the tab's done tick, so
    /// the user can see what's still open without visiting every tab.
    pub fn field_answered(&self, field: usize) -> bool {
        self.picked.get(field).is_some_and(|p| !p.is_empty())
            || self.custom.get(field).is_some_and(|c| !c.trim().is_empty())
            || self.none.get(field).is_some_and(|&n| n)
    }

    /// Whether the forward button may move on from `field`: once it carries
    /// an answer, or at once on a multi-select, where picking nothing is an
    /// answer too.
    pub fn may_advance(&self, field: usize) -> bool {
        self.field_answered(field)
            || self
                .req
                .fields
                .get(field)
                .is_some_and(|f| f.kind.is_multi())
    }

    /// Move on from `field`, recording an empty multi-select as answered with
    /// none. Answers `true` when it was the last question, which is the
    /// caller's cue to settle the form. Call only where [`Self::may_advance`].
    pub(crate) fn advance(&mut self, field: usize) -> bool {
        if !self.field_answered(field) {
            if let Some(none) = self.none.get_mut(field) {
                *none = true;
            }
        }
        self.is_last(field)
    }

    /// How many questions carry an answer.
    pub(crate) fn answered(&self) -> usize {
        (0..self.req.fields.len())
            .filter(|&f| self.field_answered(f))
            .count()
    }

    /// What a settled form of several questions says it came to, or `None`
    /// while it is open: how many answers were sent, or how it ended without
    /// sending any, never a count of picks the agent was not given.
    pub fn outcome_words(&self) -> Option<String> {
        let resolved = self.resolved.as_ref()?;
        Some(match (self.accepted, self.answered()) {
            (false, _) => resolved.clone(),
            (true, 0) => "Skipped".into(),
            (true, 1) => "1 answer".into(),
            (true, n) => format!("{n} answers"),
        })
    }

    /// Pick (single-select) or toggle (multi-select) a choice. Picks and typed
    /// text are mutually exclusive per field — the adapter resolves a field
    /// that carries both in favour of the text, so letting both show at once
    /// would render a selection that isn't the answer.
    pub(crate) fn toggle(&mut self, field: usize, option: usize) {
        let Some(f) = self.req.fields.get(field) else {
            return;
        };
        if let Some(c) = self.custom.get_mut(field) {
            c.clear();
        }
        let Some(picked) = self.picked.get_mut(field) else {
            return;
        };
        if f.kind.is_multi() {
            match picked.iter().position(|&i| i == option) {
                Some(at) => {
                    picked.remove(at);
                }
                None => picked.push(option),
            }
        } else {
            *picked = vec![option];
        }
    }

    /// Whether `field` is the last question of the form — which is what turns
    /// the card's forward button from *Next* into *Send*, and what makes
    /// skipping it the end of the form rather than a step through it.
    pub fn is_last(&self, field: usize) -> bool {
        field + 1 >= self.req.fields.len()
    }

    /// How many rows `field` offers the keyboard: the agent's choices, plus the
    /// free-text box where the form has one.
    pub fn row_count(&self, field: usize) -> usize {
        let choices = self
            .req
            .fields
            .get(field)
            .map_or(0, |f| f.kind.choices().len());
        choices + usize::from(self.has_custom(field))
    }

    /// The `n`th row of `field`, or `None` past the end — which is how a number
    /// key nobody offered is refused rather than rounded to the nearest row.
    pub fn row(&self, field: usize, n: usize) -> Option<AskRow> {
        let choices = self.req.fields.get(field)?.kind.choices().len();
        if n < choices {
            Some(AskRow::Choice(n))
        } else if n < self.row_count(field) {
            Some(AskRow::Custom)
        } else {
            None
        }
    }

    /// Pass on `field`: whatever was picked or typed there is dropped and the
    /// card moves to the next question. Answers `true` when there is no next
    /// one, which is the caller's cue to settle the whole form.
    ///
    /// **Dropped and not merely stepped over.** Skipping is the user saying
    /// this question gets no answer, and a half-typed line left behind would be
    /// sent as one — the response is built from what each field holds, not from
    /// which tab was last on screen.
    pub(crate) fn skip_field(&mut self, field: usize) -> bool {
        if let Some(picked) = self.picked.get_mut(field) {
            picked.clear();
        }
        if let Some(custom) = self.custom.get_mut(field) {
            custom.clear();
        }
        if let Some(none) = self.none.get_mut(field) {
            *none = false;
        }
        self.is_last(field)
    }

    /// Type into a field's free-text box; a non-blank answer drops that
    /// field's picks (see [`Self::toggle`] for why they can't coexist).
    pub(crate) fn set_custom(&mut self, field: usize, value: String) {
        let Some(slot) = self.custom.get_mut(field) else {
            return;
        };
        *slot = value;
        if !slot.trim().is_empty() {
            if let Some(picked) = self.picked.get_mut(field) {
                picked.clear();
            }
        }
    }

    /// A one-question single-select form: a click *is* the answer, so it
    /// submits straight away instead of arming a Send button (the shape
    /// `AskUserQuestion` almost always takes).
    pub fn is_quick(&self) -> bool {
        matches!(self.req.fields.as_slice(), [f] if matches!(f.kind, ElicitKind::Select(_)))
    }

    /// Any question answered — gates sending the form.
    pub fn has_answer(&self) -> bool {
        self.answered() > 0
    }

    /// Whether `field`'s free-text box is offered (a select's "Other", or the
    /// field itself being free text).
    pub fn has_custom(&self, field: usize) -> bool {
        self.req
            .fields
            .get(field)
            .is_some_and(|f| f.custom_key.is_some() || matches!(f.kind, ElicitKind::Text))
    }

    /// The `(key, value)` pairs for the response `content`: a typed answer wins
    /// over that field's picks (the user wrote their own instead of choosing),
    /// and an unanswered field contributes nothing; a multi-select answered
    /// with none is an empty list.
    pub(crate) fn answers(&self) -> Vec<(String, ElicitValue)> {
        let mut out = Vec::new();
        for (i, f) in self.req.fields.iter().enumerate() {
            let typed = self.custom.get(i).map(|s| s.trim()).unwrap_or_default();
            if !typed.is_empty() {
                let key = match (&f.kind, &f.custom_key) {
                    (ElicitKind::Text, _) => f.key.clone(),
                    (_, Some(k)) => k.clone(),
                    // A select with no "Other" property has nowhere to put free
                    // text; its box isn't rendered, so this can't be reached.
                    (_, None) => continue,
                };
                out.push((key, ElicitValue::Text(typed.to_string())));
                continue;
            }
            let choices = f.kind.choices();
            let values: Vec<String> = self.picked[i]
                .iter()
                .filter_map(|&c| choices.get(c).map(|c| c.value.clone()))
                .collect();
            if values.is_empty() && !self.none.get(i).is_some_and(|&n| n) {
                continue;
            }
            out.push(match f.kind {
                ElicitKind::MultiSelect(_) => (f.key.clone(), ElicitValue::List(values)),
                _ => (f.key.clone(), ElicitValue::Text(values.concat())),
            });
        }
        out
    }

    /// Put back on the card what `answers` (as [`Self::answers`] built them)
    /// picked and typed; whether any of them could be.
    pub(crate) fn fill(&mut self, answers: &[(String, ElicitValue)]) -> bool {
        let mut filled = false;
        for (key, value) in answers {
            let Some(i) = self
                .req
                .fields
                .iter()
                .position(|f| f.key == *key || f.custom_key.as_ref() == Some(key))
            else {
                continue;
            };
            let f = &self.req.fields[i];
            let typed = matches!(f.kind, ElicitKind::Text) || f.key != *key;
            match value {
                ElicitValue::Text(text) if typed => self.custom[i] = text.clone(),
                ElicitValue::Text(value) => {
                    let Some(c) = f.kind.choices().iter().position(|c| c.value == *value) else {
                        continue;
                    };
                    self.picked[i] = vec![c];
                }
                ElicitValue::List(values) => {
                    let choices = f.kind.choices();
                    self.picked[i] = values
                        .iter()
                        .filter_map(|v| choices.iter().position(|c| c.value == *v))
                        .collect();
                    self.none[i] = values.is_empty();
                }
            }
            filled = true;
        }
        filled
    }

    /// The audit-trail line shown once answered — the chosen *labels* (not the
    /// wire values), comma-joined.
    pub(crate) fn summary(&self) -> String {
        let mut parts = Vec::new();
        for (i, f) in self.req.fields.iter().enumerate() {
            let typed = self.custom.get(i).map(|s| s.trim()).unwrap_or_default();
            if !typed.is_empty() && self.has_custom(i) {
                parts.push(typed.to_string());
                continue;
            }
            let choices = f.kind.choices();
            let before = parts.len();
            parts.extend(
                self.picked[i]
                    .iter()
                    .filter_map(|&c| choices.get(c).map(|c| c.label.clone())),
            );
            if parts.len() == before && self.none.get(i).is_some_and(|&n| n) {
                parts.push("None".into());
            }
        }
        if parts.is_empty() {
            "Skipped".into()
        } else {
            parts.join(", ")
        }
    }
}

/// Identity of one [`Md`] block, unique for the life of the process.
///
/// Front-end parse caches are keyed by this. A monotone counter rather than an
/// index or an address: transcript items move when the `Vec` grows, and an
/// index renumbers when history is prepended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MdId(u64);

impl MdId {
    fn next() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// One block of streamed markdown: its raw source, and an id to cache the
/// parse against.
///
/// The *parsed* form a renderer needs (a `TextViewState` in the GPUI front end)
/// is deliberately absent — it is a derived cache of `source`, and it is
/// framework-shaped. The front end keeps its own, keyed by [`Md::id`];
/// `source` staying authoritative is also what lets persistence round-trip a
/// block without a parser.
pub struct Md {
    /// Process-unique, assigned at construction: a front end's parsed-markdown
    /// cache needs a key that survives the transcript `Vec` reallocating under
    /// it, so neither an index nor an address will do.
    pub id: MdId,
    pub source: String,
    /// The agent's id for the message this block holds, when it named one.
    /// A block merged from several chunks keeps the latest.
    pub(crate) message: Option<String>,
    /// What the agent said its messages here are, where it did. One block
    /// never holds two kinds.
    pub(crate) phase: Option<Phase>,
}

impl Md {
    pub fn parse(s: &str) -> Self {
        Self {
            id: MdId::next(),
            source: s.to_string(),
            message: None,
            phase: None,
        }
    }
    pub(crate) fn push(&mut self, s: &str) {
        self.source.push_str(s);
    }
}

/// The agent's reasoning stream, rendered collapsed as "Thought for Xs".
pub struct Thought {
    pub md: Md,
    /// When the reasoning began — runtime only (`None` once restored from disk).
    pub started: Option<Instant>,
    /// Final duration once the thought is done (persisted); `None` while live.
    pub elapsed_secs: Option<u64>,
}

impl Thought {
    pub(super) fn live(s: &str, now: Option<Now>) -> Self {
        Self {
            md: Md::parse(s),
            started: now.map(|now| now.at),
            elapsed_secs: None,
        }
    }

    /// Stamp the thought with how long it ran, to `now`.
    pub(super) fn seal(&mut self, now: Option<Now>) {
        if self.elapsed_secs.is_none() {
            self.elapsed_secs = Some(took(self.started, now));
        }
    }

    /// Still being written. A restored thought carries no start, so one saved
    /// without a duration does not read as live for the rest of its life.
    pub fn is_running(&self) -> bool {
        self.elapsed_secs.is_none() && self.started.is_some()
    }

    /// What its line says: that it is thinking, or that it thought and for
    /// how long. One that took under a second has no duration worth a word.
    pub fn label(&self) -> String {
        match self.elapsed_secs {
            _ if self.is_running() => "Thinking…".to_string(),
            None | Some(0) => "Thought".to_string(),
            Some(secs) => format!("Thought for {}", crate::duration(secs)),
        }
    }
}

/// Where one agent block sits in its turn, or in what the agent did by itself
/// after one ([`Woke`](super::Woke)): whether it is the last (which carries the
/// footer, so there is one Copy for it rather than one per fragment), and
/// whether the agent is still at it (Copy stays hidden until it settles).
///
/// **The prose itself is deliberately not here.** Copy wants the whole reply,
/// and joining it walks every block of it — paid on every redraw, for a string
/// that is only read if a button is clicked.
/// [`Chat::reply`](super::Chat::reply) is that walk, asked for at the click.
pub struct TurnAnswer {
    /// Whether the agent went on from these words, so they were said on the
    /// way. Not the answer, nor the last thing it said while nothing follows.
    pub progress: bool,
    pub is_last: bool,
    pub is_active: bool,
    /// Wall-clock duration from prompt submission to `TurnEnded`. Legacy and
    /// replayed turns without timestamps leave this absent.
    pub elapsed_secs: Option<u64>,
    /// How the turn ended, read from the notices inside it.
    pub ending: TurnEnding,
    /// What it has for Copy to hand over. How a turn ended and whether it
    /// answered are two facts: one that finished can have nothing, and one that
    /// failed can have said its answer first.
    pub reply: Reply,
}

/// What a cycle of the agent's left to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// Nothing that ends it: it said nothing, or went on working after what it
    /// said.
    None,
    /// Its answer.
    Answer,
    /// Words it was still writing as it was stopped or failed.
    Unfinished,
}

/// What an agent last left to read, for a reader the transcript is not before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastSaid {
    pub text: String,
    /// It is no answer: the cycle is over and these are only its last words,
    /// said on the way or broken off.
    pub unanswered: bool,
}

impl LastSaid {
    /// What stands over words that are no answer.
    pub const NO_ANSWER: &str = "no final answer; last said:";

    /// The words, under a line that says so where they are no answer.
    pub fn labelled(self) -> String {
        match self.unanswered {
            true => format!("{}\n{}", Self::NO_ANSWER, self.text),
            false => self.text,
        }
    }
}

impl TurnAnswer {
    /// The words beside the turn's Copy: how long it took, said as a failure
    /// where it ended on one, so a failed turn never reads as done.
    pub fn closing_line(&self) -> Option<String> {
        let took = crate::duration(self.elapsed_secs?);
        Some(match self.ending {
            TurnEnding::Finished if self.reply == Reply::None => {
                format!("Processed in {took} · no final answer")
            }
            TurnEnding::Finished => format!("Processed in {took}"),
            TurnEnding::Failed => format!("Failed after {took}"),
            TurnEnding::Stopped => format!("Stopped after {took}"),
        })
    }
}

/// Add/remove counts between two line sequences. Small and medium payloads use
/// an exact LCS; very large payloads use a bounded multiset fallback so a UI
/// redraw can never turn into an unbounded quadratic diff.
pub(crate) fn line_change_counts(old: Option<&str>, new: &str) -> (usize, usize) {
    let Some(old) = old else {
        return (new.lines().count(), 0);
    };
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let mut prefix = 0;
    while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old.len() - prefix
        && suffix < new.len() - prefix
        && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old = &old[prefix..old.len() - suffix];
    let new = &new[prefix..new.len() - suffix];
    if old.is_empty() || new.is_empty() {
        return (new.len(), old.len());
    }

    const MAX_LCS_CELLS: usize = 250_000;
    let common = if old.len().saturating_mul(new.len()) <= MAX_LCS_CELLS {
        let mut previous = vec![0usize; new.len() + 1];
        let mut current = vec![0usize; new.len() + 1];
        for old_line in old {
            for (j, new_line) in new.iter().enumerate() {
                current[j + 1] = if old_line == new_line {
                    previous[j] + 1
                } else {
                    current[j].max(previous[j + 1])
                };
            }
            std::mem::swap(&mut previous, &mut current);
            current.fill(0);
        }
        previous[new.len()]
    } else {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for line in old {
            *counts.entry(line).or_default() += 1;
        }
        let mut common = 0;
        for line in new {
            if let Some(count) = counts.get_mut(line) {
                if *count > 0 {
                    *count -= 1;
                    common += 1;
                }
            }
        }
        common
    };
    (new.len() - common, old.len() - common)
}

/// A tool call plus its per-item view state (fold state lives **on the item**,
/// not in global string-keyed sets).
pub struct ToolItem {
    pub call: ToolCall,
    /// Cached per-path diff metrics. Computing LCS belongs at event-apply time,
    /// never in the per-frame view path.
    pub diff_summary: Vec<(String, usize, usize)>,
    /// The hunks each `Diff` section draws, keyed by that section's index in
    /// `call.content`.
    ///
    /// Here for the same reason as the metrics above, and it is the half that
    /// was still being paid every frame: a card on screen recomputed the whole
    /// edit script — the quadratic table included — once per redraw, and a
    /// redraw happens for every notch of a scroll wheel. The edit only changes
    /// when the tool reports new content, which is exactly where this is
    /// filled.
    pub diff_rows: HashMap<usize, Vec<crate::diff::Row>>,
    /// The step failed while it was being shown, so it opens by itself, to
    /// what it said before it stopped.
    ///
    /// Opened for the reader rather than forced open: a terminal status that
    /// forced the row open would force it open for ever, so the control that
    /// shuts it would do nothing in the one state that most wants a way out.
    /// The reader's own choice, kept by the front end, wins over this.
    pub(crate) failed_open: bool,
    /// When this step began, for the duration below.
    ///
    /// **Not persisted, and it must not be.** An `Instant` is a reading of a
    /// clock this process started; carried into a file and back it would be a
    /// point in another process's timeline, which is not a time at all. What
    /// survives a reopen is the duration it produced.
    pub(crate) started: Option<Instant>,
    /// How long the step took, stamped once when it settled.
    ///
    /// **Measured here and nowhere else.** A duration is the difference between
    /// two moments, and the only place that sees both is the reducer the events
    /// arrive at: a renderer asking "how long has this been going" is asking
    /// per frame and getting a different answer each time, which is a number
    /// that never settles even after the step has.
    pub elapsed_secs: Option<u64>,
    /// When the step settled, in epoch seconds, stamped with `elapsed_secs`.
    ///
    /// **What lets steps that overlapped be timed together.** Two commands
    /// running side by side through a parked card each took the whole wait;
    /// their durations added up to more than the turn they ran in. With each
    /// one's end, a stretch of steps is timed from its first start to its last
    /// end instead. `None` on a step saved before this was kept.
    pub(crate) settled_at: Option<u64>,
    /// What the command exited with, where it ran through a real terminal.
    ///
    /// `None` for every step that did not: the protocol carries no exit status
    /// outside its terminal extension, so an adapter reporting a failure as a
    /// plain `tool_call` has no code to report and the row says `failed`
    /// instead. Guessing one from the output would be inventing a fact the
    /// reader would then act on.
    pub exit_code: Option<i32>,
}

impl ToolItem {
    /// How long the step has been going, while it is: `None` once it has
    /// settled, and for one with no start to count from.
    pub fn running_secs(&self) -> Option<u64> {
        self.call
            .status
            .is_running()
            .then_some(self.started)
            .flatten()
            .map(|started| started.elapsed().as_secs())
    }

    /// Stop the step's clock, once: a later update to a settled step must not
    /// restart it.
    pub(crate) fn settle_clock(&mut self, now: Option<Now>) {
        if self.elapsed_secs.is_none() {
            self.elapsed_secs = Some(took(self.started, now));
            self.settled_at = now.map(|now| now.secs);
        }
    }

    /// Start the step's clock at `now`. Only work that has not finished gets
    /// a start: a step that arrives already settled was timed by whoever ran
    /// it, and stamping it here would measure the moment it reached this
    /// process.
    pub(super) fn started_at(mut self, now: Option<Now>) -> Self {
        let running = matches!(
            self.call.status,
            ToolStatus::Pending | ToolStatus::InProgress
        );
        if running && self.started.is_none() {
            self.started = now.map(|now| now.at);
        }
        self
    }

    pub fn new(call: ToolCall) -> Self {
        let diff_rows = Self::hunks(&call);
        let diff_summary = Self::summarize_diffs(&call, &diff_rows);
        Self {
            // Only work that has not finished gets a start: a step that arrives
            // already settled was timed by whoever ran it, and stamping it here
            // would measure the moment it reached this process.
            // Started by whoever folds it in, from the time it was told: see
            // `started_at`.
            started: None,
            elapsed_secs: None,
            settled_at: None,
            exit_code: None,
            call,
            diff_summary,
            diff_rows,
            failed_open: false,
        }
    }

    fn hunks(call: &ToolCall) -> HashMap<usize, Vec<crate::diff::Row>> {
        call.content
            .iter()
            .enumerate()
            .filter_map(|(i, content)| match content {
                ToolContent::Diff { old, new, .. } => Some((
                    i,
                    crate::diff::rows(old.as_deref().unwrap_or_default(), new),
                )),
                _ => None,
            })
            .collect()
    }

    /// The +N/−M per file, counted off the rows the card draws so the two
    /// never disagree.
    fn summarize_diffs(
        call: &ToolCall,
        rows: &HashMap<usize, Vec<crate::diff::Row>>,
    ) -> Vec<(String, usize, usize)> {
        let mut summary: Vec<(String, usize, usize)> = Vec::new();
        for (i, content) in call.content.iter().enumerate() {
            if let ToolContent::Diff { path, .. } = content {
                let rows = rows.get(&i).map(Vec::as_slice).unwrap_or_default();
                let count = |added| {
                    rows.iter()
                        .filter(|row| match row {
                            crate::diff::Row::Added(_) => added,
                            crate::diff::Row::Removed(_) => !added,
                            _ => false,
                        })
                        .count()
                };
                let (adds, removes) = (count(true), count(false));
                match summary.iter_mut().find(|(current, _, _)| current == path) {
                    Some(entry) => {
                        entry.1 += adds;
                        entry.2 += removes;
                    }
                    None => summary.push((path.clone(), adds, removes)),
                }
            }
        }
        summary
    }

    /// Re-derive everything about the card that is a function of its content.
    ///
    /// One call rather than two, because the two answers come from the same
    /// sections and forgetting either leaves a card describing an edit it is no
    /// longer showing.
    pub(super) fn refresh_diffs(&mut self) {
        self.diff_rows = Self::hunks(&self.call);
        self.diff_summary = Self::summarize_diffs(&self.call, &self.diff_rows);
    }
    /// Whether the card is open until the reader says otherwise: while it
    /// runs, and once a failure opened it.
    pub fn opens_by_itself(&self) -> bool {
        self.failed_open || matches!(self.call.status, ToolStatus::InProgress)
    }
}

/// The agent's plan/checklist (Claude Code's TodoWrite): one card per turn,
/// its entries replaced in full on every `plan` update. Open until the reader
/// closes it: a plan is what the turn is working through.
pub struct PlanItem {
    pub entries: Vec<PlanEntry>,
}

impl PlanItem {
    pub fn new(entries: Vec<PlanEntry>) -> Self {
        Self { entries }
    }
}

/// A user prompt: its text plus any files attached with 📎 (rendered as
/// thumbnails / placeholder chips in the bubble).
pub struct UserMsg {
    pub text: String,
    pub attachments: Vec<AttachmentSnapshot>,
    /// Epoch seconds captured when the prompt was submitted. Replayed/legacy
    /// protocol messages may not carry one.
    pub(crate) sent_at: Option<u64>,
    /// Epoch seconds captured when the corresponding response settles. Kept
    /// on the user item because that item is the stable boundary of a turn.
    pub(crate) completed_at: Option<u64>,
    /// onehand's own note to the agent (a worker's news to its lead), sent as
    /// a prompt and drawn as a line of its own, never as a person's words.
    pub note: bool,
}

impl UserMsg {
    /// How long the turn it began took, once that is over.
    pub fn took(&self) -> Option<u64> {
        let (sent, done) = self.sent_at.zip(self.completed_at)?;
        Some(done.saturating_sub(sent))
    }

    /// Whether onehand sent it, rather than the agent putting it in its turn.
    pub fn is_sent(&self) -> bool {
        self.sent_at.is_some()
    }

    pub fn text(s: impl Into<String>) -> Self {
        Self {
            text: s.into(),
            attachments: Vec::new(),
            sent_at: None,
            completed_at: None,
            note: false,
        }
    }

    /// When it was sent, read at `now`: *09:24* on the same day, with its date
    /// on any other. `None` for a prompt nobody timed: a replayed one, or one
    /// from before times were kept.
    pub fn sent_said(&self, now: u64, tz: &impl chrono::TimeZone) -> Option<String> {
        let read = |secs: u64| {
            let at = tz.timestamp_opt(i64::try_from(secs).ok()?, 0).single()?;
            Some(at.naive_local())
        };
        let (at, now) = (read(self.sent_at?)?, read(now)?);
        let form = match at.date() == now.date() {
            true => "%H:%M",
            false => "%Y-%m-%d %H:%M",
        };
        Some(at.format(form).to_string())
    }
}

/// One rendered entry in the transcript.
pub enum ChatItem {
    /// A user prompt.
    User(UserMsg),
    /// A streamed agent reply (markdown, grown incrementally).
    Agent(Md),
    /// The agent's reasoning stream (discovery), shown as "Thought for Xs".
    Thought(Thought),
    /// A tool call card (badge + status + diff/output) with its fold state.
    Tool(ToolItem),
    /// The agent's plan/checklist (TodoWrite) with its fold state.
    Plan(PlanItem),
    /// A permission prompt with option buttons.
    Permission(PermItem),
    /// A question from the agent with its choice buttons.
    Ask(AskItem),
    /// A subagent the agent started, with the steps it took.
    Subagent(super::subagent::SubagentItem),
    /// A line the session says about itself: a remark, or a failure, with
    /// whatever machine text the agent attached to it.
    Notice {
        text: String,
        level: NoticeLevel,
        detail: Option<String>,
    },
    /// Where the session moved to another agent entry.
    Switched(SwitchNote),
    /// Where the agent started writing with no turn open. Draws nothing.
    Woke(super::cycle::Woke),
}

/// How a switch carried the conversation to its new agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SwitchKind {
    /// The new agent loaded the same session: nothing was lost.
    Resume,
    /// The new agent started a session of its own and is handed the
    /// conversation before it.
    Handoff,
}

/// One switch of a session's agent: the divider in the transcript, and the
/// record of it in the conversation's metadata.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SwitchNote {
    /// Which switch of the conversation this is, from 1.
    pub n: u32,
    pub from: String,
    pub to: String,
    pub kind: SwitchKind,
    /// How many prompts of the current segment came before it; read only for
    /// a [`SwitchKind::Resume`], whose divider a replay puts back by it.
    pub anchor: usize,
}

impl SwitchNote {
    /// The divider's line: who the conversation went to, and, for a
    /// hand-off, that the next prompt carries it.
    pub fn said(&self) -> String {
        const CARRIES: &str = "the next prompt hands it the conversation";
        match self.kind {
            SwitchKind::Resume => format!("Switched from {} to {}", self.from, self.to),
            SwitchKind::Handoff if self.from == self.to => {
                format!("{} could not reopen its session; {CARRIES}", self.to)
            }
            SwitchKind::Handoff => {
                format!("Switched from {} to {}; {CARRIES}", self.from, self.to)
            }
        }
    }
}

/// How loudly a notice draws.
///
/// The distinction is the model's rather than the renderer's because the
/// renderer cannot make it: by the time a notice is a string, "the adapter
/// died" and "the turn was interrupted" are the same shape, and telling them
/// apart means matching on the prose — which is a rule written in the one
/// place that will not be updated when the prose changes. Drawn the same, the
/// louder of the two is a grey line the size of a caption, saying the agent is
/// gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoticeLevel {
    /// Something happened and it is worth recording. The default: a line whose
    /// severity nobody stated is not an alarm.
    #[default]
    Info,
    /// A real failure — the turn or the connection did not survive it.
    Error,
    /// The failure a turn ended on: drawn as any failure, and what makes the
    /// session failed until a prompt goes out again. Its own level so that a
    /// chat rebuilt from what was written still knows, where an error a Stop
    /// drew, or a lost connection, does not make a turn failed.
    Failed,
    /// The turn was stopped by a cancel: a remark, and what makes its closing
    /// line say it stopped rather than that it finished.
    Stopped,
    /// The agent ended the turn without the work, at a limit or by refusing.
    /// **Still a failed turn** to everything that asks whether the session
    /// failed, since the work was never done; only how it reads differs.
    CutShort(CutShort),
}

/// Why an agent ended a turn without the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutShort {
    /// It ran out of room for its reply.
    OutputLimit,
    /// It reached its limit of requests for one turn.
    RequestLimit,
    /// It declined to go on.
    Refused,
}

impl CutShort {
    /// What stopped the turn, as the card's head says it.
    pub fn title(self) -> &'static str {
        match self {
            Self::OutputLimit => "Stopped at the output limit",
            Self::RequestLimit => "Stopped at the request limit",
            Self::Refused => "The agent declined to go on",
        }
    }

    /// What it means, under the head.
    pub fn sentence(self) -> &'static str {
        match self {
            Self::OutputLimit => {
                "The agent ran out of room for this reply. What it did so far is kept."
            }
            Self::RequestLimit => {
                "The agent reached its limit of requests for one turn. What it did so far is kept."
            }
            Self::Refused => "It ended the turn without doing the work.",
        }
    }

    /// Whether asking the agent to carry on can get the rest: after a limit,
    /// yes; after a refusal, the same prompt would only be refused again.
    pub fn continues(self) -> bool {
        match self {
            Self::OutputLimit | Self::RequestLimit => true,
            Self::Refused => false,
        }
    }
}

/// How a turn ended, as its closing line says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnEnding {
    Finished,
    Failed,
    /// Stopped by a cancel, at a limit, or by a refusal.
    Stopped,
}

impl NoticeLevel {
    pub fn parse(s: &str) -> Self {
        match s {
            "error" => Self::Error,
            "failed" => Self::Failed,
            "stopped" => Self::Stopped,
            "output-limit" => Self::CutShort(CutShort::OutputLimit),
            "request-limit" => Self::CutShort(CutShort::RequestLimit),
            "refused" => Self::CutShort(CutShort::Refused),
            _ => Self::Info,
        }
    }
    /// The archived form. Info is the empty string so a quiet notice costs no
    /// key on disk.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Info => "",
            Self::Error => "error",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
            Self::CutShort(CutShort::OutputLimit) => "output-limit",
            Self::CutShort(CutShort::RequestLimit) => "request-limit",
            Self::CutShort(CutShort::Refused) => "refused",
        }
    }

    /// Whether a turn ending on this notice failed, to everything that asks.
    pub fn fails_turn(self) -> bool {
        match self {
            Self::Failed | Self::CutShort(_) => true,
            Self::Info | Self::Error | Self::Stopped => false,
        }
    }

    /// Whether the notice is a failure rather than a remark.
    pub fn is_failure(self) -> bool {
        match self {
            Self::Info | Self::Stopped => false,
            Self::Error | Self::Failed | Self::CutShort(_) => true,
        }
    }
}

impl ChatItem {
    /// A quiet line about the session.
    pub fn notice(text: impl Into<String>) -> Self {
        Self::Notice {
            text: text.into(),
            level: NoticeLevel::Info,
            detail: None,
        }
    }

    /// A failure the user has to see, and the machine text the agent attached
    /// to it.
    pub(crate) fn failure(
        text: impl Into<String>,
        level: NoticeLevel,
        detail: Option<String>,
    ) -> Self {
        Self::Notice {
            text: text.into(),
            level,
            detail,
        }
    }
}

/// Whole seconds from `started` to `now`, or none where either is unknown.
pub(super) fn took(started: Option<Instant>, now: Option<Now>) -> u64 {
    started.zip(now).map_or(0, |(started, now)| {
        now.at.saturating_duration_since(started).as_secs()
    })
}
