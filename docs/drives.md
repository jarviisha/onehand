# Drives and carriers

How onehand keeps what it does apart from how it is drawn. The model says what is true; a
**drive** decides what happens next; a **carrier** carries that out in one front end; the UI
draws. A new front end rewrites its UI and its carriers, and keeps every drive, the model and
their tests.

This is the standard all code follows: rules and what happens next both live in core, with no
exceptions. It replaced an older rule that moved logic to core only when two call sites shared
it, a second front end could need it, or it wanted a test without a GUI. The code written before
it has been moved; what a front end still keeps, and why, is in
[known-gaps.md](known-gaps.md).

## The layers

| Layer | Where | Knows | Must not know |
|---|---|---|---|
| Model | `crates/core` | itself | anything above it, the clock, I/O |
| Drive | `crates/core`, beside its model | the model | I/O, threads, timers, a runtime, GPUI |
| Carrier | each front end (GPUI's are in `crates/app`) | drives, the front end | what happens next |
| UI | `crates/app`, `crates/ui`, the Workbench modes' views | everything below, to read | the order of anything |

The drives so far:

| Drive | What it decides | Its carrier |
|---|---|---|
| `onehand_core::chat::drive::SessionDrive` | one session | `ChatSession` (`crates/app/src/chat/session.rs`) |
| `onehand_core::task::drive::RunDrive` | one run, and the lane each of its sessions speaks for (`Lane`, a step's own session or the run's), asking for room at a limited step and leaving it (`AskRoom`, `LeaveRoom`; `RoomGiven` comes back) | `crates/app/src/task/carrier.rs` |
| `onehand_core::task::tasks::TasksDrive` | every task, the place each works in and the room at each limited step (`RoomKey`) | the `Tasks` global (`crates/app/src/task.rs`, `task/place.rs`) |
| `onehand_core::schedule::drive::ScheduleDrive` | the clock schedules run by | the clock in `crates/app/src/schedules.rs` |
| `onehand_core::host::drive::HostDrive` | one attach per host, what is known of each, the waits on a busy or lost host | `crates/app/src/hosts.rs`, its drive held on `Shared`, the attach run by `onehand_io::host` |
| `onehand_core::host::offload::drive::OffloadDrive` | every offloaded folder: who holds its code, its moves, the poll, a branch's updates | `crates/app/src/offload.rs`, its drive held in the `Offloads` global |
| `onehand_core::remote::drive::RemoteDrive` | the remote bridge: a line or a press from a chat, what it asks of a session (`remote::link`), what is said back, whether the person is away | `crates/app/src/remote.rs`, its drive held on `Shared`, the channel run by `onehand_io::remote` |
| `onehand_core::control::drive::ControlDrive` | onehand's tools: tokens and standing, each session's switch and grant, the cap, a worker's open, a lead's relation with its workers and what it keeps of them and in which folder, a worker coming back, a lead's turn from its call to its answer, on a named model or not, whether a session may go on another conversation; where each call goes is `control::calls::aim` | `crates/app/src/control.rs`, `control/workers.rs`, `control/keeping.rs`, the chat pane for its refusals (`chat/pane/history.rs`, `chat/pane/sessions.rs`), its drive held in one process lock, the socket served by `onehand_io::socket` |
| `onehand_core::config::drive::SettingsDrive` | the agents, the appearance, outside control's save, what each agent offers and its check, an agent's *Test* | `crates/app/src/saves.rs`, its drive held on `Shared` |
| `onehand_core::issues::drive::FileDrive` | one issues file: its read, a change shown before its write (a view's, or one written from outside the views: a tool's issue, a session's note, a run's), when it syncs with its forge and its clock while a view is on it, an issue sent there | `IssuesFile` (`crates/issues/src/view/store.rs`), one per file for the process, reached from outside the views by `onehand_issues::write` |
| `onehand_core::workspace::WorkspaceDrive` | one window's workspace: its projects, where each session sits and what goes with it, what a new session starts on and which host session each watches, a conversation asked for again, what a start finds to start on, the selection, the workspace file and what a failed write puts back, each project's `git status` | `crates/app/src/shell/carry.rs`, its drive held per window on the `Shell` |
| `onehand_core::project::ProjectsDrive` | every project onehand keeps, for every window: a folder placed in a project or as one of its own, a worktree recorded, a rename, the check command, the build hosts, each folder's offload, the project files' writes and what a failed one puts back | `crates/app/src/projects.rs`, its drive held on `Shared`, each change told to every window holding the project (`WorkspaceDrive::told`) |
| `onehand_core::board::drive::BoardDrive` | every project's board: making it, taking it away and a copy of a column's workflow put in its place (`bind`, `unbind`, `bind_copy`), its team (`set_team`), its columns (`add_column`, `edit_column`, `move_column`, `remove_column`), where an issue stands (`place`, `remove`), a start on a press (`start`), a look (`look`): the places it gives extends waiting, what moves on, starts and is dropped, an issue's start under way until it lands (`starting`), every issue entering Done said once (`Effect::EnteredDone`), which the carrier writes as `Change::BoardDone`, the issues file deciding whether it closes as *Done* or waits at *In review* for its forge; a run's end and the tasks read at boot taken in (`Input::Ended`, `Input::TasksRead`), the tasks the boards hold (`held`, said as `Effect::Held`) and the column holding a task (`column_holding`); the board files' writes and what a failed one puts back | `crates/app/src/board.rs`, its drive held on `Shared`, which reads the issues and what the tasks say beside them (`Facts`), starts the tasks and their next runs (`TasksDrive::next_run`), tells the tasks what the boards hold (`TasksDrive::set_held`), and redraws the windows holding the project |
| `onehand_core::workspace::page_starts::PageStarts` | one window's sends from its project pages: whether a send is taken (the page on screen, one at a time), what the page says while it is under way, and what a new session's agent coming up or not comes to (shown, or closed with the page saying why), and a waiting session closed freeing its page | `crates/app/src/shell/page_start.rs`, held per window on the `Shell`, which keeps the subscriptions to each session's link |
| `onehand_core::host::waits::WindowWaits` | one window's share of its hosts' waits: what waits there on each host, and what a wait's end comes to there; a model whose commands answer what lands, with no effects of its own | `crates/app/src/shell/host_project.rs`, held per window on the `Shell`, which keeps the listening |
| `onehand_core::editor::drive::EditorDrive` | one Workbench's open files: a read landing as a tab, a save and the one asked while it runs, a conflict, a locked folder, a close that would lose edits | `EditorView` (`crates/editor/src/view.rs`), one per mode |
| `onehand_core::claude_plugins::drive::PluginsDrive` | one Plugins mode: when its list is read, one change at a time, a refusal said in its project, what the agent on screen has not loaded | `PluginsView` (`crates/claude-plugins/src/view.rs`), one per mode |
| `onehand_core::connector::accounts::AccountsDrive` | who each connector acts as, as last asked, and whether a check is under way | `crates/app/src/accounts.rs`, its drive held in the `Accounts` global |
| `onehand_core::config::recents::RecentsDrive` | the list of every workspace onehand keeps: read from their folders at launch, a workspace opened, renamed, made or deleted, and the order's write (which one a launch opens is `workspace::launch_blocking`'s, a blocking read beside it) | `crates/app/src/shell/storage.rs`, its drive held on `Shared` |
| `onehand_core::instance::Arrivals` | what reaches the socket before the first window, held until it registers; a model whose commands answer what is carried, as `WindowWaits` is | `crates/app/src/instance.rs`, held in a global beside the socket |
| `onehand_core::workbench::Showing` | which Workbench mode shows: after a switch of project, for a file opened, for a mode picked, and none other while the panel refuses; a model whose commands answer the place that came to show, with no effects of its own | `Workbench` (`crates/app/src/workbench/panel.rs`), one per panel, which holds the modes and tells the one that came to show |

