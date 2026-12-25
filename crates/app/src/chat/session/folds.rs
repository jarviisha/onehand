//! What the reader has open: every fold in a session's transcript, and the
//! diffs a turn's file rows open into.
//!
//! **View state, kept here and nowhere in core.** What opens by itself (a
//! step running or one that just failed, a thought still being written) is
//! the model's to say, and for a block of work the layout's; what the reader
//! opened or closed on top of that is this side's, keyed by position, and
//! forgotten when the transcript is numbered afresh.

use super::ChatSession;
use onehand_core::chat::TranscriptItemId;

impl crate::chat::viewport::Opened for ChatSession {
    fn cluster(&self, anchor: TranscriptItemId, itself: bool) -> bool {
        self.activity_is_open(anchor, itself)
    }

    fn item(&self, at: TranscriptItemId, itself: bool) -> bool {
        self.item_is_open(at, itself)
    }

    fn turn(&self, anchor: TranscriptItemId, itself: bool) -> bool {
        self.turn_is_open(anchor, itself)
    }

    /// Closing by itself, it stays open for a reader who is in it: who
    /// scrolled up from its end, or opened something it holds. Asked of the box
    /// once, as it closes: what is pressed elsewhere later opens nothing.
    fn block(&self, anchor: TranscriptItemId, itself: bool) -> bool {
        let mut chosen = self.block_open.borrow_mut();
        let scroll = self.block_scroll.borrow();
        if let Some(scroll) = scroll.get(&anchor).filter(|_| !itself) {
            chosen.entry(anchor).or_insert_with(|| scroll.is_left());
        }
        chosen.get(&anchor).copied().unwrap_or(itself)
    }
}

impl ChatSession {
    /// How many times a fold was toggled, for a layout built from the folds.
    pub fn folds(&self) -> u64 {
        self.folds
    }

    fn fold_changed(&mut self) {
        self.folds = self.folds.wrapping_add(1);
    }

    /// Whether the item at `target` is open: the reader's choice once they
    /// made one, else `default`, what the item does by itself.
    pub fn item_is_open(&self, target: TranscriptItemId, default: bool) -> bool {
        self.item_open.get(&target).copied().unwrap_or(default)
    }

    /// Open or close the item at `target`, which shows `default` until the
    /// reader chooses.
    ///
    /// **The choice is kept against a default that moves**: a step opens
    /// while it runs and when it fails, and a reader who closed it keeps it
    /// closed, so a failure never forces a row open with no way to shut it.
    pub fn toggle_item(&mut self, target: TranscriptItemId, default: bool) {
        let now = self.item_is_open(target, default);
        self.item_open.insert(target, !now);
        self.stay_by(target);
        self.fold_changed();
    }

    /// Whether the step at `target` shows output section `section` past its
    /// cut.
    pub fn out_is_open(&self, target: TranscriptItemId, section: usize) -> bool {
        self.out_open.contains(&(target, section))
    }

    /// Show output section `section` of the step at `target` past its cut, or
    /// cut it again. Leaves `folds` alone: the run layout never reads an
    /// output well, and the row it sits in is drawn from the item either way.
    pub fn toggle_out(&mut self, target: TranscriptItemId, section: usize) {
        if !self.out_open.remove(&(target, section)) {
            self.out_open.insert((target, section));
        }
        self.stay_by(target);
    }

    /// Where the box of the cluster anchored at `anchor` is scrolled to: made
    /// when it is first drawn open, at the end of work still `going`, else at
    /// the start.
    pub fn cluster_scroll(&self, anchor: TranscriptItemId, going: bool) -> onehand_ui::RowScroll {
        self.scroll_of(anchor, going)
    }

