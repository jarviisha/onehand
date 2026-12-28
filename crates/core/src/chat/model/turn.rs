use super::cycle::End;
use super::items::{
    AskItem, ChatItem, NoticeLevel, PermItem, TranscriptItemId, TurnAnswer, UserMsg,
};
use super::{Chat, LastSaid, Link, Replay, Reply, SubagentState};
use crate::acp::{AcpRequest, Attachment, ElicitOutcome, ToolStatus};
use crate::attachment::{AttachmentDelivery, AttachmentSnapshot, StagedAttachment};
use crate::git::start::{Began, Start, Stood};

/// Why a composed prompt cannot be sent right now.
///
/// Ordered by which answer is the most useful one to give: a turn already
/// running outranks anything about the prompt itself, and a file that failed to
/// read outranks an empty buffer because it is a condition the user has to
/// clear rather than one more thing to type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubmitBlock {
    /// Nothing typed and nothing staged.
    Empty,
    /// A turn is already in flight.
    Busy,
    /// A staged file could not be read, by name.
    UnreadableAttachment(String),
    /// No live request channel: still connecting, or the adapter is gone.
    NotConnected,
    /// The prompt waits on something the front end is doing first, said in
    /// a person's words: an offloaded project's code on its way to its host.
    Waiting(String),
    /// The session is moving to another agent entry.
    Switching,
    /// The session owes its agent the earlier conversation, which only a
    /// person's prompt carries.
    HandoffOwed,
}

impl SubmitBlock {
    /// What to tell the user, on the control that refused.
    pub fn hint(&self) -> String {
        match self {
            Self::Empty => "Write a prompt first".to_string(),
            Self::Busy => "The agent is still working on the last turn".to_string(),
            Self::UnreadableAttachment(name) => format!("{name} could not be read; remove it"),
            Self::NotConnected => "The agent is not connected".to_string(),
            Self::Waiting(why) => why.clone(),
            Self::Switching => "The session is switching to another agent".to_string(),
            Self::HandoffOwed => {
                "Send a prompt here first: it hands the agent the earlier conversation".to_string()
            }
        }
    }
}

/// A prompt written while the agent was still working on the last one.
///
/// Kept whole rather than as text: an attachment staged beside it is part of
/// the same message, and dropping it on the way into the queue would send a
/// prompt that refers to a file the agent was never given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedPrompt {
    pub text: String,
    pub attachments: Vec<StagedAttachment>,
}

/// What is wrong with a prompt as written, before any agent is asked:
/// nothing in it, or a staged file that cannot be read. One rule for a
/// session's Send and for a page's, which has no session yet; a page that
/// `carries` a prompt of its own, an issue's, sends with nothing added.
pub fn draft_blocker(
    text: &str,
    staged: &[StagedAttachment],
    carries: bool,
) -> Option<SubmitBlock> {
    // Named, because "one of your attachments" sends the user looking
    // through the whole tray for the one with the red edge.
    if let Some(bad) = staged
        .iter()
        .find(|a| matches!(a.delivery, AttachmentDelivery::Unavailable))
    {
        return Some(SubmitBlock::UnreadableAttachment(bad.name.clone()));
    }
    if text.trim().is_empty() && staged.is_empty() && !carries {
        return Some(SubmitBlock::Empty);
    }
    None
}