## Rules

### 1. Every change to application state goes through a drive

There are no exceptions, not even for a change that only forwards to the model and answers no
effects. An exception list is a judgement every contributor makes differently, and a feature
that is pure today and gains I/O tomorrow changes inside its drive while its callers stay.

Telling is a session's too: which of its signals is news, the badge on its row and where the news
is said are `SessionDrive`'s, which asks where the person is (`Effect::Look`) and is answered at
once (`Input::Seen`).

A front end has no way around this rule for a session: `SessionDrive` hands out no mutable
`Chat`, and the app changes a session only through the drive's methods. Inside core no drive
changes another drive's model either (rule 10).

### 2. Reads go to the model

A drive derefs to its model (`SessionDrive` to `Chat`) and re-exports no getters. A getter
that only forwards buys nothing, and hundreds of them would bury the drive.

### 3. Application state and view state are told apart by what they mean

**Application state** is a fact about the work: what onehand does, what an agent receives, how
something ends, what any entry point reads as true. **View state** is how one viewer looks at
that work. Ask, in order:

1. Does changing it change what onehand does: a prompt sent, a step woken, a file written, an
   outcome, something told to a person? Then it is application state.
2. Must two front ends showing the same session at once agree on it? Then it is application
   state. Two windows may scroll one transcript differently, so a scroll position is view state.
