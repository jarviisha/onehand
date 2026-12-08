//! What happens next for onehand's tools: who may call them, what a session's
//! tools opened, and a worker's open from the call to its first prompt.
//!
//! **Decided here, carried out elsewhere.** A [`ControlDrive`] keeps every
//! token handed to an agent, each session's switch and set of tools, the
//! labels its issues get, the sessions its tools opened, the folders workers
//! hold, every lead's requests and each worker's lead. It is told what the
//! world reports and answers with [`Effect`]s; it has no thread, timer or
//! I/O. The socket asks it each connection's standing on every message.
//!
//! **A worker's open, step by step.** [`ControlDrive::open_worker`] checks
//! the call and its request id, and names the folder to resolve off the UI
//! thread. Once resolved ([`Input::Resolved`]) the drive refuses a
//! folder another session or a process works in, or a lead over its cap, and
//! reserves the folder and asks for the session ([`Effect::Start`]). Once
//! started ([`Input::Started`]) every change of the session wakes it
//! ([`Input::Woke`]): the mode and the model go in one pick at a time,
//! each answered, then the first prompt ([`Effect::Begin`]), and only then is
//! the relation written and the open answered ([`Input::Begun`]).
//!
//! **The lead is asked about at every step.** A lead closed or switched off
//! abandons its opens at once ([`ControlDrive::forget`],
//! [`ControlDrive::switch`]), and a wake finding it gone fails the open: its
//! session closed, its first prompt never sent, no relation written.
//!
//! **A failure leaves nothing behind and touches nothing else**: past the
//! deadline, an agent that never came up, a pick refused, a prompt not taken.
//! Only the open's own session is closed ([`Effect::Drop`]), its project with
//! it when the open added it; its folder, its place under the cap and its
//! request id are freed.

use super::kept::{Kept, KeptWorker};
use super::workers::{
    Asked, Cut, Isolation, Relation, Requests, Reservations, Resolved, Target, Worker,
};
use super::{Peer, Standing};
use crate::acp::Reach;
use crate::chat::drive::Intake;
use crate::chat::Chat;
use crate::task::Grant;
use crate::workflow::Pick;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

/// How many sessions one session's tools may have open at once.
const OPENED_CAP: usize = 4;

/// How deep workers go: a lead's worker may lead workers of its own, and
/// theirs lead none.
const DEPTH_CAP: usize = 2;

/// How much of a worker's last message its turn-end note quotes, in
/// characters.
pub const NOTE_TAIL: usize = 600;

/// How long a worker has to come up, from the call to its first prompt
/// accepted: the agent's start, its handshake, and every pick answered.
pub const OPEN_DEADLINE: Duration = Duration::from_secs(120);

/// An open in flight, by its lead and request id.
pub type Key = (u64, String);

/// What `open_worker` was asked, by the session `lead`.
#[derive(Debug, Clone)]
pub struct Open {
    pub lead: u64,
    pub project: String,
    pub agent: String,
    pub prompt: Option<String>,
    pub dirs: Vec<PathBuf>,
    pub request: String,
    pub turn: Option<u64>,
    pub model: Option<String>,
    pub name: Option<String>,
    /// Whether onehand cuts a worktree for it from `project`.
    pub isolation: Isolation,
    /// The mode the lead names for it; else the preset's, under the lead's
    /// own.
    pub mode: Option<String>,
    /// A worker coming back with its lead's conversation, as it was kept.
    pub back: Option<KeptWorker>,
}

impl Open {
    fn asked(&self) -> Asked {
        Asked {
            project: self.project.clone(),
            agent: self.agent.clone(),
            prompt: self.prompt.clone(),
            dirs: self.dirs.clone(),
            turn: self.turn,
            model: self.model.clone(),
            name: self.name.clone(),
        }
    }
}

/// What an `open_worker` call came to at once.
pub enum Begun {
    /// Answered now, with this.
    Said(String),
    /// Resolve `target` and the further folders off the UI thread
    /// (`workers::resolve_blocking`), and report [`Input::Resolved`] for
    /// `key`; and carry `fx` now, the open's deadline armed at the call. A
    /// late answer for an open already failed is **dropped**: nothing was
    /// reserved or started for it.
    Resolve {
        key: Key,
        target: Target,
        fx: Vec<Effect>,
    },
}

