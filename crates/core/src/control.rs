//! onehand's own tools, as an MCP server answers for them.
//!
//! Everything that controls onehand from outside a window speaks MCP over the
//! socket beside the instance lock: one JSON-RPC message per line. What may be
//! asked is decided here, once — the catalogue, how a call's arguments are
//! read and refused, and how each message is answered given who sent it —
//! so the socket and the app only carry it. The app performs a [`Call`] and
//! answers with the text the caller reads.
//!
//! **No tool answers a card, a permission or an approval.** Those wait for a
//! person, whoever asks; there is nothing here to call for them. The one
//! exception is `review_verdict`, which answers only the review asked of the
//! calling session itself.

pub mod answer;
pub mod calls;
mod catalogue;
pub mod drive;
pub mod kept;
pub mod link;
pub mod open;
pub mod state;
pub mod turns;
pub mod workers;

use crate::workflow::Verdict;
pub use catalogue::tool_names;
pub(crate) use catalogue::REVIEW_VERDICT;
use catalogue::{tool, tools, Tool};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// What a tool call asks the app to do, its arguments read and checked.
#[derive(Debug, PartialEq)]
pub enum Call {
    ListProjects,
    ListAgents,
    ListWorkflows,
    ReadWorkflow {
        workflow: String,
    },
    SaveWorkflow {
        text: String,
    },
    StartWorkflow {
        project: String,
        workflow: String,
        title: String,
        brief: Option<String>,
    },
    StartIssue {
        project: String,
        issue: u64,
        workflow: Option<String>,
    },
    ListTasks {
        project: Option<String>,
    },
    StopTask {
        task: String,
    },
    OpenFile {
        path: PathBuf,
    },
    ListIssues {
        project: Option<String>,
    },
    BuildOnHost {
        project: Option<String>,
        host: String,
        command: String,
    },
    CreateIssue {
        project: Option<String>,
        title: String,
        body: String,
    },
    OpenSession {
        project: String,
        agent: String,
        prompt: Option<String>,
    },
    OpenWorker {
        project: String,
        agent: String,
        prompt: Option<String>,
        /// Folders outside the project the session's agent may also write.
        dirs: Vec<PathBuf>,
        /// The caller's id for this open: the same id again answers with
        /// the same session rather than opening a second.
        request: String,
        /// The turn number `prompt` is, in the caller's count.
        turn: Option<u64>,
        /// The model the session runs, by the agent's own value.
        model: Option<String>,
        /// What the session is called wherever it is listed, its spaces
        /// collapsed.
        name: Option<String>,
        /// Whether onehand cuts a worktree for it from `project`.
        isolation: workers::Isolation,
        /// The level it opens at, never above the caller's own.
        permissions: Option<crate::chat::Permissions>,
    },
    SessionState {
        session: String,
    },
    /// Wait up to `seconds` for the worker's turn to end.
    WaitWorker {
        session: String,
        seconds: u64,
    },
    ReadWorker {
        session: String,
    },
    SendPrompt {
        session: String,
        text: String,
        turn: u64,
        /// The model the turn runs on, by the agent's own value, kept for
        /// the worker's next turns.
        model: Option<String>,
        /// When it goes, while a turn runs.
        when: turns::When,
    },
    CancelTurn {
        session: String,
    },
    AnswerQuestion {
        session: String,
        /// The question card, by the number the lead's note gave it.
        card: usize,
        /// One per question, in order.
        answers: Vec<String>,
    },
    CloseWorker {
        session: String,
        /// Remove the worktree onehand cut for it, and its branch.
        remove_worktree: bool,
    },
    /// The calling session's agent ends the review asked of it.
    ReviewVerdict {
        verdict: Verdict,
    },
}

