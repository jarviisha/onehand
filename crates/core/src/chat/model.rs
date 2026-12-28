//! The chat model and its event reducer — the whole conversation, with no
//! widget state in it.
//!
//! [`Chat`] holds the transcript, the agent-advertised sources (files, slash
//! commands, modes, config options) and the live request channel; [`Chat::apply`]
//! folds an [`AcpEvent`](crate::acp::AcpEvent) into it. Everything a *front end* needs on top of this
//! — a composer buffer, scroll offsets, find state, parsed-markdown or texture
//! caches — belongs to that front end, not here.

use crate::acp::{AcpRequest, ConfigOption, Mode, ReqTx, SlashCommand};
use crate::Now;
use std::collections::HashMap;
use std::path::PathBuf;

mod apply;
mod background;
mod cycle;
mod fork;
mod items;
mod meta;
mod permissions;
mod persist;
mod prompts;
mod subagent;
mod switch;
mod turn;
pub use apply::{ApplyOutcome, Away, UserAsk};
pub use background::{BackgroundItem, Level, Meter};
pub use cycle::{CycleParts, CycleState, CycleSummary, LastTest, Woke};
pub use fork::{fork_seed, ForkPoint, ForkSeed};
pub(crate) use items::line_change_counts;
pub use items::{
    AskItem, AskPlace, AskRow, ChatItem, CutShort, LastSaid, Md, MdId, NoticeLevel, PermItem,
    PlanItem, Reply, SwitchKind, SwitchNote, Thought, ToolItem, TranscriptItemId, TurnAnswer,
    TurnEnding, UserMsg, MAX_TERM_BYTES,
};
pub(crate) use meta::summarize_title;
pub use meta::{
    KeptSettings, Selector, SelectorChoice, MODE_SELECTOR, PERMISSIONS_SELECTOR, PLAN_SELECTOR,
};
pub use permissions::Permissions;
pub use prompts::PromptPlace;
pub use subagent::{Standing, SubagentItem, SubagentState};
pub use turn::{draft_blocker, CardAbout, QueuedPrompt, SubmitBlock, TurnActivity};

/// Where a conversation's adapter is in its life.
///
/// [`Chat::tx`] cannot answer this. It is `None` both *before* the handshake
/// finishes and *after* the adapter dies, and those are opposite things to say
/// to the user: one means wait, the other means this needs you. A front end
/// that inferred "failed" from a missing channel would light up every session
/// for the second or two it takes to connect.
///
/// This lives on the conversation, not on the workspace tree's `Session`: the
/// reducer is the only thing that ever sees `Connected` / `Disconnected`, so
/// it is the only thing that can keep the answer true. (An earlier
/// `Session::runtime` tried to hold it one level up and was never written
/// once.)
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// Spawned; the handshake has not landed yet.
    #[default]
    Connecting,
    /// Live.
    Connected,
    /// The adapter went away. A restart brings it back.
    Lost,
}

/// Where a resumed conversation is between adopting its archive and finding out
/// what the agent actually replayed.
///
/// It carries the archive rather than a yes/no because of what the middle state
/// costs. A `session/load` replays the conversation as ordinary content events,
/// so the first of them has to drop the adopted copy or the transcript shows
/// everything twice — but at that moment the replay has *started*, not
/// finished, and there is no event anywhere in the protocol that says it has.
/// An adapter that dies or stalls halfway therefore leaves a transcript holding
/// two messages of fifty, and every save writes what the transcript holds. The
/// two-message version was written over the fifty-message file, which is a
/// conversation destroyed by reopening it.
///
/// So the adopted copy is kept until something settles the question, and until
/// then it — not the live transcript — is what gets archived.
#[derive(Default)]
enum Replay {
    /// Not resuming, or the question is answered: `history ⧺ items` is the
    /// record.
    #[default]
    Settled,
    /// An archive was adopted and nothing has been replayed into it yet.
    Armed,
    /// Replayed content has started arriving. The vec is what `history` held —
    /// the last transcript known to be whole. What is in `items` is a
    /// re-delivery of it that may stop at any point, so it is not yet the
    /// record.
    Partial(Vec<ChatItem>),
}