impl Chat {
    /// Every still-pending (unresolved) permission with its live-items index,
    /// in transcript order. Rendered as a slide-up prompt above the composer
    /// (resolved ones stay inline in the transcript as an audit trail).
    pub fn pending_permissions(&self) -> Vec<(usize, &PermItem)> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| match it {
                ChatItem::Permission(p) if p.resolved.is_none() => Some((i, p)),
                _ => None,
            })
            .collect()
    }

    /// Mark a permission resolved with the chosen option's display name.
    pub(crate) fn resolve_permission(&mut self, idx: usize, option_name: String) {
        if let Some(ChatItem::Permission(p)) = self.items.get_mut(idx) {
            p.resolved = Some(option_name);
            self.touch();
        }
    }

    /// Answer the permission at `idx` with `option_id`: tell the adapter, then
    /// record the choice on the card.
    ///
    /// Lives here for the same reason [`Self::answer_ask`] does. Split across
    /// the view — resolve the option's display name, send the rpc, then call
    /// `resolve_permission` — it is three steps that must all happen, in order,
    /// on the one path where getting it wrong leaves the agent parked
    /// forever. One method is one chance to get it wrong.
    pub(crate) fn answer_permission(&mut self, idx: usize, option_id: &str) {
        let Some(ChatItem::Permission(p)) = self.items.get(idx) else {
            return;
        };
        if p.resolved.is_some() {
            return;
        }
        let name = p.option_name(option_id);
        let rpc_id = p.req.rpc_id.clone();

        self.request(AcpRequest::PermissionResponse {
            rpc_id,
            option_id: Some(option_id.to_string()),
        });
        self.resolve_permission(idx, name);
    }

    /// The still-open question at `idx`, mutable, for the drive's answers to
    /// edit in place before it is sent.
    pub(crate) fn ask_at_mut(&mut self, idx: usize) -> Option<&mut AskItem> {
        match self.items.get_mut(idx) {
            Some(ChatItem::Ask(a)) if a.resolved.is_none() => Some(a),
            _ => None,
        }
    }

    /// The same question, read-only — what a key press asks before it acts, so
    /// that what row a number names is answered by the model rather than
    /// recomputed at the keyboard.
    pub fn ask_at(&self, idx: usize) -> Option<&AskItem> {
        match self.items.get(idx) {
            Some(ChatItem::Ask(a)) if a.resolved.is_none() => Some(a),
            _ => None,
        }
    }

    /// Every unanswered question with its live-items index, in transcript order
    /// — pinned above the composer just like [`Self::pending_permissions`].
    pub fn pending_asks(&self) -> Vec<(usize, &AskItem)> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| match it {
                ChatItem::Ask(a) if a.resolved.is_none() => Some((i, a)),
                _ => None,
            })
            .collect()
    }

    /// What the session waits on a person for, in one line: its oldest
    /// unanswered permission (`asks permission: <title>`) or question
    /// (`asks: <its message>`), each named by the subagent asking when one is.
    pub fn waiting_line(&self) -> Option<String> {
        let permission = self.pending_permissions().into_iter().map(|(at, p)| {
            (
                at,
                p.asker.as_deref(),
                format!("asks permission: {}", p.req.title),
            )
        });
        let ask = self
            .pending_asks()
            .into_iter()
            .map(|(at, a)| (at, a.asker.as_deref(), format!("asks: {}", a.req.message)));
        let (_, asker, what) = permission.chain(ask).min_by_key(|(at, _, _)| *at)?;
        Some(match asker {
            Some(name) => format!("{name} {what}"),
            None => what,
        })
    }

    /// Answer the question at `idx` and settle its card. `Decline` is the Skip
    /// button: the model is told the user passed and the turn carries on.
    pub(crate) fn answer_ask(&mut self, idx: usize, skip: bool) {
        let Some(a) = self.ask_at_mut(idx) else {
            return;
        };
        let outcome = if skip {
            ElicitOutcome::Decline
        } else {
            ElicitOutcome::Accept(a.answers())
        };
        let rpc_id = a.req.rpc_id.clone();
        let summary = a.summary();
        a.settle(if skip { "Skipped".into() } else { summary }, !skip);
        self.request(AcpRequest::ElicitationResponse { rpc_id, outcome });
        self.touch();
    }

    /// Apply a request this session's person made earlier, replayed from a
    /// journal: the transcript changes as it did then and nothing is sent.
    pub(super) fn echo(&mut self, request: AcpRequest) {
        match request {
            AcpRequest::Prompt { text, .. } => {
                self.begin_turn(text, Vec::new(), self.event_time());
            }
            AcpRequest::PermissionResponse { rpc_id, option_id } => {
                let at = self.items.iter().position(|it| {
                    matches!(it, ChatItem::Permission(p) if p.resolved.is_none() && p.req.rpc_id == rpc_id)
                });
                let Some((at, ChatItem::Permission(p))) = at.map(|at| (at, &self.items[at])) else {
                    return;
                };
                let name = match option_id {
                    Some(id) => p.option_name(&id),
                    None => "Cancelled".into(),
                };
                self.resolve_permission(at, name);
            }
            AcpRequest::ElicitationResponse { rpc_id, outcome } => {
                let ask = self.items.iter_mut().find_map(|it| match it {
                    ChatItem::Ask(a) if a.resolved.is_none() && a.req.rpc_id == rpc_id => Some(a),
                    _ => None,
                });
                if let Some(a) = ask {
                    match outcome {
                        // The card reads as it did when it was answered live.
                        ElicitOutcome::Accept(answers) => {
                            let said = match a.fill(&answers) {
                                true => a.summary(),
                                false => "Answered".into(),
                            };
                            a.settle(said, true);
                        }
                        ElicitOutcome::Decline => a.settle("Skipped".into(), false),
                        ElicitOutcome::Cancel => a.settle("Cancelled".into(), false),
                    }
                    self.touch();
                }
            }
            AcpRequest::Cancel => {
                // Nothing is sent: the channel is set aside while the cards settle.
                let tx = self.tx.take();
                self.cancel_turn();
                self.tx = tx;
            }
            // Where a live pick leaves the picker, with nothing sent and
            // nothing counted as waiting: the agent answered it long ago.
            AcpRequest::SetMode(mode) => self.current_mode = Some(mode),
            AcpRequest::SetConfigOption { config_id, value } => {
                self.set_config_current(&config_id, &value);
            }
            // The agent's own `Background` events carry this.
            AcpRequest::StopBackground { .. } => {}
        }
    }

    /// Stop the in-flight turn.
    ///
    /// Cancelling **must** resolve the turn's parked permissions first. ACP
    /// requires it: leave them and the adapter's `session/request_permission`
    /// dangles forever, the card keeps live-looking buttons whose later click
    /// would echo an rpc id a since-restarted adapter never issued, and the
    /// rail dot stays stuck on "waiting for you". Ordering this correctly is
    /// exactly the kind of thing a second front end gets wrong, so it lives
    /// here rather than in either one.
    pub(crate) fn cancel_turn(&mut self) {
        self.cancelled = true;
        self.cancel_pending_permissions(false);
        self.request(AcpRequest::Cancel);
    }

    /// Answer every still-pending permission with the `cancelled` outcome and
    /// mark its card resolved. ACP requires a cancelled turn to resolve its
    /// pending `session/request_permission`s — without this the adapter's
    /// request dangles forever, the card's buttons stay live (a later click
    /// would echo an rpc id a since-restarted adapter never issued), and the
    /// rail dot stays stuck on "waiting for you". With no live `tx`
    /// (disconnected) the cards are still resolved locally.
    /// Close off every step the turn left in flight.
    ///
    /// **A turn ending is the last word on its own steps.** Nothing more will
    /// arrive for a call the adapter never settled -- a cancelled turn is the
    /// ordinary way that happens, and an adapter that simply moved on is the
    /// other -- so a step left `InProgress` stays that way for the rest of the
    /// conversation. Everything downstream reads it as live: the cluster it is
    /// in says it is still running and never reports how long it took, and the
    /// line at the foot of the transcript counts it among the steps in flight
    /// for every later turn.
    ///
    /// **`Failed` and not `Completed`.** What is known is that it did not
    /// report finishing; calling that success is the one reading the transcript
    /// cannot recover from, since a card claiming a write went through is worse
    /// than one saying it is unclear. This is the same answer
    /// `cancel_pending_permissions` gives a dangling card one line above.
    pub(super) fn settle_running_steps(&mut self, to: ToolStatus) {
        super::apply::settle_steps(&mut self.items, self.told, to);
    }

    /// Whether the turn running now already says it was stopped.
    pub(super) fn turn_says_stopped(&self) -> bool {
        self.items
            .iter()
            .rev()
            .take_while(|item| !matches!(item, ChatItem::User(_)))
            .any(|item| {
                matches!(
                    item,
                    ChatItem::Notice {
                        level: NoticeLevel::Stopped,
                        ..
                    }
                )
            })
    }

    ///
    /// `spare_working` leaves alone a request whose asker is a subagent still
    /// working: at a turn's end that is a background subagent, which outlives
    /// the turn and still waits for the answer. A Stop or a lost link spares
    /// nothing.
    pub(crate) fn cancel_pending_permissions(&mut self, spare_working: bool) {
        let asker_works = |child: &Option<String>| {
            child
                .as_deref()
                .and_then(|id| self.subagent(id))
                .is_some_and(|card| card.state == super::SubagentState::Working)
        };
        let spared: Vec<usize> = match spare_working {
            true => self
                .items
                .iter()
                .enumerate()
                .filter(|(_, it)| match it {
                    ChatItem::Permission(p) => asker_works(&p.req.child),
                    ChatItem::Ask(a) => asker_works(&a.req.child),
                    _ => false,
                })
                .map(|(at, _)| at)
                .collect(),
            false => Vec::new(),
        };
        for (at, it) in self.items.iter_mut().enumerate() {
            if spared.contains(&at) {
                continue;
            }
            match it {
                ChatItem::Permission(p) if p.resolved.is_none() => {
                    if self.tx.is_some() {
                        self.outbox.push(AcpRequest::PermissionResponse {
                            rpc_id: p.req.rpc_id.clone(),
                            option_id: None,
                        });
                    }
                    p.resolved = Some("Cancelled".into());
                }
                // A parked question dangles the same way — the agent's asking
                // tool call blocks on our answer. `Cancel` (not `Decline`)
                // aborts that tool call, which is what a cancelled turn means.
                ChatItem::Ask(a) if a.resolved.is_none() => {
                    if self.tx.is_some() {
                        self.outbox.push(AcpRequest::ElicitationResponse {
                            rpc_id: a.req.rpc_id.clone(),
                            outcome: ElicitOutcome::Cancel,
                        });
                    }
                    a.resolved = Some("Cancelled".into());
                }
                _ => {}
            }
        }
    }

    /// The item list a toggle targets: live items or the read-only history.
    pub(super) fn list(&self, target: TranscriptItemId) -> &[ChatItem] {
        match target {
            TranscriptItemId::History(_) => &self.history,
            TranscriptItemId::Live(_) => &self.items,
            TranscriptItemId::InCard { card, .. } => {
                self.card(card).map_or(&[][..], |card| &card.items)
            }
        }
    }

    /// Why this prompt cannot be sent, or `None` when it can.
    ///
    /// The rule lives here, not in a front end: what makes a prompt sendable —
    /// non-blank *or* carrying attachments, no attachment that failed to read, a
    /// live request channel, and no turn already in flight — is a property of
    /// the conversation. Restating it per front end is how two of them come to
    /// disagree about when Send is allowed.
    ///
    /// It answers with the *reason* rather than a bool because a Send that
    /// refuses without saying why is indistinguishable, from the outside, from
    /// one that is broken: the front end needs the reason to put on the button.
    pub fn submit_blocker(&self, text: &str, staged: &[StagedAttachment]) -> Option<SubmitBlock> {
        if self.busy {
            return Some(SubmitBlock::Busy);
        }
        self.prompt_blocker(text, staged)
    }

    /// Everything wrong with the prompt itself, ignoring the running turn.
    ///
    /// Split out because the queue asks a different question: a turn in flight
    /// is what queueing is *for*, while an unreadable attachment is no more
    /// sendable in a minute than it is now.
    fn prompt_blocker(&self, text: &str, staged: &[StagedAttachment]) -> Option<SubmitBlock> {
        if let Some(block) = draft_blocker(text, staged, false) {
            return Some(block);
        }
        if self.tx.is_none() {
            return Some(SubmitBlock::NotConnected);
        }
        self.changing_block()
    }

    /// Why nothing goes to the agent while onehand changes the checkout it
    /// works in, whoever sends it.
    pub fn changing_block(&self) -> Option<SubmitBlock> {
        let what = self.changing.as_ref()?;
        Some(SubmitBlock::Waiting(format!("Wait a moment: {what}")))
    }

    /// Hold a prompt until the running turn ends.
    ///
    /// Only when a turn is what stands in the way — the queue is not a place to
    /// park a prompt that could not be sent for any other reason, since nothing
    /// about the end of a turn fixes an unreadable attachment or an adapter that
    /// is gone. Anything else is still a refusal, and still says why.
    ///
    /// Replaces whatever was queued: one prompt is waiting, and the second one
    /// written is the one the user means.
    pub(crate) fn queue(&mut self, text: &str, staged: &[StagedAttachment]) -> bool {
        if !self.busy || self.prompt_blocker(text, staged).is_some() {
            return false;
        }
        self.queued = Some(QueuedPrompt {
            text: text.trim().to_string(),
            attachments: staged.to_vec(),
        });
        true
    }

    /// Take the queued prompt back, for a front end putting it back in its
    /// composer.
    pub(crate) fn unqueue(&mut self) -> Option<QueuedPrompt> {
        self.queued.take()
    }

    /// Stage a user prompt locally (called when the user submits), with any
    /// files that were attached (listed inside the prompt's own card).
    /// Submit a prompt, starting a turn. Returns `false` when nothing was sent,
    /// in which case the caller must leave its composer and staging untouched.
    ///
    /// `staged` is borrowed rather than consumed so a refusal costs the caller
    /// nothing to recover from.
    pub(crate) fn submit(&mut self, text: &str, staged: &[StagedAttachment]) -> bool {
        if self.submit_blocker(text, staged).is_some() {
            return false;
        }
        let text = text.trim();

        let request = AcpRequest::Prompt {
            text: text.to_string(),
            attachments: staged
                .iter()
                .map(|a| Attachment {
                    path: a.path.clone(),
                })
                .collect(),
        };
        // Refused *before* recording the turn locally: a link that is down
        // must not leave a prompt in the transcript that no agent received.
        if self.tx.is_none() {
            return false;
        }
        self.request(request);
        // On a host it is the host's copy the agent works in.
        if self.began == Began::NotYet && !self.host_answers {
            self.began = Began::At(Start {
                at: self.wall(),
                stood: None,
            });
            self.begins = true;
        }
        // Typed here and now, whatever a replay before it said of its own times.
        self.begin_turn(
            text.to_string(),
            staged
                .iter()
                .cloned()
                .map(StagedAttachment::snapshot)
                .collect(),
            self.wall(),
        );
        true
    }

    /// Whether the conversation was sent its first prompt, and what is known
    /// of when.
    pub fn began(&self) -> &Began {
        match self.host_answers {
            true => &Began::OnHost,
            false => &self.began,
        }
    }

    /// Whether the first prompt went since last asked.
    pub(crate) fn take_begins(&mut self) -> bool {
        std::mem::take(&mut self.begins)
    }

    /// The checkout stood at `stood` as the first prompt went.
    pub(crate) fn stood(&mut self, stood: Stood) {
        if let Began::At(start) = &mut self.began {
            start.stood = Some(stood);
        }
    }

    /// Send onehand's own `text` to the agent as a note: a prompt, drawn as a
    /// line of its own. `false` when nothing was sent, as [`Self::submit`].
    ///
    /// **Not counted in [`Self::prompts_sent`].** That count is who has
    /// prompted the session: a rise past what a lead or a run sent reads as
    /// the person taking it over. A note is neither's, and counted, the first
    /// one to a lead that is itself a worker, or to a run's session, would
    /// read as the person holding it.
    pub(crate) fn submit_note(&mut self, text: &str) -> bool {
        if !self.submit(text, &[]) {
            return false;
        }
        self.prompts_sent -= 1;
        if let Some(ChatItem::User(user)) = self.items.last_mut() {
            user.note = true;
        }
        true
    }

    /// The local half of sending a prompt, shared by a live send and a replayed
    /// one so the two cannot drift.
    fn begin_turn(&mut self, text: String, attachments: Vec<AttachmentSnapshot>, sent_at: u64) {
        self.prompts_sent += 1;
        self.cancelled = false;
        self.cut_off = false;
        self.woken = false;
        self.push_user(text, attachments, sent_at);
        self.busy = true;
    }

    pub(crate) fn push_user(
        &mut self,
        text: String,
        attachments: Vec<AttachmentSnapshot>,
        sent_at: u64,
    ) {
        // A user prompt ends the replay window, but must NOT drop the loaded
        // history: if `session/load` succeeded while replaying nothing (the
        // protocol allows it), that history is the only copy of the
        // conversation — clearing it here would erase it from the archive on
        // the next turn-end save. Keep it as read-only context instead.
        //
        // The same call covers the harder half: a replay that started, stopped
        // partway, and was then typed over. Settling puts the adopted copy back
        // when what arrived was less than what was adopted, so the prompt is
        // added to the whole conversation rather than to a fragment of it —
        // and it leaves the mark saying which of the two the file now holds,
        // which is what keeps this prompt from being written as message one of
        // a conversation that already has forty.
        self.settle_replay();
        self.last_activity = Some(sent_at);
        self.items.push(ChatItem::User(UserMsg {
            text,
            attachments,
            sent_at: Some(sent_at),
            completed_at: None,
            note: false,
        }));
        // A locally-staged prompt is complete — nothing may append to it.
        self.user_chunk_open = false;
        self.touch();
    }

    /// Close the most recent locally-timed turn, past any prompt the agent put
    /// inside it itself. A replayed/legacy prompt has
    /// no `sent_at`, so it is deliberately left without a synthetic duration.
    pub(super) fn finish_active_turn(&mut self, completed_at: u64) {
        let Some(ChatItem::User(user)) = self
            .items
            .iter_mut()
            .rev()
            .find(|item| matches!(item, ChatItem::User(user) if user.sent_at.is_some()))
        else {
            return;
        };
        if user.sent_at.is_some() && user.completed_at.is_none() {
            user.completed_at = Some(completed_at);
        }
    }

    /// Whether the item at `target` belongs to the turn running now: a live
    /// item with no prompt after it, while the session is busy. An earlier
    /// turn's step left in hand is not being worked on, whatever runs later.
    pub fn in_running_turn(&self, target: TranscriptItemId) -> bool {
        let idx = match target {
            TranscriptItemId::Live(idx) => idx,
            TranscriptItemId::History(_) => return false,
            // Worked on while its card works.
            TranscriptItemId::InCard { card, .. } => {
                return self
                    .card(card)
                    .is_some_and(|card| card.state == super::SubagentState::Working);
            }
        };
        self.busy
            && self
                .items
                .get(idx + 1..)
                .is_some_and(|after| !after.iter().any(|it| matches!(it, ChatItem::User(_))))
    }

    /// Whether the item at `target` belongs to what the agent is doing now:
    /// the turn running, or the cycle it is writing by itself.
    pub fn worked_on_now(&self, target: TranscriptItemId) -> bool {
        let of_its_own = || match target {
            TranscriptItemId::Live(idx) => self
                .items
                .get(idx + 1..)
                .is_some_and(|after| !after.iter().any(super::cycle::starts)),
            TranscriptItemId::History(_) | TranscriptItemId::InCard { .. } => false,
        };
        self.in_running_turn(target) || (self.writing_by_itself() && of_its_own())
    }

    /// Where the cycle holding the item at `idx` of `items` runs from and to,
    /// its prompt or its [`Woke`](super::Woke) left out.
    fn cycle_around(items: &[ChatItem], idx: usize) -> std::ops::Range<usize> {
        let idx = idx.min(items.len());
        let start = items[..idx]
            .iter()
            .rposition(super::cycle::starts)
            .map_or(0, |at| at + 1);
        let end = items
            .get(idx + 1..)
            .and_then(|rest| rest.iter().position(super::cycle::starts))
            .map_or(items.len(), |at| idx + 1 + at);
        start..end
    }

    /// For the agent block at `idx`, describe its cycle for the Copy affordance
    /// (see [`TurnAnswer`]). `None` when `idx` is not an agent block. A cycle is
    /// a turn, or what the agent did by itself after one: words it writes later
    /// take a foot of their own and leave the answer's where it is.
    pub fn turn_answer(&self, target: TranscriptItemId) -> Option<TurnAnswer> {
        let items = self.list(target);
        let idx = self.index_of(target);
        if !matches!(items.get(idx), Some(ChatItem::Agent(_))) {
            return None;
        }
        let cycle = Self::cycle_around(items, idx);
        let began = cycle.start.checked_sub(1).map(|at| &items[at]);
        let elapsed_secs = began.and_then(|item| match item {
            ChatItem::User(user) => user
                .sent_at
                .zip(user.completed_at)
                .map(|(start, end)| end.saturating_sub(start)),
            ChatItem::Woke(woke) => woke.secs,
            _ => None,
        });
        let end = self.cycle_end(target, &cycle);
        let items = &items[cycle.clone()];
        let last_agent = items
            .iter()
            .rposition(|it| matches!(it, ChatItem::Agent(_)))
            .map(|at| cycle.start + at);
        let (reply, held) = super::cycle::reply(items, end);
        let at = idx - cycle.start;
        let progress = !held.contains(&at) && super::cycle::left_behind(items, at);
        Some(TurnAnswer {
            progress,
            is_last: last_agent == Some(idx),
            is_active: end == End::Running,
            elapsed_secs,
            ending: ending(items),
            reply,
        })
    }

    /// Whether the agent is at work on the cycle `began` starts and `end` ends:
    /// the trailing one, with nothing begun after it. Copy waits for it.
    fn cycle_runs(&self, target: TranscriptItemId, began: Option<&ChatItem>, end: usize) -> bool {
        match target {
            TranscriptItemId::Live(_) => {
                let own = matches!(began, Some(ChatItem::Woke(_)));
                end == self.items.len() && (self.busy || own && self.writing_by_itself())
            }
            TranscriptItemId::History(_) => false,
            TranscriptItemId::InCard { .. } => self.in_running_turn(target),
        }
    }

    /// How `target`'s cycle, at `cycle` in its list, ended.
    pub(super) fn cycle_end(
        &self,
        target: TranscriptItemId,
        cycle: &std::ops::Range<usize>,
    ) -> End {
        // A subagent's card says how it ended itself.
        if let TranscriptItemId::InCard { card, .. } = target {
            return match self.card(card).map(|card| card.state) {
                Some(SubagentState::Working) => End::Running,
                Some(SubagentState::Completed) => End::Finished,
                Some(
                    SubagentState::Failed | SubagentState::Cancelled | SubagentState::Interrupted,
                ) => End::Broken,
                None => End::Unknown,
            };
        }
        let items = self.list(target);
        let began = cycle.start.checked_sub(1).map(|at| &items[at]);
        let runs = self.cycle_runs(target, began, cycle.end);
        super::cycle::end(items, cycle.clone(), runs)
    }

    /// What Copy at the foot of `target`'s cycle hands over: its whole answer,
    /// or the words it was still writing when it broke off, as Markdown. What it
    /// said on the way is not in it.
    pub fn reply(&self, target: TranscriptItemId) -> String {
        let items = self.list(target);
        let cycle = Self::cycle_around(items, self.index_of(target));
        let end = self.cycle_end(target, &cycle);
        let items = &items[cycle];
        joined(items, super::cycle::reply(items, end).1)
    }

    /// What the prompt sent when the transcript held `from` items came to, for
    /// the run that sent it, once it is over: every answer given since, or the
    /// last words said, called no answer.
    ///
    /// Every answer, since an agent that gave its plan can say later that a
    /// background command ended, and that must not stand in the plan's place.
    ///
    /// Counted from where the prompt went rather than back from the last item,
    /// so a turn that said nothing answers nothing instead of reading as the
    /// turn before it.
    pub fn came_to(&self, from: usize) -> LastSaid {
        let from = from.min(self.items.len());
        // Past the prompt itself.
        let from = self.items[from..]
            .iter()
            .position(|item| matches!(item, ChatItem::User(_)))
            .map_or(from, |at| from + at + 1);
        let (mut answers, mut words) = (Vec::new(), None);
        for cycle in cycles_back(&self.items, from) {
            // Whoever asks has decided it is over, silence or not.
            let end = super::cycle::end(&self.items, cycle.clone(), false);
            let (reply, text) = left(&self.items[cycle], end);
            match reply {
                Reply::Answer => answers.push(text),
                Reply::Unfinished | Reply::None if text.is_empty() => {}
                Reply::Unfinished | Reply::None => words = words.or(Some(text)),
            }
        }
        answers.reverse();
        LastSaid {
            unanswered: answers.is_empty(),
            text: match answers.is_empty() {
                true => words.unwrap_or_default(),
                false => answers.join("\n\n"),
            },
        }
    }

    /// Whether a prompt went out beyond the first `sent`: what a lead reads
    /// as its worker taken over by a person. Unlike [`Self::prompted_beyond`],
    /// a prompt waiting in the queue does not count until it is sent.
    pub fn prompted_since(&self, sent: usize) -> bool {
        self.prompts_sent > sent
    }

    /// Whether somebody other than whatever sent `sent` prompts has put one
    /// into this session: any more went out, or one waits behind the turn.
    /// Either came from the composer or the remote bridge, so a person is
    /// driving. Counted from what was *sent*, not from the user rows in the
    /// transcript: an adapter delivers user chunks of its own mid-turn.
    pub fn prompted_beyond(&self, sent: usize) -> bool {
        self.queued.is_some() || self.prompts_sent > sent
    }

    /// Whether the last turn was cut off by the link being lost, so how it
    /// ended is not known.
    pub(crate) fn turn_cut_off(&self) -> bool {
        self.cut_off
    }

    /// Take over the prompts the chat this one restarts had sent, `before`:
    /// a restart builds the chat anew, and a count starting again from
    /// nothing would read a person's next prompt as nobody's.
    pub(crate) fn carry_sent(&mut self, before: usize) {
        self.prompts_sent += before;
    }

    /// What sending the last prompt again sends: its text, once a turn has
    /// failed. The files staged with it were a snapshot and do not go again.
    /// `None` while nothing failed, or nothing was prompted.
    pub fn resend_text(&self) -> Option<&str> {
        if !self.failed() {
            return None;
        }
        // A note's turn is not sent again as the person's words: they did
        // not write it, and onehand tells the lead again when there is news.
        self.transcript_back().find_map(|item| match item {
            ChatItem::User(prompt) if prompt.note => Some(None),
            ChatItem::User(prompt) => Some(Some(prompt.text.as_str())),
            _ => None,
        })?
    }

    /// Whether the last turn ended on a failure, read from the transcript: a
    /// failed turn's notice with no prompt after it. Read rather than held, so
    /// a chat rebuilt by a restart or a relaunch says the same, and only a
    /// prompt going out answers it.
    pub fn failed(&self) -> bool {
        self.failure().is_some()
    }

    /// Whether the last turn stopped at a limit, with no prompt after it: the
    /// one failure asking the agent to go on can mend.
    pub fn stopped_at_limit(&self) -> bool {
        let item = match &self.replay {
            Replay::Partial(stash) => standing_failure(stash.iter().rev()),
            Replay::Settled | Replay::Armed => standing_failure(self.transcript_back()),
        };
        matches!(
            item,
            Some(ChatItem::Notice { level: NoticeLevel::CutShort(cut), .. }) if cut.continues()
        )
    }

    /// What the failure [`Self::failed`] reads says, in its own words.
    pub fn failure(&self) -> Option<&str> {
        // Mid-replay the whole transcript is the stash; what is in `items` is a
        // re-delivery of it that may stop anywhere.
        let item = match &self.replay {
            Replay::Partial(stash) => standing_failure(stash.iter().rev()),
            Replay::Settled | Replay::Armed => standing_failure(self.transcript_back()),
        };
        match item? {
            // What stopped it, which is what a lead or a run needs to read; the
            // text under it only says what that means.
            ChatItem::Notice {
                level: NoticeLevel::CutShort(cut),
                ..
            } => Some(cut.title()),
            ChatItem::Notice { text, .. } => Some(text),
            _ => None,
        }
    }

    /// The transcript newest first: the live items, then the history before them.
    fn transcript_back(&self) -> impl Iterator<Item = &ChatItem> {
        self.items.iter().rev().chain(self.history.iter().rev())
    }

    /// What the first card waiting for a person is about, in its first
    /// line: what a question asks, or what a permission is for.
    pub fn card_waiting(&self) -> Option<CardAbout> {
        // A row draws one line, so more is never kept.
        let line = |text: &str| {
            text.lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(|l| l.chars().take(CARD_SAID).collect::<String>())
        };
        self.items.iter().find_map(|it| match it {
            ChatItem::Permission(p) if p.resolved.is_none() => {
                Some(CardAbout::WantsTo(line(&p.req.title).unwrap_or_default()))
            }
            ChatItem::Ask(a) if a.resolved.is_none() => {
                Some(CardAbout::Asks(line(&a.req.message).unwrap_or_default()))
            }
            _ => None,
        })
    }

    /// A parked permission prompt is waiting for the user's answer (it blocks
    /// the turn until they click an option). Also drives the rail session
    /// row's status dot.
    pub fn awaiting_permission(&self) -> bool {
        self.items.iter().any(|it| match it {
            ChatItem::Permission(p) => p.resolved.is_none(),
            // An unanswered question blocks the turn exactly the same way.
            ChatItem::Ask(a) => a.resolved.is_none(),
            _ => false,
        })
    }

    /// The paths this session has already touched, newest first.
    ///
    /// **What the `@` list offers above the project's own files**, and the
    /// reason it is worth a group of its own: the file somebody wants to talk
    /// about next is nearly always the file that was just written, and in a
    /// repository of several thousand it is otherwise indistinguishable from
    /// every other row — same shape, same sort, found only by remembering its
    /// name well enough to type it. Here it is at the top of a list of four.
    ///
    /// Two sources, because they are the two ways a path enters a conversation:
    /// a diff the agent produced, and a file the user attached to a prompt.
    /// Both are already in the transcript, so this reads what is there rather
    /// than keeping a second list beside it that could come to disagree.
    ///
    /// **Newest first and deduplicated to the newest mention**, which is the
    /// order the question is asked in — "the one from just now" — and the
    /// reason the walk runs backwards. A file edited five times is one row.
    pub fn artifacts(&self, max: usize) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut out: Vec<String> = Vec::new();
        for item in self.items.iter().rev() {
            let paths: Vec<&str> = match item {
                ChatItem::Tool(tool) => tool
                    .call
                    .content
                    .iter()
                    .filter_map(|section| match section {
                        crate::acp::ToolContent::Diff { path, .. } => Some(path.as_str()),
                        _ => None,
                    })
                    .collect(),
                ChatItem::User(msg) => msg
                    .attachments
                    .iter()
                    .filter_map(|a| a.path.to_str())
                    .collect(),
                _ => continue,
            };
            for path in paths {
                if out.len() >= max {
                    return out;
                }
                if seen.insert(path) {
                    out.push(path.to_string());
                }
            }
        }
        out
    }

    /// What the agent last left to read since the last prompt, at most `max`
    /// characters of it (see [`excerpt`]), for anything that has to say what a
    /// turn came to somewhere the transcript is not: its answer, or the last it
    /// said, told apart by [`LastSaid::unanswered`].
    ///
    /// The latest answer, where one was given: what the agent says on the way of
    /// work it does by itself later takes nothing from it. While the turn runs,
    /// what it said last.
    ///
    /// `None` when it said nothing: a turn can end on a tool call or be
    /// cancelled before the agent says anything, and inventing a sentence for
    /// that would be worse than the headline alone.
    ///
    /// **Bounded to the turn.** Reading back through the entire transcript would
    /// find the previous turn's answer and announce it as this one's result: a
    /// wrong answer wearing the shape of a right one, and worse than saying
    /// nothing, because the reader has no way to tell.
    pub fn last_said(&self, max: usize) -> Option<LastSaid> {
        // The live transcript only. `history` is a resumed conversation's
        // archive, so reaching into it would let a session that has just come
        // back announce, as the result of its first turn, the end of a turn from
        // last week.
        let from = self
            .items
            .iter()
            .rposition(|item| matches!(item, ChatItem::User(_)))
            .map_or(0, |index| index + 1);
        let mut words = None;
        for cycle in cycles_back(&self.items, from) {
            let end = self.cycle_end(TranscriptItemId::Live(cycle.start), &cycle);
            let runs = end == End::Running;
            if runs && cycle.start > from {
                continue;
            }
            let (reply, text) = left(&self.items[cycle], end);
            if text.is_empty() {
                continue;
            }
            let said = LastSaid {
                text: excerpt(&text, max),
                unanswered: !runs && reply != Reply::Answer,
            };
            if !said.unanswered {
                return Some(said);
            }
            words = words.or(Some(said));
        }
        words
    }

    /// What this conversation is doing right now, for the header's status line —
    /// `None` when there is nothing to say. Derived from the link and, once
    /// that is up, from the live transcript while a turn is in flight.
    pub fn activity_status(&self) -> Option<String> {
        self.turn_activity()?.words(&self.agent)
    }

    /// What this conversation is doing right now, as a kind a front end can
    /// mark: `None` while it is connected and idle.
    pub fn turn_activity(&self) -> Option<TurnActivity> {
        // Before anything else, because it outranks everything else: until the
        // handshake lands there is no agent to be doing any of it. A resumed
        // conversation shows its archive the moment it is picked, so without
        // this the pane looks live several seconds before it is -- and the only
        // thing that said otherwise was a Send that refused when pressed.
        if self.link == Link::Connecting {
            return Some(TurnActivity::Connecting);
        }
        if !self.busy {
            return None;
        }
        // Both cards block the turn, but only one is an approval: a question
        // asks for an answer, and saying otherwise sends the reader looking for
        // a button that is not there. With both parked, the approval is named.
        let parked = |permission: bool| {
            self.items.iter().any(|it| match it {
                ChatItem::Permission(p) => permission && p.resolved.is_none(),
                ChatItem::Ask(a) => !permission && a.resolved.is_none(),
                _ => false,
            })
        };
        if parked(true) {
            return Some(TurnActivity::Approval);
        }
        if parked(false) {
            return Some(TurnActivity::Answer);
        }
        Some(match self.items.last() {
            // A live thought already renders "Thinking…"; a running tool already
            // shows "· running" — don't repeat them in the trailing status.
            Some(ChatItem::Thought(th)) if th.elapsed_secs.is_none() => TurnActivity::InStep,
            Some(ChatItem::Tool(t)) if t.call.status.is_running() => TurnActivity::InStep,
            Some(ChatItem::Agent(_)) => TurnActivity::Responding,
            _ => TurnActivity::Working,
        })
    }
}