3. Who sets it, a rule or the viewer's act of looking? A rule's value is application state;
   focus, what is on screen and what is open are view state.

**Persistence is a separate axis.**
- View state may be kept across restarts, in the front end's own store, which no drive reads.
- Application state may live in memory only, as a turn running or a card waiting does.

**A view fact that behaviour depends on enters as an input.** The UI keeps owning it, and the
drive is told it. For example, whether the composer still holds the words a prompt was sent
with comes back with the code send's answer (`Input::CodeSent { still }`). The drive never keeps
view state of its own.

| Application state | View state |
|---|---|
| a queued prompt, a card and its answer, a setting, a session's name, a run's step, the agent's picks | which sections, turns, tools and thoughts are open; scroll positions; focus; parsed markdown and decoded images |

### 4. The shape of a drive

```rust
// Commands, from the UI, the remote bridge, onehand's tools or another drive's link: methods.
fn prompt(&mut self, text: &str, staged: &[StagedAttachment], origin: Origin, code: Code, now: Now)
    -> (Intake, Vec<Effect>);
fn stop(&mut self) -> Vec<Effect>;
// What the world reports back: one `Input` enum.
fn handle(&mut self, input: Input, now: Now) -> Vec<Effect>;
// A stream, one event at a time, and the end of the batch it came in.
fn apply(&mut self, event: AcpEvent, now: Now) -> (Vec<Effect>, Next);
fn end_batch(&mut self) -> Vec<Effect>;
```

- **Commands are methods.** A command returns what its caller needs at once (an `Intake`) and
  effects for the rest. Who sent it is an argument (`Origin`), and what differs by sender is
  one table inside the drive, not a copy at each caller.
- **Reports are an `Input`.** The answers to effects come back through `handle`, and so do
  timers and a stream's end. Replaying a recorded sequence of inputs gives the same effects.
- **A stream is folded one event at a time.** Where a batch may end is behaviour, so `apply`
  answers it (`Next`); how many events a batch takes at most is the carrier's cap.
