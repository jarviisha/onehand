//! Switching the agent a live session runs on.
//!
//! **One drive keeps the conversation; only the adapter is replaced.** The
//! order is the whole of the rule:
//!
//! 1. refuse what cannot switch, before anything stops;
//! 2. let go of the old adapter ([`Effect::Disconnect`]), its running turn
//!    lost and its working cards settled as interrupted;
//! 3. wait for any save on its way, then save everything unsaved;
//! 4. only once that save landed, start the target ([`Effect::Connect`]);
//! 5. hold every event of the target until its handshake decides how the
//!    conversation carries over, then commit that ([`Effect::CommitSwitch`]);
//! 6. only once the commit landed, hand the conversation to the target and
//!    apply what was held.
//!
//! A failure before the commit lands rolls back: the old entry reconnects on
//! the session it had. While a switch is under way every prompt and every
//! other switch is refused, so nothing cuts into the commit.

use super::{Effect, Input, SessionDrive, Signal};
use crate::acp::{AcpEvent, Opening};
use crate::chat::model::{ChatItem, SwitchKind, SwitchNote};
use crate::config::AgentSpec;
use crate::Now;
use std::path::PathBuf;

/// Where each side of a switch keeps its sessions, resolved to real paths by
/// the carrier, or why it could not be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Storage {
    pub from: Result<PathBuf, String>,
    pub to: Result<PathBuf, String>,
}

/// Whether `to` can load the session `from` is serving: the same built-in
/// agent, keeping its sessions in the same place.
pub fn continues_natively(from: &AgentSpec, to: &AgentSpec, storage: &Storage) -> bool {
    let same_agent = from.preset().is_some() && from.preset() == to.preset();
    match (&storage.from, &storage.to) {
        (Ok(a), Ok(b)) => same_agent && a == b,
        (Err(_), _) | (_, Err(_)) => false,
    }
}

/// What a switch is asked with: the facts the carrier read for it.
#[derive(Clone, Debug)]
pub struct SwitchAsk {
    /// The entry the session runs on now.
    pub from: AgentSpec,
    /// The entry it is to run on.
    pub to: AgentSpec,
    /// Whether a workflow run works in the session.
    pub run: bool,
    /// Whether the session runs on a build host.
    pub on_host: bool,
    /// Whether `to` would start here, or why not.
    pub starts: Result<(), String>,
    pub storage: Storage,
}

/// What became of a switch, at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Switching {
    /// Under way, meaning to carry the conversation over as this.
    Started(SwitchKind),
    Refused(SwitchRefusal),
}

/// Why a switch was refused, before anything stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchRefusal {
    /// A workflow run works in the session.
    RunWorks,
    /// The session runs on a build host.
    OnHost,
    /// The target would not start: why.
    WontStart(String),
    /// Another switch is under way.
    UnderWay,
    /// It already runs on that entry.
    SameEntry,
    /// Asked of an agent the session no longer runs: another switch landed
    /// while this one's facts were read.
    Stale,
}

impl SwitchRefusal {
    /// What to tell the person who asked.
    pub fn hint(&self) -> String {
        match self {
            Self::RunWorks => "A run works in this session: stop it first".to_string(),
            Self::OnHost => "A session on a build host cannot switch its agent".to_string(),
            Self::WontStart(why) => why.clone(),
            Self::UnderWay => "The session is already switching".to_string(),
            Self::SameEntry => "The session already runs on that agent".to_string(),
            Self::Stale => "The session's agent changed meanwhile: ask again".to_string(),
        }
    }
}

/// A switch under way.
pub(super) struct Phase {
    ask: Box<SwitchAsk>,
    native: bool,
    step: Step,
}

enum Step {
    /// Waiting for the saves on their way; `freeze` once the save of
    /// everything unsaved went.
    Saving { freeze: bool },
    /// The target starting: its events held until its handshake.
    Starting { held: Vec<AcpEvent>, ended: bool },
    /// The commit written, not answered yet: still holding.
    Committing {
        note: SwitchNote,
        owed: bool,
        held: Vec<AcpEvent>,
        ended: bool,
    },
}

