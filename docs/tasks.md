# Tasks

The Tasks page and the task model behind it, as built. [workflows.md](workflows.md) holds the
engine and the run's drive.

## What a person gets

Code: `crates/app/src/tasks_page.rs`, `crates/app/src/task/listing.rs`, `crates/core/src/task.rs`, `crates/core/src/task/history.rs`

One page answering what is running, what needs me, and what has finished.

- **The Tasks page** opens in the agent pane from a rail row, which counts the
  tasks needing attention (nothing at zero; a card in a task's session counts here, never under
  Sessions too), and from a keymap command with no default key. It covers the window's workspace.
- **Four groups**, in this order:

  | Group | Holds | Row actions |
  |---|---|---|
  | *Needs attention*, waiting | a live run waiting for approval, out of time, or on a card its session parked; it keeps its place, unless a board's (which gives it up) | Extend (out of time only), Open session, Stop |
  | *Needs attention*, ended | a run that ended exhausted, failed, timed out or interrupted; its place is free | Resume (interrupted only), Retry, Dismiss |
  | *Running* | the one run working in each place | Open session, Stop |
  | *Queued* | tasks waiting for their place, and a board's task whose Extend or Continue waits for a team place | Stop |
  | *Finished* | done, stopped by a person, taken over, dismissed | none on its row; Retry in its detail |

- **Every entry in *Needs attention* stays until a person acts**: a waiting run is answered in its
  session; an ended one is resumed, retried or dismissed. Dismiss moves it to *Finished*, keeping
  its outcome.
- **What a run waits on is said**: a card by what it is about (*Asks: <its first line>*, *Wants
  to: <what the permission is for>*), on its board row and its issue; on every row, a run its
  board's lowered level reaches says *Lowering to <level>…* until the agent answers the mode, and a
  done run that opened a pull request *Pull request #N opened*, what happened, never that it is
  open.
- **The project filter** is a picker in a filter bar above the boxes, kept while the page is left;
  a project's page sets it. The boxes stand two by two while the column holds two. A row's actions
  are in its `⋯`, shown on hover and on a right-click; under *Needs attention* they also stay drawn
  as buttons. **Every box is capped at 50 rows** and says how many it left out.
- **The project page does not list tasks**; this page narrowed to the project does. Its head
  offers **Run check** when the project has a check command; pressed with a project on a host, no
  project, or one with no check command, it says so.
- **A row says where its task came from** when a person did not start it: a schedule's reads with
  the schedule's name before the workflow's (*Nightly code review · Prompt*), a tool's *by a tool*,
  a board's *from the board · <workflow>*; kept on the task, so it survives a rename or deletion. A
  schedule's or board's task fails unwatched and closes its sessions when done
  ([schedules.md](schedules.md), [board.md](board.md)).
- **A board holds its task** while an entry in one of its columns names it: the history cap passes
  over it, and *Dismiss* refuses (*It is on its board; remove it from the board first*), *Remove
  from board* letting it go. Between runs, while not queued, running or waiting, its line starts
  *on the board at <column> · <workflow> · <what it said>* in place of *from the board*. It stands
  in the group its last run puts it in. One in the board's Done, or off the board, is history.
- **History is bounded:** the newest 200 finished tasks per project; the page says how many older
  ones were removed since onehand started. A task past the cap loses its file and its marks.

### A task and its issue

Code: `crates/core/src/issues/hold.rs`, `crates/core/src/issues/drive.rs`, `crates/app/src/shell/start_task.rs`, `crates/app/src/shell/issue_work.rs`, `crates/app/src/task/place.rs`

- **A task keeps the issue it was started on**, by project and the project's issue number: a
  board's start, the `start_issue` tool and *Start task…* name it (an older board task names it
  through where it came from). The Issues views show the work on each issue by it, and a task's
  detail and the board lead back.
- **A start takes its issue first**, with the task's id, before anything is made or a worktree cut:
  a note names the task and run. Held by other work, or closed, the start makes nothing and says why
  (*#N is being worked by another task*); one failing before its task was kept gives it back. *Start task…* starts as `start_issue` does (a supervised task from the issue's brief,
  no origin), offered while the issue is open and free; it asks only the workflow (*Work an issue*
  first, never a checkout one), and what refuses it is said on its dialog, which stays.
