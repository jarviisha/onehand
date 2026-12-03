# Tasks

The Tasks page and the task model behind it, as built. [workflows.md](workflows.md) holds the
engine and the run's drive and carrier.

## What a person gets

One page that answers three questions about the work onehand does on their behalf: what is
running, what needs me, and what has finished.

- **The Tasks page** opens in the agent pane, from a rail row beside *Overview*. The row
  shows how many tasks need attention, and shows nothing at zero. A keymap command opens it too, with
  no default key.
- **It covers the window's workspace** and can be filtered by project.
- **Four groups**, in this order:

  | Group | Holds | Row actions |
  |---|---|---|
  | *Needs attention*, waiting | a live run waiting for approval, out of time, or on a card its session parked; it keeps its place | Extend (out of time only), Open session, Stop |
  | *Needs attention*, ended | a run that ended exhausted, failed, timed out or interrupted; its place is free | Resume (interrupted only), Retry, Dismiss |
  | *Running* | the one run working in each place | Open session, Stop |
  | *Queued* | tasks waiting for their place to be free, and a board's task out of time whose Extend waits for a team place | Stop |
  | *Finished* | done, stopped by a person, taken over, dismissed | none on its row; Retry in its detail |

- **Every entry in *Needs attention* comes with an action**, and it stays until a person takes one.
  A waiting run is answered in its session; an ended one is resumed, retried or dismissed. Dismiss
  moves it to *Finished* and keeps its outcome.
- **The project page does not list a project's tasks**; this page, narrowed to the project, does.
  In its head the project page offers **Run check** when the project has a check command.
  Pressed with a project on a host selected, with no project, or on one with no check command, it
  says so (`WorkspaceDrive::check_target`).
- **A row says where its task came from** when a person did not start it: a schedule's task reads
  with the schedule's name before its workflow's (*Nightly code review · Prompt*), one a tool
  started with *by a tool*. Kept on the task, so it holds after the schedule is renamed or
  deleted. See [schedules.md](schedules.md). A board's task reads *from the board · <workflow>*,
  fails unwatched and closes its session when done, as a schedule's does. See [board.md](board.md).
- **A task keeps the issue it was started on**, apart from what started it: a board's start,
  the `start_issue` tool and *Start task…* on an issue all name it, by the project and the project's own number for the issue.
  A board's task from before the issue was kept still names its issue through where it came from.
  The Issues views read it to show the work on each issue, and a task's detail and the board
  lead back to the issue by it.