impl SessionDrive {
    /// Switch this session to the entry `ask.to`. See the module header.
    pub fn switch(&mut self, ask: SwitchAsk, now: Now) -> (Switching, Vec<Effect>) {
        self.chat.tell_time(now);
        let refused = match &ask {
            _ if self.switch.is_some() => Some(SwitchRefusal::UnderWay),
            SwitchAsk { from, .. } if from.name != self.chat.agent => Some(SwitchRefusal::Stale),
            SwitchAsk { run: true, .. } => Some(SwitchRefusal::RunWorks),
            SwitchAsk { on_host: true, .. } => Some(SwitchRefusal::OnHost),
            SwitchAsk {
                starts: Err(why), ..
            } => Some(SwitchRefusal::WontStart(why.clone())),
            SwitchAsk { from, to, .. } if from.name == to.name => Some(SwitchRefusal::SameEntry),
            SwitchAsk { .. } => None,
        };
        if let Some(why) = refused {
            return (Switching::Refused(why), Vec::new());
        }
        let native = continues_natively(&ask.from, &ask.to, &ask.storage);
        let mut fx = self.disarm();
        fx.push(Effect::Disconnect);
        self.chat.detach_for_switch();
        self.chat.settle_interrupted();
        self.switch = Some(Phase {
            ask: Box::new(ask),
            native,
            step: Step::Saving { freeze: false },
        });
        fx.extend(self.after_saves());
        fx.push(Effect::Changed);
        let kind = match native {
            true => SwitchKind::Resume,
            false => SwitchKind::Handoff,
        };
        (Switching::Started(kind), fx)
    }

    /// Whether a switch is under way.
    pub fn switching(&self) -> bool {
        self.switch.is_some()
    }

    /// Whether a switch's commit is being written.
    pub(super) fn committing(&self) -> bool {
        matches!(
            self.switch.as_ref().map(|phase| &phase.step),
            Some(Step::Committing { .. })
        )
    }

    /// Once no save is on its way: the save of everything unsaved, else the
    /// target's start.
    fn after_saves(&mut self) -> Vec<Effect> {
        if self.saving > 0 {
            return Vec::new();
        }
        let Some(phase) = self.switch.as_mut() else {
            return Vec::new();
        };
        if let Step::Saving { freeze: false } = phase.step {
            phase.step = Step::Saving { freeze: true };
            if let Some(save) = self.save() {
                return vec![save];
            }
        }
        self.start_target()
    }

    fn start_target(&mut self) -> Vec<Effect> {
        let current = self.chat.session_id.clone();
        let Some(phase) = self.switch.as_mut() else {
            return Vec::new();
        };
        let opening = match (phase.native, current) {
            // Already on screen: its replay would say it twice.
            (true, Some(id)) => Opening::Reload(id),
            (true, None) | (false, _) => Opening::Fresh,
        };
        phase.step = Step::Starting {
            held: Vec::new(),
            ended: false,
        };
        vec![Effect::Connect {
            spec: phase.ask.to.clone(),
            opening,
        }]
    }

    /// A save answered while a switch is under way: a failure rolls back,
    /// as what the old agent said is not safe on disk.
    pub(super) fn switch_saved(&mut self, result: &Result<(), String>) -> Vec<Effect> {
        let saving = matches!(
            self.switch.as_ref().map(|phase| &phase.step),
            Some(Step::Saving { .. })
        );
        match (saving, result) {
            (false, _) => Vec::new(),
            (true, Err(why)) => {
                self.roll_back(format!("the conversation could not be saved: {why}"))
            }
            (true, Ok(())) => self.after_saves(),
        }
    }

