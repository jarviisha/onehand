# Workflows

How a workflow is written, checked and run. A run takes a brief through a workflow's steps: an
agent step prompts the session and is judged by gates onehand checks itself, a review step has an
agent judge earlier work, a command step runs a command in the work, an approval step waits for a
person, and the forge steps (push, pull request, status checks) take a worktree's branch to the
forge. The words are defined in [GLOSSARY.md](../GLOSSARY.md).

## Workflows

Code: `crates/core/src/workflow/template.rs`, `crates/core/src/workflow/store.rs`, `crates/core/src/workflow/builtin/`, `crates/app/src/workflow.rs`

A workflow is a TOML file:

```toml
schema_version = 1
id = "builtin:checkout"   # set by onehand: a file's own name, `builtin:<name>` when shipped
version = 1               # set by onehand: up by one at each save that changes something
name = "Work in checkout"
description = "…"
place = "checkout"        # or "worktree"
misses = 3                # misses allowed in a stretch of steps
timeout = "45m"           # the agent's working time, or "none" for no limit

[[steps]]
id = "plan"
label = "Plan"
kind = "agent"
agent = "Codex"           # optional: an agent of its own for this step; else the run's
permissions = "auto"      # agent settings, all optional: manual, allow-edits, auto, bypass
plan = true
options = { model = "strong", effort = "high" }  # by the agent's own ids
gates = ["answered", "code_unchanged"]
keep_answer = true
limit = 2                 # optional: at most 2 tasks of the project at this step at once; written as schema_version 2
prompt = """
{brief}

This step is the plan. …
"""

[[steps]]
id = "approve"
label = "Approve"
kind = "approval"
of = "plan"

[[steps]]
id = "review"
label = "Review"
kind = "review"           # an agent judges an earlier step's work
of = "implement"          # the earlier agent step it judges
on_reject = "implement"   # optional, where a send back goes; defaults to `of`
agent = "Claude"          # optional: an agent of its own; else the run's
prompt = "Review the change against the brief."
# `permissions`, `plan` and `options` as an agent step's, all optional

[[steps]]
id = "verify"
label = "Verify"
kind = "command"          # `command = "…"`; left out, the project's check command
on_fail = "implement"
# timeout = "30m"         # optional: how long the command may run, "none" for no limit; 15m left out

# On a worktree only, the forge steps:
[[steps]]
id = "push"
label = "Push"
kind = "push"             # onehand pushes the commit the last command passed on

[[steps]]
id = "pull_request"
label = "Pull request"
kind = "pull_request"     # a draft, or the one already open on the branch

[[steps]]
id = "status_checks"
label = "Status checks"
kind = "status_checks"
on_fail = "implement"     # a failing check or a conflict goes back here
wait = "1h"               # how long the checks may take; the default
```

onehand ships four, read-only:

- *Work in checkout*: Plan → Approve → Implement → Verify, in the checkout, left uncommitted.
- *Implement on a branch*: Plan → Implement → Verify, on a new `workflow/<title>` branch in a
  worktree in the project's worktree folder (beside the repository when none is set), recorded in
  the project, committed. A project that is a folder inside its repository works in the same
  folder of the new checkout.
- *Work an issue* (`builtin:issue`): the same on a branch, then Push → Pull request → Status
  checks; what a lead's `start_issue` runs by default ([control.md](control.md)).
- *Board team* (`builtin:board`), for a project's board: the same, with a *Review* after Verify
  that a reviewer in a session of its own, on the run's agent, answers with approval or a send
  back, one task at a time (`limit = 1`); its prompt says the check has just passed on the commit
  and is not to be run again.

The person's own are `<config_dir>/onehand/workflows/<slug>.toml`, made by duplicating a shipped
one or from *New workflow*.

**A file this build cannot read is never written over.** A `schema_version` above the build's was
written by a newer onehand: it is listed as unreadable and a save aimed at it is refused. **A key
onehand does not read** (`steps[2].gate`), most likely a typo a save would drop silently, makes the
file unreadable too. Every read-check-write of a workflow goes through one lock.

A file is written at this build's `schema_version`, 2; one of version 1 still reads, as the shipped
ones are.

### A step's agent

Code: `crates/core/src/task/drive/lanes.rs`, `crates/core/src/preflight/settings.rs`, `crates/app/src/workflows_page/step/settings.rs`

An agent step may name `agent = "<name>"` from the agent list; that step then works in a **lane**
of its own, a session of that agent keyed by the step, not the agent, so two steps naming the same
agent do not share one and a reviewer never judges work in the context that wrote it. It opens
unshown (in the rail, never taking the pane) on the run's first visit to the step, is named
`<task title> · <step label>`, and is kept for the rest of the run; going back reuses it, with what
it knew. Steps naming none share the run's session, named for the task. **A review step always has
a lane of its own**, named for it. The first session opened is the first step's, so no unused one
is opened.