/// What the world holds when an open's folder is resolved.
pub struct World {
    /// The lead is still a session of some window.
    pub lead_here: bool,
    /// Every window's project roots, with how many sessions are open on each.
    pub counts: Vec<(PathBuf, usize)>,
    /// Every session open in any window.
    pub live: Vec<u64>,
    /// The sessions the lead's tools opened that are still open, with the
    /// project each is on.
    pub opened: Vec<(u64, PathBuf)>,
}

/// What the person's view of a worker's first moments needs to answer the
/// open, read once its first prompt went.
pub struct Facts {
    /// What its first prompt came to, when it had one.
    pub intake: Option<Intake>,
    /// The worker's prompts sent.
    pub sent: usize,
    /// The mode and model in force, as an answer says them.
    pub mode: String,
    pub model: String,
    /// Its name as the rail shows it.
    pub name: String,
}

/// What the world reports back.
pub enum Input<'a> {
    /// Open `key`'s folder was read, with the world as it stands.
    Resolved {
        key: Key,
        resolved: Result<Resolved, String>,
        world: World,
    },
    /// Open `key`'s session started as this uid, or why not.
    Started {
        key: Key,
        started: Result<u64, String>,
    },
    /// Open `key`'s folder was placed in the project called `project`, which
    /// its answer names: what a worktree its project did not record comes to.
    Placed { key: Key, project: String },
    /// Worker `uid`'s session changed, or is gone (`chat` is `None`);
    /// `lead_here` says whether its lead is still a session of some window.
    Woke {
        uid: u64,
        chat: Option<&'a Chat>,
        lead_here: bool,
    },
    /// Worker `uid`'s first prompt went as `facts` say.
    Begun { uid: u64, facts: Facts },
    /// The wait armed with `token` ran out.
    Elapsed { token: u64 },
    /// The window holding sessions `uids` closed, without closing them one
    /// by one: what they keep on disk stays exactly as it was, so nothing is
    /// written for them again, while their opens in flight still end as
    /// they would.
    WindowClosed { uids: Vec<u64> },
    /// Worker `uid` was given the lead's turn `turn`, `text`
    /// ([`Effect::Send`]): what its prompt came to and its prompts sent
    /// since, or `None` when its session was gone.
    TurnSent {
        uid: u64,
        turn: u64,
        text: String,
        went: Option<(Intake, usize)>,
    },
    /// Session `uid`'s conversation is `session_id`, it has sent
    /// `prompts_sent` prompts, `turn_over` says its turn is over with the
    /// link up (`state::turn_over`), `busy` that a turn runs, `waiting` that
    /// a card waits on a person and `lost` that its link is lost: said when
    /// any of them changes. `tail` is the end of what it said last
    /// (`Chat::answer_tail(NOTE_TAIL)`), only once its turn is over, so a
    /// reply streaming in says nothing new. `dir` is the folder the
    /// conversation is kept in, when its chat keeps one on disk.
    Conversation {
        uid: u64,
        session_id: String,
        prompts_sent: usize,
        turn_over: bool,
        busy: bool,
        waiting: bool,
        lost: bool,
        /// What the first question waiting asks, as its lead's note says it
        /// (`answer::question_note`).
        asking: Option<String>,
        tail: Option<String>,
        dir: Option<PathBuf>,
    },
    /// The person stopped session `lead`'s turn: never said for a stop of
    /// a tool's, or of a program's.
    LeadStopped { lead: u64 },
}

