//! What happens next in one session: the prompt that comes in, the events the
//! agent sends, the save at a turn's end, the wait for a quiet spell, and the
//! stream that ends.
//!
//! **Decided here, carried out elsewhere.** A [`SessionDrive`] owns the
//! session's [`Chat`] and is told what happened: a command (a prompt, a stop),
//! one ACP event at a time, or what came of something it asked for
//! ([`Input`]). It answers with [`Effect`]s, in order, for the front end to
//! carry out: say something to whatever watches the session, write the
//! transcript, arm a timer, send an offloaded project's code first. It has no
//! timer, thread or I/O of its own.
//!
//! **One way in for a prompt.** A person's composer, the remote bridge, a
//! lead's tools, a run and issue work all send through [`SessionDrive::prompt`],
//! each naming its [`Origin`]. What differs between them is one table, in
//! [`SessionDrive::prompt`], rather than a copy of the sending rule at each.
//!
//! **Reads go to the model.** The drive derefs to its [`Chat`]; what a front
//! end draws, it reads there. Every change to the session comes through a
//! method here; a front end has no way to the model's mutators.
//!
//! **A batch of events.** The agent streams many small events, and a front end
//! repaints once per batch rather than once per event. Where a batch may end
//! is behaviour, not drawing: a card is said only once the events that came
//! with it are in, and a batch ends after any event that tells a watcher more
//! than that something was appended. [`SessionDrive::apply`] answers each event
//! with whether the batch may go on ([`Next`]); [`SessionDrive::end_batch`]
//! closes it. How many events a front end takes at most is its own cap.

use super::attention::Attention;
use super::model::{Away, Chat, Link, Permissions, QueuedPrompt, SubmitBlock, UserAsk};
use super::store::PendingWrite;
use crate::acp::{AcpEvent, AcpRequest};
use crate::attachment::StagedAttachment;
use crate::git::start::Stood;
use crate::workspace::HostName;
use crate::Now;
use std::time::Duration;

/// How long an agent writes nothing, between turns, before what it wrote is
/// saved. For an agent that never says its own work between turns has
/// settled: long enough that a burst of output lands as one write, short
/// enough that closing the window soon after loses nothing.
pub const QUIET_SAVE: Duration = Duration::from_secs(3);

/// What *Continue* sends after a turn stopped at a limit.
pub(crate) const CONTINUE_PROMPT: &str = "Continue from where you stopped.";

/// Who sent a prompt, which decides what a busy session or an offloaded
/// project does with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A person, at the composer.
    Person,
    /// A person, from outside the app, over the remote bridge.
    Remote,
    /// onehand's tools, called by a session's agent: a lead to its worker,
    /// or the first prompt of a session opened for an agent.
    Tools,
    /// A run, to the session it is driven on.
    Run,
    /// Issue work, as the session's first prompt.
    Issue,
}

/// Where an offloaded project's code is, as the front end knows it, for a
/// person's prompt. Every other origin ignores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Code {
    /// Not offloaded, or the host already holds the code.
    Here,
    /// Already on its way up: the prompt waits in the composer.
    Going,
    /// This machine holds the code, and it has to go up before the prompt:
    /// what the session says meanwhile.
    MustGo { line: String },
}

/// What became of a prompt, at once. What comes later arrives as effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intake {
    /// Sent: a turn started.
    Sent,
    /// Held behind the running turn, sent when it ends.
    Queued,
    /// Held until the agent is up, sent then.
    Held,
    /// Neither sent nor taken: the code is on its way up, and the prompt waits
    /// where it was written.
    Waiting,
    /// The code goes up first ([`Effect::SendCode`]); the prompt waits where it
    /// was written and is sent again once the code is there.
    CodeFirst,
    /// The earlier conversation is written out first
    /// ([`Effect::WriteHandoff`]); the prompt waits where it was written and
    /// is sent again, pointing at it, once it is.
    HandoffFirst,
    /// Not taken, and why.
    Refused(Refusal),
}

/// Why a prompt was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// What the session says stands in the way.
    Blocked(SubmitBlock),
    /// A prompt already waits behind this turn.
    AlreadyQueued,
    /// A tool's prompt, to an agent looser than its session's level.
    Looser { at: Permissions, level: Permissions },
    /// Nothing stood in the way, and the agent still did not take it: its
    /// request channel closed as the prompt went.
    NotTaken,
}

impl Refusal {
    /// What to tell whoever sent the prompt.
    pub fn hint(&self) -> String {
        match self {
            Self::Blocked(block) => block.hint(),
            Self::AlreadyQueued => "A prompt is already waiting behind this turn".to_string(),
            Self::Looser { at, level } => format!(
                "the agent is at {}, not its level {}",
                at.label(),
                level.label()
            ),
            Self::NotTaken => "The prompt was not accepted".to_string(),
        }
    }
}