    /// Fold one event of the target in while a switch is under way: `None`
    /// when no switch holds it, and it is applied as any other.
    pub(super) fn switch_event(&mut self, event: AcpEvent, now: Now) -> Option<Vec<Effect>> {
        let phase = self.switch.as_mut()?;
        let native = phase.native;
        let held = match &mut phase.step {
            // The old adapter is gone; anything still arriving from it is
            // part of the turn the switch already said is lost.
            Step::Saving { .. } => return Some(Vec::new()),
            Step::Committing { held, .. } => {
                held.push(event);
                return Some(Vec::new());
            }
            Step::Starting { held, .. } => held,
        };
        match event {
            AcpEvent::Connected { resumed, .. } => {
                let kind = match native && resumed {
                    true => SwitchKind::Resume,
                    false => SwitchKind::Handoff,
                };
                held.push(event);
                Some(self.commit(kind, now))
            }
            AcpEvent::LoginRequired { advice } => {
                let why = advice.unwrap_or_else(|| "it is not logged in".to_string());
                Some(self.roll_back(why))
            }
            AcpEvent::Disconnected(why) => Some(self.roll_back(why)),
            event => {
                held.push(event);
                Some(Vec::new())
            }
        }
    }

    /// The target's stream ended while a switch is under way: `None` when no
    /// switch holds it.
    pub(super) fn switch_stream_ended(&mut self) -> Option<Vec<Effect>> {
        let phase = self.switch.as_mut()?;
        match &mut phase.step {
            Step::Saving { .. } => Some(Vec::new()),
            Step::Starting { .. } => Some(self.roll_back("it stopped as it started".to_string())),
            // The commit is not overtaken: the end is said once it lands.
            Step::Committing { ended, .. } => {
                *ended = true;
                Some(Vec::new())
            }
        }
    }

    fn commit(&mut self, kind: SwitchKind, now: Now) -> Vec<Effect> {
        let Some(phase) = self.switch.as_mut() else {
            return Vec::new();
        };
        let Step::Starting { held, ended } = &mut phase.step else {
            return Vec::new();
        };
        let held = std::mem::take(held);
        let ended = *ended;
        // A debt already owed stands whatever the target holds.
        let owed = kind == SwitchKind::Handoff || self.chat.handoff_owed;
        let note = SwitchNote {
            n: self.chat.next_switch(),
            from: phase.ask.from.name.clone(),
            to: phase.ask.to.name.clone(),
            kind,
            anchor: self.chat.segment_prompts(),
        };
        let current = held.iter().rev().find_map(|event| match event {
            AcpEvent::SessionId(id) => Some(id.clone()),
            _ => None,
        });
        let to = phase.ask.to.name.clone();
        phase.step = Step::Committing {
            note: note.clone(),
            owed,
            held,
            ended,
        };
        match self.chat.switch_write(note, owed, &to, current) {
            Some(write) => vec![Effect::CommitSwitch(Box::new(write))],
            // A conversation with nowhere to write commits at once.
            None => self.committed(Ok(true), now),
        }
    }

    /// The commit answered.
    pub(super) fn committed(&mut self, result: Result<bool, String>, now: Now) -> Vec<Effect> {
        let Some(Phase {
            ask,
            step:
                Step::Committing {
                    note,
                    owed,
                    held,
                    ended,
                },
            ..
        }) = self.switch.take()
        else {
            return Vec::new();
        };
        // What was held meanwhile goes once the chat names the agent the
        // disk has.
        let renamed = self.title_held.take();
        let resave = std::mem::take(&mut self.meta_held);
        let line = match result {
            Ok(line) => line,
            Err(why) => {
                let mut fx = vec![Effect::Disconnect];
                fx.extend(
                    self.roll_back_from(&ask, format!("the switch could not be saved: {why}")),
                );
                fx.extend(self.held_writes(renamed, resave));
                return fx;
            }
        };
        let native = ask.to.preset().map(|preset| &preset.info().native);
        let kind = note.kind;
        self.chat
            .adopt_switch(note, native, ask.to.login_hint(), owed, line);
        // A file written for an earlier hand-off is not this one's.
        self.carry = Carry::Idle;
        let mut fx = vec![Effect::Signal(Signal::Switched {
            to: ask.to.clone(),
            kind,
        })];
        for event in held {
            fx.extend(self.apply(event, now).0);
        }
        if ended {
            fx.extend(self.handle(Input::StreamEnded, now));
        }
        fx.extend(self.held_writes(renamed, resave));
        fx.extend(self.end_batch());
        fx
    }

