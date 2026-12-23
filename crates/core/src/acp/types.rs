//! ACP data model only — no transport.
//! `AcpRequest` flows UI→worker; `AcpEvent` flows worker→UI. Every type is
//! serialisable, so a host can carry them as JSON.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use tokio::sync::mpsc;

/// The channel the UI uses to push requests into a live ACP worker. Unbounded so
/// `send` is synchronous and callable from the (non-async) `update`.
pub type ReqTx = mpsc::UnboundedSender<AcpRequest>;
pub type ReqRx = mpsc::UnboundedReceiver<AcpRequest>;

/// A staged prompt attachment (a file the user added with 📎).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub path: PathBuf,
}

/// A request from the UI into the ACP worker for one session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AcpRequest {
    /// Send a user prompt, starting a turn.
    Prompt {
        text: String,
        attachments: Vec<Attachment>,
    },
    /// Cancel the in-flight turn.
    Cancel,
    /// Answer a parked permission request. `option_id == None` cancels it.
    PermissionResponse {
        rpc_id: Value,
        option_id: Option<String>,
    },
    /// Answer a parked `elicitation/create` (the agent's multiple-choice question).
    ElicitationResponse {
        rpc_id: Value,
        outcome: ElicitOutcome,
    },
    /// Switch the session mode (a composer selector choice).
    SetMode(String),
    /// Set a config option (e.g. model) via `session/set_config_option`.
    SetConfigOption { config_id: String, value: String },
    /// Stop one background item, leaving the turn alone.
    StopBackground { id: String },
}

/// A slash command advertised by the agent (`available_commands_update`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
}

/// A session mode the agent offers (the composer mode selector).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode {
    pub id: String,
    pub name: String,
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

/// A config option group the agent offers (model / effort / agent persona),
/// from `configOptions` in `session/new` and `config_option_update`. The session
/// *mode* is handled separately via the standard `modes` field, so the `"mode"`
/// group is dropped at parse time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigOption {
    /// The option's stable id (e.g. `"model"`, `"effort"`).
    pub id: String,
    /// Human label (e.g. `"Model"`).
    pub name: String,
    /// What the agent says this group is (`"model"`, `"thought_level"`…),
    /// when it says.
    pub category: Option<String>,
    /// The currently selected value (matches a `ConfigChoice::value`).
    pub current: Option<String>,
    pub choices: Vec<ConfigChoice>,
}

/// One selectable value within a [`ConfigOption`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ConfigChoice {
    pub value: String,
    pub name: String,
    /// The agent's own sentence about what this choice is for.
    ///
    /// Optional because the protocol does not promise it and older adapters do
    /// not send it. Where it is there it is the only thing that tells two model
    /// names apart for somebody who has not read the vendor's release notes,
    /// which is what a list of five of them is otherwise asking of a reader.
    pub description: Option<String>,
}

impl std::fmt::Display for ConfigChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

// ── Usage and background work ───────────────────────────────────────────────

/// How full the agent's context is, with the account's rate limit when the
/// adapter reports one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub used: u64,
    pub size: u64,
    pub limit: Option<RateLimit>,
    /// The report closes a cycle the agent ran by itself (a background task
    /// finishing), not one a person's prompt started.
    pub cycle_end: bool,
    /// The report says which cycle it closes at all, a person's or the
    /// agent's own: an adapter that does says when its own work settles.
    pub marks_cycles: bool,
}

/// The account's rate limit as the adapter last reported it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RateLimit {
    pub status: LimitStatus,
    /// Fraction used; the adapter may omit it, and it can pass 1.
    pub utilization: Option<f32>,
    /// Unix seconds when the window resets.
    pub resets_at: Option<u64>,
    /// The window's name, such as `five_hour`.
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LimitStatus {
    Allowed,
    Warning,
    Rejected,
}

/// A change in the agent's background work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackgroundReport {
    Spawned {
        id: String,
        name: String,
        kind: String,
    },
    Ended {
        id: String,
        end: BackgroundEnd,
    },
}

/// How a piece of background work ended, by the adapter's own word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackgroundEnd {
    Completed,
    Failed,
    Stopped,
}

// ── Plan (ACP `plan` update — Claude Code's TodoWrite) ──────────────────────

/// One entry of the agent's plan/checklist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanEntry {
    pub content: String,
    pub status: PlanStatus,
}

/// Lifecycle of a plan entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanStatus {
    Pending,
    InProgress,
    Completed,
}