/// How a session's stream ended, which decides what follows: a fork that
/// never opened goes, saying why; a session out of reach of its host waits
/// for it to be back; any other is a lost agent, which Restart tries again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The agent went.
    Lost,
    /// The session started as a fork, and its agent never opened it: why.
    ForkNeverOpened(String),
    /// The session reads its host's copy, its host out of reach.
    OutOfReach(HostName),
    /// The session waits on its host's busy sessions, and restarts once they
    /// are done: it is not lost.
    Waiting(HostName),
}

/// What the session tells whatever watches it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// New content landed.
    Appended,
    /// A turn settled.
    TurnEnded,
    /// Work the agent did by itself, between turns, settled.
    CycleEnded,
    /// The agent parked a card and waits on a person.
    AwaitingUser(UserAsk),
    /// The agent's stream ended, as [`Ended`] says.
    Disconnected(Ended),
    /// The agent refused a pick, put back to what it last confirmed: why.
    PickRefused(String),
    /// The agent would not stop a background item: why.
    StopRefused(String),
    /// Earlier messages could not be read: why.
    EarlierFailed(String),
    /// The transcript could not be written: why. Said once, at the first of a
    /// run of failures.
    SaveFailed(String),
    /// An offloaded project's code could not go up: why.
    CodeFailed(String),
    /// The conversation's newest name could not be written, and the last
    /// one written is back: why.
    RenameFailed(String),
    /// The session runs on another agent entry now, carried over as `kind`:
    /// the carrier keeps `to` as the session's entry.
    Switched {
        to: crate::config::AgentSpec,
        kind: crate::chat::model::SwitchKind,
    },
    /// A switch rolled back to the entry it started from: the line said.
    SwitchFailed(String),
    /// The earlier conversation could not be written out for the agent: why.
    /// The prompt waits where it was written.
    HandoffFailed(String),
}

/// One thing the drive asks its front end to do, in the order given.
pub enum Effect {
    /// Tell whatever watches the session.
    Signal(Signal),
    /// The transcript changed: what is derived from it is stale.
    Changed,
    /// What the agent offers (modes, config options) changed: keep it for
    /// the next start of this agent.
    OfferChanged,
    /// Write this, and report [`Input::Saved`].
    ///
    /// A late answer is **recorded**, never dropped: the write either landed or
    /// it did not, and a failed one is handed back so the next save carries it.
    Save(Box<PendingWrite>),
    /// Report [`Input::Elapsed`] with `token` after `wait`, replacing any wait
    /// armed before. A late answer is **dropped**: a newer wait stands.
    Arm { token: u64, wait: Duration },
    /// Call off the wait armed. Its answer, if one is already on its way, is
    /// dropped by its token.
    Disarm,
    /// Send the offloaded project's code up, and report [`Input::CodeSent`]
    /// with `token`. A late answer is **recorded**: the code is up or not
    /// whatever the session has done since, and the line the session said
    /// about the send is taken back.
    SendCode { token: u64 },
    /// Write the conversation before its last hand-off where the agent can
    /// read it, and report [`Input::HandoffWritten`] with `token`. A late
    /// answer is **dropped**: a newer send writes it again.
    WriteHandoff { token: u64 },
    /// Read where the session's checkout stands
    /// ([`crate::git::start::stood_blocking`]), its first prompt going now,
    /// and report [`Input::Stood`]. The prompt waits on nothing. A late
    /// answer is **dropped** once the agent has used a tool: it may have
    /// committed by then.
    ReadStart,
    /// Read the messages before item `before` of the conversation kept in
    /// `dir` ([`crate::chat::load_before`]), and report
    /// [`Input::EarlierRead`]. A late answer is **dropped** once the
    /// transcript starts somewhere else.
    ReadEarlier {
        dir: std::path::PathBuf,
        before: usize,
    },
    /// What the prompt waited on is done (the code is up, the hand-off
    /// written): send the person's prompt again, from where it waits.
    PromptAgain,
    /// A person's prompt held for an agent that never came up, or that the
    /// agent could not take: put it back where they write, its files with it,
    /// rather than lose it.
    Unsent(QueuedPrompt),
    /// Send `request` to the agent on its channel
    /// ([`Chat::agent_channel`]), in the order given.
    ///
    /// Not answered: whether the link was up was asked before this was
    /// queued, and a channel that closed as it went is the agent's stream
    /// ending, which the stream says itself.
    Request(AcpRequest),
    /// Let go of the agent's adapter now: its stream is dropped, and with it
    /// the process. Not answered.
    Disconnect,
    /// Start the adapter of `spec` and open the session as `opening`.
    /// Answered by the new stream's own events, then its end.
    Connect {
        spec: crate::config::AgentSpec,
        opening: crate::acp::Opening,
    },
    /// Write a switch's commit, then report [`Input::SwitchCommitted`].
    ///
    /// A late answer is **recorded**: the commit landed or it did not, and
    /// nothing overtakes a switch while it is written.
    CommitSwitch(Box<crate::chat::store::SwitchWrite>),
    /// Write the conversation's name and settings, after every name written
    /// before it, and report [`Input::TitleSaved`] with `change` and `title`.
    ///
    /// A late answer is **recorded**: the write landed or it did not, and
    /// only the newest change's failure puts a name back, since a newer
    /// write carries the name on screen.
    SaveTitle {
        write: Box<PendingWrite>,
        change: u64,
        title: Option<String>,
    },
    /// News a person may want told: say where they are, as
    /// [`Input::Seen`] with `what`, read as it stands when the news is heard.
    ///
    /// A late answer is **recorded**: the news happened, and it is told as the
    /// answer says, whatever the session has done since. A carrier answers it
    /// as soon as it hears it, so none is late in practice.
    Look(Away),
    /// Say `what` outside the window: on the desktop, on a chat away from
    /// the machine, or both. Not answered.
    Tell {
        what: Away,
        desktop: bool,
        chat: bool,
    },
}