impl Call {
    /// The project the call names, if it names one.
    pub fn project(&self) -> Option<&str> {
        match self {
            Call::StartWorkflow { project, .. }
            | Call::StartIssue { project, .. }
            | Call::OpenSession { project, .. }
            | Call::OpenWorker { project, .. } => Some(project),
            Call::ListTasks { project }
            | Call::ListIssues { project }
            | Call::CreateIssue { project, .. }
            | Call::BuildOnHost { project, .. } => project.as_deref(),
            Call::ListProjects
            | Call::ListAgents
            | Call::ListWorkflows
            | Call::ReadWorkflow { .. }
            | Call::SaveWorkflow { .. }
            | Call::StopTask { .. }
            | Call::OpenFile { .. }
            | Call::SessionState { .. }
            | Call::WaitWorker { .. }
            | Call::ReadWorker { .. }
            | Call::SendPrompt { .. }
            | Call::CancelTurn { .. }
            | Call::CloseWorker { .. }
            | Call::AnswerQuestion { .. }
            | Call::ReviewVerdict { .. } => None,
        }
    }
}

/// Who a connection speaks for, fixed by its `initialize`.
#[derive(Clone, Debug, PartialEq)]
pub enum Peer {
    /// A program outside onehand: a script, the system's cron.
    Outside,
    /// The agent of the session this token was given to, through the proxy
    /// onehand starts for it.
    Session(String),
}

/// What a connection may do right now. Asked for on every message, so a
/// switch turned off holds from the next one.
#[derive(Debug)]
pub enum Standing {
    /// Every tool.
    On,
    /// Connected, and allowed nothing until switched on: the tools are not
    /// listed and no call is made.
    Off,
    /// These tools and no other, by name: a schedule's session. Only they
    /// are listed, and a call to another is refused whatever asked for it.
    Only(Vec<String>),
    /// Not allowed to talk at all, and why.
    Refused(String),
}

/// One connection's state.
#[derive(Debug, Default)]
pub struct Conn {
    peer: Option<Peer>,
}

impl Conn {
    /// Who it speaks for, once its `initialize` is answered.
    pub fn peer(&self) -> Option<&Peer> {
        self.peer.as_ref()
    }
}

/// What one line comes to.
#[derive(Debug)]
pub enum Handled {
    /// Write this line back.
    Reply(String),
    /// Perform `call`, then write [`answered`] for `id`.
    Perform { id: Value, call: Box<Call> },
    /// A notification: nothing is written.
    Quiet,
}

/// The MCP version answered when the client names none.
const PROTOCOL_VERSION: &str = "2025-06-18";

/// The JSON-RPC error a connection gets when it may not talk.
const NOT_ALLOWED: i64 = -32001;
/// The one a call gets before the connection said who it is.
const NOT_INITIALIZED: i64 = -32002;