impl PlanStatus {
    pub fn parse(s: &str) -> Self {
        match s {
            "in_progress" => PlanStatus::InProgress,
            "completed" => PlanStatus::Completed,
            _ => PlanStatus::Pending,
        }
    }
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            PlanStatus::Pending => "pending",
            PlanStatus::InProgress => "in_progress",
            PlanStatus::Completed => "completed",
        }
    }
}

// ── Tool calls ──────────────────────────────────

/// The category of a tool call — drives the badge icon + role color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Fetch,
    Execute,
    Think,
    Other,
}

impl ToolKind {
    pub fn parse(s: &str) -> Self {
        match s {
            "read" => ToolKind::Read,
            "edit" => ToolKind::Edit,
            "delete" => ToolKind::Delete,
            "move" => ToolKind::Move,
            "search" => ToolKind::Search,
            "fetch" => ToolKind::Fetch,
            "execute" => ToolKind::Execute,
            "think" => ToolKind::Think,
            _ => ToolKind::Other,
        }
    }
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            ToolKind::Read => "read",
            ToolKind::Edit => "edit",
            ToolKind::Delete => "delete",
            ToolKind::Move => "move",
            ToolKind::Search => "search",
            ToolKind::Fetch => "fetch",
            ToolKind::Execute => "execute",
            ToolKind::Think => "think",
            ToolKind::Other => "other",
        }
    }
}

/// Lifecycle of a tool call (maps to the status lozenge).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
    /// Ended under a cancel before it reported an end of its own.
    ///
    /// **Never sent by an agent.** The protocol leaves a step a turn was
    /// cancelled under to the client to name; this is that name, and it is
    /// saved, so a conversation read back still says a person stopped it
    /// rather than that it failed.
    Stopped,
}

impl ToolStatus {
    /// Whether a step in this status is still going.
    ///
    /// **Pending counts.** An adapter may hold a step at pending from the
    /// moment it starts it until it ends, so nothing separates one that waits
    /// its turn from one in hand, and reading pending as idle would call most
    /// running steps idle.
    pub fn is_running(self) -> bool {
        matches!(self, ToolStatus::Pending | ToolStatus::InProgress)
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "in_progress" => ToolStatus::InProgress,
            "completed" => ToolStatus::Completed,
            "failed" => ToolStatus::Failed,
            "stopped" => ToolStatus::Stopped,
            _ => ToolStatus::Pending,
        }
    }
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            ToolStatus::Pending => "pending",
            ToolStatus::InProgress => "in_progress",
            ToolStatus::Completed => "completed",
            ToolStatus::Failed => "failed",
            ToolStatus::Stopped => "stopped",
        }
    }
}

/// A piece of a tool call's content (rendered inside its card).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolContent {
    /// Generic text output (a command's stdout, a result blob).
    Text(String),
    /// A file edit, shown as a diff.
    Diff {
        path: String,
        old: Option<String>,
        new: String,
    },
    /// A reference to a live terminal (the ACP terminal extension); the card
    /// renders the streamed output for this `terminalId`.
    Terminal(String),
    /// An inline image result (decoded bytes). `Arc`d so
    /// clones of the (potentially large) payload are cheap and so the render
    /// layer can key its texture cache by pointer identity.
    Image(#[serde(with = "base64_bytes")] std::sync::Arc<Vec<u8>>),
}

/// Image bytes travel as a base64 string, not a JSON array of numbers.
mod base64_bytes {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;

    pub(super) fn serialize<S: Serializer>(b: &Arc<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&crate::acp::base64_encode(b))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Vec<u8>>, D::Error> {
        let text = String::deserialize(d)?;
        crate::acp::base64_decode(&text)
            .map(Arc::new)
            .ok_or_else(|| serde::de::Error::custom("invalid base64"))
    }
}

/// A tool call surfaced by the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    /// The exact ACP title. For Claude Code Bash calls this remains the raw
    /// command so clients can show it in the expanded detail surface.
    pub title: String,
    /// Optional agent-authored, human-readable summary. Claude Code exposes
    /// Bash's input `description` as `_meta.claudeCode.title`.
    pub description: Option<String>,
    pub kind: ToolKind,
    pub status: ToolStatus,
    pub content: Vec<ToolContent>,
}

/// An in-place update to an existing [`ToolCall`] (only set fields change).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallUpdate {
    pub id: String,
    pub status: Option<ToolStatus>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub content: Option<Vec<ToolContent>>,
}