/// What the front end reports back.
pub enum Input {
    /// A [`Effect::Save`] landed, or failed.
    Saved {
        write: Box<PendingWrite>,
        result: Result<(), String>,
    },
    /// The wait armed with `token` ran out.
    Elapsed { token: u64 },
    /// The code sent for `token` is up, or why not; `still` when the prompt it
    /// went ahead of still waits, unchanged, where it was written.
    CodeSent {
        token: u64,
        result: Result<(), String>,
        still: bool,
    },
    /// The agent's stream ended.
    StreamEnded,
    /// The name written for `change`, `title`, landed, or why not.
    TitleSaved {
        change: u64,
        title: Option<String>,
        result: Result<(), String>,
    },
    /// Where the person was when the news [`Effect::Look`] asked about came.
    Seen { what: Away, attention: Attention },
    /// The person is looking at this session's conversation: its news is
    /// read.
    Shown,
    /// A [`Effect::CommitSwitch`] landed, or why not.
    /// `Ok(false)` when the metadata landed and the divider's line did not.
    SwitchCommitted { result: Result<bool, String> },
    /// The hand-off written for `token`, where, or why not.
    HandoffWritten {
        token: u64,
        result: Result<std::path::PathBuf, String>,
    },
    /// Where the checkout stood for [`Effect::ReadStart`]; none outside a
    /// repository, or where git did not say.
    Stood(Option<Stood>),
    /// What [`Effect::ReadEarlier`] read, or why it could not.
    EarlierRead {
        dir: std::path::PathBuf,
        before: usize,
        result: Result<Vec<super::ChatItem>, String>,
    },
}

/// Whether a batch of events may take another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// The event told a watcher something: the batch ends here.
    Stop,
    /// It may take another, within the front end's cap.
    More,
    /// It parked a card: it takes the event after it even past the cap, which
    /// is the card's answer when a host gave one.
    PastCap,
}

/// A prompt held until the agent is up.
#[derive(Debug, Clone)]
struct Held {
    text: String,
    /// What was staged to go with it.
    staged: Vec<StagedAttachment>,
    origin: Origin,
}

/// What a batch has gathered that is said at its end.
#[derive(Debug, Default)]
struct Batch {
    changed: bool,
    quiet: bool,
    asked: Option<UserAsk>,
}

/// One session's drive. See the module header.
pub struct SessionDrive {
    chat: Chat,
    /// The token minted last.
    minted: u64,
    /// The wait armed, by its token.
    armed: Option<u64>,
    /// The code send under way, by its token.
    sending: Option<u64>,
    /// A first prompt held until the agent is up.
    held: Option<Held>,
    /// The last save failed: the next failure is not said again.
    save_failed: bool,
    /// How many saves are on their way and not answered yet.
    saving: usize,
    /// The name shown and the one last written, once a person named the
    /// conversation here.
    title: Option<crate::saving::Saving<Option<String>>>,
    batch: Batch,
    /// What the session waits on its host for, while it does.
    hold: Option<host::Hold>,
    /// A turn ended out of the person's sight and they have not looked since:
    /// the session's row says so.
    unseen: bool,
    /// onehand's notes for the agent not sent yet, oldest first
    /// ([`Self::tell_agent`]).
    notes: Vec<String>,
    /// A switch of its agent under way ([`Self::switch`]).
    switch: Option<switch::Phase>,
    /// How far the hand-off the session owes has gone.
    carry: switch::Carry,
    /// A rename made while a switch's commit is written, by its change and
    /// name: written once the commit is in, never over it.
    title_held: Option<(u64, Option<String>)>,
    /// The conversation's settings changed while a switch's commit is
    /// written: saved once it is in.
    meta_held: bool,
    /// A fallback's divider is in a save not answered yet.
    divider_saving: bool,
    /// Where the checkout stood at the first prompt is being read, and the
    /// agent has used no tool since.
    standing: bool,
}