/// Per-session chat state (keyed by session uid in `App`).
#[derive(Default)]
pub struct Chat {
    /// The owning session's uid. Scopes this chat's widget ids (the composer
    /// input, the completion list): widget operations run against *every*
    /// window's interface, so a process-global id would focus/scroll another
    /// window's composer too.
    pub uid: u64,
    pub items: Vec<ChatItem>,
    /// Read-only transcript loaded on resume; dropped once a real replay
    /// delivers agent content.
    pub history: Vec<ChatItem>,
    /// The ACP id of the agent serving the conversation now.
    pub session_id: Option<String>,
    /// The conversation's folder key: the first agent's id, which a switch
    /// to another agent's session does not move. Set from the first
    /// `SessionId`, or from the conversation it was adopted from.
    pub(crate) conv_id: Option<String>,
    /// The last switch of its agent, committed.
    pub(crate) switched: Option<SwitchNote>,
    /// Whether the agent serving it still has to be handed what came before
    /// its own session.
    pub(crate) handoff_owed: bool,
    /// Whether the agent serving this conversation forks sessions, as its
    /// last handshake said.
    pub(crate) forkable: bool,
    /// Started as a fork that has not opened yet.
    forking: bool,
    /// Why this conversation's fork never opened.
    fork_failed: Option<String>,
    /// The session's root + agent name, for the persisted metadata.
    pub root: PathBuf,
    pub agent: String,
    /// What to say when the agent answers that it is not logged in: the
    /// entry's own words, carrying the command that logs it in, when it has
    /// any.
    pub login_hint: Option<String>,
    /// The agent just answered that it is not logged in, so the failure that
    /// follows is said as how to log in rather than in the protocol's words:
    /// with the agent's own advice, when it gave some.
    login_pending: Option<Option<String>>,
    /// User-chosen conversation title. `None` keeps automatic title generation
    /// from the first prompt; persisted independently so Reset can restore it.
    pub custom_title: Option<String>,
    /// The title shown when nobody named the conversation, ahead of the one
    /// taken from the first prompt: a worker's folder, whose prompt is its
    /// lead's instructions and says nothing of which worker it is. Never
    /// saved, so Reset comes back to it while it lasts.
    pub stand_in_title: Option<String>,
    /// Last activity (epoch secs): bumped on every applied agent event and on
    /// each submitted prompt, seeded from the archive's `updated` on resume.
    /// Drives the rail session row's relative-time label. Runtime-only.
    pub(crate) last_activity: Option<u64>,
    /// The unix second a host replay last said its events happened at
    /// (`AcpEvent::At`), which the stamps `apply` writes read in place of the
    /// clock; only the next `At` moves it. A local agent never says one.
    clock: Option<u64>,
    /// Where this conversation is between adopting an archive and knowing what
    /// the agent's replay actually delivered. See [`Replay`].
    replay: Replay,
    /// Whether the trailing `User` item is still an *open* chunk target: user
    /// chunks of one replayed message merge into it, but any other content
    /// event seals it so the next user chunk starts its own bubble (two
    /// prompts replayed back-to-back around agent/tool content must not
    /// concatenate into one).
    user_chunk_open: bool,
    /// The live request channel once `Connected`; `None` while not running.
    ///
    /// Held to know the link is up, and handed to the front end that sends:
    /// the model itself sends nothing.
    pub(crate) tx: Option<ReqTx>,
    /// The time last told, by whatever drives the session. Untold, the wall
    /// clock reads as the epoch and nothing is timed.
    told: Option<Now>,
    /// What is to go to the agent, in order, taken by the session's drive
    /// and sent by its front end. Only queued while the link is up, as a
    /// request into no channel reaches nobody.
    pub(super) outbox: Vec<AcpRequest>,
    /// Whether the adapter is coming up, live, or gone. See [`Link`].
    pub link: Link,
    /// A turn is in flight (Send becomes Stop).
    pub busy: bool,
    /// A prompt written mid-turn, sent the moment the turn ends.
    ///
    /// Here rather than in a front end because *when* it goes is decided here:
    /// the reducer is the only thing that sees a turn end, and a queue flushed
    /// from anywhere else is a queue that flushes late, twice, or never.
    pub queued: Option<QueuedPrompt>,
    /// How many prompts this app has sent the agent.
    ///
    /// Not the user rows in the transcript: an adapter can deliver user chunks
    /// of its own mid-turn, and each lands there as a user row, so counting the
    /// rows counts things nobody here typed. This moves only when a prompt
    /// actually goes out, which is what anything asking "has somebody else
    /// prompted this session" needs.
    pub prompts_sent: usize,
    /// The turn running when the link was lost, cut off with it: how it
    /// ended nobody knows. Cleared by the next prompt.
    cut_off: bool,
    /// The turn was cancelled — a Stop, here or from the remote bridge —
    /// rather than finished by the agent: asked for during it, or said by
    /// its stop reason. Holds until the next prompt goes out.
    pub cancelled: bool,
    pub(crate) resumed: bool,
    /// Whether the conversation was sent its first prompt, and what is known
    /// of when: what its checkout is compared from.
    began: crate::git::start::Began,
    /// Its first prompt just went, and where its checkout stands is still to
    /// be asked for.
    begins: bool,