/// Which message of the agent's a chunk belongs to, as the agent names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    #[serde(rename = "message")]
    pub id: String,
    /// What the agent says the message is, where it says.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known_phase"
    )]
    pub phase: Option<Phase>,
}

/// A word another build knows and this one does not says nothing; refusing it
/// would lose the message's id with it.
fn known_phase<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Phase>, D::Error> {
    let word = Option::<String>::deserialize(from)?;
    Ok(word.as_deref().and_then(Phase::parse))
}

impl From<&str> for Message {
    /// A message its agent says nothing more of.
    fn from(id: &str) -> Self {
        Self {
            id: id.to_string(),
            phase: None,
        }
    }
}

/// What an agent says one of its messages is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Said on the way.
    Commentary,
    /// The answer.
    FinalAnswer,
}

impl Phase {
    /// As agents write it; a word this build does not know says nothing.
    pub(crate) fn parse(word: &str) -> Option<Self> {
        match word {
            "commentary" => Some(Self::Commentary),
            "final_answer" => Some(Self::FinalAnswer),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Commentary => "commentary",
            Self::FinalAnswer => "final_answer",
        }
    }
}

impl ToolCallUpdate {
    /// Whether it says enough to draw a step nothing announced: a title or
    /// some content.
    pub(crate) fn draws(&self) -> bool {
        self.title.as_deref().is_some_and(|t| !t.is_empty())
            || self.content.as_ref().is_some_and(|c| !c.is_empty())
    }
}

// ── Permission (permission buttons) ─────────────────────────────

/// One choice the agent offers for a permission request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionOption {
    pub id: String,
    pub name: String,
    /// `allow_once` / `allow_always` / `reject_once` / `reject_always`.
    pub kind: String,
}

/// What an option would actually do, reduced from the protocol's four `kind`
/// strings to the three answers a card has to tell apart.
///
/// Here rather than at the button that draws it: which of these is *the* safe
/// yes is a fact about the protocol, not a styling opinion, and a renderer
/// deciding it from the raw string is a renderer that reads `allow_always` as
/// "allow" and offers the widest grant on the card as its most obvious button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionWeight {
    /// Grant, for this call only.
    AllowOnce,
    /// Grant, and stop asking — the same word with a far longer reach.
    AllowAlways,
    /// Any refusal, **and anything this build does not recognise**: an option
    /// whose meaning is unknown is one that must not be dressed as the answer
    /// to give without reading.
    Deny,
}

impl PermissionOption {
    pub fn weight(&self) -> PermissionWeight {
        match self.kind.as_str() {
            "allow_once" => PermissionWeight::AllowOnce,
            "allow_always" => PermissionWeight::AllowAlways,
            _ => PermissionWeight::Deny,
        }
    }
}

impl PermissionRequest {
    /// What `option`'s button says: the protocol's own word for its kind,
    /// which is all an answer has to say, the agent's wording of it (*Yes, and
    /// auto-accept edits*) left to be read beside it rather than on it.
    ///
    /// The agent's name instead where the kind is not one of the protocol's
    /// four, or where another option of this request is of the same kind:
    /// two buttons saying one word are two answers nobody can tell apart.
    pub fn label<'a>(&self, option: &'a PermissionOption) -> &'a str {
        let word = match option.kind.as_str() {
            "allow_once" => "Allow once",
            "allow_always" => "Always allow",
            "reject_once" => "Deny",
            "reject_always" => "Always deny",
            _ => return &option.name,
        };
        let alike = self
            .options
            .iter()
            .filter(|o| o.kind == option.kind)
            .count();
        match alike {
            1 => word,
            _ => &option.name,
        }
    }

    /// The one option a key of `weight` answers with.
    ///
    /// **A refusal key refuses as narrowly as it can**: `reject_once` where
    /// the agent offers it, else the first refusal. Two options share the
    /// refusing weight, and the one the agent happened to list first could
    /// be the one that refuses for ever, under a key pressed beside a button
    /// that said "once".
    pub fn keyed(&self, weight: PermissionWeight) -> Option<&PermissionOption> {
        let mut of_weight = self.options.iter().filter(|o| o.weight() == weight);
        match weight {
            PermissionWeight::Deny => self
                .options
                .iter()
                .find(|o| o.kind == "reject_once")
                .or_else(|| of_weight.next()),
            _ => of_weight.next(),
        }
    }
}

