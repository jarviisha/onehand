# Control

How onehand is driven from outside a window: the socket the running process listens on, what a
second launch does with it, and onehand's own tools, which a program outside onehand may call over
it when Settings allows, or the agent of a session a person has switched on.

**No tool answers a card, a permission or an approval.** Those wait for a person, or are answered
by the session's own *Cards* level, which only a person sets; no tool is written for them, and a
session a tool opens starts on *Manual*. The one exception is `review_verdict`, which answers only
the review asked of the calling session itself.

## The socket

- **Who binds it:** the process holding `instance.lock` (one per config directory), the moment it
  takes the lock and before GPUI starts; it is served once GPUI is up, and a launch in between
  waits in the socket's backlog. Holding the lock proves no other process owns the socket, so the
  holder removes a stale file before it binds. A process that could not take the lock at all
  binds nothing.
- **Where:** beside the lock, `<config dir>/onehand.sock`. A path too long for a Unix socket
  address (more than 107 bytes) moves to `$XDG_RUNTIME_DIR/onehand-<hash>.sock`, the temp
  directory when that is unset; the hash is FNV-1a over the config directory, so every build on
  that directory finds the same name.
- **Mode `0600`:** the user's own, as the config directory beside it is.
- **What is said:** JSON-RPC 2.0, one message per line. A connection says what it is in its first
  line: `onehand/open` is a second launch, answered and closed; `onehand/route` is a shim's
  routed command, served until its run ends; anything else starts an MCP conversation, carried on
  until the client hangs up. A first line that does not come within five
  seconds, or any line past 64 KiB without a newline, drops the connection.
- **Where the rule lives:** core's `instance` reads and writes a second launch's lines and holds
  what arrives before the first window, core's `control` every MCP message and where each call
  goes (`control::calls`), and the tools' drive (`control::drive::ControlDrive`) each
  connection's standing, every token, switch and grant, the cap, and a worker's open from the call
  to its answer. The socket is served on `onehand_io::socket`'s runtime, which crosses to GPUI over
  a channel only to carry out a call; the app's `instance` and `control` carry what the drive
  answers. The drive is held in one lock for the process, since a token is minted and let go where
  no window is at hand and the socket reads standing on every message.

## A second launch

`main` takes the lock before GPUI starts, right after `--version`. When another process holds it,
the launch sends

```json
{"jsonrpc":"2.0","id":1,"method":"onehand/open","params":{"path":"/abs/path"}}
```

with its first argument made absolute (no argument: no `path`), waits up to five seconds for the
answer, and exits.

| Answer | The running process | The second launch |
|---|---|---|
| a folder | opens it as a project in the window in front (the first one when none is), selecting it if it is one already, and raises that window; a line that lands before the first window is up is held until that window registers | exits 0 |
| no path | raises that window | exits 0 |
| not a folder (`-32602`) | nothing | prints `onehand: <path> is not a folder`, exits 1 |
| a path that is not UTF-8 | (never sent) | prints `onehand: <path> is not a UTF-8 path`, exits 1 |
| nobody on the socket | (an older build, or one that could not bind) | prints `onehand is already running on <dir>`, exits 1 |

## A routed command