    fn scroll_of(&self, key: TranscriptItemId, going: bool) -> onehand_ui::RowScroll {
        self.row_scroll
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| onehand_ui::RowScroll::new(going))
            .clone()
    }

    /// What the line of the cluster anchored at `anchor` takes the keyboard
    /// with, kept here so it outlives the row, which is drawn anew each frame.
    pub fn cluster_focus(&self, anchor: TranscriptItemId, cx: &gpui::App) -> gpui::FocusHandle {
        self.line_focus
            .borrow_mut()
            .entry(anchor)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// Where the float on subagent `card` is scrolled to, made as a cluster's
    /// is. Its clusters have no box of their own: their rows are the float's.
    pub fn card_scroll(&self, card: u64, going: bool) -> onehand_ui::RowScroll {
        self.scroll_of(float_box(card), going)
    }

    /// The float opens on subagent `card` afresh.
    pub fn forget_card_scroll(&self, card: u64) {
        self.row_scroll.borrow_mut().remove(&float_box(card));
    }

    /// Something was opened or closed at `target`: the box holding it does
    /// not run on to its new end, past what the reader pressed.
    ///
    /// In a card that is the float. In the conversation it is the block of its
    /// cycle, or, each step shown on its own, the cluster that starts nearest
    /// before it: a cluster is every step between two paragraphs, so only what
    /// is no step (a thought) stands after one and outside it.
    fn stay_by(&self, target: TranscriptItemId) {
        use TranscriptItemId::InCard;
        self.stay_by_block(target);
        let held = self.row_scroll.borrow();
        let nearest = match target {
            InCard { card, .. } => held.get(&float_box(card)),
            _ if !matches!(
                self.chat.item_at(target),
                Some(onehand_core::chat::ChatItem::Tool(_))
            ) =>
            {
                None
            }
            _ => held
                .iter()
                .filter(|(anchor, _)| is_before(anchor, target))
                .max_by_key(|(anchor, _)| anchor.index())
                .map(|(_, scroll)| scroll),
        };
        if let Some(scroll) = nearest {
            scroll.stay();
        }
    }

    /// The same for the block of `target`'s cycle, which holds all of its work,
    /// thoughts among it.
    fn stay_by_block(&self, target: TranscriptItemId) {
        let blocks = self.block_scroll.borrow();
        let block = blocks
            .iter()
            .filter(|(anchor, _)| is_before(anchor, target))
            .max_by_key(|(anchor, _)| anchor.index());
        // The nearest one drawn, which can be an earlier cycle's.
        if let Some((anchor, scroll)) = block
            && self
                .chat
                .cycle_began(target)
                .is_none_or(|began| began == *anchor)
        {
            scroll.stay();
        }
    }

    /// Whether the prompt at `target` is shown whole past its cut.
    pub fn prompt_is_open(&self, target: TranscriptItemId) -> bool {
        self.prompt_open.contains(&target)
    }

    /// Show the prompt at `target` whole, or cut it again.
    pub fn toggle_prompt(&mut self, target: TranscriptItemId) {
        if !self.prompt_open.remove(&target) {
            self.prompt_open.insert(target);
        }
        self.fold_changed();
    }

    /// Whether the activity run anchored at `anchor` is showing its steps:
    /// the reader's choice once they made one, else `default`.
    pub fn activity_is_open(&self, anchor: TranscriptItemId, default: bool) -> bool {
        self.activity_open.get(&anchor).copied().unwrap_or(default)
    }

    /// Hold the activity run anchored at `anchor` open or closed, whatever
    /// it goes on to do.
    pub fn set_activity_open(&mut self, anchor: TranscriptItemId, open: bool) {
        self.activity_open.insert(anchor, open);
        match anchor {
            TranscriptItemId::InCard { .. } => self.stay_by(anchor),
            // Opened again, its box starts afresh.
            _ => {
                self.row_scroll.borrow_mut().remove(&anchor);
                self.stay_by_block(anchor);
            }
        }
        self.fold_changed();
    }

    /// Hold the block of work of the cycle `anchor` began open or closed. Its
    /// box starts afresh.
    pub fn set_block_open(&mut self, anchor: TranscriptItemId, open: bool) {
        self.block_open.borrow_mut().insert(anchor, open);
        self.block_scroll.borrow_mut().remove(&anchor);
        self.fold_changed();
    }

    /// Where the box of the block of the cycle `anchor` began is scrolled to,
    /// made as a cluster's is.
    pub fn block_scroll(&self, anchor: TranscriptItemId, going: bool) -> onehand_ui::RowScroll {
        self.block_scroll
            .borrow_mut()
            .entry(anchor)
            .or_insert_with(|| onehand_ui::RowScroll::new(going))
            .clone()
    }

    /// What that block's line takes the keyboard with.
    pub fn block_focus(&self, anchor: TranscriptItemId, cx: &gpui::App) -> gpui::FocusHandle {
        self.block_focus
            .borrow_mut()
            .entry(anchor)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// Whether the section anchored at `anchor` is showing its steps.
    pub fn section_is_open(&self, anchor: TranscriptItemId) -> bool {
        self.section_open.contains(&anchor)
    }

    /// Fold or unfold the section anchored at `anchor`.
    pub fn toggle_section(&mut self, anchor: TranscriptItemId) {
        if !self.section_open.remove(&anchor) {
            self.section_open.insert(anchor);
        }
        self.stay_by(anchor);
        self.fold_changed();
    }

    /// Whether the turn summary anchored at `anchor` is open, given what it
    /// would do if nobody had said.
    pub fn turn_is_open(&self, anchor: TranscriptItemId, default: bool) -> bool {
        self.turn_open.get(&anchor).copied().unwrap_or(default)
    }

    /// Open or close the turn summary anchored at `anchor`.
    pub fn toggle_turn(&mut self, anchor: TranscriptItemId, default: bool) {
        let now = self.turn_is_open(anchor, default);
        self.turn_open.insert(anchor, !now);
        self.fold_changed();
    }

    /// Whether `path`'s diff is showing under the turn anchored at `anchor`.
    pub fn file_is_open(&self, anchor: TranscriptItemId, path: &str) -> bool {
        // **Built and asked, not scanned.** This is answered once per file row
        // per frame, so walking the set turns a turn's worth of rows into a
        // quadratic over what the whole conversation has open.
        self.file_open.contains_key(&(anchor, path.to_string()))
    }

    /// Show or hide `path`'s diff under the turn anchored at `anchor`.
    ///
    /// **The diff is computed here, once, and kept.** Taking it in the renderer
    /// instead put an LCS over two whole files inside a render pass -- which
    /// runs on every frame the row is on screen, for as long as it is open, and
    /// the table that diff builds is megabytes wide on a large file. The row
    /// changes what it draws only when somebody clicks it, so this is the one
    /// moment the work is actually needed.
    pub fn toggle_file(&mut self, anchor: TranscriptItemId, path: &str, body: &[TranscriptItemId]) {
        let key = (anchor, path.to_string());
        if self.file_open.remove(&key).is_none() {
            let rows = self.with_turn_items(body, |items| {
                onehand_core::chat::turn_file_diff(items, path)
            });
            self.file_open.insert(key, rows);
        }
        self.fold_changed();
    }

    /// The diff showing under `path`'s row, if it is showing.
    pub fn file_diff(
        &self,
        anchor: TranscriptItemId,
        path: &str,
    ) -> Option<&[onehand_core::diff::Row]> {
        self.file_open
            .get(&(anchor, path.to_string()))
            .map(Vec::as_slice)
    }
    /// Run `f` over the transcript items `body` names.
    ///
    /// The summary block holds a turn's items by id rather than by value, so
    /// this is how it reaches them when a row is opened -- and it is a closure
    /// rather than a returned `Vec<&ChatItem>` because those borrow the chat
    /// this session owns.
    pub fn with_turn_items<T>(
        &self,
        body: &[TranscriptItemId],
        f: impl FnOnce(&[&onehand_core::chat::ChatItem]) -> T,
    ) -> T {
        let items: Vec<&onehand_core::chat::ChatItem> = body
            .iter()
            .filter_map(|target| self.chat.item_at(*target))
            .collect();
        f(&items)
    }

    /// Folds are keyed by position, and the transcript is numbered afresh,
    /// so a choice kept from before would land on an unrelated step.
    pub(super) fn forget_folds(&mut self) {
        self.numbering = self.chat.numbering();
        self.activity_open.clear();
        self.section_open.clear();
        self.prompt_open.clear();
        self.turn_open.clear();
        self.file_open.clear();
        self.item_open.clear();
        self.out_open.clear();
        self.row_scroll.borrow_mut().clear();
        self.line_focus.borrow_mut().clear();
        self.block_open.borrow_mut().clear();
        self.block_scroll.borrow_mut().clear();
        self.block_focus.borrow_mut().clear();
        self.fold_changed();
    }
}

/// What the float on subagent `card` keeps its scroll under: the card's first
/// place, which no cluster in it uses, since none there has a box.
fn float_box(card: u64) -> TranscriptItemId {
    TranscriptItemId::InCard { card, index: 0 }
}

/// Whether `anchor` is `target` or stands before it, in the same list.
fn is_before(anchor: &TranscriptItemId, target: TranscriptItemId) -> bool {
    use TranscriptItemId::{History, Live};
    anchor.index() <= target.index()
        && matches!(
            (anchor, target),
            (History(_), History(_)) | (Live(_), Live(_))
        )
}