- **A start takes its issue first** (`issues::link::take_for`), with the task's id, before
  anything is made or a worktree cut (`control::start_task_as`): `start_issue`, *Start task…* and
  the board's start alike. Taking it moves the issue from *New*, *Ready* or *In review* to *In
  progress*, with a note naming the task and its run. *Start task…* starts as `start_issue` does, a supervised task from the
  issue's brief, with no origin, since a person started it; offered while the issue is open and
  free, it asks only the workflow (*Work an issue* first, never one that works in the checkout),
  and what refuses it is said on its dialog, which stays. Held by other work, or closed, the start makes nothing and says why (*#N is being
  worked by another task*). One that took the issue and then failed before its task was kept
  gives it back, guarded by the task's id (`link::give_back`). Retry, Resume and Extend of a task
  naming an issue take it the same way for the run they make or continue; refused, the task is
  untouched and the reason is said in the window, a Resume's as *Not resumed: <why>*. An issue
  since deleted refuses them too (*There is no issue #N.*). What refuses a renewal without the
  issue (the task at work, its worktree removed, the work moved) is asked before the take; one the
  tasks refuse only after it holds the issue again for the run the task last made. A project with
  no issues file on this machine, on a host, holds nothing and refuses nothing.
- ***Work here* takes the issue for a session** whose conversation is named once its agent names
  it, and then notes on the issue that the session took it up; the note lands only if that
  naming take went through. Refused, it starts nothing. Taken, and then no session to hold it
  (none could start, the window closed, or the session, or its window, closed before its
  conversation was named), it is given back, letting go only a session's hold not named yet
  (`link::give_back_unnamed`). The give-back is heard by the app, not the window, so it is
  written after the window has gone.
- **A person's mark and the hold.** Marking an issue *New* or *Ready*, or closing it, lets its
  hold go in the same change, so what that work reports later is stale and changes nothing;
  marking it *In progress* or *In review* keeps the hold. *Hand on* lets the hold go alone, with a
  note (*Handed on from <what>*). Both are refused while the holding task is queued, running or
  waiting (*It is at work: Stop it first*), and go through once it is at rest. A session that holds
  is never at work in this sense: handing it on only ends its claim on the issue.
- **A run's end reports to its issue** (`link::owed_by_end`), as the tasks say it
  (`Signal::IssueEnded`), for every task naming an issue, whoever started it: ended done, it lets
  the issue go, *In progress* moving to *In review*; taken over by a person, the issue passes to
  that session's conversation, as its agent named it; any other end keeps the issue held, the work
  unfinished. Each leaves a note on the issue (*Task t (run r) ended done*, *… ended unfinished*,
  *… taken over by a session*), with the pull request the run opened. The report names its run,
  so one landing after the issue was marked or handed on is stale and changes nothing. A board
  task's report is written before the board's *Done* for the same end, which comes only after a
  later read of the file; the issues file writes in the order asked. A dismissed task naming an
  issue gives its hold back once the dismissal is written (`Signal::IssueLetGo`,
  `link::give_back`). A failed write is said in a window holding the project.
- **A task may finish its issue** (`Task::finishes`): a person's choice when starting it, never
  a board's, a schedule's or a tool's, and off unless chosen. Kept on the task, so a Retry, a
  Resume and a next run carry it. Its run ending done then closes the issue as *Done* in the same
  guarded report, the hold let go (*Closed: task t (run r) succeeded*), even after a person
  marked the issue *In review* meanwhile, a mark that keeps the hold; any other end reports as
  any task's does. An issue kept in step with a forge and linked to it is never closed by a run,
  chosen or not: it goes to *In review*, and the forge's own close, which merging its work makes,
  brings *Done* at the next sync. That is the board's rule for entering Done, said once
  (`Issues::forge_closes`), here with the forge the issues file says it is kept in step with;
  `issues::closes_itself` answers it for an issue. A task file from before the choice reads as not
  finishing.
- **At boot**, once the tasks are read, the issues file of each project on this machine is read
  off the UI thread, and what a write cut off by the last exit left owed is written, in order
  (`link::owed_at_boot`): the report of a holding task's last run that ended done or taken over,
  and the hold of a task no longer kept, or dismissed, given back, unless it was taken since the
  boot began: a start racing the boot, its task perhaps not kept yet. An end that keeps the issue is
  not reported again, so a second boot writes nothing; nothing is ever taken at boot.
- **A board holds its task** while an entry in one of its columns names it: the history cap passes
  over it, and *Dismiss* refuses it (*It is on its board; remove it from the board first*), the
  board's *Remove from board* letting it go instead. Between two runs, while it is not queued,
  running or waiting, its line starts with where the board holds it, in place of *from the board*:
  *on the board at <column> · <workflow> · <what it said>*, so a long ending cut short never hides
  it and *board* is said once. It stands in the group its last run puts it in, *Finished* after a run done. One in
  the board's Done, or off the board, is history like any other.
- **History is bounded:** the most recent 200 finished tasks per project. The page says how many
  older ones were removed since onehand started.
- **Every box is capped at 50 rows** and says how many more it left out.
- **The project filter** is a picker in a filter bar above the boxes, kept while the page is left;
  a project's page sets it. The boxes stand two by two while the column holds two. A row's actions
  are in its `⋯`, shown while it is pointed at, and on a right-click; under *Needs attention* they
  also stay drawn as buttons.

**The task detail** opens in place of the boxes when a row's text is pressed, read as a page at
the prose width. It shows:

- **a trail**: *Tasks* to go back (Esc too) › the project › the row's name (where it came from, or where its board holds it, then the workflow), as a breadcrumb, then what can be done with the task: the most
  fitting a primary (a secondary while *Awaiting approval*, *Out of time* or the way out holds the view's one
  primary), the next a secondary, the rest in ⋯ (*Retry…* on a finished task, and *Remove worktree…* in the danger ink once its pull request reads merged); ⋯ is
  always drawn, so that late arrival shifts nothing;
- **a head**: the title, large, and a muted line: the issue the task works (`Task::issue`), by its
  forge's reference where its brief closes one there, else `#N`, pressed to show it in the
  Workbench's Issues mode, then the row's line, led by *on the board at <column>* as the row is; a project not in the
  window, or a number its issues file no longer keeps, is said in a notification instead, naming
  the issue as the link does;
- **Way out**, as core's `task::work::way_out` decides it: on an ended task, and on a done one that
  opened a pull request, while it has something to say or a pull request was read. Why it ended or
  where its work stands, in the words of `next_action` given the pull request as read; under it the
  pull request the task opened (`pull_request_said`), pressed to open it, its place kept while it
  is read; then *Retry with current settings…* when that is a way out (first for a configuration
  failure), or *Refresh* after a read that failed, which reads it again. The pull request is read
  when the detail opens (`Task::pull_request_ask`), and an answer is kept only while the detail
  still shows that task and its last run is the one asked about;
- **Awaiting approval**, while the last run waits on one, in a page's box with its mark and title in the warning ink: its answer (its last 60 lines, said
  when cut, *Review…* opening all of it), *Revise…* and *Continue* each beside what it starts, and
  *Open session*. It is answered here as on the strip, through the same call: each press carries
  the visit it was drawn from, and one the run no longer waits at shows the new answer instead;