A shim on an agent's `PATH` hands its command to the running process
([hosts.md](hosts.md#routed-builds)) in one first line (`route_request`,
`crates/core/src/host/route/call.rs`):

```json
{"jsonrpc":"2.0","id":1,"method":"onehand/route","params":{"program":"cargo","args":["build"],"cwd":"/abs/path"}}
```

and says nothing after it. The process decides and builds off the socket's runtime
(`serve_blocking`, served in `crates/io/src/socket.rs`), writing back, as they come, one
notification per line, `{"jsonrpc":"2.0","method":"onehand/line","params":{"out":"…"}}` for a line
the command printed or `{"note":"…"}` for onehand's own, `{"note":"running on <host>","started":
"<host>"}` once the code is checked out and the command starts on the host, then the answer:
`{"jsonrpc":"2.0","id":1,"result":{"exit":<code>}}` for a command that ran on the host, or
`{"result":{"run":"here","settled":<bool>}}` for one the shim runs itself, `settled` when a
command it starts in turn runs here too without asking: builds on hosts are off, or the host it
was meant for did not answer. A connection that drops before the answer stops the
build. No line passes 64 KiB either way (`LINE_CAP`): a line the command printed that would
pass the cap once written as JSON goes as several `out` lines (`chunks`), and the shim takes a longer reply line as onehand gone. Gone before the command started
(no `started`, no `out`), the shim runs the command here; gone after, it fails with exit 1
(`Unreached::Cut`) and never runs it a second time. The
process holds at most 256 lines the shim has yet to read (`ROUTE_BACKLOG`); past them the run
waits for the shim. Each run that ends, and each host's answer that changes its standing while the run goes
on, tells the app (`Incoming::Routed`), which redraws its windows, so the project page reads how
the host answered during a long build too.

## The MCP conversation

- **Tools only:** `initialize`, `ping`, `tools/list`, `tools/call`. Resources, prompts and other
  methods are answered `-32601`; a notification is not answered.
- **`initialize` decides who the connection is.** Without a token it is an outside client,
  refused (`-32001`, saying where the switch is) while outside control is off. A token
  (`_meta.onehand.session`) is refused as an unknown session until sessions are given tokens.
- **Asked on every message:** turning outside control off refuses the next `tools/list` or
  `tools/call` of a client already connected (`-32001`). A call before `initialize` is `-32002`.
- **A refusal the caller can act on is the tool's answer**, marked `isError`: an argument missing
  or of the wrong type, a project or task not found, a file outside the project on screen. An
  unknown tool is `-32602`; a malformed line `-32700`, and the conversation goes on.
- **A `project` argument** names a project of the window by its name, its own folder or one of
  its worktrees' folders (`control::pick_project`); named by a worktree's folder, a session starts
  in that worktree, on the project's row.
- **Where a call lands:** an outside program's in the window in front, or the first one; a
  session's in the window holding that session, about its own project (`control::calls::aim`). A
  call that arrives before the first window is up is held, and carried the moment that window
  registers (`instance::Arrivals`).

## The tools

| Tool | Input | Does | Answers |
|---|---|---|---|
| `list_projects` | none | the window's projects | `name — path — check: yes/no`, one per line, then ` — builds on: <hosts>` for a project with build hosts and ` — worktrees: <branch>, …` for one with worktrees |
| `list_agents` | none | the agents a session can be opened with | one name per line |
| `open_session` | `project`, `agent`, optional `prompt` | opens a session on the project with that agent, in the folder named, not shown; it appears in the rail, the person's own, beside any session already on the project; `prompt` is sent once the agent is up. A session's agent opens one the same way, counted under its cap | what it opened, or why not |
| `open_worker` | `project`, `agent`, `request`, optional `prompt` (with `turn`), `model`, `dirs` and `name`; `project` may also be a worktree's top level | for a session's agent only, never listed to an outside program: opens a worker, see *A worker* below | the worker's handle and what it runs with, or why not |
| `list_workflows` | none | the library's workflows | `id — name`; an unreadable file says why |
| `read_workflow` | `workflow` id | the workflow's file as TOML, a shipped one's too | the TOML, or why not |
| `save_workflow` | `toml` | `workflow::store::save_text_blocking`: read as a file is (a key onehand does not read refuses), checked as the editor's *Save* is, and refused when another workflow has its name. It goes over the person's own file with its `id`, else into a new file: a shipped workflow is copied, never changed. The library is read again | `Saved <name> as <id>, version <n>`, or every problem, in the editor's words |
| `start_workflow` | `project`, `workflow` id, `title`, optional `brief` | a new task through `task::submit`, as the launcher makes it: on the checkout or on a worktree cut first, as the workflow's place says; what blocks the launcher's *Run* blocks it, in the same words | `Task <id> started: <title>`, or `Task <id> queued: …`, or why not |
| `start_issue` | `project`, `issue` number, optional `workflow` id | the same, the brief being the issue: one of the project's own issues, as its Issues tab numbers them. A supervised task: nothing is said on the forge, and the brief names the issue (by its forge reference when the issue file is kept in step with a forge) without telling the agent it is alone. The task names the issue it was started on, and takes it first: refused with *#N is being worked by …* while other work holds it, starting nothing. Its task never marks the issue done when its run succeeds: that is a person's choice, ticked in *Start task…*. Without `workflow`, `builtin:issue`, *Work an issue* | as above |
| `list_tasks` | optional `project` | the tasks of the window's projects, or of one | `id — title — state — step — next: …`, the next actions as the Tasks page offers them |
| `stop_task` | `task` id | as the Tasks page's Stop, for a task of the window's projects | `Stopping <title>`, or why not |
| `open_file` | `path` | opens the file in the Workbench and shows the Workbench, without taking focus | what it opened, or why not |
| `list_issues` | optional `project` | the project's own open issues, as its Issues tab keeps them (a synced project's imported ones too); the calling session's project when none is named | `#<n> — <title> — <state>`, one per line, the state in the Issues views' words (*New*, *Ready*, *In progress*, *In review*) |
| `create_issue` | optional `project`, `title`, optional `body` | writes one issue into the project's own issue file, through the copy every view of it shares, so it shows in every window's views of the file as it lands; an open issue with the same title (case and spaces aside) is not written again. It takes no labels: the issue gets those of the calling session's schedule | `Wrote issue #<n>: …`, or `Issue #<n> is already open with that title` |
| `build_on_host` | optional `project`, `host`, `command` | runs `command` in the project's folder on one of its build hosts ([hosts.md](hosts.md#builds-on-a-host)), the calling session's project when none is named. It builds the project's own folder: an agent in a worktree of its own, or one whose own call would give up before a long build ends, runs `onehand --build` from its shell instead, and the tool's description says so. Answered when the command ends, so nothing else can be asked on that connection meanwhile | `exit <n>` or `did not finish`, whose `PATH` lacked the program, `brought back: <paths>`, then the last 200 lines printed; or why it could not build |
| `session_state` | `session`, a worker's handle | for a session's agent, about a worker it opened; never listed to an outside program | the worker's state, one fact per line; `link: closed` once it is gone; or why not |
| `send_prompt` | `session`, `text`, `turn`, optional `model` | for a session's agent, gives a worker it opened its next turn, on `model` when named; never listed to an outside program | `turn <n> accepted`, `turn <n> already sent`, or why not |
| `cancel_turn` | `session` | for a session's agent, cancels the turn a worker it opened runs, as the person's Stop does | `cancelling turn <n>`, or why not |
| `close_worker` | `session` | for a session's agent, closes a worker it opened, as the person's *Close session* does; never listed to an outside program | `closed`, or why not |
| `review_verdict` | `verdict`, `approve` or `send_back`; `note`, required for `send_back` | for a session's agent, never listed to an outside program and never a schedule's to give: ends the review its run asked of this session, during that review's turn. The verdict is held until the turn ends, and the last one given counts ([workflows.md](workflows.md)) | `Approved. The review ends when this turn does.`, `Sent back to <step>. The review ends when this turn does.`, or `No review is waiting on this session.` / `A send back needs a note saying what to change.` / `This review has no step to send the work back to.` / `` `verdict` must be approve or send_back `` |

