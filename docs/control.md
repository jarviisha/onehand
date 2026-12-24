# Control

How onehand is driven from outside a window: the socket the running process listens on, what a
second launch does with it, and onehand's own tools, which a program outside onehand may call
when Settings allows, or the agent of a session a person has switched on.

**No tool answers a permission or an approval.** Those wait for a person, or for the session's
own *Permissions* level, which only a person raises: a session a tool opens starts on *Manual*, a
lead's worker at its lead's level or below. Two tools answer a card: `review_verdict`, only the
review asked of the calling session, and `answer_question`, only a question its own worker asks.

## The socket

Code: `crates/core/src/instance.rs`, `crates/app/src/instance.rs`, `crates/io/src/socket.rs`, `crates/core/src/control/drive.rs`

- **Bound by the holder of `instance.lock`** (one per config directory), as it takes the lock and
  before GPUI starts; served once GPUI is up, a launch in between waiting in the backlog. Holding
  the lock proves no other process owns it, so a stale file is removed first. A process without
  the lock binds nothing.
- **At `<config dir>/onehand.sock`**, or a hashed name under `$XDG_RUNTIME_DIR` when that path is
  too long for a Unix socket, so every build on the config directory finds the same name
  (`crates/core/src/instance.rs`).
- **Mode `0600`**, the user's own, as the config directory is.
- **JSON-RPC 2.0, one message per line.** The first line says what the connection is:
  `onehand/open` a second launch, `onehand/route` a shim's routed command, anything else an MCP
  conversation. A slow first line or an overlong line drops the connection
  (`crates/io/src/socket.rs`).

## A second launch

Code: `crates/app/src/main.rs`, `crates/app/src/instance.rs`, `crates/core/src/instance.rs`

`main` takes the lock right after `--version`. When another process holds it, the launch sends
`{"jsonrpc":"2.0","id":1,"method":"onehand/open","params":{"path":"/abs/path"}}` (its first
argument made absolute; none, no `path`), waits up to five seconds, and exits.

| Answer | The running process | The second launch |
|---|---|---|
| a folder | opens it as a project in the window in front (else the first), selecting it if already there, and raises the window; held until the first window registers | exits 0 |
| no path | raises that window | exits 0 |
| not a folder (`-32602`) | nothing | `onehand: <path> is not a folder`, exit 1 |
| a path that is not UTF-8 | (never sent) | `onehand: <path> is not a UTF-8 path`, exit 1 |
| nobody on the socket | (one that could not bind) | `onehand is already running on <dir>`, exit 1 |

## A routed command

Code: `crates/core/src/host/route/call.rs`, `crates/io/src/socket.rs`

A shim on an agent's `PATH` ([hosts.md](hosts.md#routed-builds)) sends one `onehand/route` line
(`program`, `args`, `cwd`) and nothing after. The process streams `onehand/line` notifications
(the command's output, onehand's notes, `started` once it runs on the host), then answers
`{"exit":<code>}` for a command run on the host or `{"run":"here","settled":<bool>}` for one the
shim runs itself. The wire's details are in `crates/core/src/host/route/call.rs`.

- A connection that drops before the answer stops the build.
- No line passes 64 KiB either way; a longer reply line is onehand gone to the shim.
- Gone before the command started, the shim runs it here; gone after, it fails with exit 1 and
  never runs it a second time.
- Each run's end, and each change in how a host answered, redraws the windows, so the project page
  reads the host's standing during a long build.

## The MCP conversation

Code: `crates/core/src/control.rs`, `crates/core/src/control/calls.rs`, `crates/io/src/socket.rs`, `crates/app/src/control.rs`

- **Tools only:** `initialize`, `ping`, `tools/list`, `tools/call`; anything else `-32601`; a
  notification is not answered.
- **`initialize` decides who the connection is.** No token: an outside client, refused (`-32001`,
  naming where the switch is) while outside control is off. A token (`_meta.onehand.session`)
  names a session.
- **Asked on every message:** turning outside control off refuses a connected client's next
  `tools/list` or `tools/call` (`-32001`). A call before `initialize` is `-32002`.