/// What a conversation is doing while it is not idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnActivity {
    /// The agent is not up yet.
    Connecting,
    /// A permission waits on the person.
    Approval,
    /// A question waits on the person.
    Answer,
    /// The agent is writing its answer.
    Responding,
    /// In a step or a thought, which its own row already names.
    InStep,
    /// At work, with nothing more particular to say.
    Working,
}

impl TurnActivity {
    /// What the status line says, `agent` named while it connects; `None`
    /// where the transcript already says it.
    pub fn words(self, agent: &str) -> Option<String> {
        match self {
            Self::Connecting => Some(format!("Connecting to {agent}…")),
            Self::Approval => Some("Waiting for your approval…".to_string()),
            Self::Answer => Some("Waiting for your answer…".to_string()),
            Self::Responding => Some("Responding…".to_string()),
            Self::InStep => None,
            Self::Working => Some("Working…".to_string()),
        }
    }

    /// Whether it waits on the person rather than the agent.
    pub fn waits_on_person(self) -> bool {
        match self {
            Self::Approval | Self::Answer => true,
            Self::Connecting | Self::Responding | Self::InStep | Self::Working => false,
        }
    }
}

/// The failed turn's notice a transcript, read newest first, still stands on:
/// one no prompt the person sent has followed. A user message the agent
/// delivered itself carries no time it was sent and answers nothing.
pub(super) fn standing_failure<'a>(
    mut back: impl Iterator<Item = &'a ChatItem>,
) -> Option<&'a ChatItem> {
    back.find_map(|item| match item {
        ChatItem::User(prompt) if prompt.sent_at.is_some() => Some(None),
        ChatItem::Notice { level, .. } if level.fails_turn() => Some(Some(item)),
        _ => None,
    })
    .flatten()
}