- **A task a tool starts is driven off screen**: its session is in the
  rail (a schedule's that ends done leaves it, `docs/schedules.md`) and the task on the Tasks page,
  and nothing the person is looking at moves. Only its first
  drive: a Resume or Retry a person presses later shows, as theirs does. A person still sees the
  toasts the launcher's start shows (queued, over the cap).
- A project is named by its name or its path. A name two projects share is refused, naming both.
- **The tools reach only the projects whose sessions run on this machine.** A project on a host,
  or one offloaded to a host, is not listed, and a call naming it is refused with `<project> runs
  its sessions on a host; onehand's tools do not reach it yet`
  rather than said not to exist ([hosts.md](hosts.md)). A host session's agent is given no token.
- Every list answers at most 50 lines and ends `… and N more not listed` when it was cut.
- `open_file` takes an absolute path without `..`, inside the project on screen; another
  project's file is refused rather than switching projects under the person. It takes no line:
  the editor cannot go to one.

## Outside control

Settings ▸ Connections, *Outside control*: off by default, kept as `control.outside` in
`onehand.toml`. The section names the socket's path and says what a program may and may never do.
Turning it on or off holds at once, for clients already connected too; a write that fails puts
it back and says so.

## A session's agent

- **Every session's agent is given one MCP server**, in `session/new` and `session/load`: onehand
  itself, the stdio kind every ACP agent takes, as `onehand --mcp-proxy <socket> <token>`. `main`
  runs the proxy before the instance lock and exits when the socket closes; it carries the agent's
  lines to the socket and back, putting the session's token on `initialize` whatever the agent
  wrote there. No flag becomes a folder: `--mcp-proxy` takes exactly its two arguments.
- **A token per started agent.** It is minted when the agent is started, which for the warm
  adapter is before any session exists, and passed to the session that claims it; it goes with
  the session. A token no session holds yet is known and switched off, so an agent that starts its
  servers at `session/new` is connected, offered nothing, and told when that changes. A token
  whose session closed is refused as no such session. The token is on the proxy's command line,
  so another process of the same user can read it, as it can read the config.
- **The switch is the session's**, in the composer's `+` menu: *Agent controls onehand*, under
  a heading of its own, *This session*. Off by default, kept by the session through a restart of
  its agent and not saved, so a session reopened later starts off. While it is on, *Controls onehand* stands in the composer's status
  row; pressing it switches it off. A session the tools opened, or a run they started, starts
  off.
- **A set of tools.** Beside all and none, a session may stand with a set of tools by name: a
  schedule's task's sessions stand with the schedule's, copied onto the task, and an issue they
  write gets the schedule's labels. Only those tools are listed, and a call to any other is
  refused naming it, whatever asked for it. Switching the session on in the composer gives it all
  of them; switching it off goes back to the set. See [schedules.md](schedules.md). A review
  step's session stands with `review_verdict` added to its task's set, given before its agent
  starts, so an agent that lists its tools once lists it. A session given its set before it
  claimed its token, as the warm adapter's is, tells that token's connections once it claims it.
- **No reconnect.** While the switch is off, `tools/list` is empty and every `tools/call` is
  refused. Switching either way sends `notifications/tools/list_changed` to each of that session's
  connections; an agent that ignores it still cannot call anything while off.
- **A session's call lands in its own window.** `open_file` resolves a relative path against the
  session's project. `stop_task` refuses the task whose session is calling. A session's tools may
  have at most four sessions open at once, sessions and workers together; the fifth `open_session`
  or `open_worker` is refused, naming the four.

## A worker

What a session's agent opens with `open_worker`: a session that works a job for it, which it
follows and gives turns. A session the person should hold as their own is opened with
`open_session` instead, and none of the following holds for it. An outside program is never
offered `open_worker`, and `open_session` takes none of its further arguments.

- **Its name**: `name`, its spaces collapsed, not empty and at most 40 characters, says what
  the worker works on. It is the worker's title wherever it is listed and the answer's `name:`, saved as
  a rename is, and a rename by the person replaces it. Without one, the worker is named for its
  folder's last component, never for its prompt, which is the lead's instructions; that name is
  not saved, and *Reset title* comes back to it while the worker stays open.
- **The folder**: a project of the window, or the top level of a git worktree of a repository one
  of the window's projects belongs to. Every path is canonicalized first (symlinks resolved),
  and the repository is told by git's common directory, read the same way from the worktree and
  from each project, main checkout, linked worktree or a folder inside one. A folder inside a
  checkout is refused, naming the top level; any other folder, naming why. A worktree is its
  project's: one its project does not record yet is recorded as the worker's (`made_by = worker`),
  and the worker runs in it on the project's row, selecting nothing; a project not in the window
  comes in as a row added for the worker, never written to the workspace file.
- **What it may write besides its folder**, sent as ACP's `additionalDirectories` in
  `session/new`, `session/load` and `session/fork`: the repository's common git directory when
  the folder is a linked worktree, where its commits go, then each of `dirs`, absolute, existing
  and canonicalized, and never `/`, the home folder, the worker's folder or one inside it, or a
  folder holding it or the repository's main checkout. The first that fails refuses the call,
  naming it as given and as resolved. The answer names them. A session with any never takes the
  warm adapter, which opened its session without them, and a restart of its agent sends them again.
- **One worker per folder.** A folder a session of any window is open on, or one holding such a
  session's folder, is refused; a session's folder holding the worker's (a lead in the main
  checkout, its workers' worktrees beneath) is not. So is a folder a worker is opening or open
  on, or a folder inside it or holding it, which are the same files: it is reserved, by its canonical path, in the same update that checks it, until the open
  fails or the worker closes.
- **Nothing else working in it.** Every process of the user is read for one whose directory is in
  the folder (`/proc` on Linux, `lsof` elsewhere), leaving out onehand itself, everything it
  starts itself (its agents, whose sessions are checked by folder above, a `git status`, an
  editor) and its terminal's shells: an earlier run's worker,
  left by a crash, is what this finds. Any found refuses the
  open, naming each by pid and command; a process whose directory could not be read for any
  other reason than being gone, or than the system refusing it to its own user (a process it may
  not trace, such as `systemd --user` or `ssh-agent`, which an agent never is), refuses it as
  unknown, as does a process table that could not be read at all. Nothing is opened either way.
- An open that can no longer start (its window closed, its agent unknown) records nothing of its
  folder. One whose agent fails once started has already recorded its worktree in its project: the
  checkout is on disk, and the project lists it as the worker's.
- A worker whose window closed holds its folder no longer: the next open lets it go.
- A worker the person closes takes its project's row with it when that row was added for it and
  holds nothing else; the worktree stays on disk, recorded in its project.
- The checks read git, the file system and the process table off the UI thread.
- **The answer comes once the worker is up**, within 120 seconds of the call: its agent connected,
  put in its mode and on its model one pick at a time, each answered, then its prompt accepted.
  - **The mode** is not the lead's to name: it is what the worker's agent is known to need to
    edit without a person granting each change (its preset's `worker_mode`), else the agent's
    own.
  - **The model**, when named, is a value of the agent's model option. An agent that offers no
    model option, or not that value, refuses the open, naming what it offers; one that refuses
    the pick does too. A worker never runs on another model.
  - A `prompt` needs a `turn`, the caller's number for it, and a `turn` needs a prompt.
- **What it answers**, one fact per line: `session:` the handle, `w-` and 32 hex digits, minted
  when the worker's session starts and the worker's for good: it names the same worker in every
  run, whatever uid its session has then; `name:` as the rail shows it; `project:` its project's
  name, when the window holds it; `folder:` the folder it runs in;
  `mode:` and `model:` in force, or *the agent's own*; `dirs:` or *none*; and `turn: <n>
  accepted` with a prompt, which means the agent was handed it, nothing more.
- **`request` is the caller's id for the open**, per lead and for this run of the app; a lead
  retrying an open across a restart opens afresh. The same
  id with the same arguments, while the open runs, answers that it is still opening; once it
  answered, the same answer again; once it failed, it opens afresh. The same id with other
  arguments is refused. Nothing is opened, sent or counted under the cap twice.
- **A failure leaves nothing behind and touches nothing else**: past the 120 seconds, an agent
  that never came up, a mode or model refused, a prompt not taken. Only the open's own session is
  closed, ending its agent; its project goes only if the open added it and no session is left on
  it; its folder, its place under the cap and its request id are freed; the answer says why.
- **`session_state`** reads a worker the caller opened, one fact per line, each from core's own
  facts rather than the rail's single mark:
  - `link`: `connecting`, `connected` or `lost`; once the worker's session is gone the whole
    answer is `link: closed`, the one line that proves it stopped, since closing a session ends
    its agent, with `why:` on a second line for a worker that did not come back with its lead.
  - `turn`: `none`, `running`, `failed: <its words>`, `cancelled` (a person's Stop is not a
    failure), `lost with the link` (cut off, so how it ended is not known) or `ended`.
  - `waiting`: the permissions and questions parked, which only a person answers, or `none`.
  - `activity`: `running:` with the turn, background work by name, subagents and the agent
    working by itself; `none reported`; or `unknown` while the link is not connected, since a
    lost link clears what onehand held. `none reported` is enough to send the next turn, never
    proof the agent stopped.
  - `held by`: `person` once a prompt of theirs has gone to the agent, else `lead`; a restart of
    the worker's agent keeps the count it is read from, and a restart of the app keeps the hold
    itself.
  - `turns`: the lead's last turn number, `ended` once it is over, the link up and the lead still
    holding the worker, else `not yet ended`.
  - `mode`, `model`, `dirs`, as in force.

  A handle in the shape earlier builds gave, `<run>-<uid>`, is refused as an earlier run's.
  Anything that is not the caller's own worker, open or closed, or a handle that never was one,
  gets the same refusal, so a lead learns nothing of sessions that are not its own.
- **`send_prompt`** gives the caller's worker its next turn, and is checked in this order:
  refused once the person holds the worker; the same turn and text again answers `turn <n>
  already sent` and sends nothing, even while that turn still runs, so a lost answer can be
  retried; the same turn with other text, or a turn below the last sent, is refused; then
  refused, not queued, while a turn runs, while connecting or once the link is lost, in the
  composer's own words. `turn <n> accepted` means the agent was handed it, nothing more.
  - **`model`**, when named, is a value of the worker's model option, picked as the composer
    picks it, after the checks above, so a retried turn picks nothing. The turn goes once the
    pick is answered and that model is in force: an agent that offers no model option, or not
    that value, or refuses the pick, refuses the turn, naming what it offers, and nothing is
    sent; a pick not answered within 120 seconds refuses it too. While the pick is under way,
    another `send_prompt` is refused, the same turn and text again told it is waiting; the turn
    is checked once more before it goes, and the lead closing or its tools switched off refuses
    it. The model stays in force for
    the worker's next turns, since it is the session's own setting, and `session_state`'s
    `model:` says it.
- **`cancel_turn`** cancels the turn the caller's worker runs, as the person's Stop does. It is
  refused while a permission or a question waits, which only a person answers, while the person
  holds the worker, and with no turn running; it answers no card. `cancelling turn <n>` means the
  cancel was sent; `session_state` says when the turn is over.
- **`close_worker`** closes the caller's worker as the person's *Close session* does: its session
  and its agent end, its conversation and its worktree stay, its project goes when it was added
  for the worker and holds nothing else, and its folder and its place under the cap are freed.
  It is refused while the person holds the worker, while a permission or a question waits on a
  person, and while a turn runs (`cancel_turn` first, then close once `session_state` says the
  turn is over). It answers `closed`, and so does a worker already closed, so a retry is
  harmless; its handle reads `link: closed` from then on.
- ***Give back to the lead***, in the worker's header, is offered while the person holds
  the worker and its lead is open and switched on: it counts every prompt the person sent as the
  lead's, so the lead holds it again. Nothing is sent, nothing said in the transcript; the lead
  learns of it through `session_state`. With no such lead the worker stays the person's.
- **What the person sees**: a worker, from the moment its session starts opening, is listed in the
  rail under its lead and shown in the pane as any session, its header naming the lead
  (`docs/screens.md`); a lead closed or lost lets its workers go back under their own
  project, the person's to work with or close until a closed lead's conversation takes them back.
- **The lead is asked about at every step**, and its closing or being switched off wakes the open
  at once. A lead that went while its worker was opening abandons the open: it fails as above,
  its prompt never sent. A person watching a worker whose open failed is put back on what is
  active.
- **The person closing a lead asks first** while it leads workers, opening or open, whatever runs:
  the question names each worker, with *waiting on you* or *a turn is running* beside one whose
  close would stop that, and its row's menu reads *Close session…*. *Close all*, which Enter
  answers, closes every worker as the person's *Close session* does,
  then the lead; *Close the lead only* closes the lead alone, releasing its workers.
- **A lead closed alone releases its workers**: they stay open, listed under their own project,
  the person's to prompt or close, and their relation stays the lead's, unusable and still kept
  beside its conversation, so the conversation opened again takes them back (*Coming back*). A lead
  whose conversation was never written yet has nothing to take them back from: its workers end
  with it, their handles answering `link: closed` with `why: its lead was closed`. A worker
  still coming back as its lead closes is not opened, and stays kept for the next time.
- **A lead lost** drops its relations: its workers stay open, owned by nobody, and
  are the person's to close. Switched off, a lead abandons its opens in progress, though not its
  workers coming back; its open workers keep their relation, unusable until it is switched on
  again. The cap of four counts workers still
  open, the ones opening included; one that failed to open gives its place back.
- **What a lead holds is kept beside its conversation**, in `workers.json` in the lead's
  conversation directory, so it moves and is deleted with that conversation: for each worker the
  lead still holds, in the order they opened and once its conversation is known, its handle,
  conversation, agent, folder, `dirs`, name, the lead's last turn number and text, whether the
  person holds it, and whether the lead's last turn had not been seen to end; and the handles of the 64 workers that ended last. It is written whenever any of it
  changes, through the one atomic write, off the UI thread. A file that cannot be read keeps
  nothing, and the next write replaces it. The request ids and the worker's transient project
  last as long as the run of the app. A clean quit ends every worker with its agent's process
  group; a crash may leave one working, which the coming back finds through the process reading
  above.
- **What ends a kept worker.** Quitting the app or closing the window keeps every worker, and so
  does the person closing the lead alone, which releases them. A worker closed by the person, a
  released one included, or by the lead ends its entry; a released lead left with no worker writes
  its file a last time. An ended worker's handle keeps answering `link: closed` to its lead in later
  runs. A session that leads no worker and goes on another conversation (*Resume in this
  session…*) leaves the ended ones with the conversation they ended in.
- **Coming back.** When a session opens a lead's conversation, from the history, the project
  page or *Resume in this session…*, each worker its closing released and still open is that
  session's worker again at once, in whatever window it is open, as it stands rather than as the
  file has it: listed under it in that window (a row of its own in another), its relation, its
  hold and its ended workers' handles the new session's, counted under its cap. A released worker
  whose window closed since is not open, and comes back as below.
  Every other worker kept there comes back as a worker of that
  session, in the order kept, through the checks an open runs: its folder resolved again off the
  UI thread, refused when a session of any window or a process works in it or another worker
  holds it, reserved again, and counted under the cap. A folder that is no project of the window
  comes back as a transient project, selecting nothing. It resumes its own conversation, on the
  `dirs` it had, and keeps its relation: the handle the lead already holds, the lead's last turn,
  and who holds it. It comes back idle: its agent connects only once it is shown or its lead
  calls a tool on it, and until then `session_state` reads `link: connecting` and `send_prompt`
  is refused in the composer's connecting words; the lead calls again. A turn that was running
  at quit reads `lost with the link`. It needs its lead open, not its lead's tools switched on,
  which every new run leaves off until the person switches them on. A worker that cannot come
  back (its folder or its conversation gone, its agent no longer in the agent list, its folder
  held) is not opened: its entry ends, and its handle answers `link: closed` with `why:` saying
  so. The person sees only its absence from the rail.
- **One lead conversation, one session.** *Resume in this session…* is refused while the session
  leads workers, so two leads' workers are never merged past the cap; and a conversation a
  session of any window already has open is not opened again, the history marking it
  *already open*. Each is said in a toast.