/// **Closing honours the saves still on their way.** The model writes what is
/// left as it goes, from the mark the newest save moved; were a save still on
/// its way to fail after that, its turn would be in neither write. So a
/// session closed with one on its way writes the whole transcript instead,
/// and the store drops the lines of any save built before that write lands.
impl Drop for SessionDrive {
    fn drop(&mut self) {
        if self.saving > 0 {
            self.chat.write_whole();
        }
    }
}

impl std::ops::Deref for SessionDrive {
    type Target = Chat;
    fn deref(&self) -> &Chat {
        &self.chat
    }
}

impl SessionDrive {
    pub fn new(chat: Chat) -> Self {
        Self {
            chat,
            minted: 0,
            armed: None,
            sending: None,
            held: None,
            save_failed: false,
            saving: 0,
            title: None,
            batch: Batch::default(),
            hold: None,
            unseen: false,
            notes: Vec::new(),
            switch: None,
            carry: switch::Carry::Idle,
            title_held: None,
            meta_held: false,
            divider_saving: false,
            standing: false,
        }
    }

    fn mint(&mut self) -> u64 {
        self.minted += 1;
        self.minted
    }

    /// Send `text` with `staged`, from `origin`.
    ///
    /// | Origin | Busy | Offloaded, this machine holds the code |
    /// |---|---|---|
    /// | Person | queued, replacing what waited | the code goes first |
    /// | Remote | queued, unless a prompt already waits | sent as it is |
    /// | Tools, Run, Issue | refused: they never queue | sent as it is |
    ///
    /// Only a person's prompt waits on the code. Every other origin is kept off
    /// an offloaded project before it gets here, where projects are listed or
    /// picked, except the remote bridge's, which reaches every open session.
    ///
    /// While onehand changes the checkout, every origin is refused
    /// ([`Self::checkout_changing`]).
    pub fn prompt(
        &mut self,
        text: &str,
        staged: &[StagedAttachment],
        origin: Origin,
        code: Code,
        now: Now,
    ) -> (Intake, Vec<Effect>) {
        self.chat.tell_time(now);
        let (intake, fx) = self.intake(text, staged, origin, code, true);
        (intake, self.sent(fx))
    }

    /// A prompt `owes` when it pays the hand-off the session owes, as every
    /// prompt but a resend or a carry-on does: those send words already
    /// said, which only the composer's next words follow.
    fn intake(
        &mut self,
        text: &str,
        staged: &[StagedAttachment],
        origin: Origin,
        code: Code,
        owes: bool,
    ) -> (Intake, Vec<Effect>) {
        if self.switch.is_some() {
            return (
                Intake::Refused(Refusal::Blocked(SubmitBlock::Switching)),
                Vec::new(),
            );
        }
        // No person reads what a tool sends, so none goes to an agent looser
        // than its level.
        if let Some(at) = self.chat.looser().filter(|_| origin == Origin::Tools) {
            let level = self.chat.permissions();
            return (Intake::Refused(Refusal::Looser { at, level }), Vec::new());
        }
        // Read before sending: a send that went clears what refused it.
        let blocker = self.chat.submit_blocker(text, staged);
        let carried = match owes {
            true => match self.owed_intake(text, origin, blocker.is_none()) {
                Ok(carried) => carried,
                Err(answer) => return answer,
            },
            false => None,
        };
        let text = carried.as_deref().unwrap_or(text);
        if origin == Origin::Person {
            match code {
                Code::Going => return (Intake::Waiting, Vec::new()),
                Code::MustGo { line } if blocker.is_none() => {
                    let token = self.mint();
                    self.sending = Some(token);
                    self.chat.say_host_wait(line);
                    return (
                        Intake::CodeFirst,
                        vec![
                            Effect::Signal(Signal::Appended),
                            Effect::Changed,
                            Effect::SendCode { token },
                        ],
                    );
                }
                Code::Here | Code::MustGo { .. } => {}
            }
        }
        if blocker.is_none() {
            if self.chat.submit(text, staged) {
                if carried.is_some() {
                    self.handoff_sent();
                }
                return (Intake::Sent, vec![Effect::Changed]);
            }
            return (Intake::Refused(Refusal::NotTaken), Vec::new());
        }
        let queues = match origin {
            Origin::Person | Origin::Remote => true,
            Origin::Tools | Origin::Run | Origin::Issue => false,
        };
        if queues && blocker == Some(SubmitBlock::Busy) {
            if origin == Origin::Remote && self.chat.queued.is_some() {
                return (Intake::Refused(Refusal::AlreadyQueued), Vec::new());
            }
            if self.chat.queue(text, staged) {
                return (Intake::Queued, Vec::new());
            }
        }
        let why = blocker.map_or(Refusal::NotTaken, Refusal::Blocked);
        (Intake::Refused(why), Vec::new())
    }