A lane takes its level and plan from the step's own, else the run's, else *Manual*; a raw `mode`
the run names applies to the run's session only. A step's baseline (what an unnamed setting goes back to) is what
its session had in force when it came up, not kept, so a Resume reads it from the new session. Only
the current lane is worked. A person prompting any of the run's sessions takes the whole run over;
Stop cancels the current lane's turn; a done schedule or board task closes every lane's session.

A lane's session lost while the run is elsewhere is forgotten (it stays in the rail, to read why)
and the next visit opens a new one, noted *The session of <step label> was gone; a new one was
opened.*, its context lost. The current lane's session lost stops the run, as the run's own does. A
lane that cannot open fails the run with *The agent of <step label>, <agent>, did not start* (no
agent name when the run's own is meant): a configuration failure, way out *Retry with current
settings*, when the agent is no longer in the list; an ordinary failure when it did not come up. A
first step's lane that cannot open is refused before the run begins, in the generic words of a
session not started. The preflight blocks a step naming an agent not in the list (*<step label>
names <agent>, which is not in the agent list.*) and judges that step's settings against its own
agent's offer.

The editor's *Agent* picker offers *The run's agent*, which writes no key, then each agent in the
list; one the list no longer holds is shown marked *(not in the agent list)* and kept.

### Agent settings

Code: `crates/app/src/workflows_page/step/settings.rs`, `crates/core/src/workflow/settings.rs`, `crates/app/src/agent_check.rs`

An agent step may name `permissions`, `plan` and `options` (config option ids to values, by the
agent's own ids as it sends them, never the names the composer shows). A `mode` is the agent's own
mode id, sent as written, never read as a level. Nothing is judged at save, since a
workflow is not tied to an agent. **A value the agent does not offer blocks**, before the start
when the offer is known, at the step when found only while running; it never runs on something
else. **A setting a step does not name goes back to what the run started with**, never what the
step before left, so a *Plan* in a planning mode cannot leave *Implement* unable to edit. No shipped
workflow names any: model ids differ between agents.

On the Workflows page an agent step has an *Agent settings* section offering the choices of the
step's agent, else the one runs take by default (the first configured), as seen in this process; a
muted line under the heading names it (*Choices … offers*).

- *Permissions* (*Run's own*, then the four levels) and *Plan* (*Run's own*, *On*, *Off*) lead;
  a raw mode kept shows as a *Mode* field. Each option offered, in the agent's order, is a row named by its id: *Run's value*, then each value
  (twelve options and twelve values at most, then how many more). Picking sets the value, *Run's …*
  clears it, and either drops a typed row for the same id.
- A value the step names that the agent does not offer stays on its row, chosen: a model
  in the warning ink, marked *not offered*; another option's value muted, marked *not seen*, since
  values were learned under whatever model the agent last ran.
- *Other options* below: rows typed by id and value, and *Add option*, for what the agent does not
  list.
- While the offer is not known, the option rows are typed, and the line says so beside
  *Check the agent*, started in the project selected in the rail (else the window's first open
  one, else the home folder); a value picked while the offer was known keeps its row, unmarked.
  When the check answers, a typed row naming an offered option with one of its values becomes that
  option's pick, unless it is being typed in. With no agent configured both are typed, and the line
  says so (*No agent is configured, so there is nothing to pick from*).
- A shipped workflow's choices refuse (*Built in: duplicate it to change it*), with no *Add
  option*. An option set twice on a step is a problem (*the option model is set twice*), and *Save*
  refuses. Otherwise the editor judges nothing: the preflight does.

### Id and version

Only the store's save sets them, whatever it is handed. A new file (new, duplicate, import) takes
its file name as `id` at version 1; an existing one keeps its `id`, and its `version` goes up by
one when what it says changed (the version and schema left out). A file written by hand with no `id`
takes its file name when read. No old version is kept: a run's snapshot holds the one it ran.
*Retry with current settings* finds a task's workflow by the same `id`, so a rename still finds it,
at the version on offer now; a snapshot with no `id` (a check's) finds none. A file copied by hand
keeps its id, and of two sharing one the first is taken.

### Import and export

Code: `crates/app/src/workflows_page/actions.rs`, `crates/app/src/workflows_page/grid.rs`, `crates/core/src/control.rs`

*Export…* is in the ⋯ of every readable card and of the editor, shipped ones included, through a
native save dialog. *Import…* beside *New workflow* picks a `.toml`; one that does not read is
refused in a notification, one that does opens in the form as a new workflow. Nothing is written
until *Save* (validation, the name check, the save), so an import always gets a new id.

An agent does the same through onehand's tools ([control.md](control.md)): `read_workflow` gives a
workflow's TOML, and `save_workflow` takes it back through the same parse, validation and name
check, over the person's own file with that id, else into a new one.

### Step limit

Code: `crates/core/src/workflow/run/room.rs`, `crates/app/src/workflows_page/step.rs`

`limit` on any step, at least 1, caps how many tasks of one repository, running the same workflow,
take that step at once; without it there is no cap. 0 is refused (*limit is 0: give at least 1, or
leave the key out*). The editor's *Limit* field beside the label takes the number; one that is not a
whole number is a problem of the draft, said and not read as no limit. Waiting for room is in
[The engine](#the-engine).

### Validation

Code: `crates/core/src/workflow/validate.rs`

Validation runs on every keystroke of the form, before *Save* and before a run starts; what it
refuses is `validate.rs`'s, each kind tested in `validate_names_each_kind_of_problem`. Two refusals
have reasons a reader needs: `{check_output}` in a step no later command or status checks step
sends back to, or `{revise}` in one no later approval or review sends back to, would always be
empty; and a worktree workflow with no agent step gated `committed` could end on an empty branch.

### Prompts

Code: `crates/core/src/workflow/prompt.rs`

A variable is `{name}`:

- `{brief}`: the title and details; `{instructions}`;
- `{check_output}`: what the failed command printed; `{revise}`: a person's note on a revision;
- `{output.<id>}`: what an earlier step kept;
- `{handover}`: on a board, what the task's run before this one last answered (its last visit to
  an agent step keeping its answer, else, for a retry that made no such visit, the last answer it
  carried over, else what that run was handed itself). Empty on a first run and never refused as
  always empty, since a workflow cannot know whether it runs first. Placed only where the prompt
  names it; onehand never adds it.

**Any other brace is text**, so a code sample needs no escaping; unknown names are refused at
validation, so filling a prompt in never fails.

onehand adds, after the prompt: the instructions, a failed command's output, and a revision note
with the answer it revises, each **only when the prompt does not place it itself** and only when
there is one; then a horizontal rule, where the work is, the repository-conventions paragraph, and
one line per gate saying what onehand will check.

## The engine

Code: `crates/core/src/workflow/run.rs`, `crates/core/src/workflow/run/`, `crates/core/src/workflow/facts.rs`, `crates/core/src/workflow/status_checks.rs`

The engine (`workflow::Run`) is the only place a transition is decided: the run's drive reports
what happened and gets back the next action. Each report appends a transition to the run's
history, capped (`HISTORY_MAX`).

- **An agent step** is measured first, so its work is judged against where it started, then
  prompted. When its turn ends the gates are read in order against the step's mark; the first that
  fails is the miss, and the session gets a carry-on prompt naming it. In a checkout a miss on
  `code_unchanged` or `uncommitted` is measured again first and the mark keeps both fingerprints,
  because a person in the same checkout may have made the change; the agent is told to undo only
  its own.
- **A step's answer is every answer since the run's own prompt** ([GLOSSARY](../GLOSSARY.md)), cut
  at a cap: words that work followed are not one, however the turn ended. `{output.<id>}` and
  *Review…* read it, or the last words where there is none.
- **Finishing and answering are two facts.** A turn that finished and gave no answer misses
  `answered`, and the session is asked for the answer alone and told to do nothing again; the step's
  prompt is not sent again and the run does not move back. `answered` is judged last, so nothing else is
  owed by then. Out of misses on it, the run ends saying so, and that a *Retry* does the step again;
  a *Resume* sends the step's prompt with a line saying its work is done.
- **A review step** is prompted as an agent step is, with no gates, and judged by the verdict its
  agent gave with `review_verdict` ([control.md](control.md)); its prompt ends with a line naming
  that tool. The verdict is held until the turn ends (work the turn left running counts as the
  turn), and the last one counts. *Approve* goes on. *Send back* is a miss: the run revisits
  `on_reject` (default `of`), whose prompt carries the note as `{revise}` or, when it does not name
  it, as `<review label> asked for changes:` and the note, then its earlier answer (a person's
  *Revise* says `A person asked for changes:`). A turn with no verdict is a miss: the review is
  asked again, told to end by calling `review_verdict`. Past the misses the run ends exhausted at
  the review. The review's answer is kept as `{output.<id>}`. **A review is not an approval**:
  nobody is waited on, the budget runs, the Tasks page shows it at work, *Continue* and *Revise…*
  do not apply; a person can still take over or Stop. A verdict from anywhere but that review's own
  session, at its turn, is refused and changes nothing.
- **A command step** runs its command, or the project's check command, and passes on its exit
  status alone; failing is a miss and goes back to `on_fail` carrying the output. **Its visit keeps
  how it came out**, pass or fail: the exit code, the last 200 lines printed, and the commit and the
  fingerprint of the uncommitted work (untracked files included) read once it ran. A pass covers
  both, so an edit after the check, committed or not, is never taken for checked work; the head is
  recorded as `verified_at` when there is one. **It runs as long as its `timeout` says**: fifteen
  minutes when none, no limit for `none`; past it, the command and what it started are stopped and
  it fails. The run's own clock does not run meanwhile. It runs on the PATH an agent's commands
  run on, route shims first, so a routed build goes to its build host.
- **The forge steps** go to the connector the run's setup names (the one serving the project when a
  worktree task starts); with none, each passes at once and the branch is the result.
  - **A push carries the commit the check passed on** (`verified_at`), never the head; a push with
    nothing verified fails. A retry keeps `verified_at`, and the pull request the last run opened.
    A push the forge turns down is not tried again over HTTPS.
  - *Pull request* takes the one open on the branch, or opens a draft written from the commits the
    branch adds (those on no other remote branch, oldest first) and the brief: one commit is the
    pull request (subject the title, body the body, as a squash merge keeps it); several are the
    brief's title and a line per commit, up to a cap, the rest counted; none read, the brief's title
    alone. A brief from an issue kept in step with the forge ends the body *Closes <reference>*
    unless it says so already. One closed unmerged is refused, never opened again beside. The run
    keeps the pull request it opened or took up (number and address), and, when a board started
    it, the column it started in; one not read back is still found by its branch.
  - Either failing fails the run on the forge; a retry starts at that step again.
  - *Status checks* are judged **on the commit that was pushed**; checks on other heads are waited
    past. A failing check or a conflict wins over one still running and goes back to `on_fail` as a
    miss, carrying what failed and up to three logs as `{check_output}` (an Actions job's log read
    from the job, so a fast failure is repaired while slower jobs run; every log fenced longer than
    any fence it prints). All passing takes the pull request out of draft and goes on; none at all
    after a ten-minute grace (or `wait`, when shorter) counts as passing. A forge that cannot be
    read, or a draft that cannot leave draft, is waited on like a running check; nothing is waited
    on past `wait` (default 1h): the run fails. Merged ends it done; closed, or no pull request,
    fails it. Repairs count against `misses`.
- **An approval step** waits. *Continue* goes on; *Revise…* goes back to the step it approves,
  whose prompt carries the note and its last answer; a revision is not a miss. **Each press names
  the run and the approval visit it was drawn from**, and is taken only while that run waits at
  that visit (visit ids count from 1 in every run), so a stale window, a double press, a press
  after a cut-off and one on a run a Retry replaced approve nothing.
- **A step with a `limit` has room for that many runs.** Counted are the tasks of one repository
  whose workflow has the same id and that hold room at that step; the asking run's snapshot gives
  the limit, and a workflow with no id is never limited. A run reaching a full step closes its
  visit and waits, noted `Waiting for room at <label>.` in the session it is in, its budget paused;
  *Step N of M: <label>* is said once it starts. A step in a lane of its own opens its session only
  once it starts. **Room is held** from being granted until the run moves to another step or ends;
  going back to a step it holds asks for nothing, any other limited step asks for its own. Waiting
  runs are served first in, first out per step, and keep their place; Stop or take over ends a
  waiting run and it leaves the queue. **Room is in memory only**: after a restart the run comes
  back cut off, and its Resume asks for room again.
- **Misses are counted per stretch**: reset only when the run reaches a step further on than it has
  been, so a failing command cannot loop with its `on_fail` step forever.
- **A stop never judges the turn** that was under way, whatever the reason: a cut-short turn must
  not pass as finished work. **A resume keeps the step's mark**, so work before a restart counts.

## The run's drive

Code: `crates/app/src/task/carrier.rs`, `crates/core/src/task/drive.rs`, `crates/core/src/task/drive/`, `crates/core/src/task/marks.rs`, `crates/core/src/git/snapshot.rs`

The run's drive (`task::drive::RunDrive`) decides in core, with no timer or I/O of its own; the
app's carrier only carries out its effects and reports back, and every command to a run goes
through the link that joins it with its session. The rules a contributor meets:

- **A session a run works in refuses a new conversation and an agent restart** (*New
  conversation*, `/clear`, *Resume in this session…*, *Restart the agent*): either would replace the
  session under the run, which would read it as closed. A step's own session the run has left may
  do either; the run opens another on its next visit.
- **The forge is called one call at a time**; the pull request is not opened once Stop was
  pressed, and the checks are looked at each minute. A run whose forge cannot be called at all (no
  branch of its own, no connector of its name) fails there.
- **Every ending goes through one end, and a step's command is stopped first**: its whole process
  group is killed, and the run is said stopped only once it exited, so no build or test keeps
  writing to the work. A command called off before it started never starts. The first reason given
  is the one the run ends with. **A run a person stopped, or stopped out of time, stops the
  background work its turns started**; work from before the run is left alone, and so is
  everything when the run was taken over or its session went.
- **The level.** A prompt asked for before the adapter is up waits for it. Each visit puts the
  step's level and plan, else the run's, else *Manual*, in force first, and the prompt
  waits for the agent to answer the mode it sends. An agent without the level's mode, or refusing
  it, falls back to its Manual mode, onehand answering cards at the level. One that stays looser
  than the level fails the run at that step, before its prompt: *the agent did not take permissions
  Manual: it is still at Bypass*. A raw mode the setup names is put in force before the first prompt; an agent that does not offer or refuses it
  fails the run on its mode. A run resumed into a wait (approval,
  status checks, room) is put in its mode as soon as its session is up, not at its next prompt, so
  a person working there meanwhile meets the run's mode. Then the mode and every option value in
  force, among those offered, are kept once as the run's starting settings, saved with it so a
  Resume finds the same; a Retry takes them afresh. An option the agent publishes only later is not
  among them, so a step not naming it leaves it as the agent has it.
- **The budget counts only the agent's work on a step**, never a wait on a person or for room,
  nor what onehand does between turns. `timeout = "none"` has no limit; only a Stop ends the run.
- **A run whose time runs out waits for the person**: its turn is cancelled, the transcript says
  *Out of time at <step> after <spent> of <given>. Extend to go on.* (`<given>` the timeout plus
  what extends added), and the run stays in its session with its context. *Extend* adds the
  workflow's timeout, kept in the run's file, and sends *You ran out of time at <step>. You have <n>
  more minutes. Carry on with the step from where you were.*; the step goes on in the same visit,
  judged by the same gates. An *Extend* pressed while the cancelled turn is still ending waits for
  it. *Stop* ends the run timed out, so *Retry* is there. A run cut off by a restart while it waits
  comes back cut off, and *Resume* brings it back out of time at once.
- **Every visit to an agent step starts with its settings in force**: the step's own over the run's
  starting ones, picked one at a time before the first prompt (the level, a raw mode, then `model`,
  then the rest by id), each answered before the next is planned, since an answer can change what the agent
  offers. **A setting the step names that the agent does not offer**, or any pick refused but a level's, fails
  the run at that step as a configuration failure naming the setting and the agent's reason. One
  only taken from the starting settings is left as the agent has it when no longer offered, so a
  step changing only the model is not failed on an effort the new model lacks. An offer carried in
  a pick's answer is taken first; an adapter publishing it only later turns a value not offered into
  a refused pick, failing all the same. When anything was sent the session gets *Settings: permissions … ·
  model … · …*, and the visit records everything the agent reported in force when its prompt went,
  an alias as reported. A Resume opens a new visit and sets the settings again. A person's pick in
  the composer during a run holds until the next visit; one the agent refuses is the person's, not
  the run's. Settings come from the snapshot, so *Retry* keeps them and *Retry with current
  settings* takes the workflow's current ones. **An alias is never taken for the value named**: a
  value the choices never list (`opus[1m]` against `opus`) counts as nothing in force, so a step
  naming `opus` sends it, and an option the run started on an alias is not a starting setting.
- **Every run belongs to a task, whose file is written after every action**
  (`<config_dir>/onehand/tasks/<id>.json`) by one ordered writer, so a late save never lands over a
  newer one; it is kept whatever the outcome. A save that fails is said once in the run's window
  until a write lands. A run with no outcome after a restart was cut off. **A run whose agent
  stopped or whose session went can be resumed**: neither is the run's own outcome, and quitting can
  look like either. Quitting calls off every command still running and waits briefly for each to
  exit, then for the queued writes, so a run's last save is not lost.
- **A run records step visits**: each stay at a step, its times, what it kept, its command's result,
  the settings it ran with, and how it came out. Going back is a new visit; resuming closes the
  cut-off visit as `interrupted` and opens a new one of the same step. **A failed run keeps what it
  failed on**: *configuration* when what the preflight would have blocked is found only while
  running (the agent no longer configured, a mode or step setting not offered or refused, no check
  command, a workflow that no longer validates), *forge*, or *other*.
- **Each visit's start and end is pinned as a commit** under
  `refs/onehand/tasks/<task>/<run>/<visit>/<start|end>`: the work as it stands, untracked files in
  and ignored ones out, the person's index untouched, kept from `git gc`. The start mark lands
  before the step's first action touches the work; one commit serves a visit's end and the next's
  start. A mark that cannot be pinned is logged and left out and never stops a run: gates read the
  measured facts, not the commits. While a mark is pinned, an approval, a revision or an ending
  waits for it, so no prompt is sent to a run already over. A press is routed by task, so any
  window can make it. A run taken up again pins the marks the app quit before pinning.
- **The uncommitted work's fingerprint is FNV-1a**, never std's hasher, because it is compared after
  a restart, possibly by a build made with another Rust; an untracked file counts by its contents,
  since the step after a failed check often fixes the file the change before it created.
- **What waits for approval is shown from the run**, not the transcript: *Review…* opens the kept
  answer, so a run resumed in a new session is not approved blind. A press the run no longer waits
  for is not an error: *Continue* shows what it waits on now, saying *The answer changed since you
  opened it.*, and *Revise…* refuses in place, keeping the note.

## Starting, queueing and resuming

Code: `crates/app/src/shell/workflows.rs`, `crates/app/src/workflows_page.rs`, `crates/core/src/preflight.rs`, `crates/app/src/agent_check.rs`, `crates/core/src/task/queue.rs`

The composer's `+` menu and the keymap's `run_workflow` (no default key) open the launcher on the
project on screen. A checkout workflow starts a session there; a worktree workflow first cuts
`workflow/<title>` (or the first free `-N`) and adds it to the project.

**A new branch starts from the project's base branch** (`crates/core/src/base.rs`): *From* in the
launcher, on a project's page and in the *New worktree* and *New branch here* dialogs, else *Base
branch* in Settings ▸ Projects, else the default branch of `origin`; none is a refusal, and `HEAD` is only ever picked
(*Current branch*). It is fetched first, and *Cancel* calls that off. One that cannot be fetched is
said, with *Start from the last copy* there; off screen (a board, a schedule, a tool) the start is
refused. The worktree records the branch and the commit it started at, and a run's pull request goes
into it when it is a branch of `origin` somebody chose, else into the default. GitHub closes no issue
for a pull request into another branch than the default.

A command step naming no command needs the project's check command, set on the project's page
beside *Run check* and kept in the workspace file.

**Workflows are written on a page of their own**, from the rail's *Workflows* row (both docks go,
the row highlighted; Settings has no Workflows page):

- The cards: the person's own (*Yours*) first, then *Built in*, four to a row on a wide pane and
  fewer as it narrows, *New* the one primary; a search over names and descriptions, the cap applied
  after it (*Showing N of M workflows*; *No workflows match*). Hovering a card turns its edge the
  muted ink with no fill. Enter on a focused card opens it. A card's ⋯ holds *Export…* and, on the
  person's own, *Delete…* (asked); neither opens the card. An unreadable file's card names the file
  and says *Cannot be read: …* in the warning ink; pressed, it shows the reason and *Delete…*.
- Pressing a card opens its workflow in the editor, a page of its own; a shipped one opens
  read-only, its fields disabled and no *Save*, changed by *Duplicate to edit* (*<name> copy*).
- The editor sets the workflow's fields (*About*, *How it runs*) in a column beside *Steps*; the
  steps run down a rail, a numbered dot each, one open at a time in the column beside them, each
  saying where its failure sends the run back (*on failure ↑ 2*) and its first problem without
  being opened; its ⋯ holds *Move up* and *Move down* (refused at the ends) and *Remove*. ↓ and ↑
  with no field holding the caret open the next or previous step; Esc closes the step, then goes
  back to the cards. Narrower, the fields stack over the steps; narrower still, the steps alone,
  an open step taking their place under *Steps* (back). A prompt has *Write larger…* (*Read
  larger…* on a shipped one), a dialog with what it may use, *Use prompt* and *Cancel*.
- A name another workflow has is said in the bar along the editor's foot (*Another workflow is
  already called …*), and *Save* refuses until it changes; one write lands at a time, and the saved
  workflow stays open. *Cancel* and *Workflows* (back) ask, as Esc does, when the form holds changes
  (*Discard the workflow being edited?*, *Keep*, *Discard*); closing the window asks *Discard the
  workflow being written?*.