- **Out of time**, while the last run waits after its time ran out, in the same box and inks: how
  long it worked against what it was given, *Extend* beside what it gives, and *Open session*; gone
  once Extend was pressed and waits for a team place, which the head's line says. *Stop*
  is the trail's;
- **Run N**, or *Run N · <column>* for a run a board started in one of its columns (`Run::label`),
  the last run's timeline as a vertical stepper (a dot per visit on a rail, a check once
  it ended, its number ringed in `info` while it runs): one line per step visit (the step, why it ended, when it
  started and how long it took), each opening onto what it kept or printed (its last 60 lines) and
  the files it changed between its start and end marks, with their added and removed lines.
  Pressing a file shows its line diff in the transcript's diff renderer, cut at 400 lines; a binary
  file is listed but does not open. A visit under way, on a task at work, says *In progress*; an open
  visit of any other task was cut off by a quit or a lost session, says *Cut off* and gives no
  duration; one with a mark missing says *No marks were pinned for this visit*. A read that fails says *Reading
the diff failed: <why>* in the warning ink. The timeline draws the newest 100 visits and a visit
lists 100 files, each cap said;
- **Earlier runs**, newest first and the newest 20 of them: the run's label (*Run N*, or *Run N ·
  <column>*), how it ended and when, each opening onto the same timeline. A board task's runs so
  read as the columns it went through.

What a visit changed and a file's diff are read off the UI thread when opened, from the run's
worktree, or from its project once the worktree is gone; while they are read the detail says so.

## The model

```
Task ──< Run ──< Step visit
 │        │        ├─ visit id, step id, started and ended at
 │        │        ├─ marks at its start and end ── refs/onehand/… in the repository
 │        │        ├─ what it answered or printed, and how it came out
 │        │        └─ its command's result, on a command step
 │        ├─ snapshot of the workflow (frozen when the run starts)
 │        ├─ session it used
 │        ├─ the pull request it opened, when it did
 │        └─ outcome, and what a failed one failed on
 ├─ source (the launcher, a project's check, an issue)
 ├─ brief (workflow tasks only)
 ├─ place (checkout or worktree + branch), shared by every run
 └─ outcome = the last run's outcome, or Dismissed
```

- **A task is the work. A run is one execution of it.** Retry starts a new run. Resume carries on
  the same run with its marks kept.
- **A task is anything with a lifecycle and an outcome:**
  - a run (`workflow::Run`);
  - the project's check command run on its own.

  A plain agent session is not a task and never appears on the page.
- **A task uses a workflow; it does not own one.** There is no "workflow run": each of the task's
  runs keeps a snapshot of the workflow it started with.
- **The place belongs to the task.** Every run works in the same checkout, or the same worktree and
  branch, so a retry sees the work the run before it left.