    /// Tell the agent `text` from onehand itself, as a note: a worker's news to
    /// its lead.
    ///
    /// **Sent when the agent can take a prompt, never into a turn.** While a
    /// turn runs, or the link is down, it is kept, and every note kept goes
    /// as one prompt once the agent is free again; a person's queued prompt
    /// goes before them. Kept apart from that queue, which is the person's
    /// one slot. Notes still kept when the session closes are dropped: the
    /// lead they were for is gone.
    pub fn tell_agent(&mut self, text: &str, now: Now) -> Vec<Effect> {
        self.chat.tell_time(now);
        self.notes.push(text.to_string());
        let fx = self.send_notes();
        self.sent(fx)
    }

    /// The notes kept and not sent yet, for a restart to carry to the
    /// session that replaces this one.
    pub fn notes_kept(&self) -> &[String] {
        &self.notes
    }

    /// Keep `notes` a session this one replaces had not sent yet: they go
    /// once this one's agent can take a prompt.
    pub fn carry_notes(&mut self, notes: Vec<String>) {
        self.notes.extend(notes);
    }

    /// Send the notes kept, as one, if the agent can take a prompt now.
    fn send_notes(&mut self) -> Vec<Effect> {
        if self.notes.is_empty() || self.chat.queued.is_some() {
            return Vec::new();
        }
        let text = self.notes.join("\n");
        if self.chat.submit_blocker(&text, &[]).is_some() || !self.chat.submit_note(&text) {
            return Vec::new();
        }
        self.notes.clear();
        vec![Effect::Changed]
    }

    /// Send `text` from `origin` once the agent is up and its checkout is not
    /// being changed: at once when that is so already. If it never comes up, a person's words come back
    /// ([`Effect::Unsent`]); any other origin's are dropped.
    ///
    /// Issue work's prompt goes only to a session nobody has prompted yet: a
    /// person who wrote first is driving it.
    pub fn prompt_when_up(
        &mut self,
        text: &str,
        staged: &[StagedAttachment],
        origin: Origin,
        now: Now,
    ) -> (Intake, Vec<Effect>) {
        self.chat.tell_time(now);
        if self.switch.is_some() {
            return (
                Intake::Refused(Refusal::Blocked(SubmitBlock::Switching)),
                Vec::new(),
            );
        }
        match self.chat.link {
            Link::Connected if !self.held_waits(origin) => self.prompt_held(
                Held {
                    text: text.to_string(),
                    staged: staged.to_vec(),
                    origin,
                },
                now,
            ),
            Link::Connecting | Link::Connected => {
                self.held = Some(Held {
                    text: text.to_string(),
                    staged: staged.to_vec(),
                    origin,
                });
                (Intake::Held, Vec::new())
            }
            Link::Lost => (
                Intake::Refused(Refusal::Blocked(SubmitBlock::NotConnected)),
                Vec::new(),
            ),
        }
    }

    /// Whether its agent is at work or about to be: a first prompt held for
    /// it goes by itself once it is up.
    pub fn at_work(&self) -> bool {
        self.held.is_some() || self.chat.running()
    }

    /// Whether a prompt from `origin` waits for the agent to be set as asked:
    /// for the picks its session starts on, and, from a tool, for the mode
    /// sent to bring it down to its level.
    fn setting_awaited(&self, origin: Origin) -> bool {
        self.chat.start_picks_wait() || self.level_awaited(origin)
    }

    /// Whether a prompt held from `origin` is not to go yet, its agent up.
    fn held_waits(&self, origin: Origin) -> bool {
        self.chat.changing.is_some() || self.setting_awaited(origin)
    }

    fn level_awaited(&self, origin: Origin) -> bool {
        origin == Origin::Tools
            && self.chat.looser().is_some()
            && self.chat.pick_waiting(super::MODE_SELECTOR)
    }

    /// The prompt held until the agent is up goes, once it is and nothing
    /// else keeps it; one whose agent never came up goes back.
    fn held_goes(&mut self, now: Now) -> Vec<Effect> {
        let waits = (self.held.as_ref()).is_some_and(|held| match self.chat.link {
            Link::Connecting => true,
            Link::Connected => self.held_waits(held.origin),
            Link::Lost => self.setting_awaited(held.origin),
        });
        let Some(held) = self.held.take_if(|_| !waits) else {
            return Vec::new();
        };
        match self.chat.link {
            Link::Connected => self.prompt_held(held, now).1,
            Link::Lost if held.origin == Origin::Person => vec![Effect::Unsent(QueuedPrompt {
                text: held.text,
                attachments: held.staged,
            })],
            Link::Lost | Link::Connecting => Vec::new(),
        }
    }