- **Retry, Resume, Extend and a next run take the issue** the same way for the run they make or
  continue; refused, the task is untouched and the reason said in the window (a Resume's as *Not
  resumed: <why>*); a deleted issue refuses too (*There is no issue #N.*). What refuses without the
  issue (the task at work, its worktree removed, the work moved) is asked before the take. A project
  with no issues file on this machine, on a host, holds and refuses nothing.
- ***Work on issue…* puts the issue on its project's page** and holds nothing. It goes as a prompt
  *Show prompt* reads whole, the person's words last. Under *Start in* the page says what becomes of
  the changes: only in a worktree cut for the issue does the agent commit; pushing is the person's.
- **The page's *Send* takes the issue for that start**, by an id of its own, before a worktree is
  cut or a session made, and sends it as it then reads. Refused, or with no session or agent coming
  up, the page says why and keeps the words, adding *The board may start it next* when it is so.
  Once the agent names the conversation, that start's hold becomes the conversation's, then a note
  says the session took it up; handed on meanwhile, the issue stays so and neither is written. A
  start that comes to nothing gives it back, even after its window has gone: that frees only the
  start's own hold, never the conversation's.
- **An issue is open or closed**; the rest its work says, in one line (`task/work/next.rs`) in every
  list, detail, board and tool: its holder's, else a board's start to come, else its result's.
  Other tasks are history.
- **Closing and the hold.** *Close issue* and *Reopen issue* let the hold go, so what that work
  reports later is stale; *Hand on* lets it go alone, noted *Handed on from <what>*. All refuse
  while the holder works (*Its session is still working*) or once other work took the issue.
- **A task that goes unfinished takes the acceptance with it**, stopped, failed, dismissed or handed
  on, so no board starts another; a session handed on leaves it.
- **The result**: which work last ended done, run or session, its pull request, and whether its
  merge is to close the issue. It stands until other work begins (a session's agent named its
  conversation, a run sent its first prompt or ran a command), or the issue is closed or reopened.
  *Queue*, a take and *Hand on* only stop its merge closing the issue, so a failed start loses no
  pull request. A merge alone closes nothing.
- **A session's hold says where that session stands**, in whichever window it is: starting, working,
  needing a person, failed, stopped or closed. *Finish work* writes the result and lets
  the hold go in one write; it refuses while the session works or waits (*Its session is still
  working*), and is stale once other work holds the issue. Closing the session keeps the hold, said
  in a notice with *Show issue*.
- **A run's end reports to its issue**, for every task naming one: done lets it go and
  writes the result; taken over passes it to that session's conversation; any other end keeps it
  held. Each leaves a note (*Task t (run r) ended done*, *… ended unfinished*, *… taken over by a
  session*) with the pull request the run opened. The report names its run, so one landing after a
  close or hand-on is stale. A board task's report is written before the board's *Done* for the same
  end; the issues file writes in the order asked. A dismissed one gives its hold back once the
  dismissal is written. A failed write is said.
- **A task may finish its issue**: a person's choice when starting it, off unless chosen, never a
  board's, schedule's or tool's; Retry, Resume and a next run carry it. Ending done with
  no pull request closes the issue in the same report (*Closed: task t (run r) succeeded*); with one it
  waits for the merge. One linked to the forge its file is in step with is the forge's to close.
- **At boot**, once tasks are read, each local project's issues file is read off the UI thread and
  what an exit cut short is written in order: the report of a holding task's last run that ended
  done or taken over, and the hold of a task no longer kept, or dismissed, or of a session's start
  cut off before its naming, given back unless taken since the boot began. An end that keeps the issue is not reported again, so a second boot writes
  nothing; nothing is taken at boot.

### The task detail

Code: `crates/app/src/tasks_page/detail.rs`, `crates/app/src/tasks_page/detail/visits.rs`, `crates/app/src/task/approval.rs`, `crates/core/src/task/work.rs`

It opens in place of the boxes when a row's text is pressed, read as a page at the prose width:

- **a trail**: *Tasks* to go back (Esc too) › the project › the row's name, as a breadcrumb, then
  the task's actions: the most fitting a primary (a secondary while *Awaiting approval*, *Out of
  time* or the way out holds the view's one primary), the next a secondary, the rest in ⋯ (*Retry…*
  on a finished task, *Remove worktree…* in the danger ink once its pull request reads merged); ⋯ is
  always drawn, so a late arrival shifts nothing;
