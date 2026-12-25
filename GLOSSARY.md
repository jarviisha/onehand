# onehand

A desktop app that runs AI coding agents. This glossary holds the words whose meaning is
particular to onehand; general programming terms are left out.

## Workspace

**Workspace**:
What one window holds: the projects it groups, and their sessions.
_Avoid_: solution, folder set

**Project**:
A repository, or a folder, that onehand keeps under a name of its own, with the worktrees cut from
it and the sessions started on it. One project in several workspaces is the same project.
_Avoid_: repo (a project can be a folder inside one), root

**Project folder**:
The folder a project was added from. Renaming the project leaves it as it is.
_Avoid_: root, home

**Worktree**:
A further checkout of a project folder's repository, recorded in the project with its branch, the
issue that was cut for, where it started, and what cut it: a split, a run, a worker, or git listing one onehand did not cut. One the project
records that git no longer lists is *missing*; one git lists that no project records is offered to
the project whose folder it holds.
_Avoid_: clone, copy

**Base branch**:
The branch a new branch starts from: `origin`'s default unless one is chosen.

**Changes**:
The files of a checkout that differ now from its last commit (*Uncommitted*), from where its work
left the base branch, or from the commit it was on as the session on screen was sent its first
prompt (*Since the session started*), whoever changed them, and the Workbench mode showing them.
_Avoid_: diff view, source control

**Session**:
One conversation with one agent on one project, carried over the Agent Client Protocol. A run
works in one, or in one more for each step that names an agent of its own.
_Avoid_: chat, thread, tab

**Background work**:
What an agent started that runs on after its turn ends: a background command. The session stays
running while it lives, and while the agent answers it once it ends, and it can be stopped one
item at a time without stopping the turn.
_Avoid_: task, job, process