    /// What waited for the commit: the name given meanwhile, the settings
    /// changed meanwhile.
    fn held_writes(&mut self, renamed: Option<(u64, Option<String>)>, resave: bool) -> Vec<Effect> {
        let mut fx = match renamed {
            Some((change, title)) => self.write_title(change, title),
            None => Vec::new(),
        };
        // A name's write carries the settings too.
        if resave && fx.is_empty() {
            fx.extend(self.save_meta());
        }
        fx
    }

    /// Back to the entry the switch started from, on the session it had,
    /// saying why.
    fn roll_back(&mut self, why: String) -> Vec<Effect> {
        match self.switch.take() {
            Some(phase) => self.roll_back_from(&phase.ask, why),
            None => Vec::new(),
        }
    }

    fn roll_back_from(&mut self, ask: &SwitchAsk, why: String) -> Vec<Effect> {
        let opening = match self.chat.session_id.clone() {
            Some(id) => Opening::Reload(id),
            None => Opening::Fresh,
        };
        let line = format!("Couldn't switch to {}: {why}", ask.to.name);
        self.chat.items.push(ChatItem::notice(line.clone()));
        vec![
            Effect::Connect {
                spec: ask.from.clone(),
                opening,
            },
            Effect::Signal(Signal::SwitchFailed(line)),
            Effect::Changed,
        ]
    }
}

/// What a prompt owing a hand-off meets while a save is on its way.
const SAVING: &str = "The conversation is still being saved: send it again in a moment";

/// How far the hand-off a session owes its agent has gone. Whether one is
/// owed at all is the conversation's ([`crate::chat::Chat`]'s
/// `handoff_owed`), so it outlives the session.
#[derive(Default)]
pub(super) enum Carry {
    /// Nothing written for it yet.
    #[default]
    Idle,
    /// The file being written, under this token.
    Writing(u64),
    /// The file written: the next person's prompt points at it.
    InHand(PathBuf),
    /// The prompt carrying `file` went, its turn not over: the debt is paid
    /// once the agent took it.
    InFlight(PathBuf),
}

impl SessionDrive {
    /// What a prompt from `origin` meets while the session owes its agent
    /// the earlier conversation: `None` when it goes as any prompt does,
    /// with the words it goes with.
    pub(super) fn owed_intake(
        &mut self,
        text: &str,
        origin: super::Origin,
        open: bool,
    ) -> Result<Option<String>, (super::Intake, Vec<Effect>)> {
        if !self.chat.handoff_owed || matches!(self.carry, Carry::InFlight(_)) {
            return Ok(None);
        }
        if origin != super::Origin::Person {
            let why = super::Refusal::Blocked(crate::chat::model::SubmitBlock::HandoffOwed);
            return Err((super::Intake::Refused(why), Vec::new()));
        }
        // What stands in the way of the prompt is said before any writing.
        if !open {
            return Ok(None);
        }
        let waits = |again: Vec<Effect>| {
            let why = crate::chat::model::SubmitBlock::Waiting(SAVING.to_string());
            Err((super::Intake::Refused(super::Refusal::Blocked(why)), again))
        };
        // A divider whose save failed is asked again, by the prompt that
        // needs it; with nothing left to save, it is on disk.
        let read_off_disk = !matches!(self.carry, Carry::InHand(_));
        if read_off_disk && self.divider_saving && self.saving == 0 {
            match self.save() {
                Some(save) => return waits(vec![save]),
                None => self.divider_saving = false,
            }
        }
        match &self.carry {
            Carry::InHand(file) => Ok(Some(self.lead_in(text, file))),
            // Read off the disk, it would miss what a save on its way holds
            // (a fallback's divider): the words wait, for a moment.
            Carry::Idle | Carry::Writing(_) | Carry::InFlight(_) if self.divider_saving => {
                waits(Vec::new())
            }
            Carry::Idle | Carry::Writing(_) | Carry::InFlight(_) => {
                let token = self.mint();
                self.carry = Carry::Writing(token);
                Err((
                    super::Intake::HandoffFirst,
                    vec![Effect::WriteHandoff { token }],
                ))
            }
        }
    }