- **a head**: the title, large, and a muted line: the issue the task works (the forge's reference
  where its brief closes one there, else `#N`), pressed to show it in the Workbench's Issues mode,
  then the row's line; a project not in the window, or a number its issues file no longer keeps, is
  said in a notification instead;
- **Way out**, on an ended task, and on a done one that opened a pull request, while it has
  something to say: why it ended or where its work stands, then the pull request it opened (pressed
  to open it; *Open pull request* while it is read), then *Retry with current settings…* when that is a way out (first for a
  configuration failure), or *Refresh* after a read that failed. The pull request is read when the
  detail opens, and an answer is kept only while the detail still shows that task and run;
- **Awaiting approval**, in a box with its mark and title in the warning ink: the answer (its last
  60 lines, said when cut, *Review…* opening all), *Revise…* and *Continue* each beside what it
  starts, and *Open session*. It is answered as on the strip, through the same call; gone once Continue waits for a team place;
- **Out of time**, in the same box and inks: how long it worked against what it was given, *Extend*
  beside what it gives, and *Open session*; gone once Extend waits for a team place, which the
  head's line says. *Stop* is the trail's;
- **Run N** (*Run N · <column>* for a run a board started in a column): the last run's timeline as
  a vertical stepper (a dot per visit on a rail, a check once ended, its number ringed in `info`
  while it runs), a line per visit (the step, why it ended, when it started and how long), each
  opening onto what it kept or printed (last 60 lines) and the files changed between its marks with
  added and removed lines. A file opens its line diff in the transcript's diff renderer, cut at 400
  lines; a binary file is listed but does not open. A visit under way says *In progress*; an open
  visit of a task not at work says *Cut off*, with no duration; one missing a mark says *No marks
  were pinned for this visit*; a failed read says *Reading the diff failed: <why>* in the warning
  ink. The newest 100 visits and 100 files a visit are drawn, each cap said;
- **Earlier runs**, newest first, the newest 20: label, how it ended and when, each opening onto the
  same timeline, so a board task's runs read as the columns it went through.

What a visit changed and a file's diff are read off the UI thread when opened, from the run's
worktree, or its project once the worktree is gone; meanwhile the detail says so.

### Removing a worktree

Code: `crates/app/src/shell/cleanup.rs`, `crates/core/src/task/tasks/cleanup.rs`, `crates/core/src/worktree/removal.rs`

**Worktrees are never removed unasked**: one may hold unpushed commits. Once its pull request reads
merged, *Remove worktree…* opens a modal naming the folder and branch in the danger tint, judged
when it opens and again on *Remove*. It refuses, listing every reason, while the forge cannot be
read or says it is not merged; while the branch holds commits past the head the forge merged (or
that head is not in this clone); while anything is uncommitted or untracked; while another branch
is checked out; and while anything of onehand's uses the folder in any window (a project open in
it with its sessions, terminals and unsaved Workbench files, a task working there, a shell or
Neovim whose directory is inside it, on Linux). onehand closes nothing for the person. What goes is
the worktree's top, and the branch with `git branch -D`, the forge's merged head being the measure;
if `-D` fails the worktree stays removed, the branch kept, and the failure said. A removal is kept
on the task, so nothing offers it again; the marks stay until the history cap drops them. A button
waits wherever it is drawn while its action is under way.

## The model

Code: `crates/core/src/task.rs`, `crates/core/src/workflow/run/visits.rs`, `crates/core/src/task/files.rs`