impl PermissionRequest {
    /// What a host answers by itself while nobody watches: its narrowest
    /// grant, once before always. None when the agent offers no grant, which
    /// leaves the card for a person.
    pub fn bypass_answer(&self) -> Option<AcpRequest> {
        let allow = self
            .keyed(PermissionWeight::AllowOnce)
            .or_else(|| self.keyed(PermissionWeight::AllowAlways))?;
        Some(AcpRequest::PermissionResponse {
            rpc_id: self.rpc_id.clone(),
            option_id: Some(allow.id.clone()),
        })
    }
}

/// How a subagent's session ended, as the adapter reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubagentEnd {
    Completed,
    Failed,
    Cancelled,
    Disconnected,
}

/// A parked permission request awaiting a user choice. `rpc_id` is the raw
/// JSON-RPC id the worker must echo back in its response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub rpc_id: Value,
    pub tool_call_id: Option<String>,
    /// What kind of work is being asked for, as the tool call declared it.
    ///
    /// The only word the protocol offers about *what* this is, and the card
    /// needs one: a title that is a bare command says what would run without
    /// saying it would run at all. There is no tool name on the wire, so an
    /// unrecognised kind stays `Other` and the card prints nothing rather
    /// than guessing at a label.
    pub kind: ToolKind,
    pub title: String,
    pub options: Vec<PermissionOption>,
    /// The subagent session that asks, when it is not the root session.
    pub child: Option<String>,
    /// The paths the work touches, as the tool call names them: what a level
    /// that allows edits checks before it allows any.
    #[serde(default)]
    pub locations: Vec<std::path::PathBuf>,
}

// ── Elicitation (the agent *asking a question*, not asking permission) ───────
//
// `elicitation/create` is how Claude Code's `AskUserQuestion` tool reaches the
// client: a form whose fields are enum-typed, i.e. the multiple-choice prompt
// the first-party clients render. The adapter only enables the tool when we
// advertise `clientCapabilities.elicitation.form` (see `init_params`), so this
// whole surface is opt-in. The same channel also carries MCP-server
// elicitations and the model's refusal-fallback consent prompt, which are plain
// forms — hence the generic field model rather than an AskUserQuestion-shaped one.

/// One selectable choice of an [`ElicitField`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElicitChoice {
    /// The value written back into the response (the schema's `const`).
    pub value: String,
    /// The button label (`title`, else the value itself).
    pub label: String,
    /// Optional secondary line under the label.
    pub description: Option<String>,
}

/// Words a choice's label carries when taking it throws work away.
const DESTRUCTIVE: &[&str] = &[
    "delete",
    "deletes",
    "drop",
    "drops",
    "remove",
    "removes",
    "destroy",
    "destroys",
    "erase",
    "erases",
    "wipe",
    "wipes",
    "discard",
    "discards",
    "purge",
    "purges",
    "overwrite",
    "overwrites",
];

impl ElicitChoice {
    /// Whether this choice reads as the one that cannot be undone.
    ///
    /// **A word test on the agent's own label, because the protocol carries no
    /// flag for it.** A form's choices arrive as a bare enum of strings: there
    /// is nothing on the wire that separates "Leave them" from "Drop them", and
    /// the one place the difference is written down is the wording the agent
    /// chose for the person reading it.
    ///
    /// Wrong in the safe direction, which is what makes a heuristic affordable
    /// here. A false positive tints a harmless option and costs a moment's
    /// hesitation; a false negative draws a destructive one exactly as plainly
    /// as it is drawn today. Neither can pick anything on the user's behalf --
    /// this decides a colour, never an answer.
    ///
    /// Split on non-alphanumerics rather than searched for as substrings, so
    /// "undropped" and "removable" are not read as warnings.
    pub fn is_destructive(&self) -> bool {
        self.label
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| DESTRUCTIVE.contains(&word.to_ascii_lowercase().as_str()))
    }
}

/// What one [`ElicitField`] asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElicitKind {
    /// Exactly one of the choices.
    Select(Vec<ElicitChoice>),
    /// Any number of the choices (an array-typed field).
    MultiSelect(Vec<ElicitChoice>),
    /// Free text (a schema property with no enum).
    Text,
}

impl ElicitKind {
    pub fn choices(&self) -> &[ElicitChoice] {
        match self {
            ElicitKind::Select(c) | ElicitKind::MultiSelect(c) => c,
            ElicitKind::Text => &[],
        }
    }
    pub(crate) fn is_multi(&self) -> bool {
        matches!(self, ElicitKind::MultiSelect(_))
    }
}