/// How the turn made of `items` ended: failed where a failure it ended on is
/// in it, stopped where a stop or a cut short is, finished otherwise.
pub(super) fn ending(items: &[ChatItem]) -> super::TurnEnding {
    use super::TurnEnding;
    let mut ending = TurnEnding::Finished;
    for item in items {
        if let ChatItem::Notice { level, .. } = item {
            match level {
                NoticeLevel::Failed => return TurnEnding::Failed,
                NoticeLevel::Stopped | NoticeLevel::CutShort(_) => ending = TurnEnding::Stopped,
                NoticeLevel::Info | NoticeLevel::Error => {}
            }
        }
    }
    ending
}

/// The cycles in `items` from `from` on, the latest first: what the agent did by
/// itself after the prompt before `from`, then the turn.
fn cycles_back(items: &[ChatItem], from: usize) -> Vec<std::ops::Range<usize>> {
    let mut cycles = Vec::new();
    let mut to = items.len();
    for at in (from..items.len()).rev() {
        if let ChatItem::Woke(_) = items[at] {
            cycles.push(at + 1..to);
            to = at;
        }
    }
    cycles.push(from..to);
    cycles
}

/// What the cycle holding `items`, which ended as `end`, left to read: its
/// reply, or its last words where it has none.
fn left(items: &[ChatItem], end: End) -> (Reply, String) {
    let (reply, held) = super::cycle::reply(items, end);
    let text = match reply {
        Reply::Answer | Reply::Unfinished => joined(items, held),
        Reply::None => items
            .iter()
            .rev()
            .find_map(|item| match item {
                ChatItem::Agent(md) => Some(md.source.trim()).filter(|text| !text.is_empty()),
                _ => None,
            })
            .unwrap_or_default()
            .to_string(),
    };
    (reply, text)
}