A task holds its runs, a run its step visits: `Task` in `crates/core/src/task.rs`, `Run` and
`Visit` in `crates/core/src/workflow/run.rs` say what each keeps.

- **A task is the work; a run is one execution of it.** Retry starts a new run; Resume carries on
  the same one, marks kept. **The engine decides transitions**; a task only wraps its runs.
- **A task is anything with a lifecycle and an outcome**: a run of a workflow, or the project's check
  command run on its own (a one-step run that fails on a failed command, with no session; a folder
  outside git or with no commit passes too). A plain agent session is not a task.
- **A task uses a workflow, it does not own one**: each run keeps a snapshot of the one it started
  with.
- **The place belongs to the task**: every run works in the same checkout, or worktree and branch,
  so a retry sees what the run before left.
- **A task's sessions are named for it**: every session a run starts takes the task's title unless
  it has a name, a step's own `<task title> · <step label>`
  ([workflows.md](workflows.md#a-steps-agent)).
- **What a run keeps beyond its outcome is optional in its file**: what a failed run failed on, the
  pull request it opened, each command visit's result. Absent, the failure reads as *other* and the
  rest is drawn as *not recorded for this run*, never a guess; a visit cut off mid-command, and a
  retry carrying the last run's commit, check nothing. A pull request opened but not read back is
  known from its step's visit ending done on the forge, and found by its branch.
- **A run is a list of step visits**: going back is a new visit, never a rewrite
  (`implement → verify (fails) → implement` is three). Visits are not capped: each ends on a miss or
  a person.
- **Which group a task sits in is never stored**: it is worked out from its last run, so the page and
  the rail count cannot drift apart. Rows sort by group; finished ones newest move first, every other
  group oldest made first.

### The life of a task

Code: `crates/app/src/task/place.rs`, `crates/core/src/task/tasks.rs`, `crates/core/src/task/tasks/place.rs`, `crates/core/src/task/queue.rs`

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
queue**, Resume and Retry included; *Queued* finding the place free moves straight on, unseen.
**Stop on a queued row calls off that start only**: a resume or retry goes back to *Ended*, its
earlier run untouched; a task that never ran a step goes to *Finished*, stopped by a person, with no
empty run. A task that ended but still holds its place has nothing to stop and offers no *Stop*.

**Queued, Running and Waiting hold the place; Ended and Finished do not.** A run gives its place up
only once its agent's turn is over (or its agent or session goes, or thirty seconds pass) and its
command's process group has exited, never when Stop is pressed. **A place is the checkout git
sees**: the repository's canonical top level, symlinks resolved, or a folder's own canonical path
outside git, so two projects in one checkout share it. Every task holds its place, a check
included; a plain session holds none. A task whose window or folder is gone when its turn comes
stays interrupted, and the place passes on.

**A task waiting for room still holds its place.** It sits under *Running* (*Waiting for room at
<step>*, in its row and its session's notes), its budget paused, and goes on first in, first out
when room frees ([workflows.md](workflows.md#the-engine)).

**After a restart nothing starts by itself**: a running or queued task comes back interrupted,
under *Needs attention*, waiting for Resume. A board's page offers *Resume all* while one of its
tasks is cut off: each resumes, oldest started first, as team places free, after runs waiting to
come back and before new starts; one resumed by hand meanwhile is skipped. Pressed again, it adds
only what is not queued yet, and refuses when all are.

### Retry and Resume

Code: `crates/app/src/shell/retry.rs`, `crates/core/src/workflow/run/retry.rs`, `crates/core/src/workflow/run/handover.rs`, `crates/core/src/task/tasks.rs`, `crates/core/src/preflight.rs`

**A next run** is a board's: a task whose issue enters another of its board's workflow columns gets
a new run of that column's workflow, on the same place, at the first step, carrying only what the
last run last answered (`{handover}`), with the agent, mode, check command and timeout a new task
takes now. It keeps the column's name, which labels it. It is driven off screen, and refused on a
task at work, one whose worktree was removed, or work with another branch checked out. A task's runs
may so be of different workflows; Retry and Resume read the last one.

| | Resume | Retry |
|---|---|---|
| Run | the same one | a new one |
| Offered for | an interrupted run only (the agent stopped or the session went) | every outcome under *Needs attention*, and *Finished* from the detail; a dismissed task retried is live again |
| Workflow | the run's own snapshot | the previous run's snapshot; *Retry with current settings* runs the newest version |
| Starts at | where it was, marks kept | the first step that cannot be carried over (below), or an earlier one picked in the dialog; a run that got to the end starts at the first step by default |
| Misses | as they were | from zero |
| Place | through the queue | through the queue |

**What a retry carries over is decided step by step, from the first.** A step's output, and its
approval, carry over only while that step's configuration is the same in both workflows, and so is
everything it reads (the steps its prompt names, the step it approves, its `on_fail`). The first
that differs, and everything after, runs again, approvals included; a step id with a new prompt is a
different step. On the previous run's own snapshot nothing differs, so a retry starts where it
stopped.

**The work is compared with where the previous run left it**, its last visit's end mark (or start
mark, for a visit cut off):

- **Another branch checked out** refuses the retry, naming the branch to check out again.
- **The work changed** (another head, or other uncommitted changes) is said in the dialog, and
  outputs still carry over, since fixing something by hand is the usual reason to retry; the start
  is held at or before the last command step up to it, so nothing is pushed unchecked.

No mark, or a comparison that fails, skips this. **A check task is retried at once**, with no
dialog, from its one step.

**A Retry and a Resume are preflighted by the run's own setup** (its agent, mode, check command and
forge): Settings changed since neither block nor clear a block, and a block says *the run keeps its
own setup*. The Retry dialog lists the findings under its description, blocks in the danger ink, and
*Retry* is spent (Enter too) while one remains; a block of the run's agent, mode or check command
says *Retry with current settings* runs with what Settings say now. A blocked Resume is said in a
notification where it was pressed.

**The Retry dialog says what it keeps**, a line each from the last run: the agent, the mode, the
check command, the timeout (*no limit* for `none`) and the workflow's version; one Settings now say
otherwise for says what they say, in the warning ink, and that *Retry with current settings* runs
it. Enter retries as *Retry* does.

**Retry with current settings** is a second action, never a change to *Retry*, which means only "as
the last run was". It runs **the task's own workflow, by id, at the version on offer now**, with the
rest from where a new task takes it: the first agent configured, the workflow's own timeout and
mode, the project's check command. Its dialog says first what changes (*Agent: Codex → Claude
Code*, a line each, or *Nothing differs from the last run's configuration.*), where it starts and
why, and what its preflight (judged as a new start, validation included) found. A workflow whose
id is no longer on offer, or no longer validates, blocks. A timed-out run is offered it as a way out when the
timeout it would run with now differs.

**Where it starts is the earlier of** the carry-over start for the version it runs and **the first
command step before it whose command changes** (its own, or the check command when it names none).
Not the last: in `Implement → Verify (project check) → Package (own command) → Push`, a changed
project check starts at Verify, since starting at Package would push work the new check never ran
on. A changed agent, mode or timeout moves no start. On changed work the start is held as for
*Retry*.

**The dialog has a step menu**, *From …*, listing the first step up to where the retry would start,
defaulting to that start, or to the first step when the last run got to the end. The description
says where the pick starts, why, and how many answers it carries; only steps before it carry.

**Retry with current text** is offered on an issue that reads otherwise than the brief of the task
holding it, once that task is not at work (the issue's facts line and row say *Changed since its
task started*): a new run from the first step on what the issue reads now, the issue taken for it
whatever its state. The task is named by that text from then on.

## On disk

Code: `crates/core/src/instance.rs`, `crates/core/src/task/files.rs`, `crates/core/src/workflow/store.rs`

```
<config_dir>/onehand/
  instance.lock              held for the process's life; one onehand per config directory
  workflows/<slug>.toml      a person's own workflows
  tasks/<id>.json            one per task, unfinished or in the history
```

**Only one onehand runs on a config directory**: two would each keep their own place locks and
both write `tasks/`. More windows open in the one process; a second launch hands over to it
([control.md](control.md)).