/// What the front end carries out.
#[derive(Debug)]
pub enum Effect {
    /// Tell every connection of session `uid`'s agent that its tools changed.
    ToolsChanged(u64),
    /// Start the worker's session on `root` with `dirs`, off screen, and
    /// name it for `folder` (or `name`); report [`Input::Started`]. A late
    /// answer is **cleaned up**: a session started for an open that failed
    /// meanwhile is closed ([`Effect::Drop`]).
    Start {
        key: Key,
        root: PathBuf,
        dirs: Vec<PathBuf>,
        folder: String,
        name: Option<String>,
        /// A worker coming back: its session goes on this conversation, by
        /// its session id, and connects only once shown or called on.
        resume: Option<String>,
    },
    /// Report [`Input::Woke`] for `uid` whenever its session changes, and
    /// once now. A late report, for a worker no open nor turn holds any more, is
    /// **dropped**: the drive answers it by unwatching.
    Watch(u64),
    /// Stop watching `uid`.
    Unwatch(u64),
    /// Put `pick` to worker `uid`'s agent. Its answer is the session's
    /// change, reported as [`Input::Woke`]; one for an open already over is
    /// **dropped** with it.
    Pick { uid: u64, pick: Pick },
    /// Send worker `uid` its first prompt, if it has one, from onehand's
    /// tools, then report [`Input::Begun`] in the same pass. A late answer,
    /// for an open that failed meanwhile, is **dropped**: the session it went
    /// to is being closed.
    Begin { uid: u64, prompt: Option<String> },
    /// Report [`Input::Elapsed`] with `token` after `wait`. A late
    /// answer is **dropped** by its token: the open or turn it timed is over.
    Arm { token: u64, wait: Duration },
    /// Close worker `uid`'s session, open `key`'s, and its project when the
    /// open added it and nothing else stands on it.
    Drop {
        key: Key,
        uid: u64,
        root: PathBuf,
        added: bool,
    },
    /// Answer the open `key` with `outcome`.
    Answer {
        key: Key,
        outcome: Result<String, String>,
    },
    /// What the person's view reads of the workers changed.
    Changed,
    /// Write `kept` in `dir`, lead `lead`'s conversation folder, replacing
    /// what was there, off the UI thread; first, when `moved_from` names the
    /// folder it was last written in, write nothing there (its file goes).
    /// `last`: the lead is gone, and this is the last write for it. Late
    /// answers do not exist: a later `Keep` for the same lead is the whole
    /// of it again, and the last asked for is what stays.
    Keep {
        lead: u64,
        kept: Kept,
        dir: PathBuf,
        moved_from: Option<PathBuf>,
        last: bool,
    },
    /// Remove the worktree `cut` for a worker whose open failed, and its
    /// branch with git's safe delete, after its session closed; forget it
    /// in its project. git refuses a worktree with changes, which then
    /// stays. Nothing is reported: a late answer has nobody to tell.
    RemoveCut { cut: Cut },
    /// Stop the turn running on worker `uid`, as the person's Stop does. A
    /// late answer is **dropped**: the turn's end is reported as any is.
    Cancel { uid: u64 },
    /// Answer the lead's `wait_worker` on worker `uid`: with what the worker
    /// said, or, `timed_out` after that many seconds, that its turn still
    /// runs. A late answer is **dropped**: nobody waits on it.
    WaitAnswer { uid: u64, timed_out: Option<u64> },
    /// Send worker `uid` the lead's turn `turn`, `text`, from onehand's
    /// tools, then report [`Input::TurnSent`] in the same pass. A late
    /// answer is **recorded**: the prompt went, so the relation moves on and
    /// the turn's call is answered; an answer for a call already answered is
    /// dropped by [`Effect::TurnAnswer`].
    Send { uid: u64, turn: u64, text: String },
    /// Answer the turn worker `uid` was given with `outcome`. One for a call
    /// already answered, or never asked, is **dropped**.
    TurnAnswer {
        uid: u64,
        outcome: Result<String, String>,
    },
    /// Tell lead `lead` what one of its workers came to, as a note its
    /// session sends its agent once it can (`SessionDrive::tell_agent`). Not
    /// answered; a lead gone by then is told nothing.
    Note { lead: u64, text: String },
}

/// What a `send_prompt` came to at once.
#[derive(Debug, PartialEq, Eq)]
pub enum Sending {
    /// Answered now, with this; nothing was sent.
    Said(Result<String, String>),
    /// Answered later, by [`Effect::TurnAnswer`] for this worker: hold the
    /// call's answer until then.
    Later,
}