- **Effects are ordered.** "Do A, then B once A answers" is A now, and B on A's input.
- **A drive never reads the clock.** A wait is an `Arm` effect answered by an `Elapsed` input,
  and what may stamp or time something is told the time, in one shape for every drive
  (`onehand_core::Now`: the wall clock's seconds and an instant), which the carrier reads with
  `Now::read`. Its model reads no clock either (rule 12). What a drive names a new thing by is
  handed in the same way, never minted inside: an Editor tab's id comes with the read's answer
  (`Input::Read { uid }`), a task's with the command that makes it.
- **Our own enums are matched whole.** A drive, a link and their tests name every variant of an
  enum this workspace declares, with no `_`, `other` or binding arm, `matches!`, `if let` or
  `let … else` that lets the rest through: a variant added later is then a compile error at every
  place that has to decide about it. A router that hands the rest on lists what it hands on. A
  read that many places share is matched whole once, beside its enum (`AcpEvent::ends_stream`).
- `Effect` and `Input` need not be `Clone` or `PartialEq`; tests compare what they need.

### 5. A late answer is handled as its effect declares

An answer can arrive after the drive has moved on, and the act it answers may still have
happened: a save may have written, code may be on its host, a command may still be running.
Each effect that is answered declares, in its own doc, which of these its late answer gets:

| Late answer | When | Example |
|---|---|---|
| **Drop** | the act left nothing behind | the quiet wait, superseded by a later one (`Arm`/`Elapsed`) |
| **Record** | the act happened and must be known | a save that failed is handed back to the next; code that went up is up |
| **Clean up** | the act left a resource nobody holds | a temporary file, a started process |
| **Await** | something stays held until the act ends | a command called off frees its place only when it exits |

- Only a *drop* answer needs a token to tell it apart: a *record* answer carries what it is
  about.
- Calling an act off is its own effect, and never stands in for the answer that says it is over.
- Closing honours the answers still on their way. A session closed while a save is in flight
  cannot wait for it, since its drive goes with it; so it writes the whole transcript instead,
  and the store drops the lines of any save built before that write lands. Restarting a session
  with a save in flight does the same: the snapshot handed on says so, and the session that
  carries on writes the whole transcript at its first save.

### 6. A failure is an input

Every effect that can fail is answered with a `Result`. What a person is told about a failure is a signal the
drive gives (`Signal::SaveFailed`, `Signal::CodeFailed`), said once at the edge of a run of
failures; the words and where they appear are the front end's.

### 7. A carrier carries out, and decides nothing

A carrier does these things, and nothing else:
- holds its drive;
- pumps a stream into it;
- carries out its effects in order;
- reports each result back;
- defers what would update another entity, or one already being updated.

An `if` about what happens next in a carrier is a rule in the wrong place.

A drive's effects may need more than one part of a front end. `SendCode` needs the composer and
the window, which the session entity does not have. So the session's carrier keeps its drive
private and changes it only through its own commands: `ChatSession::drive` gives the drive a
command and carries out everything it says, and the three commands whose answer is partly the
pane's (`prompt`, `code_sent`, `seen`) carry the rest out too and hand the pane's share back as
a type of its own, which the compiler warns a caller about when it is thrown away. A caller that has to carry the
effects after an update of its own borrows the drive with `lend` and settles what it owes after.
Whichever part carries an effect, it is carried exactly once.

### 8. The compiler holds the rule

A model's methods that change application state are `pub(crate)`, so only drives in core can
call them, and core exports drives and the model's read side. A call from the app to
`Chat::submit` does not compile, and `dead_code` finds a mutator no drive uses.

Built for `Chat`, `Task`, the task queue and the workflow engine's `Run`: every method that
changes them is `pub(crate)`, and `Task`'s fields are `pub(crate)` behind read accessors: every
task is built in core, and a test that sets one up reaches its fields through the
`test-support` feature. The clock, hosts and offloaded projects keep their state in their drives' private fields; an offloaded folder's
entry is read through its drive, never handed out to change. The remote bridge's chats, the tools'
state and the settings are kept in their drives too, and so is each window's workspace tree, whose
mutators are `pub(crate)` and which `WorkspaceDrive` derefs to without `DerefMut`, and what is
shown of an issues file, which `FileDrive` derefs to; `Issues`' mutators and `LocalIssue`'s
fields are `pub(crate)`, the fields behind read accessors, and every change to the file is a
`Change`, written by its drive. `Chats`' mutators are `pub(crate)`, the tools'
state is private to `ControlDrive`, and `SettingsDrive` derefs to its settings without `DerefMut`, as `RecentsDrive` does to the recents, whose mutators are `pub(crate)`. A Workbench's open files are
`EditorDrive`'s, which derefs to them, and `RootEditors`' fields are `pub(crate)`; the Plugins
mode's state is private to `PluginsDrive`, and what each connector said of its account to
`AccountsDrive`.
A schedule is the file's data, and
what the clock or a switch writes onto it is decided by core's functions the carrier runs in its
writer (`schedule::merge_looked`, `schedule::switch`). A model a drive takes over later makes its
mutators `pub(crate)` in the same change.

No guard backs this up yet: a guard is added once the same mistake has been made in several
places, as every guard in `crates/app/src/guards.rs` was.

### 9. A drive sits beside its model

`SessionDrive` is `core/src/chat/drive.rs`; a run's drive is `core/src/task/drive.rs`, the
tasks' `core/src/task/tasks.rs`, the clock's
`core/src/schedule/drive.rs`, hosts' `core/src/host/drive.rs` and offloaded projects'
`core/src/host/offload/drive.rs`, the remote bridge's `core/src/remote/drive.rs`, the tools'
`core/src/control/drive.rs`, the settings' `core/src/config/drive.rs`, the recents'
`core/src/config/recents.rs`, a window's workspace
`core/src/workspace/drive.rs`, an issues file's `core/src/issues/drive.rs`, the Editor's
`core/src/editor/drive.rs`, and the Plugins mode's `core/src/claude_plugins/drive.rs`; which Workbench mode shows is
`core/src/workbench.rs`, beside the modes' contract. The
repository is cut by feature, and there is no `application/` folder to split each feature in
two.

### 10. Drives meet in a link

A drive never holds another. Where one drive's effects become another's commands, and one's
signals another's inputs, is behaviour too. So it is a GUI-free module of core tested with the
real drives on both sides, as `task::drive::link` joins a run and its session (`Joined`, the only
way a front end gives a run a command: it makes what the run asks of its session there, its picks,
its notes, its prompt and its cancel, and tells the run of a prompt not taken, in the same call),
and `task::tasks::link` a run and its task. A start off screen's project is kept in its window's workspace by
`task::tasks::link::keep`, which the window lends its `WorkspaceDrive` for. The note a session
working an issue by hand owes it once its conversation is named is `issues::link::TakenUp`'s,
which reads the session's `Chat` and answers the `Change` its file's drive writes. What a task's
work owes its issue is `issues::link`'s too: the hold a start takes (`take_for`), the report a
run's end makes (`owed_by_end`), the hold a failed start or a dismissal gives back (`give_back`)
and what a cut-off write left owed at boot (`owed_at_boot`), each a `Change` naming the task and
run by their ids alone. Its carrier is `crates/app/src/holds.rs`: a start waits for its take's
answer, and the rest (`Signal::IssueEnded`, `Signal::IssueLetGo`, the boot's) is written through
`onehand_issues::write` in the order said and left. A drive that reads
the tasks reads them with the runs under way through `task::tasks::link::Seen`, which says what
each task is doing. Which of a session's signals checks an offloaded
project's code is `OffloadDrive::session_said`'s, and how a host stands, the offload poll is
told as it comes round (`HostSeen`). Outside control's value is the tools' drive's and its save
the settings', joined in `control::link`. What a board asks of drives with other owners, an extend given its place (a run's) and an issue
closed (its file's), its carrier carries as their commands (`task::give_place`,
`onehand_issues::write`); a start, a next run and the tasks it holds it carries to `TasksDrive`
(`control::start_task_as`, `TasksDrive::next_run`, `TasksDrive::set_held`), where a start or a
next run landed answered back as `Input::Landed`. A GPUI subscriber
that routes between drives is a rule in the wrong place.

Whole flows are tested across their links in `task::flows`, with every drive real and a harness
playing the front end, each effect carried once by core's own blocking bodies on a scratch
repository: a schedule's task from its look through its run and session to its end. An effect the flows are
not built to reach (a command, the forge) fails the
harness, so a flow that starts reaching one is noticed; one with nothing to carry out in a flow (a
write of no consequence there, a clock, a redraw) is passed over.

**A drive reads another drive's model, and never changes it.** The run's drive reads its
session's `Chat` and decides the mode and the settings picks to put in force; it keeps them, and
the link makes each through `SessionDrive::pick` before anything else reaches the run. A run's
commands are `pub(crate)`, so a front end cannot call its drive without the link; joining it with
the session it runs on is still the carrier's to get right.

### 11. Every carrier is tested against its contract

A few tests per carrier, with a fake source of events, and GPUI's test context where the carrier
is GPUI's (`ChatSession`'s are in `crates/app/src/chat/session/tests.rs`). They check that:
- effects run in the order given, each exactly once;
- every failure reaches the drive, and none is swallowed;
- each late answer gets the handling its effect declares;
- after a session closes, nothing of it stays running and no effect runs for it;
- deferred work runs after the update that asked for it, never inside it.