    fn prompt_held(&mut self, held: Held, now: Now) -> (Intake, Vec<Effect>) {
        let untouched =
            !self.chat.busy && self.chat.prompts_sent == 0 && self.chat.queued.is_none();
        if held.origin == Origin::Issue && !untouched {
            return (
                Intake::Refused(Refusal::Blocked(SubmitBlock::Busy)),
                Vec::new(),
            );
        }
        let (intake, mut fx) = self.prompt(&held.text, &held.staged, held.origin, Code::Here, now);
        // A person's words the agent would not take are put back, not lost;
        // as are those waiting on a hand-off, sent again from there.
        if held.origin == Origin::Person
            && matches!(intake, Intake::Refused(_) | Intake::HandoffFirst)
        {
            fx.push(Effect::Unsent(QueuedPrompt {
                text: held.text,
                attachments: held.staged,
            }));
        }
        // A tool was answered as its session opened, so the session says it.
        if let Intake::Refused(why @ Refusal::Looser { .. }) = &intake {
            let said = format!("The first prompt was not sent: {}", why.hint());
            self.chat.items.push(super::ChatItem::notice(said));
            fx.push(Effect::Changed);
        }
        (intake, fx)
    }

    /// Send the last prompt again, after a turn that failed, as a person's.
    ///
    /// Never queued: an error can be said before the turn it ends has
    /// closed, and a resend queued then would replace a prompt already
    /// waiting, which the person wrote and did not take back.
    pub fn resend(&mut self, now: Now) -> (Intake, Vec<Effect>) {
        self.chat.tell_time(now);
        let Some(text) = self.chat.resend_text().map(str::to_string) else {
            return (Intake::Refused(Refusal::NotTaken), Vec::new());
        };
        if self.chat.busy {
            return (
                Intake::Refused(Refusal::Blocked(SubmitBlock::Busy)),
                Vec::new(),
            );
        }
        if let Some(owed) = self.carry_on_owed() {
            return (owed, Vec::new());
        }
        let (intake, fx) = self.intake(&text, &[], Origin::Person, Code::Here, false);
        (intake, self.sent(fx))
    }

    /// Ask the agent to carry on, after a turn it stopped at a limit; refused
    /// for any other ending, and while a turn runs.
    pub fn continue_after_limit(&mut self, now: Now) -> (Intake, Vec<Effect>) {
        self.chat.tell_time(now);
        if !self.chat.stopped_at_limit() {
            return (Intake::Refused(Refusal::NotTaken), Vec::new());
        }
        if self.chat.busy {
            return (
                Intake::Refused(Refusal::Blocked(SubmitBlock::Busy)),
                Vec::new(),
            );
        }
        if let Some(owed) = self.carry_on_owed() {
            return (owed, Vec::new());
        }
        let (intake, fx) = self.intake(CONTINUE_PROMPT, &[], Origin::Person, Code::Here, false);
        (intake, self.sent(fx))
    }

    /// Take the queued prompt back, for a front end putting it back where it
    /// was written.
    pub fn unqueue(&mut self) -> Option<QueuedPrompt> {
        self.chat.unqueue()
    }

    /// Stop the running turn.
    pub fn stop(&mut self) -> Vec<Effect> {
        self.chat.cancel_turn();
        self.sent(Vec::new())
    }

    /// `fx`, then what the model queued for the agent meanwhile.
    pub(crate) fn sent(&mut self, mut fx: Vec<Effect>) -> Vec<Effect> {
        if self.chat.take_begins() {
            self.standing = true;
            // Ahead of the prompt it is read for.
            fx.push(Effect::ReadStart);
        }
        fx.extend(self.chat.take_requests().into_iter().map(Effect::Request));
        fx
    }