**Cycle**:
One unbroken run of an agent: a turn, or what it does by itself after one, answering background work
that ended. Each has its own answer, length and *Copy*.
_Avoid_: turn (for the agent's own)

**Block**:
All the work of one cycle, held under one line in the *Compact* view of a transcript. The *Detailed*
view shows the same work step by step.
_Avoid_: group, section

**Answer**:
The words a cycle ends on: those the agent calls its answer, else the last it said with no work after
them, once the cycle finished. A cycle can finish without one.
_Avoid_: reply, result

**Card**:
A permission or a question an agent parked in its session, waiting for a person to answer.
_Avoid_: prompt, dialog, popup

**Take over**:
A person putting a prompt of their own into the session of a run; the run stops and the session
becomes an ordinary one. Answering a card the run's agent parked is not taking over.
_Avoid_: hijack, adopt

**Lead**:
A session whose agent controls onehand and opened other sessions to work for it, its workers.
_Avoid_: parent, manager, orchestrator

**Worker**:
A session a lead opened with `open_worker`, listed under its lead while the lead is open. The
lead holds it until the person sends it a prompt; *Give back to the lead* returns it; the lead
may close it. One opened on a worktree runs in that folder of its project, which records the
worktree as the worker's when it did not hold it.
_Avoid_: child, subagent, job

**Subagent**:
A helper an agent starts inside its own turn, which its adapter reports with steps of its own.
It runs in the agent, not as a session of onehand: nothing in the rail, no composer, no prompt
of the person's. The transcript draws it as one line, and its own steps are read in a float.
Not a worker, which is a session a lead opened.
_Avoid_: child, worker, sub-session

## Agents

**Built-in agent**:
Claude Code, Codex or Copilot, named in the agent list by its preset: onehand chooses and tries its
adapter, runs the agent on the person's machine, and promises it every feature.
_Avoid_: official agent, supported agent

**Declared agent**:
Any other agent, written out in the agent list with its command; it gets what the protocol gives.
_Avoid_: custom agent, third-party agent

**Preset**:
What onehand knows about one built-in agent: its adapter and the version tried, the binary it
drives, and the defaults it needs. Kept in code; the agent list names it by id.
_Avoid_: template, profile

## Workflows

**Workflow**:
The steps a run takes, in order, with each step's prompt, gates, command or approval, and the
workflow's place, allowance of misses and timeout. Kept as one TOML file each; the ones onehand
ships are read-only and are duplicated to be changed.
_Avoid_: pipeline, template on its own, recipe, playbook

**Workflow id**:
What names a workflow whatever it is called: a person's own takes its file's name when first saved,
a shipped one `builtin:<name>`. A duplicate or an import gets a new one. Retry finds the newer
workflow by it, so a rename does not lose it.
_Avoid_: template id, key, slug

**Workflow version**:
A counter on a workflow, 1 when its file is made and up by one at each save that changes what it
says. Only the latest is kept; a run's snapshot holds the one it ran.
_Avoid_: template version, revision

**Run**:
One pass of a workflow over a brief: a snapshot of the workflow as it was when the run began, the
step it is at, its marks, what its steps kept, its step visits, its outcome once it has one, and
the history of its transitions. Kept in its task's history whatever its outcome.
_Avoid_: workflow run, pipeline run, job, execution, instance

**Task**:
The work onehand does on a person's behalf: a brief on a place, and every run of it. Kept as one
file each, unfinished or as history; it reads as its last run's outcome. Dismissing an ended task
keeps it as history and never offers it again. The project's check command run on its own is a
task too, with one command step and no session. Each project keeps its newest finished
tasks (`task::history::KEPT`); older ones are removed, with their marks.
_Avoid_: job, ticket, workflow run

**Retry**:
A new run of a task, after its last run ended; unlike Resume, which carries the same run on. Where
it starts, what it carries over and when it is offered:
[Retry and Resume](docs/tasks.md#retry-and-resume).
_Avoid_: rerun, restart

**Needs attention**:
A session whose last turn failed, until a prompt goes out again (a restart or a relaunch does not
answer it), whose agent went away or waits on a person, as the rail counts it; or a task a person
should act on, of two kinds: one **waiting** on a person (an approval, an Extend once out of time,
or a card its agent parked), and one **ended** on something nobody chose (cut off, exhausted,
failed, timed out, or its agent or session gone). Done, stopped by a person, taken over and
dismissed tasks are finished instead.
_Avoid_: failed (one kind only), errors, inbox

**Next action**:
What a task waits on, in one sentence, and the one thing to press about it, if any: worked out
each time from the task and its runs, never stored.
_Avoid_: todo, call to action, status

**Step visit**:
One stay of a run at a step, with its times, its marks at start and end, what it kept and how it
came out. Going back to a step, or resuming at one, is a new visit, never a rewrite of the last.
_Avoid_: attempt, iteration

**Step**:
A named stretch of a run. An agent step prompts the session and is judged by its gates; a
command step runs a command in the work, onehand itself; an approval step waits for a person to
approve what an earlier step answered, or to send it back with a note; a review step has an agent
do that instead; a forge step takes a worktree's branch to the forge.
_Avoid_: stage, phase, task

**Step limit**:
How many tasks of one repository, running the same workflow, may be at a step at once, set on the
step as `limit`. Past it, a task waits for room before the step.
_Avoid_: WIP, WIP limit, slot, quota

**Room**:
A place at a limited step: held by a task from the moment it is granted until the task moves to
another step or ends, and waited for first in first out. Kept in memory only.
_Avoid_: slot, seat, lock

**Review step**:
A step whose agent judges an earlier step's work and gives a verdict: approve, or send back with a
note. It works in a session of its own, and a send back is a miss. Nobody is waited on.
_Avoid_: gate (that is onehand's own check), approval on its own (that waits for a person)

**Lane**:
A run's session for one step, or the run's own session: a step that names its own agent, and every
review step, works in a lane of its own, keyed by the step. Only the current lane is worked; a
lane's session that is lost without being the current one is opened again when its step is.
_Avoid_: thread, track (a board has no lane in the kanban sense: its parts are columns)

**Verdict**:
What a review step's agent gives, by the tool `review_verdict`: approve, or send back with a note.
Held until the review's turn ends; the last one given counts.
_Avoid_: result, decision

**Agent settings**:
An agent step's level, plan and config options (model, effort, whatever else the agent names), the
options by the agent's own ids and values. Each visit to the step runs with them; a setting the step does not
name goes back to what the run started with.
_Avoid_: agent config, step config

**Step's agent**:
The agent an agent step names to work it, from the agent list, instead of the run's. The step has a
session of its own in the run, opened the first time the run reaches it and kept until the run
ends. Steps naming none share the run's session.
_Avoid_: role, persona

**Forge step**:
A step onehand does on the forge itself, never the agent: *push* (the commit the check passed on),
*pull request* (a draft, or the one open on the branch) and *status checks*. With no forge serving
the project each passes at once, and the branch is the result.
_Avoid_: integration step, deploy step

**Status checks**:
What a forge runs on a pull request's head and reports back. A forge step waits on them: all
passing takes the pull request out of draft; one failing, or a conflict, goes back to an earlier
step to repair it.
_Avoid_: check (that is the project's command), CI, build

**Gate**:
A condition onehand checks itself when an agent step's turn ends, read from git and the transcript
and never from what the agent says it did: answered, code unchanged, code changed, committed,
uncommitted. A turn that fails one is a miss.
_Avoid_: check (that is the project's command), assertion, guard

**Miss**:
A turn that failed a gate, or a command that failed. Past the workflow's allowance in one stretch of
steps, the run ends exhausted.
_Avoid_: retry, failure

**Brief**:
What a run is asked to do: a title, the details, and instructions asked of every step.
_Avoid_: task, ticket, prompt

**Acceptance** (in a brief):
How a person will judge the work, written into the issue under its own heading; read by the agent,
never checked by onehand as a gate. An issue written from a template that leaves it empty is told
so, as advice.
_Avoid_: definition of done, criteria on their own

**Issue template**:
A form a new issue is written from: the project's own under `.github/ISSUE_TEMPLATE/`, or the ones
onehand ships. It fills the body in and puts its labels on; its headings are what the issue's body
is read against, as advice.
_Avoid_: template on its own (that is a workflow)

**State** (of an issue):
Open or closed, and nothing else: what is happening to it is its work's to say. *Accepted* is beside
it, a person's word that a board may start it as it reads.
_Avoid_: status, ready, in review

**Result** (of an issue):
What the work that last ended done on it came to, a task's or a session's alike: which work, and its
pull request. It stands until other work begins.
_Avoid_: outcome (that is a run's)

**Hold**:
The one piece of work, a task or a session, that an issue names as working it. Taken when a person
starts the work, kept until that work is done or a person hands the issue on. Unrelated to a room
or a team place.

**Mark**:
A point in the work a run measures from: where an agent step started (the commit and the
fingerprint of the uncommitted work), and the commit a command last passed on. Each step visit's
start and end also carries a pinned commit of the work, untracked files included, kept under
`refs/onehand/tasks/<task>/<run>/<visit>/<start|end>`.
_Avoid_: baseline, checkpoint, snapshot (that is what a build carries to a host)

**Place**:
Where a run's work happens: the checkout the project is open on, left uncommitted, or a new
branch in a worktree of its own, committed there. Also what the queue locks: the checkout git sees
(its canonical top level, or a folder's own path outside git), held by one task, or a change of
onehand's to that checkout, at a time.
_Avoid_: mode, target

**Queued**:
A task waiting for its place while it is taken. It starts by itself, first in first out, once the
place is free; *Stop* calls the start off.
_Avoid_: pending, scheduled

**Check command**:
A project's own command for "the work is sound", run by onehand in a command step that names no
command of its own.
_Avoid_: test command, CI

**Outcome**:
How a run ended: done, stopped (and why), exhausted at a step, or failed.
_Avoid_: result, status

**Resume**:
Carrying on a run whose agent stopped, whose session went or that a restart cut off, from the
step it was at, with its marks kept. It goes through the queue like any start. Nothing resumes a
run by itself.
_Avoid_: restart, retry

**Preflight**:
What onehand checks before a start cuts a worktree or starts an agent, and what it found: each
finding blocks the start or only says something, and says where it is changed. It judges the
configuration that will actually run, which for a Resume or a Retry is the run's own.
_Avoid_: precheck, validation (that is the workflow's own)

**Schedule**:
A project, what to start there (a session with a prompt, or a workflow on a brief), the agent and
how it runs, the tools its agent may use, and when, as a cron expression; it starts a task at each
due time while onehand is open, and, for the times it missed while it was not, once or not at all,
as it says.
_Avoid_: cron job, timer, job

**Board**:
A project's issues laid out as work: its *Backlog*, the columns a person defines, in order, and
what is done. Each column is a person's or runs a workflow. One piece of work, an issue, crosses
the columns from left to right keeping its task, so its worktree and its runs go with it.
_Avoid_: kanban, card, ticket

**Column**:
One stretch of a board between the Backlog and Done, with a name, its issues in order, and who
works them: a person, or a run of one workflow on each. A workflow column starts its run when an
issue enters it or when a person presses *Start*. An issue ready to leave a column (at once in a
person's, once its run there ended done in a workflow's) moves on to the next by itself, when that
one has room, or waits for a person to move it. A column may hold a limit: how many issues it holds
at most, those waiting to move on counted.
_Avoid_: lane, stage, step (that is a workflow's), swimlane, WIP limit

**Backlog**:
The issues of a project's own tracker a person has put on its board and that no column holds, in
their order. An issue enters it only when a person adds it; it never starts anything.
_Avoid_: icebox, inbox

**To do**:
The first column a new board is made with: a person's, whose issues move on by themselves into the
column that runs the board's workflow. A person puts issues in it in order; first moves on first.
An issue there is not a task yet.
_Avoid_: queue (that is the places', `task/queue.rs`), ticket

**Queue** (an issue):
Put it last in its board's To do, or leave it where it waits with no task, and accept it to run as
the person saw it.
Not *Queued*, which is a task waiting for its place.
_Avoid_: approve, schedule

**Team size**:
How many of a board's runs may work at once, 1 to 8. The board starts a run by itself only while
fewer than that hold a place; a run waiting on a person holds none. A person's *Start*, an answered
card, and an Extend or Continue given a place go past it.
_Avoid_: concurrency, WIP limit

**Runs may**:
A board's policy: the most its runs may do, a permission level, never exceeded by any of its
sessions.
_Avoid_: ceiling (in the interface), autonomy

## Issues

**Tracker**:
Where an issue lives: on a forge, kept by onehand, or kept by onehand in step with a forge.
_Avoid_: backend, provider

**Connector**:
What onehand reaches a forge through: its account, its issues, labels and pull requests.
_Avoid_: integration, adapter (that is an agent's)

## Hosts

**Host**:
Another machine onehand reaches over SSH and runs sessions on, named the way `ssh` names it: an
alias from the person's SSH config, or `user@machine`. It keeps working while the laptop is off.
_Avoid_: server, remote, cloud, VPS (one kind of host)

**Host project**:
A project whose folder lives on a host; its sessions run there. The laptop holds no copy of it.
_Avoid_: remote project

**Offloaded project**:
A project whose folder is on this machine and whose sessions run on a host, against that host's
mirror of it. Its tree, editor, terminal and git stay this machine's. Offloading converts the
project in place; *Run here again* puts it back.
_Avoid_: remote project, synced project

**Mirror**:
The host's copy of an offloaded project's folder, which its sessions there run in: what git does
not ignore, plus `.git`. It belongs to the laptop that made it, and stays on the host when the
project runs here again.
_Avoid_: clone (that is git's), copy (that is a host session's journal kept here)

**Sync mode**:
How an offloaded project's code comes back, picked when it is offloaded: *into this folder*, a
mirror with a key, or *on a branch*. Changing it means running the project here again first.
_Avoid_: sync strategy, mode (alone, it names the Workbench's)

**Branch mode**:
The sync mode with no key: the host's sessions work on the host's branch in a mirror of its own,
and this machine's folder is never locked. Its code goes up only on *Update host from laptop*, as
its last commit merged into that branch.
_Avoid_: branch sync, PR mode

**Host's branch**:
`onehand/<host>`, the branch an offloaded project's sessions work on in branch mode. The host
commits what each turn leaves onto it; this machine fetches it into the remote-tracking ref of
that name, and merging it is the person's.
_Avoid_: remote branch (that is any `origin/…`), work branch

**Key**:
Which side may change an offloaded project's code: this machine, or the host. It goes to the host
with the code before a prompt, and comes back with the code once nothing works on it there. While
the host holds it, while code goes up to it, and until what was kept is read, this machine's editor,
terminals and git actions on the project are off.
_Avoid_: lock (that is what holding it does here), owner (that is the laptop a mirror belongs to)

**Host service**:
The onehand process on a host, with no window. It runs that host's sessions and their agents,
keeps a journal for each, and carries on with nobody attached. One per user on a host.
_Avoid_: daemon, server, agent (that is what it runs)

**Attach**:
The laptop connecting to a host service to show its sessions; **detach** is letting go. Only one
laptop is attached to a host at a time, and the newer attach wins. Detaching never stops anything
on the host.
_Avoid_: connect (that is a session reaching its agent), log in

**Journal**:
A host session's transcript as the host keeps it: one line per entry, only ever added to, holding
what the agent sent and what the person asked, in order. The laptop rebuilds the conversation by
replaying it. A host service that restarts reads its sessions back from their journals.
_Avoid_: log, history, transcript file (that is `items.jsonl` on the laptop)

**Copy** (of a host session):
The laptop's own copy of a host session's journal, the same lines with the host's numbers, added
to as entries arrive. It lets a session be read while its host is away and a later attach fetch
only what it lacks. The host's journal stays the truth: a copy that disagrees is dropped and taken
again.
_Avoid_: cache, backup, mirror (that is an offloaded project's folder)

**Permissions**:
What an agent may do without asking, one list for every agent: *Manual* (every card waits for the
person), *Allow edits* (a permission to read or edit files is allowed once, never for always; the
rest waits), *Auto* (the agent's own reviewer decides), *Bypass* (every card answered as a
permission bypass answers it). The level puts a preset's agent in its closest own mode and is what
onehand answers cards at. A project keeps a default, which only a session the person sends from its
page starts on; a new conversation keeps the level of the one it leaves; a lead's worker opens at *Allow edits*
or its lead's lower level, every other session on *Manual*, and each session's own level is kept
with its conversation.
_Avoid_: Cards, mode (the agent's own, which a level sets), approval (a workflow step's), auto-approve

**Plan**:
A switch beside the level: the agent plans before it changes anything, in its own plan mode. Off,
the level's mode comes back. Offered for a preset's agent only.
_Avoid_: plan mode (as a permission)

**Continue in a new session**:
Carrying a past conversation into a new session, with its agent or another: the conversation is
written as a *hand-off* file the new session's agent is pointed at in its first prompt. Not the
*Continue* of a turn the agent ended at its limit, nor a workflow approval's *Continue*.
_Avoid_: resume (which reopens the same conversation with its own agent)

**Switch agent**:
Moving a session to another agent entry, its conversation kept: the target loads the session
when it shares the agent's store, else the next prompt hands it the conversation (*hand-off*).
_Avoid_: resume, continue in a new session (each opens a conversation; this keeps the one here)

**Permission bypass**:
A host project's switch, on by default and drawn as its page's *Permissions* chip at *Bypass*, under which the host service answers every card its
sessions park: a permission is allowed, and a question is told to decide on its own and say what
it chose. Kept on the host, so it holds while the laptop is away.
_Avoid_: auto-approve, YOLO mode

**Declared host**:
A host a person added in Settings, kept for every workspace with the system a probe found. A host
a project names without anyone having declared it is _not declared_, and is taken for Linux on
x86_64.

**Build-only host**:
A declared host no session runs on: any that is not Linux on x86_64. A project's code can be
compiled there, and nothing else of onehand reaches it.
_Avoid_: build server, build machine, VPS

**Build host**:
A host a project builds on: one of the entries on its page, with what a build brings back. A
build-only host and a host that runs sessions can both be one.

**Routed command**:
A command a project names, such as `cargo build`, whose run by one of its agents goes to the
project's picked build host instead of this machine, with what it brings back.
_Avoid_: intercepted, proxied, wrapped command

**Snapshot**:
The commit a build carries to a host: the folder as it stands, uncommitted work included and
ignored files left out, made aside so the branch and the index do not move.
_Avoid_: mirror (that is an offloaded project's copy), stash

**Artifact**:
A path a build brings back from a host into the project: a file or a folder.
_Avoid_: output, build product

**Service build**:
Which copy of the host service a host runs, named by a hash of the binary itself. The laptop puts
its own service build on a host beside any other, and restarts the service onto it only when no
session there is mid-turn and no terminal is open there, or when a person agrees to stop them. A
*build*, alone, is a project built on a build host.
_Avoid_: version, build (alone, for this)

## How onehand is built

**Drive**:
The part of core that decides what happens next for one thing (a session, a run, or every task
and the places they work in): it is told
commands and what came of its effects, and answers with effects. It does no I/O and holds no
timer. Not the `drive` skill, which runs the app in a headless session when the owner asks for it.
_Avoid_: controller, service, manager, orchestrator, use case

**Carrier**:
What carries out a drive's effects in one front end and reports what came of them; it decides
nothing.
_Avoid_: driver, adapter (that is an agent's), glue, bridge (that is the remote bridge)

**Effect**:
One thing a drive asks its carrier to do: a write, a send, a wait, a signal to whatever watches.
_Avoid_: action (that is a run engine's), command (that is what a drive is told)

**Application state**:
A fact about the work, which changes what onehand does or must read the same from every front
end: a queued prompt, a card's answer, a setting. Every change to it goes through a drive.
_Avoid_: model state, business state

**View state**:
How one viewer looks at the work, which changes nothing onehand does: what is open, scrolled to
or focused. It stays in the front end, kept across restarts or not.
_Avoid_: UI state