- The draft, the pick and the search are the page's, held per window, so leaving and coming back
  finds them as they were. The pick is kept by key (a file, or a shipped workflow's id), never by
  place, as the list is read again after every save.
- *Run…* on a card asks which project at once. *Run…* in the editor's head refuses while the
  workflow holds changes or was never saved, as a run starts from what is saved; otherwise it asks
  which project, the one selected in the rail first, and opens the launcher on it with the workflow
  picked.

**The launcher** reads, top to bottom: the workflow menu, what it does and where, a collapsed
*Preview* (a line with where it works, its timeout, misses and version; a line per step; the first
prompt as the agent would receive it, filled as the brief is typed, in a scrolling box), *Title*,
*Details* and *Instructions*, then what the preflight found (blocks in the danger ink) above *Run*,
spent while a block remains; it scrolls so its footer stays.

**A start is preflighted before anything of its own** (`onehand_core::preflight`): one pure
function returns findings, each blocking or only saying, with where it is changed. It never cuts
or starts; whoever carries the start out still does. It judges the configuration that will
actually run, and the app gathers the facts without reaching the disk or network in a render. Who
each connector acts as is asked off the UI loop at launch and on *Check again* in Settings ▸
Connections; until it answers the account blocks nothing. Whether the folder is in git and which
forge serves it are read when the launcher opens; until they land, neither blocks. A Resume and a
Retry are judged by the run's own setup, a *Retry with current settings* as a new start is
([tasks.md](tasks.md#retry-and-resume)).

| Check | Blocks when | Says |
|---|---|---|
| Workflow | it is not there, or validation finds problems (each listed, first) | |
| Agent | none is configured, or the one named is no longer | |
| Mode | a raw mode the run names: the agent's current offer, learned in this process from the spec as it is now, does not hold it | the mode is not known yet, with *Check the agent* |
| Level | never | the run, or a step on the run's agent, at *Auto* its agent has no mode for: *Auto is not offered by <agent>: it runs at Manual.* |
| Step settings | an agent step's mode, `model` or option id is not in the agent's offer as learned (eight at most, then how many more), e.g. *Step 3 (Implement): the agent offers no `opus` for `model` (it offers: strong, cheap).* | another option's value not in it: not known yet under the model the step runs on, checked when the step starts; nothing of the offer known yet, once for the whole workflow, with *Check the agent* (not said when the mode's own *not known yet* is) |
| Check command | the workflow runs the project's check command and the project has none | the workflow runs no command: nothing verifies the work |
| Place | a worktree workflow on a folder outside git | for a new checkout run, a person's own prompted session in the same checkout, by name (*Your session “…” works in this checkout too …*); the place taken by another task, naming it (a Retry of a checkout task too) |
| Base | no base branch is set or picked and there is no `origin` | |
| Forge | `gh` missing or signed out, as last seen, and the workflow has forge steps (*GitHub cannot be used: `gh` is not signed in …*, *Changed in Settings ▸ Connections.*) | forge steps and no forge serving the project: *No forge serves the project: the forge steps pass at once, and the branch is the result.* |
| Limits | | the timeout and misses allowed, from the snapshot that will run (*Limits: 45m of work, …; 3 failed turns …*) |

**What an agent offers is learned whenever it comes up**, a person's session included: its modes
and each config option's values, kept per agent spec (command and arguments, compared whole) for
the life of the process. An edited spec is another spec; a restart forgets, so an upgraded adapter
is never judged by an old list. Only a current list blocks; otherwise the mode is *not known yet*
and the drive's check at the step stays the authority. An option's values are only certain under
the model in force when learned, so a step is judged on other options' values only where an id is
missing.

**Check the agent**, beside a mode or step settings not known yet, starts that agent in the project
with no session, reads the modes and options its `session/new` answers with, and closes it, off the
UI thread, prompting nothing and never taking the adapter parked for the next session. It is the one
check that costs an agent start, so only its press runs it. The launcher, judged every frame, turns
*not known yet* into a block or nothing; a dialog judged once says beside the button what the agent
offers. A failure to come up, or no answer within 90 seconds, is said there (*… could not be
checked: …*).

**Every start goes through the queue**, Resume included. A place is the checkout git sees: the
canonical top level of the repository, or a folder's own canonical path outside git, so two projects
that are folders of one checkout share one place. One task works in a place at a time; a start
finding it taken waits, first in, first out, says so in a notification (*… is queued behind <its
title>, working in <folder>*) and shows under *Queued* on the Tasks page, where *Stop* calls it off.
A task called off before its run took a step drops that empty run and reads as stopped by a person;
a resume called off goes back to how it was. **A place is given up only once the work has stopped**:
a run ending while its session's turn goes on keeps it until that turn ends, the agent goes or the
session closes, or thirty seconds pass, and a command step ends only once its process group
exited. The end mark is pinned first; then the next task waiting starts in the window it was asked
from. A worktree workflow's worktree is its own place, so it never waits.

The launcher keeps the new task before asking for its place, so one waiting survives a restart.
After a restart nothing is running or queued: a task whose last run has no outcome reads as
interrupted, under *Needs attention* with *Resume*, *Retry* and *Dismiss* (kept as history, never
offered again), beside those that ended exhausted, failed or timed out; a project page links there
with one line saying what its tasks need. Nothing restarts an agent by itself. *Resume* adds the
task's folder back as a project if it left the workspace, starts a session on the run's agent and
resumes the run, which also starts a run that never took a step. *Retry* starts a new run instead
([tasks.md](tasks.md#retry-and-resume)).

**A board starts a next run on an existing task** when one of its issues enters another workflow
column: that column's workflow, from its first step, on the task's own place (project, folder,
branch and forge), carrying no answer, with the agent, mode, check command and timeout a new task
takes now. It keeps the column's name, which labels it in the task's detail, and is handed what the
run before last answered as `{handover}`; a Retry of it keeps both. It is refused while the task
works, once its worktree was removed, or while another branch is checked out than the one its last
run worked on. [board.md](board.md) says when a board starts one.

## Checking it by hand

The workflow mock agent plays an agent's part, so each case runs in seconds without an API key. Add
it with the script's absolute path (the agent starts in the scratch project, where a relative path
is `MODULE_NOT_FOUND`), first in the agent list, since a run takes the first:

```toml
[[agents]]
name = "Mock workflow"
command = "node"
args = ["/absolute/path/to/onehand-gpui/crates/core/examples/mock_workflow_agent.js"]
```

The words in a brief's title that change its play, and what `--settings` offers, are in the
script's header. It never edits during a plan or commits in a checkout, so the `code_unchanged` and
`uncommitted` carry-ons need a person changing the work mid-step.

Use a scratch repository with one commit, open as a project, its check command
`sleep 5 && grep -q 'check: pass' mock-workflow.txt`, and *Work in checkout* unless said otherwise;
`git checkout . && git clean -fd` between cases. Walk:

- **Runs:** brief `go` with *Continue* (done; on a branch, one commit); `miss` (exhausted after
  four misses, *Needs attention*, rail count); `fail-check` (Verify fails, Implement reruns with the
  output, done); *Revise…* (no miss counted, *Review…* shows the kept answer); *Stop* during
  Verify's `sleep 5` (no `sleep` left: `pgrep -f 'sleep 5'`); `git for-each-ref refs/onehand` after
  a run (a `start` and an `end` per visit).
- **Restarts:** quit mid-Implement, then *Resume* (marks kept, done); quit at the approval, then
  *Resume* (waits again).
- **Queue:** two tasks in one checkout (the second queued, named in the notification, starts by
  itself); *Stop* on the queued row (to *Finished*, no run kept); *Dismiss* (kept with
  `"dismissed": true`); *Run check* passing and with `false`.
- **Retry:** from an earlier step via *From …*; of a done and a dismissed task; after a rename
  (keeps *version 1*); after changing the timeout or check command (the dialog's warning lines,
  *Retry with current settings* starting at the first command that changes); with nothing changed
  (*Nothing differs from the last run's configuration.*); with the workflow deleted (blocked);
  a workflow edited under a run (the snapshot still runs).
- **Files:** an unknown key (`steps[N].gate`) in a file and an import; export then import (name
  clash, then a new id at version 1).
- **Launcher:** *Preview*; *From* on each kind of branch, with no network, *Cancel* while it
  fetches; a worktree workflow outside git; *Check the agent* on an edited spec (no
  session, no prompt, no adapter left: `pgrep -f mock_ui_agent`); an agent that does not exist; the
  *Limits* line; a shared checkout; a signed-out `gh`; no forge.
- **Forge** (a GitHub project with CI, *Work an issue*): push, draft, out of draft once checks pass;
  a failing check repaired; no CI (draft left after ten minutes); no GitHub `origin` (forge steps
  pass at once).
- **Worktree removal** on a merged *Work an issue* task: removed; refused while a terminal (or a
  shell `cd`ed into it) uses it, with commits past the merge, with untracked files, with another
  branch checked out, or when something changed after the modal opened; a project in a repository's
  folder removes the worktree's top.
- **The page:** cards, search, keys, narrow widths, a draft kept across pages and asked before it
  is dropped, *Run…* from a card and refused on unsaved changes, *Write larger…*, a shipped and an
  unreadable workflow, the check command on the project page.
- **With `--settings`** (a duplicate of *Work in checkout*, brief `go fast`): a step setting
  `model` `cheap` (its *Settings* note and answer), going back restores it, a step naming nothing
  goes back to the start, `opus` blocked, `effort` `high` under `cheap` failing at the step,
  `effort` `max` refused (*Max effort is not available on this plan*), *Check the agent* learning
  the options, the editor before and after the check, no agent configured, a shipped workflow's
  choices, what a visit ran with on the task's detail, an option set twice.
- **Issues and the task detail**: the *Template* row (*Bug* fills *Problem*, *Scope*, *Acceptance*
  and *How to check* and adds `bug`; a project's `.github/ISSUE_TEMPLATE/*.md` offers its own
  instead; the facts line says *No … written*, never for a free-form body); the Issues page (its
  head, what it keeps across pages, covering the list when narrow, *Open in Issues* pinning an issue
  *Outside current filters*); one file under the tab and the page (one sync); a kept draft and *Drop
  this draft?*; the task detail's *Awaiting approval*; at the narrowest dock and largest zoom the
  primary action and *Step · step N of M* drawn whole.