/// Answer one line read off `conn`, `standing` saying what its peer may do.
pub fn handle(conn: &mut Conn, line: &str, standing: impl Fn(&Peer) -> Standing) -> Handled {
    let Ok(msg) = serde_json::from_str::<Value>(line) else {
        return Handled::Reply(error(&Value::Null, -32700, "not a JSON-RPC line"));
    };
    // A batch, or a value that is no message at all, is answered rather than
    // taken for a notification: a client waiting on it would wait for ever.
    if !msg.is_object() {
        return Handled::Reply(error(
            &Value::Null,
            -32600,
            "one message per line, as an object",
        ));
    }
    let Some(id) = msg.get("id").cloned() else {
        return Handled::Quiet;
    };
    let params = &msg["params"];
    let Some(method) = msg["method"].as_str() else {
        return Handled::Reply(error(&id, -32600, "a request names its method"));
    };
    let reply = |result: Value| Handled::Reply(ok(&id, result));
    let fail = |code: i64, why: &str| Handled::Reply(error(&id, code, why));
    match method {
        "initialize" => {
            let peer = match params["_meta"]["onehand"]["session"].as_str() {
                Some(token) => Peer::Session(token.to_string()),
                None => Peer::Outside,
            };
            if let Standing::Refused(why) = standing(&peer) {
                return fail(NOT_ALLOWED, &why);
            }
            conn.peer = Some(peer);
            let version = params["protocolVersion"]
                .as_str()
                .unwrap_or(PROTOCOL_VERSION);
            reply(json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": true}},
                "serverInfo": {"name": "onehand", "version": env!("CARGO_PKG_VERSION")},
            }))
        }
        "ping" => reply(json!({})),
        "tools/list" | "tools/call" => {
            let Some(peer) = &conn.peer else {
                return fail(NOT_INITIALIZED, "initialize first");
            };
            let standing = standing(peer);
            if let Standing::Refused(why) = &standing {
                return fail(NOT_ALLOWED, why);
            }
            let outside = matches!(peer, Peer::Outside);
            let for_sessions = |name: &str| tool(name).is_some_and(|t| t.for_sessions_only);
            let allowed = |name: &str| match &standing {
                _ if outside && for_sessions(name) => false,
                Standing::On => true,
                Standing::Only(names) => names.iter().any(|n| n == name),
                Standing::Off | Standing::Refused(_) => false,
            };
            if method == "tools/list" {
                let tools: Vec<Value> = tools()
                    .iter()
                    .filter(|tool| allowed(tool.name))
                    .map(Tool::listed)
                    .collect();
                return reply(json!({ "tools": tools }));
            }
            let name = params["name"].as_str().unwrap_or("");
            if tool(name).is_none() {
                return fail(-32602, &format!("no tool named `{name}`"));
            }
            if !allowed(name) {
                let why = match standing {
                    _ if outside && for_sessions(name) => {
                        format!("`{name}` is for a session's agent")
                    }
                    Standing::Only(_) => format!("`{name}` is not among this session's tools"),
                    _ => "onehand's tools are switched off for this session".to_string(),
                };
                return Handled::Reply(answered(&id, Err(why)));
            }
            match parse(name, &params["arguments"]) {
                Ok(call) => Handled::Perform {
                    id,
                    call: Box::new(call),
                },
                Err(why) => Handled::Reply(answered(&id, Err(why))),
            }
        }
        _ => fail(-32601, &format!("no method `{method}`")),
    }
}

/// The reply to call `id`, whose outcome is `outcome`: the text the caller
/// reads, marked an error when it was refused.
pub fn answered(id: &Value, outcome: Result<String, String>) -> String {
    let (text, refused) = match outcome {
        Ok(text) => (text, false),
        Err(why) => (why, true),
    };
    ok(
        id,
        json!({"content": [{"type": "text", "text": text}], "isError": refused}),
    )
}