- **A task's session is named for the task.** Every session a run starts, a Resume's included,
  takes the task's title as its name unless it already has one, so the rail tells runs apart
  rather than showing each by the first line of its prompt. A step that names its own agent works in
  a session of its own, named `<task title> · <step label>`, opened unshown when the run first
  reaches the step ([workflows.md](workflows.md#a-steps-agent)); finishing a schedule's or a
  board's task closes all of a run's sessions, not only the first.
- **What a run keeps beyond its outcome is optional in its file**, added beside the old fields and
  never in place of one: what a failed run failed on (configuration, forge or other), the pull
  request its pull request step opened, and each command visit's result (passed or not, the exit,
  how its output ended, and the commit and the fingerprint of the work it ran on). The task file
  has no version, so a file written before them reads with them absent: the failure reads as
  *other*, and what is drawn of the rest says *not recorded for this run*, never a guess. An older
  run's check is the commit alone only where a command step's visit says its command passed; a
  visit cut off while its command ran, and a retry carrying the last run's commit for its push,
  check nothing. An older run's pull request is read from a pull request step's visit done on the
  forge. An older build reading a newer file drops them the next time it saves the task; the task
  is never lost.

### The life of a task

```mermaid
stateDiagram-v2
    [*] --> Queued: started
    Queued --> Running: its place is free
    Running --> Waiting: approval or card waits
    Waiting --> Running: approved / answered
    Running --> Ended: exhausted, failed, timed out, interrupted
    Running --> Finished: done, stopped by a person, taken over
    Waiting --> Finished: stopped by a person, taken over
    Waiting --> Ended: interrupted
    Queued --> Ended: app restarts (interrupted)
    Queued --> Finished: Stop before its first step ran
    Queued --> Ended: Stop on a resume or retry (back as it was)
    Ended --> Queued: Resume (same run) / Retry (new run)
    Ended --> Finished: Dismiss
    Finished --> Queued: Retry from the task detail
```

*Waiting* and *Ended* are the two halves of *Needs attention*. **Every start goes through the
queue**, Resume and Retry included: a task resumed while another works in its place waits as
*Queued*. *Queued* that finds the place free moves straight on, so a person never sees it.
**Stop on a queued row calls off that start only**: a resume or retry goes back to *Ended* with its
earlier run untouched, and a task that never ran a step goes to *Finished*, stopped by a person,
with no empty run recorded.

**Queued, Running and Waiting hold the place; Ended and Finished do not.** A run gives its place up
only once its agent's turn is over and its command's process group has exited, never when Stop is
pressed, so the next task cannot start on work still being written.

**A task waiting for room still holds its place.** It works, not waits on a person: it is at a full
step (*Waiting for room at <step>*, in its row and its session's notes), sits under *Running*, and
its budget is paused. It goes on when a task holds room at that step no longer, first in first
out; the rules are in [workflows.md](workflows.md#the-engine).

Which group a task sits in is never stored: it is worked out from the task's last run, so the page
and the rail count cannot drift apart.

### Retry and Resume

**A next run** is a board's: a task whose issue enters another of its board's workflow columns
gets a new run of that column's workflow (`TasksDrive::next_run`), on the same place as its last
run, at the first step, carrying nothing but what that last run last answered (`{handover}`), with
the agent, mode, check command and timeout a new task takes now. It keeps the column's name
(`Run::column`), which labels it. It takes its issue for the new run first, and is refused while
other work holds it. It is driven off screen, and refused on a task at work, on one
whose worktree was removed, and on work with another branch checked out, as a retry is. A task's
runs may so be of different workflows; Retry and Resume read the last one.

| | Resume | Retry |
|---|---|---|
| Run | the same one | a new one |
| Offered for | an interrupted run only (the agent stopped or the session went: `Outcome::resumable`) | every outcome under *Needs attention*, and *Finished* from the detail; a dismissed task retried is live again |
| Workflow | the run's own snapshot | the previous run's snapshot; *Retry with current settings* runs the newest version |
| Starts at | where it was, marks kept | the first step that cannot be carried over (below), or an earlier one picked in the dialog; a run that got to the end starts at the first step by default |
| Misses | as they were | from zero |
| Place | through the queue | through the queue |

**What a retry carries over is decided step by step, from the first.** A step's output, and an
approval of it, carry over only while that step's configuration is the same in the workflow the
retry uses as in the one the previous run used, and so is everything it reads: the steps its
prompt names, the step it approves, its `on_fail`. The first step that differs, and everything
after it, runs again, approvals included. A step id kept with a new prompt is a different step.
With the previous run's own snapshot, nothing differs, so a retry starts where that run stopped.

**The work is compared with where the previous run left it**, its last visit's end mark:

- **Another branch checked out** refuses the retry, naming the branch to check out again: marks and
  outputs read against another branch would be wrong.
- **The work changed** (another head, or other uncommitted changes) is said in the retry dialog,
  and the retry still carries outputs over, since a person fixing something by hand is the usual
  reason to retry. The new run's first mark records the work as it now is.

A run cut off before its last visit ended is compared with that visit's start mark instead
(`Run::last_mark`). A retry with no mark to compare against, or whose comparison fails, skips this
check. **A check task is retried at once**, with no dialog: it is a fresh run of its one step.

**A Retry and a Resume are preflighted by the run's own setup** (`onehand_core::preflight`, kinds
*Retry* and *Resume*), since that is what runs: its agent, its mode, its check command and its
forge. Settings changed since neither blocks it
nor clears a block, and a block says so: *the run keeps its own setup*. The Retry dialog lists what
the preflight found under its description, blocks in the danger ink, and *Retry* is spent while one
remains (Enter does nothing then). A block of the run's own agent, mode or check command says
that *Retry with current settings* runs with what Settings say now. A Resume blocked is said in a
notification where it was pressed, and nothing starts.

**The Retry dialog says what it keeps** before it starts anything, one line each from the last
run: the agent, the mode, the check command, the timeout (*no limit* for `none`) and the workflow's version. A line that
Settings now say otherwise for says what they say, in the warning ink, and that *Retry with
current settings* runs it.

**Retry with current settings** is a second action beside *Retry*, never a change to what *Retry*
does; *Retry* means only "as the last run was". It runs **the task's own workflow, by id, at the
version on offer now**, with the rest of the configuration from where a new task takes it: the
first agent configured, the workflow's own timeout and mode, and the project's check command. Its dialog
says, before anything starts, what changes (*Mode: plan → auto*, one line each, or that nothing
does), where it starts and why (`StartWhy`), and what its preflight (kind *Retry with current settings*, judged
as a new start is, validation included) found. A workflow whose id is no longer on offer, or that
no longer validates, blocks.

**Where it starts is the earlier of two points**: the carry-over start for the version it runs,
and **the first command step before it whose command changes**. A command step's command is its
own, or the check command when it names none, compared as the last run ran it against as this run
will. Not the last command step: in `Implement → Verify (project check) → Package (own command) →
Push`, a changed project check starts at Verify, since starting at Package would push work the new
check never ran on. A changed agent, mode or timeout moves no start. On work changed since the
last run stopped, the start is held at the last command step up to it, as for *Retry*.

**The dialog has a step menu**, *From …*, listing the first step up to where the retry would start;
it defaults to that start, or to the first step when the last run got to the end. The description
says where the pick starts, why, and how many answers it carries; only the steps before it carry.

In code: `Run::retry_offer` (`crates/core/src/workflow/run/retry.rs`) says the latest step a
retry may start from and the one the dialog offers first, the work having changed or not; it is
built on `Run::retry_start` (where a retry would start), `Run::retry_offered` and `Run::recheck`.
`Run::retry_plan` says where a retry from a picked step starts and how many answers it carries,
which is what the dialog says. `Run::retry_of`
builds the new run from that plan, with `step` and `furthest` at its start and the outputs of the
steps before it. A step counts as passed by where it stood in the last run's own template, so
dropping an earlier step never moves a failed one into the past. `Task::retry` pushes it and
clears `dismissed`, so a task let go comes back live and a failure lands under *Needs attention*
again. A check is retried from its one step, so one that passed runs again.
`Run::resume` enters the run's own step on its first start, which is step 0 for a fresh run.
`task::marks::against_blocking` answers `Same`, `Changed` or `OtherBranch`, `Against::refuses_retry`
says why the last refuses, and `Shell::begin_retry` (`crates/app/src/shell/retry.rs`) asks the
question. A Retry asks the tasks' drive first (`TasksDrive::retry_asked`): a check is retried
at once and asks for its place, and anything else is asked about (`Retry::Confirm`). A retry and
a Resume ask for their place themselves; a Resume its preflight refuses is said
(`Signal::NotResumed`). On `Changed` the
start is held at or before the last command step up to it (`Run::recheck`): a retry carries
`verified_at`, and without the check running again on the work as it is now, a push would send
the commit the last check passed on. Enter in the dialog retries as *Retry* does.
`Run::with_current` works out a retry with current settings from the last run, the workflow on
offer by its id (`crate::workflow::newest`) and what a new task of its kind takes now
(`workflow::Current`, from `task::now_for`): what changes, the setup, and the start.
`Task::retry_with` pushes that run, and `Shell::begin_retry_current` asks first. The task
detail is told, per ended task, whether the timeout it would run with now differs from its last
run's (`Work::timeout_moved`, from the app's `task::facts::timeout_moved`), which is when a
timed out run is offered the second way out.

## The architecture

The split stays the one the engine already has: **core decides, the app does.** Nothing below adds
an async runtime to core or a GUI dependency to it.

```
crates/core (GUI-free, blocking)          crates/app (GPUI)
─────────────────────────────────         ──────────────────────────────────────
workflow::template / validate / store     settings: Workflows
workflow::run   (the engine;              task::carrier     ── the run's carrier:
                 workflow::Run)                 │  session events → the run's drive
task::drive     (RunDrive: one run)             ▼
task::tasks     (TasksDrive: every task,  Tasks global ── one per process: carries
                 the queue, a run's end)        │  the tasks' drive, holds the runs'
task            (Task, Run list,                │
                 outcome, group rule)           ▼
task::queue     (who may run where)       Tasks page in the agent pane, rail row
task::files     (Writer, one thread)
task::marks     (commit objects + refs)
```

### Core

- **The engine does not change in kind.** `workflow::Run` (`PipelineRun` before the rename) stays, and
  goes on taking reports and answering with the next `Action`. A task wraps its runs; it does not
  move transitions out of the engine.
- **`Task`** (`crates/core/src/task.rs`) holds its id (its first run's), its brief and setup (the
  project and place), the list of its runs, and whether it was dismissed. Brief and setup are kept
  on the task as well as on each run, so a task called off before its run started still says what
  it was. `Task::outcome` is the last run's, or stopped by a person with no run; `Task::resumable`
  is not dismissed and that outcome unset or resumable. Both are written once in core, as
  `GitStatus::label` is, never per call site. `Task::source` is `Workflow` or `Check`; a file from
  before it, or one an earlier build wrote for an issue it worked unattended (`Issue`), reads as
  `Workflow`.
- **The group rule is pure** (`Task::group`). The app passes what only it knows, `Working::Queued`,
  `Running` or `Waiting`, which maps straight to its group. Otherwise a task not dismissed whose
  outcome is unset (cut off) or `Outcome::needs_attention` (exhausted, failed, timed out, agent or
  session gone) is *Ended*, and everything else is *Finished*.
- **The next action is pure** (`task::work::next_action`), beside the group rule. From a task as
  `Work::of` reads it (the group, with *waiting* told apart into an approval, an
  approval step's open visit, and a card, anything else waiting on a person), whether a forge serves
  the project and the pull request as last read, it returns one sentence, at most
  one primary action and the secondary ones in their order, so no caller picks its own. It matches
  the groups, `Outcome` and `Stop` exhaustively.
- **The history cap is pure** (`task::history::over_cap`): the ids of the *Finished* tasks past the
  newest `KEPT` (200) of each project a task was started from (`setup.repo`, never a worktree),
  leaving out the tasks a board holds (`TasksDrive::held`), which a person cannot dismiss either.
  Recency is the latest move across a task's runs, then its id, which is the nanos it was made at.
- **What happens to every task is the tasks' drive's** (`task::tasks::TasksDrive`), beside the
  runs' (`task::drive::RunDrive`): a request for a place, a start queued or begun
  (`TasksDrive::begin`), a run's end and what it still holds, Stop on a queued task, dismiss,
  retry and the history cap. It reads no disk and keeps no timer; it answers with effects the app
  carries out, and is told what came of them. `task::tasks::link` makes a run's save and its end
  its task's. A new task from the launcher is a `task::Launch`: the first blocking finding of its
  preflight refuses it, then a workflow that cannot be read or no title. One a schedule or a tool
  starts off screen is `Launch::off_screen`, refused by every blocking finding said together, and
  `TasksDrive::start_off_screen` decides the rest: a worktree cut first when its workflow works on
  one, its project kept in the window without being put on screen, then the task kept with where it
  came from and asking for its place. Where a task asked for lands (`Effect::Told`) is the drive's:
  queued, refused, its window gone, or driven (`Input::Driven`). What a task's session is given
  when it is driven (its grant) comes with `Begin::Session`.
- **The queue rule is pure** (`task::queue::Queue`). Given a place, it answers whether a start runs
  now or queues, and which queued task goes next when a place frees up (first in, first out). Every task
  holds its place's lock, a single command included, so a check waits behind a workflow that is
  still editing. A plain session holds no lock.
- **A place is the checkout git sees, not the path a project was opened at.** The lock is keyed by
  the canonical path of the worktree's top level (`git rev-parse --show-toplevel`, symlinks
  resolved), so two projects that are folders of one checkout, or one checkout reached through a
  symlink, share one lock. A folder outside git is keyed by its own canonical path
  (`task::queue::place_blocking`).
- **A run is a list of step visits.** Going back to a step, after a failed command or a revision,
  is a new visit, never a rewrite of the last one: `implement → verify (fails) → implement` is three
  visits. Each keeps its own id, times, marks, output and result, which is what the task detail's
  timeline is drawn from (`workflow::Visit`). Resuming closes the cut-off visit as `interrupted`
  and opens a new one of the same step. Visits are not capped: each ends on a miss or a person.
  The run also keeps its `Outcome` now, so a run with none after a restart reads as interrupted.
- **Each visit's start and end is pinned as a commit.** A `Mark` is a head and a fingerprint of the
  uncommitted work, enough to tell whether two states differ but not to rebuild a diff, so the
  visit also keeps a commit of the work at each end (`Visit::start`, `Visit::end`), made like this:

  ```
  GIT_INDEX_FILE=<temp> git read-tree HEAD
  GIT_INDEX_FILE=<temp> git add -A
  tree=$(GIT_INDEX_FILE=<temp> git write-tree)
  commit=$(git commit-tree $tree -p HEAD -m "onehand mark")
  git update-ref refs/onehand/tasks/<task>/<run>/<visit>/<start|end> $commit
  ```

  The visit id is in the path, so a step visited twice keeps both pairs. The commit's message also
  carries `Branch: <name>`, the branch checked out when it was pinned, so a retry can tell the work
  moved to another branch without the run's schema changing; a mark from before it names none, and
  the branch check is skipped for it. `task::marks::pin_blocking`
  does this with onehand's own author and committer, so a repository with no identity set still
  gets its marks, and reads an empty tree on an unborn `HEAD`. One commit serves a visit's end and
  the next visit's start (`Run::boundaries`, `Run::pinned`).

  It is not `git stash create`, which leaves untracked files out and makes a commit nothing points
  at, so `git gc` prunes it within weeks. The temporary index leaves the person's own index alone.
  The refs are deleted when their task falls out of the history cap
  (`task::marks::drop_blocking`, every ref under `refs/onehand/tasks/<task>/`).
- **One writer, in order.** `task::files::Writer` is the task store's writer: one thread, saves
  carried out in the order sent, `flush` on quit. A finished task's file is kept as history until the
  history cap removes it through the same thread (`Writer::remove`), so a save still queued cannot
  bring a removed file back.

### On disk

```
<config_dir>/onehand/
  workflows/<slug>.toml      was pipelines/, moved at boot
  tasks/<id>.json            one per task, unfinished or in the history; replaces pipeline-runs/
```

The move runs at every boot until there is nothing left to move, and **is safe to stop at any
point and run again**:

- **Each file moves on its own:** the new file is written in full (to a temporary name, then
  renamed into place), and only then is the old one removed. A crash between the two leaves both,
  and the next boot finishes the job.
- **Ids are stable.** A migrated task takes the old run's id, so a file found in both places
  becomes one task, never two. A template already in `workflows/` under the same slug is kept, and
  the old copy is removed.
- **A file this build cannot read is left where it is**, untouched, and listed as unreadable, the
  rule `schema_version` already keeps.
- **An old directory is removed only once it is empty.**

Every old run becomes a task with one interrupted run. There is no way back to an older build,
which this pre-release accepts; that does not excuse a move that can lose a file.

### One instance

**Only one onehand runs on a config directory.** At boot it takes `File::lock` on
`<config_dir>/onehand/instance.lock` and holds it for its life; the kernel lets go if the process
dies. A second instance says that onehand is already running and exits. Without it, two processes
would each hold their own place locks, both run the migration and both write `tasks/`, and the one
ordered writer would be two. More windows open in the one process. It is taken before the
migration it protects.

### The app

- **One `Tasks` global** (`crates/app/src/task.rs`) carries the tasks' drive, which holds every
  task, the queue and the window each queued task was asked from, and holds the runs under way by
  task id (each with its session's uid, if it has a session) and what watches the tasks still
  draining. `Workflows` keeps only the workflows on offer.
- **Every start goes through `task::request`** (`TasksDrive::request`), given the window to speak in (a handle, so nothing that starts a task needs to be inside a
  window): a new task through `task::submit`, which keeps it and then asks (the launcher, *Run
  check*); a schedule's or a tool's through `task::start_off_screen`, whose drive asks once the
  task is kept; Retry and Resume ask for an existing one, the drive asking itself once a retry's
  run is made. A free place starts the task at once
  (`Shell::drive_task`, as `TasksDrive::begin` says); a taken one queues it and says so in a
  notification. A task already running or waiting is left alone.
- **The run's drive and carrier stay the only code that turns session events into reports.** They
  pin the work at every boundary a step change crosses, before the step's first action, and hand an
  ended run to the tasks' drive (`task::tasks::link::finished`). That one keeps the place until the
  session's turn is over (or its agent or session goes, or `DRAIN_LIMIT`, thirty seconds, runs out),
  pins the last end mark, then releases the place and starts the next task in the window it was
  asked from; one whose window or folder is gone stays interrupted, and the place passes on.
- **The page reads its rows per frame** from `task::rows`, the window's tasks (by `setup.repo` or
  `setup.dir`), sorted by `task::sort_listed`
  (core): by group, finished rows by when they last moved, newest first, every other group by
  when the task was made, oldest first. The rail's count is `task::attention`, counted from the same
  rows. `Tasks::working` says what a task does: queued or holding its place, as the tasks' drive
  says (`TasksDrive::working`), and waiting where its run's drive waits on a person (an approval or
  an unanswered card).