Not built yet for every carrier or every check. `ChatSession`'s tests hold order and exactly once,
requests reaching the agent in order, a failed save reaching the drive, the quiet wait and its
cancel at the stream's end, a close with a save in flight and a wait armed, and a watch ended by
its host's lost connection said as out of reach, one taken by another machine ended. The pane's
half of it (`crates/app/src/chat/pane/offload_send/tests.rs`, the send itself stood in for) holds
the code asked for once, the prompt going once from the composer after it and not when it was
rewritten meanwhile, a failed send and code no longer here to send reaching the drive, and a late answer sending
nothing. The run's and
the tasks' carriers' tests (`crates/app/src/task/tests.rs`) hold a run's prompt going once, its
failed writes reaching its drive and said once, a session closed under a run leaving nothing
listening, a finished run hearing nothing more, the place held while a cancelled turn drains, a
Stop before a command starts, a dismiss put back when its write fails, a worktree's removal
landing with its task after its window closed, and (`crates/app/src/task/tests/forge.rs`, against a forge that
records what it is asked) a run's push, pull request look, open and read back reaching the forge
once and in order, a refused push reaching its drive and opening nothing, a forge not built in
said, its status checks looked at each time the clock comes round and not a second before, a draft taken
out of draft once they pass, and a failing one's log read once and sent back to the agent; on a real shell (`crates/app/src/shell/rig.rs`), a
check's retry running it again at once and a tool's task coming up off screen. On a real issues
file (`crates/app/src/task/tests/hold.rs`), they hold a run on an issue ended done letting it go
*In review*, one taken over leaving it to the session's conversation, and a dismissed task giving
it back. Hosts' carrier
(`crates/app/src/hosts/tests.rs`) holds a wait's end reaching every listener once and the last
listener going ending the wait and its clock; offloaded projects'
(`crates/app/src/offload/tests.rs`) an errand's answer landing once, the poll's clock coming round
and armed again, an answer reaching its asker once, a late answer for a folder let go landing on
nothing, and keeping a kept folder again telling nobody, so the window's observer settles.
The clock's (`crates/app/src/schedules/tests.rs`)
its first look after its wait, a file it cannot read said, a look that moves nothing writing
nothing, and a failed switch put back. The remote bridge's carrier (`crates/app/src/remote/tests.rs`) holds a line answered once, a
session no window holds said gone, a scan landing once off the UI thread and nothing told after the
channel ends; the tools' (`crates/app/src/control/tests.rs`) a switch told to each connection
once, after the call, an open's deadline coming round on the clock, and a call landing in the
window in front or in its session's with another window in front, and
(`control/workers/tests.rs`, its agents played over a channel) a worker's open carried through a
window: its start, watch and first prompt, and a window closed before its start, with its lead or
apart from it; the settings' (`crates/app/src/saves/tests.rs`) a write landing
once, a failed appearance put back, the agent list kept, and an agent check's probe answered once
or failing after its wait, against a channel; the recents'
(`crates/app/src/shell/storage/tests.rs`) a deleted workspace's folder gone once its window has
closed, and the list without it; the holds' (`crates/app/src/holds/tests.rs`, on a real issues
file) the first taker holding and other work refused, and the boot reporting a cut-off end once,
letting go a hold of a task no longer kept but not one taken since the boot began, taking
nothing and writing nothing the second time,
with a board run's report written before the board's *Done* for the same end
(`crates/app/src/board/tests.rs`); a second launch's (`crates/app/src/instance.rs`) what arrives before
the first window carried once it registers, in order; the workspace's (`crates/app/src/shell/carry/tests.rs`, on a real `Shell`) a burst
written once after its wait, a failed write put back on screen and in its field, a window closing
writing the burst still waiting, and a run's session ended leaving no agent and no project; an
issues file's (`crates/issues/src/view/store/tests.rs`) one file for every view, read once, a
write landing once with its answer reaching the drive and its maker, one written from outside the
views answering its maker once after the update that landed it, with no view holding the file too,
a view's write after it still the newest, and the file's clock syncing it once five minutes after
its last sync, however many views are on it, and no longer once none is; the Issues views' reads
of the work (`crates/issues/src/view/reads/tests.rs`, against core's fake connector under its
`test-support` feature) a pull request read landing once for its work and never for another
issue, and the page's list read with what a cut list missed looked up; the Workbench's
(`crates/app/src/workbench/panel/tests.rs`) the mode that comes to show after a switch, for a file
opened and for a pick, told once; the Editor's
(`crates/editor/src/view/tests.rs`) a read building one buffer, a write going through the disk its
buffer was read from, a failure said once, and a save asked while one writes running after it with
the text typed since; the Plugins mode's (`crates/claude-plugins/src/view/tests.rs`, against a
`claude` of its own) one change at a time, what went through counted, and a refusal said only in
its project. Still untested: `SaveTitle` (written on the ordered writer's own thread, which
GPUI's test scheduler does not wait for), deferred work but that teardown, a command called off while it runs (the test scheduler runs it to its end before a
Stop can reach it), a host's real attach, which runs on a runtime GPUI's test
scheduler does not drive, and so a project page on a host letting go of its wait as it is listed
again (the window's waits are tested let go of as a session closes or restarts, as a page is
left, and as the form is put away or adds its project, in
`crates/app/src/shell/host_project/tests.rs`). A window's waits let go of as a past conversation
is picked in a session's place are tested by hand: the rig's host has no wait of its own, so the
listener ends by itself as soon as the conversation's read is let run, and a test of it passes
whether the waits are let go of or not. The issue work's note is
not tested on a real shell, as the rig's agents cannot name a conversation; its rule is
tested in core. The flows' harness drives a task in the shell's order (`Flow::drive`)
rather than through the shell, which needs a window; and the flows do not reach a check, a command step, the forge steps, a session's own saves or its
telling, each held by its drive's tests.