    // ── composer sources ──
    /// Agent-advertised slash commands for `/` completion.
    pub commands: Vec<SlashCommand>,
    /// Session modes offered by the agent (composer selector).
    pub modes: Vec<Mode>,
    /// The currently selected mode id.
    pub current_mode: Option<String>,
    /// Agent config options (model/effort/agent) — composer selectors.
    pub config_options: Vec<ConfigOption>,
    /// What the agent last confirmed for each pick, by group (the mode
    /// selector or a config option's id): what a refused pick goes back to.
    confirmed: HashMap<String, String>,
    /// How many picks sent to the agent are still unanswered, by group: a
    /// refusal while a newer pick waits is superseded by it, so only the
    /// newest pick's refusal puts back what is shown.
    picks_out: HashMap<String, u32>,
    /// The level a board's lowered ceiling brought it down to, while the
    /// mode sent for it waits for the agent's answer.
    lowering: Option<Permissions>,
    /// The config picks a *resumed* conversation was last using, armed from
    /// the archive on load and replayed once the adapter reconnects
    /// (`reapply_prefs`). The adapter rebuilds effort/agent from static
    /// settings on `session/load`, so without this a reopened session loses
    /// them. The mode is the level's, not replayed.
    pub(crate) pending_config: Vec<(String, String)>,
    /// What a person picked for a fresh session before it connected, by
    /// group (`mode` for the mode): set once it does.
    start_picks: Vec<(String, String)>,
    /// What this session answers of its cards by itself, and the agent's own
    /// mode it puts the agent in.
    permissions: permissions::Permissions,
    /// Whether the agent plans before it changes anything.
    plan: bool,
    /// The agent's own modes the levels map to; none for an agent no preset
    /// describes, which is left in its own mode.
    native: Option<&'static crate::config::Native>,
    /// A host answers this session's cards, not onehand.
    host_answers: bool,
    /// The highest level this session may run at: a board's policy, for a
    /// session a board's task works in. None for no ceiling.
    cap: Option<permissions::Permissions>,
    /// The agent's questions always wait for a person, at every level: a
    /// board's session never decides for the person.
    questions_wait: bool,
    /// The mode last sent for the level, until the agent answers it.
    native_sent: Option<String>,
    /// Modes the agent refused for a level: not asked for again.
    refused_modes: Vec<String>,
    /// The conversation this one continued, by its title.
    continued: Option<String>,
    /// Files staged with 📎 to send with the next prompt.
    /// Live terminals (ACP terminal extension), keyed by terminalId.
    pub terminals: HashMap<String, TermView>,