/// One question of an elicitation form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElicitField {
    /// The schema property name — the key the answer goes back under.
    pub key: String,
    /// Short heading (the schema's `title`).
    pub title: Option<String>,
    /// The question text (the schema's `description`; absent for a
    /// single-question form, where the prompt is the elicitation `message`).
    pub description: Option<String>,
    pub kind: ElicitKind,
    /// The paired free-text "Other" property (`<key>_custom`), when the form
    /// offers one — a typed answer there overrides the picked choice.
    pub(crate) custom_key: Option<String>,
}

/// A parked `elicitation/create` awaiting the user's answers. `rpc_id` is the
/// raw JSON-RPC id the worker must echo back, exactly as for a permission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Elicitation {
    pub rpc_id: Value,
    pub tool_call_id: Option<String>,
    /// The prompt line above the fields.
    pub message: String,
    pub fields: Vec<ElicitField>,
    /// The subagent session that asks, when it is not the root session.
    pub child: Option<String>,
}

/// What a host tells an agent that asks a question while nobody watches.
pub const BYPASS_ANSWER: &str = "Nobody is watching this session to answer. Decide on your own \
judgement and carry on, and in your reply say what you chose and why.";

impl Elicitation {
    /// What a host answers by itself while nobody watches: [`BYPASS_ANSWER`]
    /// in every question's free text, a select's *Other* box or a text field.
    /// A choice is never picked for the agent. A form with nowhere to write is
    /// declined, which tells the agent to carry on without an answer.
    pub fn bypass_answer(&self) -> AcpRequest {
        let answers: Vec<(String, ElicitValue)> = self
            .fields
            .iter()
            .filter_map(|f| match (&f.kind, &f.custom_key) {
                (ElicitKind::Text, _) => Some(f.key.clone()),
                (_, Some(other)) => Some(other.clone()),
                (_, None) => None,
            })
            .map(|key| (key, ElicitValue::Text(BYPASS_ANSWER.into())))
            .collect();
        let outcome = match answers.is_empty() {
            true => ElicitOutcome::Decline,
            false => ElicitOutcome::Accept(answers),
        };
        AcpRequest::ElicitationResponse {
            rpc_id: self.rpc_id.clone(),
            outcome,
        }
    }
}

/// One answer value in the response `content` map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElicitValue {
    Text(String),
    List(Vec<String>),
}

/// How the user settled an elicitation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ElicitOutcome {
    /// Answered — `(key, value)` pairs folded into the response `content`.
    Accept(Vec<(String, ElicitValue)>),
    /// Skipped: the model is told the user declined and the turn continues.
    Decline,
    /// Aborted (the turn was cancelled) — kills the asking tool call.
    Cancel,
}