    /// Words the person wrote before, sent again (a retry, *Continue*),
    /// while the agent is still owed the conversation: refused, as they
    /// would reach it without it, until a prompt of the person's carries it.
    pub(super) fn carry_on_owed(&self) -> Option<super::Intake> {
        (self.chat.handoff_owed && !matches!(self.carry, Carry::InFlight(_))).then(|| {
            let why = super::Refusal::Blocked(crate::chat::model::SubmitBlock::HandoffOwed);
            super::Intake::Refused(why)
        })
    }

    /// Why a retry or *Continue* would be refused now: for the hand-off owed,
    /// or while the checkout is being changed.
    pub fn carrying_on_waits(&self) -> Option<crate::chat::model::SubmitBlock> {
        match self.carry_on_owed() {
            Some(_) => Some(crate::chat::model::SubmitBlock::HandoffOwed),
            None => self.chat.changing_block(),
        }
    }

    /// The prompt carrying the hand-off went.
    pub(super) fn handoff_sent(&mut self) {
        if let Carry::InHand(file) = std::mem::take(&mut self.carry) {
            self.carry = Carry::InFlight(file);
        }
    }

    fn lead_in(&self, text: &str, file: &std::path::Path) -> String {
        let title = self
            .chat
            .conversation_title()
            .unwrap_or_else(|| self.chat.agent.clone());
        crate::chat::handoff::lead_in(text, file, &title, false)
    }

    /// The hand-off file for `token` written, or why not. A late answer is
    /// dropped: a newer send writes the file again.
    pub(super) fn handoff_written(
        &mut self,
        token: u64,
        result: Result<PathBuf, String>,
    ) -> Vec<Effect> {
        if !matches!(self.carry, Carry::Writing(t) if t == token) {
            return Vec::new();
        }
        match result {
            Ok(file) => {
                self.carry = Carry::InHand(file);
                vec![Effect::PromptAgain]
            }
            Err(why) => {
                self.carry = Carry::Idle;
                vec![Effect::Signal(Signal::HandoffFailed(why))]
            }
        }
    }

    /// A turn ended: the debt its prompt carried is paid when the agent took
    /// the prompt, and owed again when it did not. A prompt waiting behind
    /// the turn then carries it, as it goes next.
    pub(super) fn settle_debt(&mut self) {
        let Carry::InFlight(file) = std::mem::take(&mut self.carry) else {
            return;
        };
        if self.chat.last_turn_accepted() {
            self.chat.handoff_owed = false;
            return;
        }
        if let Some(mut queued) = self.chat.queued.take() {
            queued.text = self.lead_in(&queued.text, &file);
            self.chat.queued = Some(queued);
            self.carry = Carry::InFlight(file);
        }
    }

    /// The agent opened a session of its own: over a conversation it does
    /// not hold, outside a switch or a fork, it is owed that conversation.
    /// One owed already (a restart) still has what is unsaved, its divider
    /// perhaps, saved before the hand-off is read off the disk.
    pub(super) fn opened_fresh(&mut self, forking: bool) -> Option<Effect> {
        // On screen or loaded: a live session keeps its own in `items`.
        let held = !self.chat.history.is_empty()
            || (self.chat.items.iter()).any(|item| matches!(item, ChatItem::User(_)));
        if forking || !held {
            return None;
        }
        if !self.chat.handoff_owed {
            self.chat.owe_handoff();
        }
        let save = self.save();
        self.divider_saving = save.is_some();
        save
    }
}

#[cfg(test)]
mod tests;