    // ── what runs beside the turns ──
    /// The agent's live background work, oldest first, by its own reports.
    background: Vec<background::BackgroundItem>,
    /// Background items a person asked to stop, until they end.
    stop_asked: Vec<String>,
    /// The latest context report: tokens used, and the window's size.
    context: Option<(u64, u64)>,
    /// The latest rate-limit report of each kind, in the order first seen.
    limits: Vec<crate::acp::RateLimit>,
    /// The adapter has said which cycle a report closes, so it says when its
    /// own work between turns settles and no quiet spell has to guess.
    cycles_marked: bool,
    /// What the agent is doing by itself between turns, as far as its reports
    /// let onehand tell.
    own_cycle: background::OwnCycle,
    /// The agent's own cycle is marked in the transcript and not yet known to
    /// be over: what it writes next belongs to it. Outlives `own_cycle`, which
    /// a silence ends on a guess.
    woken: bool,
    /// When the agent last wrote anything, as its events say the time.
    wrote_at: u64,
    /// What onehand is doing to the checkout the agent works in, while it is:
    /// no prompt goes meanwhile.
    pub(crate) changing: Option<String>,
    /// How many times the transcript has changed, counting from zero.
    ///
    /// A front end derives expensive things from a transcript -- a run layout,
    /// a search -- and needs to know when to derive them again. Lengths alone
    /// cannot answer that: a streaming answer, a tool changing status and a
    /// terminal printing a line all rewrite an item that is already there.
    ///
    /// A counter rather than a description of what changed. It can only ever
    /// be read as "something did", so the worst a missed distinction costs is
    /// work the caller would have done anyway -- where a wrong *description*
    /// would leave the wrong thing on screen.
    revision: u64,
    /// The line saying the session waits on its host's busy sessions: where
    /// it was put and what it says, so it alone is taken back.
    host_wait_line: Option<(usize, String)>,
    /// Moved each time the transcript is numbered afresh, so whatever is keyed
    /// by an item's position knows its keys now name other items.
    numbering: u64,

    // ── what is on disk ──
    /// Where this conversation is kept. `None` never persists — which is what
    /// makes a chat built in a test provably inert, and what lets the store's
    /// own tests point one at a directory of their own.
    pub(crate) store: Option<PathBuf>,
    /// The project the conversation's folder is of, when one is known as the
    /// chat is made: written into its metadata, which lists it by project.
    pub(crate) project: Option<crate::project::ProjectId>,
    /// How many transcript positions (history then items) are already written.
    ///
    /// Positions rather than lines: the two differ only by the cards that are a
    /// question rather than a record, which are never written and never move.
    /// Advanced when a save is *built*, not when it lands, so a second save
    /// before the first has finished has nothing left to add rather than a
    /// duplicate of it.
    persisted: usize,
    /// The next save replaces the transcript file instead of adding to it.
    ///
    /// Set in exactly one place, and see it for why: a replay that arrives
    /// chunked differently from the file cannot be spliced onto it.
    rewrite: bool,
    /// Whether what was read back stopped at the read bound.
    ///
    /// A conversation long enough to hit it comes back as its tail, and a tail
    /// must never be written back over the file it is a tail of. Written this
    /// way round so a chat that was never read from disk — which is every chat
    /// in every test — is not one by default.
    bounded: bool,
    /// What of the conversation is still on disk alone, before `history`.
    unread: Option<Unread>,
    /// How the reading of it goes.
    earlier: Earlier,
}

/// The part of a conversation that was not read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unread {
    /// The folder the conversation is kept in.
    pub dir: PathBuf,
    /// How many of its first items were not read.
    pub items: usize,
    /// Its first prompt, capped, which is among them: what names it.
    pub preview: String,
}

/// Earlier messages still on disk, and how reading the next of them goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Earlier {
    #[default]
    Kept,
    Reading,
}

/// Live state of one referenced terminal (the card renders this).
#[derive(Default)]
pub struct TermView {
    pub output: String,
    pub exited: bool,
    pub exit_code: Option<i32>,
}