fn ok(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

fn error(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

/// Read tool `name`'s `arguments` into a call, or say which argument is wrong.
fn parse(name: &str, arguments: &Value) -> Result<Call, String> {
    let empty = Map::new();
    let args = match arguments {
        Value::Null => &empty,
        Value::Object(args) => args,
        _ => return Err("the arguments must be an object".to_string()),
    };
    let Some(tool) = tool(name) else {
        return Err(format!("no tool named `{name}`"));
    };
    if let Some(extra) = args.keys().find(|k| !tool.takes(k)) {
        return Err(format!("`{name}` takes no argument `{extra}`"));
    }
    let optional = |key: &str| -> Result<Option<String>, String> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(s.clone())),
            Some(_) => Err(format!("`{key}` must be a string that is not empty")),
        }
    };
    let required = |key: &str| optional(key)?.ok_or_else(|| format!("`{key}` is required"));
    let flag = |key: &str| -> Result<bool, String> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(on)) => Ok(*on),
            Some(_) => Err(format!("`{key}` must be true or false")),
        }
    };
    Ok(match name {
        "list_projects" => Call::ListProjects,
        "list_agents" => Call::ListAgents,
        "list_workflows" => Call::ListWorkflows,
        "read_workflow" => Call::ReadWorkflow {
            workflow: required("workflow")?,
        },
        "save_workflow" => Call::SaveWorkflow {
            text: required("toml")?,
        },
        "start_workflow" => Call::StartWorkflow {
            project: required("project")?,
            workflow: required("workflow")?,
            title: required("title")?,
            brief: optional("brief")?,
        },
        "start_issue" => Call::StartIssue {
            project: required("project")?,
            issue: args
                .get("issue")
                .and_then(Value::as_u64)
                .filter(|&n| n > 0)
                .ok_or("`issue` must be an issue's number, a whole number from 1")?,
            workflow: optional("workflow")?,
        },
        "list_tasks" => Call::ListTasks {
            project: optional("project")?,
        },
        "stop_task" => Call::StopTask {
            task: required("task")?,
        },
        "open_file" => Call::OpenFile {
            path: PathBuf::from(required("path")?),
        },
        "list_issues" => Call::ListIssues {
            project: optional("project")?,
        },
        "build_on_host" => Call::BuildOnHost {
            project: optional("project")?,
            host: required("host")?,
            command: required("command")?,
        },
        "create_issue" => Call::CreateIssue {
            project: optional("project")?,
            title: required("title")?,
            body: optional("body")?.unwrap_or_default(),
        },
        "open_session" => Call::OpenSession {
            project: required("project")?,
            agent: required("agent")?,
            prompt: optional("prompt")?,
        },
        "open_worker" => Call::OpenWorker {
            project: required("project")?,
            agent: required("agent")?,
            prompt: optional("prompt")?,
            dirs: folders(args.get("dirs"))?,
            request: required("request")?,
            turn: match args.get("turn") {
                None | Some(Value::Null) => None,
                Some(turn) => Some(
                    turn.as_u64()
                        .filter(|&n| n > 0)
                        .ok_or("`turn` must be a turn number, a whole number from 1")?,
                ),
            },
            model: optional("model")?,
            name: optional("name")?
                .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
                .map(|name| match name.chars().count() {
                    ..=NAME_MAX => Ok(name),
                    _ => Err(format!("`name` must be at most {NAME_MAX} characters")),
                })
                .transpose()?,
            isolation: workers::Isolation::parse(optional("isolation")?.as_deref())?,
            permissions: optional("permissions")?
                .map(|id| {
                    crate::chat::Permissions::from_id(&id).ok_or(
                        "`permissions` is \"manual\", \"allow-edits\", \"auto\" or \"bypass\"",
                    )
                })
                .transpose()?,
        },
        "session_state" => Call::SessionState {
            session: required("session")?,
        },
        "wait_worker" => Call::WaitWorker {
            session: required("session")?,
            seconds: args
                .get("seconds")
                .and_then(Value::as_u64)
                .filter(|seconds| (1..=WAIT_CAP).contains(seconds))
                .ok_or(format!(
                    "`seconds` must be a whole number from 1 to {WAIT_CAP}"
                ))?,
        },
        "read_worker" => Call::ReadWorker {
            session: required("session")?,
        },
        "send_prompt" => Call::SendPrompt {
            session: required("session")?,
            text: required("text")?,
            turn: args
                .get("turn")
                .and_then(Value::as_u64)
                .filter(|&n| n > 0)
                .ok_or("`turn` must be a turn number, a whole number from 1")?,
            model: optional("model")?,
            when: turns::When::parse(optional("when")?.as_deref())?,
        },
        "cancel_turn" => Call::CancelTurn {
            session: required("session")?,
        },
        "answer_question" => Call::AnswerQuestion {
            session: required("session")?,
            card: args
                .get("card")
                .and_then(Value::as_u64)
                .and_then(|card| usize::try_from(card).ok())
                .ok_or("`card` must be the card's number, as the note gave it")?,
            answers: match args.get("answers") {
                Some(Value::Array(items)) => items
                    .iter()
                    .map(|item| item.as_str().map(str::to_string))
                    .collect::<Option<Vec<String>>>(),
                Some(_) | None => None,
            }
            .ok_or("`answers` must be a list of answers, one per question")?,
        },
        "close_worker" => Call::CloseWorker {
            session: required("session")?,
            remove_worktree: flag("remove_worktree")?,
        },
        "review_verdict" => Call::ReviewVerdict {
            verdict: match args.get("verdict").and_then(Value::as_str) {
                Some("approve") => Verdict::Approve,
                Some("send_back") => match args.get("note").and_then(Value::as_str) {
                    Some(note) if !note.trim().is_empty() => Verdict::SendBack(note.to_string()),
                    _ => return Err("A send back needs a note saying what to change.".to_string()),
                },
                _ => return Err("`verdict` must be approve or send_back".to_string()),
            },
        },
        _ => return Err(format!("no tool named `{name}`")),
    })
}