    /// Fold one event in.
    pub fn apply(&mut self, event: AcpEvent, now: Now) -> (Vec<Effect>, Next) {
        self.chat.tell_time(now);
        if self.switch.is_some() {
            let fx = self.switch_event(event, now).unwrap_or_default();
            return (self.sent(fx), Next::Stop);
        }
        let fresh = matches!(event, AcpEvent::Connected { resumed: false, .. });
        let forking = self.chat.opens_as_fork();
        self.standing &= !matches!(event, AcpEvent::ToolCall(_) | AcpEvent::ToolUpdate(_));
        let outcome = self.chat.apply(event);
        let mut fx = vec![Effect::Signal(Signal::Appended)];
        if fresh {
            fx.extend(self.opened_fresh(forking));
        }
        if outcome.turn_ended {
            self.settle_debt();
        }
        // The turn's save is built before what waited behind it goes: built
        // after, it would write the next prompt as a turn still running,
        // and the file, written only at its end, would never hear when that
        // turn finished.
        let turn_save = outcome.turn_ended.then(|| self.save()).flatten();
        // Last of a turn's end, so a prompt written mid-turn opens its own
        // turn against a conversation that has finished closing the last.
        if outcome.turn_ended {
            if let Some(QueuedPrompt { text, attachments }) = self.chat.unqueue() {
                // A failed send leaves the prompt queued rather than dropping
                // it: the adapter dying is not the person's cue to retype it.
                if !self.chat.submit(&text, &attachments) {
                    self.chat.queued = Some(QueuedPrompt { text, attachments });
                }
            }
        }
        fx.extend(self.held_goes(now));
        self.batch.changed |= outcome.transcript_changed;
        self.batch.quiet |= self.chat.starts_quiet_save(&outcome);
        // A cycle ending inside a person's turn is that turn's, and the turn's
        // end saves it; one that wrote nothing, or nothing settled, says
        // nothing.
        let cycle_ended = outcome.cycle_ended && self.chat.unsaved_between_turns();
        let told = outcome.turn_ended
            || cycle_ended
            || outcome.pick_refused.is_some()
            || outcome.stop_refused.is_some();
        // A card is said once the events after it are in, as a card the host
        // answered comes with its answer and waits on nobody; but before
        // anything said of this event, as it was asked first.
        self.batch.asked = outcome.asked_user.or(self.batch.asked);
        if let Some(ask) = self
            .batch
            .asked
            .take_if(|_| told)
            .filter(|_| self.chat.awaiting_permission())
        {
            self.say(&mut fx, Signal::AwaitingUser(ask));
        }
        if outcome.turn_ended {
            fx.extend(turn_save);
        } else if cycle_ended {
            fx.extend(self.save());
        }
        if outcome.turn_ended {
            self.say(&mut fx, Signal::TurnEnded);
        }
        if cycle_ended {
            self.say(&mut fx, Signal::CycleEnded);
        }
        if let Some(why) = outcome.stop_refused {
            fx.push(Effect::Signal(Signal::StopRefused(why)));
        }
        if let Some(why) = outcome.pick_refused {
            fx.push(Effect::Signal(Signal::PickRefused(why)));
        }
        if outcome.offer_changed {
            fx.push(Effect::OfferChanged);
        }
        let next = match (told, outcome.asked_user.is_some()) {
            (true, _) => Next::Stop,
            (false, true) => Next::PastCap,
            (false, false) => Next::More,
        };
        // Last, after whatever the turn's end sent first.
        fx.extend(self.send_notes());
        (self.sent(fx), next)
    }

    /// Close the batch [`Self::apply`] has been folding.
    pub fn end_batch(&mut self) -> Vec<Effect> {
        let batch = std::mem::take(&mut self.batch);
        let mut fx = Vec::new();
        if let Some(ask) = batch.asked.filter(|_| self.chat.awaiting_permission()) {
            self.say(&mut fx, Signal::AwaitingUser(ask));
        }
        if batch.changed {
            fx.push(Effect::Changed);
        }
        // Every batch restarts the wait: a silence is counted from the agent's
        // last word.
        if self.chat.busy {
            fx.extend(self.disarm());
        } else if let Some(wait) = self.chat.own_cycle_wait() {
            fx.push(self.arm(wait));
        } else if batch.quiet {
            fx.push(self.arm(QUIET_SAVE));
        }
        fx
    }

    /// What the front end reports back.
    pub fn handle(&mut self, input: Input, now: Now) -> Vec<Effect> {
        self.chat.tell_time(now);
        match input {
            Input::Saved { write, result } => {
                let mut fx = self.saved(&write, result.clone());
                fx.extend(self.switch_saved(&result));
                // Only a divider on disk lets the hand-off be read.
                self.divider_saving &= self.saving > 0 || result.is_err();
                fx
            }
            Input::Elapsed { token } => self.elapsed(token),
            Input::CodeSent {
                token,
                result,
                still,
            } => self.code_sent(token, result, still),
            Input::StreamEnded => {
                if let Some(fx) = self.switch_stream_ended() {
                    return fx;
                }
                self.chat.stream_ended();
                let mut fx = self.disarm();
                let ended = self.ended();
                self.say(&mut fx, Signal::Disconnected(ended));
                fx
            }
            Input::TitleSaved {
                change,
                title,
                result,
            } => self.title_saved(change, title, result),
            Input::Seen { what, attention } => self.seen(what, attention),
            Input::Shown => self.shown(),
            Input::SwitchCommitted { result } => self.committed(result, now),
            Input::HandoffWritten { token, result } => self.handoff_written(token, result),
            Input::Stood(stood) => {
                if let Some(stood) = stood.filter(|_| std::mem::take(&mut self.standing)) {
                    self.chat.stood(stood);
                }
                Vec::new()
            }
            Input::EarlierRead {
                dir,
                before,
                result,
            } => {
                let failed = self.chat.put_earlier(&dir, before, result);
                let told = failed.map(|why| Effect::Signal(Signal::EarlierFailed(why)));
                told.into_iter().chain([Effect::Changed]).collect()
            }
        }
    }