- **Stop goes through `task::stop_task`**, whatever the task does: a queued one is called off
  (`TasksDrive::stop_queued`), a live run is stopped (`RunDrive::stop`), and a running check has its
  command called off. A task that ended but
  still holds its place, its session's turn not yet over, has nothing to stop, and its row offers
  no *Stop*.
- **The check command as a task** (`Task::check`) is a run of a template named *Check* with one
  command step whose `on_fail` is empty, so a failure ends the run failed. The template is made on
  the spot and never saved or validated. *Run check* on the project page keeps the task and asks
  for its place like any other. It runs on the same drive as every run, with no session: a drive
  started without one (`RunDrive::start` with no chat) arms no timeout and carries out only what needs
  no session. It pins the start mark, runs the command with a cancel flag, reports
  `command_finished` (passed on the exit status alone, so a folder outside git or a repository with
  no commit passes too) (or `stopped` by a person when called off), says *Check passed in <project>*
  or *Check failed in <project>* in the window it was asked from (nothing when stopped), then pins
  the end mark and gives the place up.
- **The history cap runs** in the tasks' drive once the tasks are read at boot and whenever a task
  lets go of its place, is dismissed or is called off. Each task past the cap has its file removed,
  leaves the drive, and has its marks dropped off the UI thread; a failure is logged. How many went is counted
  per project since boot only.