/// Where an open in flight stands.
enum Phase {
    /// Its folder is being read.
    Resolving,
    /// Its folder is reserved and its session asked for.
    Starting {
        folder: PathBuf,
        added: bool,
        root: PathBuf,
        dirs: Vec<PathBuf>,
    },
    /// Its session is up or coming up.
    Up {
        uid: u64,
        root: PathBuf,
        added: bool,
        dirs: Vec<PathBuf>,
        picked: Vec<String>,
        /// The handle minted for it as it started.
        handle: String,
    },
}

struct Pending {
    open: Open,
    /// The name of the project the folder named is of, when the window
    /// holds it; for the answer.
    project: Option<String>,
    /// The mode wanted: the one named, else the preset's.
    mode: Option<String>,
    /// Whether the lead named `mode`.
    named: bool,
    /// How far the lead's own mode reaches, when it says.
    ceiling: Option<(Reach, String)>,
    phase: Phase,
    /// The deadline's wait, armed at the call.
    token: u64,
    /// The worktree cut for it, once its folder was read.
    cut: Option<Cut>,
}

/// A worker of the caller's, found by its handle.
pub enum Found {
    /// Its session is open, `uid`.
    Open { uid: u64 },
    /// Its session is gone.
    Closed,
}

/// What closing a session asks first.
#[derive(Debug, PartialEq, Eq)]
pub enum CloseAsks {
    /// Nothing would be lost: close it.
    Now,
    /// Its turn is running, and closing loses it.
    Turn,
    /// It leads these workers, opening or open, oldest first: whether they
    /// close with it, whatever runs, since a worker left behind holds its
    /// agent and a place under the cap with nobody to give it work.
    Workers(Vec<u64>),
}

/// Why a session is not put on another conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeRefused {
    /// It leads workers, open or opening.
    LeadsWorkers,
    /// A session of some window already has that conversation open.
    AlreadyOpen,
    /// A workflow run works in it, which would read its session as closed.
    RunWorks,
    /// A turn runs in it, which leaving would throw away.
    TurnRunning,
}

/// A worker gone, as its handle still reads to the lead it had.
struct Closed {
    lead: u64,
    /// Why it did not come back, when that is what ended it.
    why: Option<String>,
    /// When it ended, among the others: the newest are the ones kept.
    seq: u64,
}

/// How many ended workers each lead keeps, the newest: a lead working for
/// months must not write an ever longer file at every change.
const KEPT_CLOSED: usize = 64;

/// onehand's tools' drive. See the module header.
#[derive(Default)]
pub struct ControlDrive {
    /// Each token handed to an agent, and the session holding it once one
    /// does.
    tokens: HashMap<String, Option<u64>>,
    /// A program outside onehand may use the tools.
    outside: bool,
    on: HashSet<u64>,
    /// The tools each session not switched on may use: its schedule's.
    only: HashMap<u64, Vec<String>>,
    /// The labels an issue each session's agent writes gets.
    labels: HashMap<u64, Vec<String>>,
    /// The sessions each session's tools opened.
    opened: HashMap<u64, Vec<u64>>,
    reserved: Reservations,
    requests: Requests,
    /// Each worker's lead, by the worker's uid.
    workers: HashMap<u64, Relation>,
    /// The uid each worker's handle names while its session is open, from
    /// the moment it starts.
    handles: HashMap<String, u64>,
    /// What each closed worker's handle still answers, by the handle.
    closed_workers: HashMap<String, Closed>,
    /// The conversation each session was last said to be on.
    conversations: HashMap<u64, String>,
    /// The folder each session's conversation is kept in, when it keeps one.
    kept_in: HashMap<u64, PathBuf>,
    /// Where each lead's workers were last written.
    written: HashMap<u64, PathBuf>,
    pending: HashMap<Key, Pending>,
    /// Where each open that failed while its session was starting would
    /// have started it, and whether it added that project.
    abandoned: HashMap<Key, (PathBuf, bool, Option<Cut>)>,
    /// Each worker's turn waiting on its model's pick.
    turning: HashMap<u64, turning::Turning>,
    /// Each worker's turn kept until its running one ends (`queued`).
    queued: HashMap<u64, (u64, String)>,
    /// The workers whose queued turn was just sent, until it is said to
    /// have gone.
    queued_going: std::collections::HashSet<u64>,
    /// Each worker's wait: its deadline's token and its seconds.
    waits: HashMap<u64, (u64, u64)>,
    /// Whether each worker was last said to have a card waiting and its link
    /// lost, so its lead is told when either starts, once.
    ///
    /// ponytail: kept for the run, never pruned: a worker's uid is never
    /// reused, and an entry is two bools.
    told: HashMap<u64, (bool, bool)>,
    /// The leads the person closed alone, whose workers wait for their
    /// conversation to open again: each with the ones parked, which come
    /// back with it rather than being taken back (still coming back as it
    /// closed, or their window closed since), by when they opened.
    released: HashMap<u64, Vec<(u64, KeptWorker)>>,
    minted: u64,
}