/// The longest name a session may be given, so a rail row still shows it.
const NAME_MAX: usize = 40;

/// The longest `wait_worker` waits, in seconds: shorter than an agent's
/// own timeout on a tool call.
const WAIT_CAP: u64 = 45;

/// A list of folder paths, as `dirs` takes it: absent is none.
fn folders(value: Option<&Value>) -> Result<Vec<PathBuf>, String> {
    let refused = || "`dirs` must be a list of folder paths".to_string();
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::String(path) if !path.trim().is_empty() => Ok(PathBuf::from(path)),
                _ => Err(refused()),
            })
            .collect(),
        Some(_) => Err(refused()),
    }
}

/// A project of the window as onehand's tools name it: its name, its own
/// folder, and its worktrees' (branch, folder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub path: PathBuf,
    pub worktrees: Vec<(String, PathBuf)>,
}

impl Named {
    /// A project of `name` at `path`, with no worktrees.
    pub fn new(name: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            worktrees: Vec::new(),
        }
    }

    /// Its folders: its own, then its worktrees'.
    pub fn folders(&self) -> impl Iterator<Item = &Path> {
        std::iter::once(self.path.as_path())
            .chain(self.worktrees.iter().map(|(_, folder)| folder.as_path()))
    }

    fn folder(&self, path: &Path) -> Option<&Path> {
        self.folders().find(|folder| *folder == path)
    }
}

/// The folder of `projects` that `named` names: a project's own or a
/// worktree's by its path, or a project's own by its name when only one
/// project has it.
pub fn pick_project<'a>(projects: &'a [Named], named: &str) -> Result<&'a Path, String> {
    let as_path = Path::new(named.trim_end_matches('/'));
    if let Some(folder) = projects.iter().find_map(|project| project.folder(as_path)) {
        return Ok(folder);
    }
    let alike: Vec<&Path> = projects
        .iter()
        .filter(|project| project.name == named)
        .map(|project| project.path.as_path())
        .collect();
    match alike.as_slice() {
        [one] => Ok(one),
        [] => Err(format!("no project named {named} in this window")),
        many => {
            let paths: Vec<String> = many.iter().map(|p| p.display().to_string()).collect();
            Err(format!(
                "{} projects are named {named}: {}; name one by its path",
                many.len(),
                paths.join(", ")
            ))
        }
    }
}

/// `line` as the proxy sends it on: an `initialize` carries the session's
/// token, whatever the client put there; every other line goes as it is.
pub fn with_token(line: &str, token: &str) -> String {
    let Ok(mut msg) = serde_json::from_str::<Value>(line) else {
        return line.to_string();
    };
    if msg["method"] != "initialize" {
        return line.to_string();
    }
    if !msg["params"].is_object() {
        msg["params"] = json!({});
    }
    if !msg["params"]["_meta"].is_object() {
        msg["params"]["_meta"] = json!({});
    }
    msg["params"]["_meta"]["onehand"] = json!({"session": token});
    msg.to_string()
}

/// The `mcpServers` entry a session is given: onehand at `command`, as the
/// proxy to the socket at `socket`, speaking for the session `token` names.
/// The stdio kind, which every ACP agent takes.
pub fn proxy_entry(command: &Path, socket: &Path, token: &str) -> Value {
    json!({
        "name": "onehand",
        "command": command.to_string_lossy(),
        "args": ["--mcp-proxy", socket.to_string_lossy(), token],
        "env": [],
    })
}

/// A token nobody can guess, for one session.
///
/// Two of std's randomly seeded hashers, rather than a crate for it: the
/// token keeps one agent from speaking for another session, and the socket
/// is the user's own already.
pub fn new_token() -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    let half = || {
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    };
    format!("{:016x}{:016x}", half(), half())
}

/// What a connection is sent when its session's switch changes, so the
/// agent asks for the list again.
pub fn tools_changed() -> String {
    json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}).to_string()
}