- **After a restart nothing starts by itself.** A task that was running or queued comes back
  interrupted, under *Needs attention*, and waits for Resume.
- **Worktrees are never removed unasked.** A task's worktree may hold unpushed commits. Once its
  pull request is merged a person may press *Remove worktree…* in the task detail's ⋯, in the
  danger ink, once it has read the pull request merged (`Act::RemoveWorktree`); the task's marks
  stay until the history cap drops them. What happens when is the tasks' drive's, which also holds
  what a person pressed and is still being done (`TasksDrive::acting`), so a button waits wherever
  it is drawn.
- **What a removal is judged on.** Its modal names the folder and the branch, in the danger tint.
  The judgement is core's (`worktree::removal::judge`), on facts read off the UI thread when the
  modal opens and again when *Remove* is pressed: it refuses while the forge cannot be read or says
  the pull request is not merged, while the branch holds commits past the head the forge merged (or
  that head is not in this clone), while anything is uncommitted or untracked, and while anything
  of onehand's uses the folder in any window: a project open inside it, with its sessions,
  terminals and the Workbench's unsaved files, a task still working there, or any shell or Neovim whose directory is inside it now,
  as the system says (`/proc/<pid>/cwd`, so on Linux; elsewhere the projects open on it are what
  tells). Every reason is listed; onehand closes nothing for the person. The branch is judged by
  the forge's merged head, not by `git branch -d`, which refuses the usual squash merge and cannot
  see a remote branch deleted after the merge: a branch holding nothing past that head goes with
  `git branch -D`. It is the task's own branch, and only that: a worktree with another branch
  checked out is refused. What is removed is the worktree's top, found off the UI thread, since a
  project in a folder of its repository works in that folder of the worktree. If `-D` fails, the
  worktree stays removed, the branch is kept, and the failure is said. A removal is kept with the
  task (`Task::worktree_removed`), so nothing offers it again, even when the window it was pressed
  in closed while it ran. Each step (the judgement, the question, the judgement again and the
  removal) is the tasks' drive's (`Effect::JudgeRemoval`, `ConfirmRemoval`, `RemoveWorktree`); the
  shell reads what uses the folder in each window and asks.

## Not built

- **A cap on concurrency across every task.** A task waits only for its place.
- **Arbitrary commands as tasks.** Only the project's check command, until a real need shows.
- **Plain sessions on the page.** A card a plain session parks is signalled on the rail.
- **Warning when a task starts beside a person's own session** in the same checkout.