impl ControlDrive {
    // Tokens and standing.

    /// A new token, known and held by nobody yet: its agent is connected,
    /// offered nothing, and told when a session claims it and is switched on.
    pub fn mint(&mut self) -> String {
        let token = super::new_token();
        self.tokens.insert(token.clone(), None);
        token
    }

    /// Session `uid` holds `token` from now on.
    pub fn claim(&mut self, token: &str, uid: u64) {
        self.tokens.insert(token.to_string(), Some(uid));
    }

    /// `token` went with whatever held it.
    pub fn release(&mut self, token: &str) {
        self.tokens.remove(token);
    }

    /// The session holding `token`, once one does.
    pub fn holder(&self, token: &str) -> Option<u64> {
        self.tokens.get(token).copied().flatten()
    }

    /// The tokens session `uid` holds.
    pub fn tokens_of(&self, uid: u64) -> Vec<String> {
        self.tokens
            .iter()
            .filter(|(_, held)| **held == Some(uid))
            .map(|(token, _)| token.clone())
            .collect()
    }

    /// What a connection may do now: read on every message it sends.
    pub fn standing(&self, peer: &Peer) -> Standing {
        match peer {
            Peer::Outside if self.outside => Standing::On,
            Peer::Outside => Standing::Refused(
                "outside control is off: switch it on in Settings ▸ Connections".to_string(),
            ),
            Peer::Session(token) => match self.tokens.get(token) {
                None => Standing::Refused("no such session".to_string()),
                Some(Some(uid)) if self.on.contains(uid) => Standing::On,
                Some(Some(uid)) if self.only.contains_key(uid) => {
                    Standing::Only(self.only[uid].clone())
                }
                // Not claimed yet (a warm adapter's), or switched off.
                Some(_) => Standing::Off,
            },
        }
    }

    /// Whether a program outside onehand may use the tools.
    pub fn outside(&self) -> bool {
        self.outside
    }