### 12. A model does no I/O and reads no clock

A model changes itself and answers; it sends nothing, writes nothing, and is told the time rather
than reading it. `Chat` queues what is to go to its agent, which its drive hands on as
`Effect::Request`, and stamps and times by the `Now` its drive was told; a run stamps its moves
and its visits with the time each move is made at, which the run's and the tasks' drives pass on. One thing in it still
does I/O: the save its drop writes when a session closes, synchronously, on the thread that
drops it.

## A new feature

Before any GPUI code is written:

1. Name the application state the feature adds, and check it against rule 3.
2. Pick the drive it belongs to, or add one beside its model.
3. Write its commands, inputs and effects in core, and their tests. Declare each answered
   effect's late answer (rule 5).
4. Carry out its effects in a carrier, add no rule there, and give the carrier its contract
   tests (rule 11).
5. Draw it.

A feature whose drive method only forwards to the model still does steps 2 and 3.

A view that only shows what is on disk, or runs a program, holds no application state and gets
no drive: the Files tree and the Markdown reader read the disk, with what is open being the
viewer's, and Neovim runs one program per project as the terminal dock runs its shells.

## Moving behaviour into a drive

Behaviour found outside a drive is moved, not left beside it:

1. Write characterisation tests of what it does today first: in core where the logic already is,
   in the app's `#[cfg(test)]` modules, on a real shell where it needs one (`shell::rig`), where
   it is not.
2. Move it. A move changes nothing a person sees unless it says so, and what it changes on
   purpose goes into the changelog.
3. A bug the move finds is fixed in a commit of its own, its test red first.

**Who holds a drive.** Each drive is held by what draws it (`ChatSession` holds a
`SessionDrive`), or, when it is one for the process, by the front end's process-wide state
(`Shared`, a global). Drives meet in links (rule 10); no hub holds every drive, and one is
considered again only on a concrete need. Two drives with different owners, a window and the
process, that cannot be joined in one call are joined by the carrier that holds one lending it
for the call (`Shell::with_workspace`), or by one carrier carrying the other's command.