/// Carry an agent's MCP conversation between `input` and `output` (its
/// stdin and stdout) and the socket at `socket`, speaking for the session
/// `token` was given to. Returns when the socket closes. Blocking.
pub fn proxy(
    socket: &Path,
    token: &str,
    input: impl std::io::BufRead + Send + 'static,
    mut output: impl std::io::Write,
) -> std::io::Result<()> {
    use std::io::Write as _;
    let stream = std::os::unix::net::UnixStream::connect(socket)?;
    let mut to_socket = stream.try_clone()?;
    let token = token.to_string();
    // Its own thread, so the socket's end closing ends the proxy even while
    // the agent has nothing to send.
    std::thread::spawn(move || {
        for line in input.lines() {
            let Ok(line) = line else { break };
            if writeln!(to_socket, "{}", with_token(&line, &token)).is_err() {
                break;
            }
        }
        let _ = to_socket.shutdown(std::net::Shutdown::Write);
    });
    let mut from_socket = std::io::BufReader::new(stream);
    let mut line = String::new();
    while std::io::BufRead::read_line(&mut from_socket, &mut line)? > 0 {
        output.write_all(line.as_bytes())?;
        output.flush()?;
        line.clear();
    }
    Ok(())
}

/// How many lines a list answers with.
pub const LISTED: usize = 50;

/// `lines` as one answer, cut at [`LISTED`] and saying how many were left
/// out; `empty` when there are none.
pub fn listed(lines: Vec<String>, empty: &str) -> String {
    if lines.is_empty() {
        return empty.to_string();
    }
    let left_out = lines.len().saturating_sub(LISTED);
    let mut said: Vec<String> = lines.into_iter().take(LISTED).collect();
    if left_out > 0 {
        said.push(format!("… and {left_out} more not listed"));
    }
    said.join("\n")
}

/// What `list_agents` answers: each agent by name, with the models it
/// offered when a session of it last came up, as `agents-seen.toml` keeps
/// them; nothing is started to find out.
pub fn agents_said(agents: &[(String, Option<&crate::config::AgentFacts>)]) -> String {
    let mut blocks: Vec<String> = (agents.iter().take(LISTED))
        .map(|(name, facts)| {
            let models = match facts {
                None => "not seen yet".to_string(),
                Some(facts) => offered(
                    (facts.options.iter())
                        .find(|option| option.role() == Some(crate::acp::Role::Model))
                        .map(|option| {
                            let values: Vec<&str> =
                                option.choices.iter().map(|c| c.value.as_str()).collect();
                            values.join(", ")
                        })
                        .unwrap_or_default(),
                ),
            };
            format!("name: {name}\nmodels: {models}")
        })
        .collect();
    let left_out = agents.len().saturating_sub(LISTED);
    if left_out > 0 {
        blocks.push(format!("… and {left_out} more not listed"));
    }
    match blocks.is_empty() {
        true => "No agent is set up; add one in Settings ▸ Agents".to_string(),
        false => blocks.join("\n\n"),
    }
}

/// `list`, or that the agent offers none.
fn offered(list: String) -> String {
    match list.is_empty() {
        true => "it offers none".to_string(),
        false => list,
    }
}

/// What `list_issues` answers from `kept`: its open issues, one per line,
/// each with what the work on it reads as, if any. Its pull requests are not
/// read for it.
pub fn open_issues(
    kept: &crate::issues::Issues,
    work: &crate::issues::work::ByNumber,
    live: &crate::issues::standing::Live,
    now: u64,
) -> String {
    let lines = kept
        .listed()
        .into_iter()
        .filter(|issue| issue.open())
        .map(|issue| {
            let on = work.get(&issue.number());
            let said = issue
                .next(on, live, crate::task::work::PrSeen::Unread, now)
                .said;
            let said = said.map(|said| format!(" — {said}")).unwrap_or_default();
            format!("#{} — {}{said}", issue.number(), issue.title())
        })
        .collect();
    listed(lines, "No open issue in this project")
}

#[cfg(test)]
mod tests;