    /// Let a program outside onehand use the tools, or stop it, from its next
    /// message on. Whether anything changed.
    pub fn set_outside(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.outside, on) != on
    }

    // A session's switch and grant.

    /// Whether session `uid`'s agent may use every tool.
    pub fn switched_on(&self, uid: u64) -> bool {
        self.on.contains(&uid)
    }

    /// Switch session `uid`'s tools on or off. Off abandons its opens.
    pub fn switch(&mut self, uid: u64, on: bool) -> Vec<Effect> {
        let changed = match on {
            true => self.on.insert(uid),
            false => self.on.remove(&uid),
        };
        let mut fx = Vec::new();
        if changed {
            fx.push(Effect::ToolsChanged(uid));
            if !on && !self.only_has(uid, "open_worker") {
                fx.extend(self.abandon_of(uid, false));
            }
            if !on && !self.only_has(uid, "send_prompt") {
                fx.extend(self.turns_of_lead_ended(uid, "the lead's tools were switched off"));
            }
        }
        fx
    }

    /// Give session `uid` what its task was given: the tools it may use while
    /// nobody switches it on, and the labels its issues get. A task given
    /// nothing changes nothing.
    pub fn grant(&mut self, uid: u64, grant: &Grant) -> Vec<Effect> {
        let mut fx = Vec::new();
        // An agent may have listed its tools before the session held its
        // token (a warm adapter's): told, it asks again.
        if !grant.tools.is_empty()
            && self.only.insert(uid, grant.tools.clone()).as_ref() != Some(&grant.tools)
        {
            fx.push(Effect::ToolsChanged(uid));
        }
        if !grant.labels.is_empty() {
            self.labels.insert(uid, grant.labels.clone());
        }
        fx
    }

    /// The labels an issue session `uid`'s agent writes gets.
    pub fn labels(&self, uid: u64) -> Vec<String> {
        self.labels.get(&uid).cloned().unwrap_or_default()
    }

    /// Session `uid` closed: its switch and what its tools opened go with it,
    /// its opens are abandoned, and an open whose session it was fails. A
    /// lead whose conversation is kept releases its workers rather than
    /// ending them (`released`).
    pub fn forget(&mut self, uid: u64) -> Vec<Effect> {
        let releasing = self.would_release(uid);
        if releasing {
            self.release_workers(uid);
        }
        let mut fx = self.abandon_of(uid, true);
        fx.extend(self.turn_forgotten(uid));
        fx.extend(self.wait_over(uid));
        self.queued_forgotten(uid);
        fx.extend(self.turns_of_lead_ended(uid, "the lead was closed"));
        if let Some(key) = self.key_of(uid) {
            fx.extend(self.fail(&key, "the session was closed before it was ready".into()));
        }
        self.on.remove(&uid);
        self.opened.remove(&uid);
        self.labels.remove(&uid);
        self.only.remove(&uid);
        self.reserved.release_worker(uid);
        self.requests.forget_lead(uid);
        self.conversations.remove(&uid);
        if let Some(relation) = self.workers.remove(&uid) {
            self.close_record(relation.handle, relation.lead, None);
            fx.extend(self.keep_after_worker_ended(relation.lead));
        }
        if releasing {
            // Its workers keep their relation, and their handles, for its
            // conversation to take back; it writes them as they stand.
            // Its opens still coming back are parked, not failed, so nothing
            // on the way wrote for it: this is its one write.
            self.handles.retain(|_, worker| *worker != uid);
            fx.extend(self.keep(uid));
            fx.push(Effect::Changed);
            return fx;
        }
        // Its own handle goes, and its workers' with their relations: a lead
        // with no conversation kept has nothing to take them back from, so
        // none of them comes back with it.
        let mut gone = vec![uid];
        let mut ended = Vec::new();
        self.workers.retain(|&worker, relation| {
            let mine = relation.lead == uid;
            if mine {
                gone.push(worker);
                ended.push(relation.handle.clone());
            }
            !mine
        });
        self.handles.retain(|_, worker| !gone.contains(worker));
        for handle in ended {
            self.close_record(handle, uid, Some("its lead was closed".to_string()));
        }
        // What it keeps is written once, whole, last: one written on the
        // way, by an open failing, still lists workers this lets go.
        fx.retain(|effect| match effect {
            Effect::Keep { lead, .. } => *lead != uid,
            Effect::ToolsChanged(_)
            | Effect::Start { .. }
            | Effect::Watch(_)
            | Effect::Unwatch(_)
            | Effect::Pick { .. }
            | Effect::Begin { .. }
            | Effect::Arm { .. }
            | Effect::Drop { .. }
            | Effect::Answer { .. }
            | Effect::Changed
            | Effect::Send { .. }
            | Effect::TurnAnswer { .. }
            | Effect::Note { .. }
            | Effect::RemoveCut { .. }
            | Effect::Cancel { .. }
            | Effect::WaitAnswer { .. } => true,
        });
        if self.keeps(uid) {
            fx.extend(self.keep_last(uid));
        }
        // Kept until that last write, which goes where its conversation was.
        self.kept_in.remove(&uid);
        self.written.remove(&uid);
        fx
    }

    fn only_has(&self, uid: u64, tool: &str) -> bool {
        self.only
            .get(&uid)
            .is_some_and(|tools| tools.iter().any(|t| t == tool))
    }

    /// Whether `lead` may still open a worker, `here` saying it is still a
    /// session of some window.
    fn lead_allowed(&self, lead: u64, here: bool) -> bool {
        here && (self.on.contains(&lead) || self.only_has(lead, "open_worker"))
    }

    // The cap.

    /// Whether `lead`'s tools may open one more session, `open` being the
    /// sessions they opened that are still open, with their projects. Keeps
    /// only those.
    pub fn admit(&mut self, lead: u64, open: &[(u64, PathBuf)]) -> Result<(), String> {
        self.admit_but(lead, open, None)
    }

    /// [`Self::admit`], its workers still coming back counted too, but for
    /// the open `except`, which is the one asking.
    fn admit_but(
        &mut self,
        lead: u64,
        open: &[(u64, PathBuf)],
        except: Option<&Key>,
    ) -> Result<(), String> {
        let coming: Vec<String> = self
            .pending
            .iter()
            .filter(|(key, _)| key.0 == lead && Some(*key) != except)
            .filter_map(|(_, pending)| pending.open.back.as_ref())
            .map(|back| format!("a worker coming back on {}", back.folder.display()))
            .collect();
        if open.len() + coming.len() >= OPENED_CAP {
            let said: Vec<String> = open
                .iter()
                .map(|(uid, at)| format!("session {uid} on {}", at.display()))
                .chain(coming)
                .collect();
            return Err(format!(
                "this session's tools already have {OPENED_CAP} sessions open: {}; \
                 one has to close first",
                said.join(", ")
            ));
        }
        self.opened
            .insert(lead, open.iter().map(|(uid, _)| *uid).collect());
        Ok(())
    }

    /// `lead`'s tools opened session `uid`.
    pub fn opened_one(&mut self, lead: u64, uid: u64) {
        self.opened.entry(lead).or_default().push(uid);
    }

    /// The sessions `lead`'s tools opened.
    pub fn opened_by(&self, lead: u64) -> Vec<u64> {
        self.opened.get(&lead).cloned().unwrap_or_default()
    }

    /// What the world reports back.
    pub fn handle(&mut self, input: Input<'_>) -> Vec<Effect> {
        match input {
            Input::Resolved {
                key,
                resolved,
                world,
            } => self.resolved(&key, resolved, &world),
            Input::Started { key, started } => self.started(&key, started),
            Input::Placed { key, project } => {
                if let Some(pending) = self.pending.get_mut(&key) {
                    pending.project = Some(project);
                }
                Vec::new()
            }
            Input::Woke {
                uid,
                chat,
                lead_here,
            } => self.woke(uid, chat, lead_here),
            Input::Begun { uid, facts } => self.begun(uid, facts),
            Input::Elapsed { token } => self.elapsed(token),
            Input::WindowClosed { uids } => {
                self.released_window_closed(&uids);
                for uid in uids {
                    self.kept_in.remove(&uid);
                    self.written.remove(&uid);
                }
                Vec::new()
            }
            Input::TurnSent {
                uid,
                turn,
                text,
                went,
            } => self.turn_sent(uid, turn, &text, went),
            Input::LeadStopped { lead } => self.lead_stopped(lead),
            Input::Conversation {
                uid,
                session_id,
                prompts_sent,
                turn_over,
                busy,
                waiting,
                lost,
                asking,
                tail,
                dir,
            } => self.conversation(
                uid,
                session_id,
                prompts_sent,
                Said {
                    turn_over,
                    busy,
                    waiting,
                    lost,
                    asking,
                    tail,
                },
                dir,
            ),
        }
    }
}

/// What a session's report says of its turn and its link.
#[derive(Debug, Clone)]
pub(crate) struct Said {
    pub(crate) turn_over: bool,
    pub(crate) busy: bool,
    pub(crate) waiting: bool,
    pub(crate) lost: bool,
    pub(crate) asking: Option<String>,
    pub(crate) tail: Option<String>,
}

/// This run of the app, as handles of earlier builds named it: a handle in
/// that shape is told apart by its length, and refused. Never written
/// anywhere.
pub(crate) fn this_run() -> String {
    static RUN: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(|| super::new_token()[..8].to_string());
    RUN.clone()
}

mod opening;
mod queued;
mod relations;
mod released;
mod turning;
mod waiting;

#[cfg(test)]
mod tests;