- **A refusal the caller can act on is the tool's answer**, marked `isError` (an argument missing
  or mistyped, a project or task not found, a file outside the project on screen). An unknown tool
  is `-32602`; a malformed line `-32700`, and the conversation goes on.
- **A `project` argument** names a project of the window by its name, its folder or one of its
  worktrees' folders; named by a worktree, a session starts in that worktree on the project's row.
  A name two projects share is refused, naming both.
- **Where a call lands:** an outside program's in the window in front, or the first one; a
  session's in its own window, about its own project. A call before the first window is up is held
  until it registers.

## The tools

Code: `crates/core/src/control/catalogue.rs`, `crates/core/src/control/calls.rs`, `crates/app/src/control.rs`, `crates/app/src/control/start.rs`, `crates/app/src/control/workers.rs`

Each tool's input schema and description are `catalogue.rs`'s; its answers are `calls.rs`'s.
What the table adds is who may call it and what a description cannot say:

| Tool | Who, and what to know |
|---|---|
| `list_projects` | anyone |
| `list_agents` | anyone: each agent's models, as last seen |
| `open_session` | anyone; a session not shown, in the rail as the person's own, counted under a session's cap |
| `open_worker` | a session's agent only: opens a worker (*A worker*) |
| `list_workflows` | anyone |
| `read_workflow` | anyone; a shipped workflow's too |
| `save_workflow` | anyone; checked as the editor's *Save* is. A shipped one is copied, never changed |
| `start_workflow` | anyone; a task as the launcher makes it, blocked as its *Run* is |
| `start_issue` | anyone; the brief is the project's own issue (default workflow `builtin:issue`). Supervised: nothing said on the forge, and the brief does not say the agent is alone. Takes the issue first; never closes it on success, which is the person's tick in *Start task…* |
| `list_tasks` | anyone; next actions as the Tasks page offers them |
| `stop_task` | anyone; as the Tasks page's Stop |
| `open_file` | anyone; shows the file in the Workbench without taking focus |
| `list_issues` | anyone; the caller's project by default. Each open issue with the line its work reads as; no pull request is read for it |
| `create_issue` | anyone; an open issue with the same title is not written again. Labels are the calling session's schedule's |
| `build_on_host` | anyone; blocks the connection until done ([hosts.md](hosts.md#builds-on-a-host)) |
| `session_state` | a session's agent only: the worker's state |
| `read_worker` | a session's agent only: the worker's answer to its turn, 8000 characters at most |
| `wait_worker` | a session's agent only: waits up to 45 seconds for the worker's turn to end |
| `send_prompt` | a session's agent only: the worker's next turn |
| `cancel_turn` | a session's agent only: as the person's Stop |
| `close_worker` | a session's agent only: as *Close session* |
| `answer_question` | a session's agent only: its worker's question card, never a permission |
| `review_verdict` | a session's agent only, never a schedule's: ends the review its run asked of this session, held until the turn ends, the last given counting ([workflows.md](workflows.md)) |

Tools marked "a session's agent only" are never listed to an outside program. Every refusal is
answered in words, "or why not".

- **A task a tool starts is driven off screen:** its session is in the rail (a schedule's that
  ends done leaves it) and the task on the Tasks page; nothing the person looks at moves. Only its
  first drive is: a later Resume or Retry shows as the person's does. The launcher's toasts
  (queued, over the cap) still show.
- **Only projects whose sessions run on this machine.** A host or offloaded project is not listed,
  and naming one is refused, `<project> runs its sessions on a host; onehand's tools do not reach
  it yet` ([hosts.md](hosts.md)). A host session's agent is given no token.
- **Every list answers at most 50 lines**, ending `… and N more not listed` when cut.
- **`open_file`** takes an absolute path without `..` inside the project on screen (a session's
  relative path resolves against its project); another project's file is refused rather than
  switching projects. It takes no line: the editor cannot go to one.

## Outside control

Code: `crates/core/src/control/link.rs`, `crates/app/src/settings/pages.rs`

Settings ▸ Connections, *Outside control*: off by default, `control.outside` in `onehand.toml`. The
section names the socket's path and what a program may and may never do. A change holds at once,
for connected clients too; a write that fails puts it back and says so.

## A session's agent

Code: `crates/core/src/control.rs`, `crates/core/src/control/drive.rs`, `crates/app/src/main.rs`, `crates/app/src/chat/composer/presentation.rs`

- **Every session's agent is given onehand as one stdio MCP server**, in `session/new` and
  `session/load`: `onehand --mcp-proxy <socket> <token>`, run before the instance lock, which
  puts the session's token on `initialize` whatever the agent wrote. `--mcp-proxy` takes exactly
  its two arguments; neither becomes a folder.
- **A token per started agent**, minted at its start (for the warm adapter, before any session)
  and going with the session that claims it. An unclaimed token is known and switched off, so the
  agent connects, is offered nothing, and is told when that changes. A closed session's token is
  refused. The token is on the proxy's command line, readable by the same user, as the config is.
- **The switch is the session's:** *Agent controls onehand*, under *This session* in the
  composer's `+` menu. Off by default, kept through a restart of its agent, not saved. While on,
  *Controls onehand* stands in the composer's status row and switches it off when pressed. A
  session the tools opened, or a run they started, starts off.
- **A set of tools.** Beside all and none, a session may stand with a named set: a schedule's
  task's sessions stand with the schedule's, and their issues get its labels
  ([schedules.md](schedules.md)). Only those are listed; any other call is refused, naming it.
  Switching on in the composer gives all; off goes back to the set. A review step's session gets
  `review_verdict` added before its agent starts. A set given before the token is claimed (the
  warm adapter's) reaches that token's connections once claimed.
- **No reconnect.** Off: `tools/list` empty, every call refused. Each switch sends
  `notifications/tools/list_changed` to the session's connections; an agent ignoring it still
  cannot call while off.
- **A session's own task:** `stop_task` refuses the task whose session is calling.
- **At most four sessions open through a session's tools**, sessions and workers together; the
  fifth `open_session` or `open_worker` is refused, naming the four.

## A worker

Code: `crates/core/src/control/drive.rs`, `crates/core/src/control/`, `crates/app/src/control/workers.rs`, `crates/app/src/control/keeping.rs`, `crates/app/src/shell/workers.rs`

What a session's agent (its *lead*) opens with `open_worker`: a session working a job for it,
followed and given turns. A session the person should hold is opened with `open_session`, and
none of this holds for it. An outside program is never offered `open_worker`.

**Opening.**

- **Name:** `name`, spaces collapsed, 1 to 40 characters, its title everywhere and saved as a
  rename; a rename by the person replaces it. Without one, its folder's last component, never its
  prompt; not saved, and *Reset title* returns to it.
- **Folder:** a project of the window, or the top level of a git worktree of a repository one of
  its projects belongs to (paths canonicalized; repository told by git's common directory). A
  folder inside a checkout is refused, naming the top level. A worktree its project does not
  record yet is recorded as the worker's (`made_by = worker`); a project not in the window comes in
  as a row added for the worker, never written to the workspace file.
- **Isolation:** `isolation = "worktree"` cuts a worktree of a project of the window off its
  `HEAD`, beside the repository, on a new branch `onehand/worker-<8 hex>`, and opens on it as on
  any worktree. A failed open removes it and its branch once its session closed.
- **What it may write besides:** the repository's common git directory for a linked worktree,
  then each of `dirs` (absolute, existing; never `/`, home, the worker's folder or inside it, nor
  one holding it or the main checkout), sent as ACP's `additionalDirectories`. The first that fails
  refuses, naming it as given and as resolved. A worker with any never takes the warm adapter.
- **One worker per folder.** A folder a session of any window is open on, or holding one, is
  refused; a lead's folder holding the worker's is not. A folder a worker opens or holds, or one
  inside or around it, is refused: it is reserved in the same update that checks it, until the
  open fails or the worker closes.
- **Nothing else working in it.** Any process of the user whose directory is in the folder, apart
  from onehand, what it started and its terminal's shells, refuses the open, naming pid and
  command (an earlier run's crashed worker is the case). An unreadable process (other than gone, or
  refused by the system to its own user) or process table refuses it as unknown.
- **Ready within 120 seconds:** agent connected, its level then the model picked one at a
  time, each answered, then the prompt accepted. The level is the `permissions` named, refused
  above the lead's own, else *Allow edits* lowered to the lead's; a lead whose session is gone
  counts as *Manual*. A board lane's worker is held under the board's level, and follows it down. A `model`
  not offered, or a pick refused, refuses the open naming what is offered; a worker never runs on
  another model. An agent that stays looser than the level refuses it too, saying where it is. A `prompt` needs a `turn`, and the reverse.
- **The answer**, one fact per line: `session:` the handle (`w-` + 32 hex, the worker's for good
  across runs), `name:`, `project:` when the window holds it, `folder:`, `branch:` for a worktree cut for it,
  `permissions:` and
  `model:` (or *the agent's own*), `dirs:` (or *none*), and `turn: <n> accepted` with a prompt
  (handed to the agent, nothing more).
- **`request`** is the caller's id for the open, per lead and run: same id and arguments while
  running answers it is still opening; once answered, the same answer; once failed, opens afresh.
  The same id with other arguments is refused. Nothing is opened, sent or counted twice.
- **A failure leaves nothing behind:** only its own session is closed; its project goes if the
  open added it and nothing else is on it; folder, cap place and request id are freed; the answer
  says why. An open that never started records nothing of its folder; one whose agent failed has
  already recorded its worktree.
- **The lead is asked about at every step.** A lead closed or switched off abandons the open; its
  prompt is never sent. A person watching a failed open is put back on what is active.
- The checks read git, the files and the process table off the UI thread.
- A worker whose window closed holds its folder no longer; one the person closes takes its
  project's row when that row was added for it and holds nothing else, the worktree staying.

**Following it.**

- **The lead is told, not left to ask.** While its tools are on and it holds the worker (not the
  person), a note goes to the lead's agent when the lead's last turn ends, when a card starts
  waiting on a person, and when the worker's agent is lost, each once, as it happens:
  `onehand: worker <name> (<handle>) ended turn <n>:`, then the end of its answer, 600
  characters at most, each line quoted with `> `, then `Read all of it with read_worker.`; a turn
  that said nothing ends `ended turn <n> with no reply.` A note goes
  only when the lead can take a prompt: while its own turn runs it waits, and every note waiting
  goes as one once the turn ends, after a person's queued prompt. The lead's transcript draws it
  as a remark, not a prompt. A lead gone by then is told nothing.
- **`read_worker`** answers `turn: <n> <how it stands>`, then the worker's answer to that
  turn, its last 8000 characters at most (`cut:` says so), or `no reply yet`. Here and in the note, a
  turn that ended without an answer gives its last words under `no final answer; last said:`. Refused as
  `session_state` is.
- **`session_state`** answers one fact per line from core's own facts (`crates/core/src/control/state.rs`
  names them). `activity: none reported` is enough to send the next turn, never proof it stopped;
  `held by` is kept across a restart of the agent and of the app.

  Anything not a minted handle of the caller's own worker gets the same refusal, so a lead learns
  nothing of others' sessions.
- **`send_prompt`**, checked in order: refused once the person holds the worker; the same turn and
  text again answers `turn <n> already sent` and sends nothing; the same turn with other text, or
  a lower turn, is refused; then, while a turn runs, refused unless `when` is `queue` or `steer`;
  refused while connecting, with the link lost, or while onehand changes the checkout (*Rename
  branch…*), in the composer's words. A `model` is picked after those checks, as the composer picks it; not offered, refused, or unanswered in 120 seconds refuses the turn. While the pick
  runs, another `send_prompt` is refused (the same turn told it is waiting); the lead closing or
  being switched off refuses it, the turn checked again before it goes. The model stays for later turns. An agent looser than its
  level is put back the same way before the turn, a queued one is refused instead.
- **`answer_question`** answers a question card its worker's agent waits on, by the number the
  note gave (`asks, card <n>: …`, with its choices): one answer per question, a choice's label or
  value (any case; commas for several), else free text where the question takes it. Refused for a
  permission, a card already answered, or while the person holds the worker.
- **A queued turn** (`when = "queue"`) is answered `turn <n> queued` at once and sent as the
  running turn ends; `steer` stops that turn first (refused while a card waits). One per worker,
  naming no model; the same turn and text again answers the same, another is refused. Dropped,
  and told in a note, when the person takes the worker, its agent is lost or it is refused as it
  goes; dropped unsaid when the worker closes or the app restarts.
- **`wait_worker`** waits 1 to 45 `seconds` for the turn to end or the agent to be lost, then
  answers as `read_worker`, or `still running after <n>s`; at once when the turn is over. One wait
  per worker; refused while the person holds it or with no turn sent.
- **`cancel_turn`** is refused while a card waits, while the person holds the worker, and with no
  turn running; it answers no card.
- **The person's Stop on a lead** stops each worker it holds whose turn runs with no card waiting,
  and drops its queued turn unsaid; a stop by a tool or a program reaches no worker.
- **Two deep.** A worker whose tools the person switched on may open workers of its own; theirs
  are refused `open_worker`. Its notes go to its own lead; `close_worker` refuses it while it
  leads workers still open; the person's Stop and closing a lead reach both levels, deepest first.
- **`close_worker`** ends the session and its agent; the conversation and worktree stay; its project
  goes when added for it and empty; folder and cap place freed. Refused while the person holds it,
  a card waits, or a turn runs (`cancel_turn` first). A worker already closed answers `closed` too.
  `remove_worktree` (refused for a worker nothing was cut for) then removes its cut worktree, kept
  across restarts, and its branch with `git branch -d`; git keeps either when it would lose work,
  and the answer says what went.
- ***Give back to the lead***, in the worker's header while the person holds it and its lead is
  open and switched on, counts the person's prompts as the lead's. Nothing is sent or said in the
  transcript. With no such lead the worker stays the person's.

**What the person sees.** A worker is listed in the rail under its lead from the moment it starts
opening, its header naming the lead. A lead closed or lost lets its workers go under their own
project, the person's.

**Closing and keeping.**

- **Closing a lead asks first** while it leads workers: the question names each, with *waiting on
  you* or *a turn is running* beside one that close would stop; its row's menu reads *Close
  session…*. *Close all* (Enter) closes every worker then the lead; *Close the lead only* releases
  them.
- **A lead closed alone releases its workers:** open, under their own project, the person's; their
  relation is kept beside the lead's conversation so opening it again takes them back. A lead
  whose conversation was never written ends its workers with it (`why: its lead was closed`).
- **A lead lost** drops its relations: its workers stay open, owned by nobody. **Switched off**, it
  abandons opens in progress; its open workers keep their relation, unusable until on again. The
  cap counts workers open or opening; a failed open gives its place back.
- **Kept in `workers.json`** in the lead's conversation directory (moved and deleted with it): per
  worker held, its handle, conversation, agent, folder, `dirs`, name, the lead's last turn number
  and text, who holds it and whether that turn was seen to end; and the last 64 ended handles.
  Written atomically off the UI thread on any change; unreadable, it keeps nothing. Request ids
  and transient projects last only the run. A clean quit ends every worker's process group; a
  crash may leave one, which the process check finds.
- **What ends a kept worker:** a close by the person or the lead. Quitting, closing the window, or
  closing the lead alone keeps it. An ended handle answers `link: closed` in later runs.
- **Coming back.** A session opening a lead's conversation (history, project page, *Resume in
  this session…*, or listed again at a launch and shown) takes back each released worker still
  open, as it stands, at once. Every other
  kept worker comes back through an open's checks (folder resolved, refused when worked in or
  held, reserved, counted), on its own conversation and `dirs`, keeping handle, last turn and
  hold. It comes back idle: its agent connects when shown or called on, `session_state` reading
  `link: connecting` until then; a turn running at quit reads `lost with the link`. It needs its
  lead open, not switched on. One that cannot come back (folder or conversation gone, agent
  unknown, folder held) ends, answering `link: closed` with `why:`; the person sees only its
  absence. A released worker whose window closed since comes back the second way; a folder no
  project of the window holds comes back as a transient project, selecting nothing; a worker still
  coming back as its lead closes is not opened, and stays kept.
- A released lead left with no worker writes its file a last time; a session that leads none and
  goes on another conversation leaves the ended handles with the one they ended in.
- **One lead conversation, one session.** *Resume in this session…* is refused while the session
  leads workers, and a conversation open in any window is not opened again (the history marks it
  *already open*); each said in a toast.