/// The words of the blocks at `held` in `items`, a blank line between two
/// messages. One message onehand's own line came in the middle of is whole.
fn joined(items: &[ChatItem], held: Vec<usize>) -> String {
    let mut whole = String::new();
    let mut before: Option<&str> = None;
    for at in held {
        let ChatItem::Agent(md) = &items[at] else {
            continue;
        };
        let message = md.message.as_deref();
        if !whole.is_empty() && (message.is_none() || message != before) {
            whole.truncate(whole.trim_end().len());
            whole.push_str("\n\n");
            whole.push_str(md.source.trim_start());
        } else {
            whole.push_str(&md.source);
        }
        before = message;
    }
    whole.trim().to_string()
}

/// The end of `text`, at most `max` characters of it.
///
/// **The end and not the beginning**, which is the whole point. An answer opens
/// by restating the problem and closes by saying what was done about it, so a
/// notification carrying the first paragraph is a notification telling the user
/// something they already knew, and one carrying the last is the answer.
///
/// The cut is moved forward to the next paragraph, failing that the next line,
/// failing that the next space, so the excerpt starts on something rather than
/// halfway through a word. All three are looked for in the same short window,
/// because a boundary hunted far enough would throw away most of what was asked
/// for: one unbroken run of characters is a URL or a blob rather than prose, and
/// beginning in the middle of one costs nothing worth the rest of the answer.
/// What is left is marked with a leading ellipsis, because an excerpt that does
/// not say it is one reads as the whole reply.
fn excerpt(text: &str, max: usize) -> String {
    let total = text.chars().count();
    if total <= max {
        return text.to_string();
    }
    let cut = text
        .char_indices()
        .nth(total - max)
        .map_or(0, |(index, _)| index);
    let tail = &text[cut..];

    // How far a boundary may be hunted for. A quarter of the excerpt is
    // enough to clear a broken word or a stray list marker and not enough to
    // turn a paragraph's worth of answer into two lines.
    let give_up = tail
        .char_indices()
        .nth(max / 4)
        .map_or(tail.len(), |(index, _)| index);
    let head = &tail[..give_up];
    // A paragraph break beats a line break: inside a list or a fenced block
    // every line ends in one, and stopping at the first would start the
    // excerpt on the second half of an enumeration. A space is the last
    // resort and the common one -- in ordinary prose it is a character or
    // two away, and it is what keeps the excerpt from opening on the tail of
    // a broken word.
    let start = head
        .find("\n\n")
        .map(|index| index + 2)
        .or_else(|| head.find('\n').map(|index| index + 1))
        .or_else(|| {
            head.char_indices()
                .find(|(_, c)| c.is_whitespace())
                .map(|(index, c)| index + c.len_utf8())
        })
        .unwrap_or(0);
    format!("…{}", tail[start..].trim_start())
}

/// The most characters of a card's words a row is given.
const CARD_SAID: usize = 120;

/// What a card waiting for a person is about, as a row says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardAbout {
    /// A question, by its first line.
    Asks(String),
    /// A permission, by what it is for.
    WantsTo(String),
}

impl CardAbout {
    /// As a row says it: *Asks: …*, *Wants to: …*; the card alone when it
    /// gave no words.
    pub fn said(&self) -> String {
        match self {
            Self::Asks(what) if what.is_empty() => "Asks something".to_string(),
            Self::WantsTo(what) if what.is_empty() => "Asks for a permission".to_string(),
            Self::Asks(what) => format!("Asks: {what}"),
            Self::WantsTo(what) => format!("Wants to: {what}"),
        }
    }
}