/// An event from the ACP worker out to the UI. `Message` wraps this with the
/// session uid so the app routes it to the right chat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AcpEvent {
    /// Handshake complete and a session exists. Carries the request channel so
    /// the UI can start sending prompts.
    #[serde(skip)]
    Connected {
        tx: ReqTx,
        resumed: bool,
        /// Whether the agent forks sessions.
        forkable: bool,
    },
    /// The agent's ACP session id (used to name the persisted transcript).
    SessionId(String),
    /// A streamed chunk of the agent's reply (markdown), and the id of the
    /// message it belongs to when the agent names one: a fork names that id
    /// as the point it cuts after.
    AgentChunk {
        text: String,
        /// Flat on the wire, as the id alone was: a build on the other side
        /// that knows no phase still reads the rest.
        #[serde(flatten)]
        message: Option<Message>,
    },
    /// A streamed chunk of the agent's reasoning (the `think`/discovery stream).
    ThoughtChunk(String),
    /// A streamed chunk echoed as the user's message (seen on resume replay).
    UserChunk(String),
    /// A new tool call appeared in the turn.
    ToolCall(ToolCall),
    /// An update to an existing tool call (status / content).
    ToolUpdate(ToolCallUpdate),
    /// The agent (re)published its plan/checklist (Claude Code's TodoWrite) —
    /// the full entry list each time.
    Plan(Vec<PlanEntry>),
    /// The context fill, and the rate limit when reported.
    Usage(Usage),
    /// Background work started or ended.
    Background(BackgroundReport),
    /// A subagent started in a session of its own.
    SubagentSpawned {
        id: String,
        name: String,
        task: String,
    },
    /// A subagent's session ended.
    SubagentEnded { id: String, end: SubagentEnd },
    /// An event from a subagent's session, not the root's.
    InChild { child: String, event: Box<AcpEvent> },
    /// The adapter refused to stop a background item (it may have just ended).
    StopRefused { why: String },
    /// The agent is asking permission; parked until the user chooses.
    Permission(PermissionRequest),
    /// The agent is asking a *question* (`AskUserQuestion` / an MCP form);
    /// parked until the user answers or skips.
    Elicitation(Elicitation),
    /// The agent advertised its slash commands (`/` completion source).
    AvailableCommands(Vec<SlashCommand>),
    /// The session's modes (offered by `session/new`).
    Modes {
        current: Option<String>,
        available: Vec<Mode>,
    },
    /// The current mode changed.
    ModeChanged(String),
    /// The agent took a pick: `group` is the mode selector or a config
    /// option's id, now at `value`.
    PickConfirmed { group: String, value: String },
    /// The agent refused a pick, and why: what is shown goes back to the
    /// value it last confirmed.
    PickRefused { group: String, why: String },
    /// The session's config options (model/effort/agent), from `session/new`
    /// and `config_option_update`.
    ConfigOptions(Vec<ConfigOption>),
    /// A chunk of live output from a terminal (ACP terminal extension).
    TerminalOutput { terminal_id: String, chunk: String },
    /// A terminal's process exited.
    TerminalExit {
        terminal_id: String,
        exit_code: Option<i32>,
    },
    /// The current turn finished.
    TurnEnded { stop_reason: String },
    /// A non-fatal error reported by the agent (e.g. a failed prompt): a
    /// sentence a person reads, and whatever the agent attached beside its
    /// message, kept apart as machine text.
    Error {
        text: String,
        detail: Option<String>,
    },
    /// The adapter's own marker for a turn the person cut short, which it
    /// sends in the person's voice, as a user chunk.
    Interrupted,
    /// The agent answered that it is not logged in (ACP's `auth_required`,
    /// `-32000`), ahead of the failure that request ends in. Its own event, so
    /// the front end can say how to log in instead of the protocol's words.
    /// `advice` is the agent's own way to log in, as it described it at the
    /// handshake, when it described one.
    LoginRequired { advice: Option<String> },
    /// Something the host wants the person to know, which is not a failure.
    Notice(String),
    /// A request this session's person made earlier, replayed from a host's
    /// journal. Applied to the transcript as the request would have been;
    /// never sent.
    Echo(AcpRequest),
    /// The events after this one happened at this unix second; a host replay says it.
    At(u64),
    /// The adapter died / timed out / closed — the session is now `Failed`
    /// (restartable with Ctrl+Shift+R). Terminal for this worker.
    Disconnected(String),
}

impl AcpEvent {
    /// Whether it ends the stream: nothing comes after it from this worker.
    pub(crate) fn ends_stream(&self) -> bool {
        match self {
            AcpEvent::Disconnected(_) => true,
            AcpEvent::Connected { .. }
            | AcpEvent::SessionId(_)
            | AcpEvent::AgentChunk { .. }
            | AcpEvent::ThoughtChunk(_)
            | AcpEvent::UserChunk(_)
            | AcpEvent::ToolCall(_)
            | AcpEvent::ToolUpdate(_)
            | AcpEvent::Plan(_)
            | AcpEvent::Usage(_)
            | AcpEvent::Background(_)
            | AcpEvent::SubagentSpawned { .. }
            | AcpEvent::SubagentEnded { .. }
            | AcpEvent::InChild { .. }
            | AcpEvent::StopRefused { .. }
            | AcpEvent::Permission(_)
            | AcpEvent::Elicitation(_)
            | AcpEvent::AvailableCommands(_)
            | AcpEvent::Modes { .. }
            | AcpEvent::ModeChanged(_)
            | AcpEvent::PickConfirmed { .. }
            | AcpEvent::PickRefused { .. }
            | AcpEvent::ConfigOptions(_)
            | AcpEvent::TerminalOutput { .. }
            | AcpEvent::TerminalExit { .. }
            | AcpEvent::TurnEnded { .. }
            | AcpEvent::Error { .. }
            | AcpEvent::Interrupted
            | AcpEvent::LoginRequired { .. }
            | AcpEvent::Notice(_)
            | AcpEvent::Echo(_)
            | AcpEvent::At(_) => false,
        }
    }
}

#[cfg(test)]
mod tests;