impl Chat {
    /// A chat bound to a session's uid + root + agent (uid scopes widget ids;
    /// root/agent feed the persisted metadata), kept in `store`.
    ///
    /// The store is a parameter rather than something reached for inside,
    /// because a chat that persists and a chat that does not are the same type
    /// and the difference has to be made where one is built.
    pub fn new(
        uid: u64,
        root: PathBuf,
        agent: String,
        store: Option<PathBuf>,
        project: Option<crate::project::ProjectId>,
    ) -> Self {
        let mut chat = Self::default();
        chat.uid = uid;
        chat.root = root;
        chat.agent = agent;
        chat.store = store;
        chat.project = project;
        chat
    }

    /// When the event being applied happened: the host's word for it, or the
    /// time last told.
    fn event_time(&self) -> u64 {
        self.clock.unwrap_or_else(|| self.wall())
    }

    /// Tell the model what time it is, ahead of what it is told next.
    pub(crate) fn tell_time(&mut self, now: Now) {
        self.told = Some(now);
    }

    /// The wall clock as last told, in seconds since the epoch.
    fn wall(&self) -> u64 {
        self.told.map_or(0, |now| now.secs)
    }

    /// The transcript's current revision. See the field.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// How many items stand before the first one loaded: its position.
    pub fn first(&self) -> usize {
        self.unread.as_ref().map_or(0, |unread| unread.items)
    }

    /// Where the item at `target` is in the list that holds it; past its end
    /// for one that is not loaded.
    fn index_of(&self, target: TranscriptItemId) -> usize {
        match target {
            TranscriptItemId::History(at) => at.checked_sub(self.first()).unwrap_or(usize::MAX),
            TranscriptItemId::Live(_) | TranscriptItemId::InCard { .. } => target.index(),
        }
    }

    /// Every item loaded, each by what it is known by, oldest first.
    pub fn addressed(&self) -> impl Iterator<Item = (TranscriptItemId, &ChatItem)> {
        let history = self.history.iter().zip(self.first()..);
        let live = self.items.iter().enumerate();
        history
            .map(|(item, at)| (TranscriptItemId::History(at), item))
            .chain(live.map(|(at, item)| (TranscriptItemId::Live(at), item)))
    }

    /// How many times the transcript has been numbered afresh.
    pub fn numbering(&self) -> u64 {
        self.numbering
    }

    /// Record that the transcript changed.
    ///
    /// Called from the few places that mutate what is rendered: [`Self::apply`]
    /// for every event that is not pure session metadata, [`Self::push_user`]
    /// for a locally-staged prompt, [`Self::load_history`] for an adopted
    /// archive, and the two that settle a blocking card. What is open or
    /// closed is the front end's, and moves nothing here.
    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Say that the session waits on its host's busy sessions, in a line of
    /// onehand's own that [`Self::unsay_host_wait`] takes back.
    /// Queue `request` for the agent, if the link is up.
    pub(crate) fn request(&mut self, request: AcpRequest) {
        if self.tx.is_some() {
            self.outbox.push(request);
        }
    }

    /// What was queued for the agent since last asked, in order.
    pub(crate) fn take_requests(&mut self) -> Vec<AcpRequest> {
        std::mem::take(&mut self.outbox)
    }

    /// The channel to the agent, for the front end that sends what the
    /// session's drive queued: `None` while the link is down.
    pub fn agent_channel(&self) -> Option<&ReqTx> {
        self.tx.as_ref()
    }

    pub(crate) fn say_host_wait(&mut self, text: String) {
        self.host_wait_line = Some((self.items.len(), text.clone()));
        self.items.push(ChatItem::notice(text));
        self.touch();
    }

    /// Take back the line [`Self::say_host_wait`] put, if it is still where
    /// it was put, saying what it said; nothing else is touched.
    pub(crate) fn unsay_host_wait(&mut self) {
        let Some((at, said)) = self.host_wait_line.take() else {
            return;
        };
        let here = matches!(
            self.items.get(at),
            Some(ChatItem::Notice { text, level: NoticeLevel::Info, .. }) if *text == said
        );
        if here {
            // Whatever came after the line moves up one, so a front end's
            // choices kept by position would land on other items.
            if at + 1 < self.items.len() {
                self.numbering = self.numbering.wrapping_add(1);
            }
            self.items.remove(at);
            self.touch();
        }
    }
}

#[cfg(test)]
mod tests;