    /// Read the messages before the first one loaded, if any are on disk alone
    /// and none is being read.
    pub fn read_earlier(&mut self) -> Vec<Effect> {
        let read = self.chat.begin_earlier().into_iter();
        read.map(|unread| Effect::ReadEarlier {
            dir: unread.dir,
            before: unread.items,
        })
        .collect()
    }

    /// Write what is not on disk yet, if anything: `None` while the session
    /// has nowhere to write, no id, or nothing new, which keeps a session
    /// nobody used out of the list of conversations that were had.
    ///
    /// The transcript is written at the end of *every* turn rather than only
    /// when the session is dropped, so a crash, or any exit that runs no
    /// drops, costs the turn in flight instead of the whole conversation.
    /// Building the write moves the conversation's mark, so two saves in
    /// flight at once cannot both carry the same turn; the writing itself is
    /// the front end's, off its UI thread.
    fn save(&mut self) -> Option<Effect> {
        let write = self.chat.flush()?;
        self.saving += 1;
        Some(Effect::Save(Box::new(write)))
    }

    /// Write the conversation's name and settings alone: a rename, which can
    /// come mid-turn, when a line written would be a step not yet finished.
    pub fn save_meta(&mut self) -> Vec<Effect> {
        // The agent before must never land over the switch's commit.
        if self.committing() {
            self.meta_held = true;
            return Vec::new();
        }
        let Some(write) = self.chat.flush_meta() else {
            return Vec::new();
        };
        self.saving += 1;
        vec![Effect::Save(Box::new(write))]
    }

    fn saved(&mut self, write: &PendingWrite, result: Result<(), String>) -> Vec<Effect> {
        self.saving = self.saving.saturating_sub(1);
        match result {
            Ok(()) => {
                self.save_failed = false;
                Vec::new()
            }
            Err(why) => {
                // The mark moved when the save was built; handed back, the
                // next save carries what this one could not.
                self.chat.unflush(write);
                // Only the edge. A directory gone read-only fails at the end of
                // every turn, and one message per turn is how the first is lost.
                let first = !self.save_failed;
                self.save_failed = true;
                match first {
                    true => vec![Effect::Signal(Signal::SaveFailed(why))],
                    false => Vec::new(),
                }
            }
        }
    }

    fn arm(&mut self, wait: Duration) -> Effect {
        let token = self.mint();
        self.armed = Some(token);
        Effect::Arm { token, wait }
    }

    fn disarm(&mut self) -> Vec<Effect> {
        match self.armed.take() {
            Some(_) => vec![Effect::Disarm],
            None => Vec::new(),
        }
    }

    /// The quiet spell ran out: save what the agent wrote between turns if any
    /// of it is unsaved and settled, end the cycle it ran by itself, and look
    /// again after its wait when a step it left in flight holds the cycle.
    fn elapsed(&mut self, token: u64) -> Vec<Effect> {
        if self.armed != Some(token) {
            return Vec::new();
        }
        self.armed = None;
        let mut fx = Vec::new();
        if self.chat.unsaved_between_turns() {
            fx.extend(self.save());
            self.say(&mut fx, Signal::CycleEnded);
        }
        if self.chat.quiet_spell() {
            fx.push(Effect::Changed);
        }
        if let Some(wait) = self.chat.own_cycle_wait() {
            fx.push(self.arm(wait));
        }
        fx
    }

    fn code_sent(&mut self, token: u64, result: Result<(), String>, still: bool) -> Vec<Effect> {
        self.chat.unsay_host_wait();
        let mut fx = vec![Effect::Signal(Signal::Appended), Effect::Changed];
        if self.sending.take_if(|t| *t == token).is_none() {
            return fx;
        }
        match result {
            Ok(()) if still => fx.push(Effect::PromptAgain),
            Ok(()) => {}
            Err(why) => fx.push(Effect::Signal(Signal::CodeFailed(why))),
        }
        fx
    }
}

mod cards;
pub use cards::AskAnswer;
mod changing;
mod host;
pub use host::HostLink;
mod life;
pub use life::{Closing, Restarting};
mod settings;
mod switch;
pub use switch::{continues_natively, Storage, SwitchAsk, SwitchRefusal, Switching};
mod telling;
mod titles;

#[cfg(test)]
mod tests;
