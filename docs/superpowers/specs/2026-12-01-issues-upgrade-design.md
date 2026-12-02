# Issues upgrade: following the work, a state end to end, a Backlog a person fills

Design agreed with the owner on 2026-12-01, after an audit of the code at `40013464` and an
independent review of the first draft. It says how the change is to be built; the owning
documents are updated by each pull request, and the last one removes this file.

## Intent

Since the board shipped, an issue is the piece of work everything else is about, and it is the
thinnest thing in the app: `open: bool`, labels and a few notes. A task started on it shows
nothing on it; nothing leads from a task, a session or a board row back to it; the board's
Backlog is every open issue; and work started off the board can be started again by the board.

The owner wants, in this order:

1. To follow the work on an issue from the issue itself.
2. An issue that carries a state end to end, from a fixed set, that a person can mark.
3. An issue worked on the board, or off it by a task or by a session of its own.
4. An issue that can go from a person's start to done with nobody stepping in, as an option.
5. A Backlog that never fills by itself, and starts empty after the upgrade.
6. Holding an issue that is never permanent: a person can mark it and hand it on, to the board
   or to another task, when the work has to be done again.

## Goals, non-goals, anti-goals

**Goals.** The six above, each landing in a pull request that leaves the app whole.

**Non-goals.** States a person defines; assignees, milestones, sub-issues; a forge's
`state_reason`; forge comments; a watcher of pull requests in the background; a *Merge* step in
workflows; issues on a host project; a sync that comes round while no Issues view is on the
file (it stays a known gap, see *Known gaps kept*).

**Anti-goals.** What would make this a failure even if it works:

- An issue taken and worked without a person starting it: what #356 removed stays removed. A
  person starts every piece of work (a press, a move on the board, a tool call a person's
  session made).
- A state that says something nobody decided: a late report of an old run overwriting a
  person's mark, or an older build reopening closed issues on the forge.
- Two pieces of work on one issue at once, unknown to each other.
- A Backlog an issue enters by a side effect.

## Constraints

- `docs/drives.md`: state changes only through a drive; no drive changes another's model; a rule
  never lives in a carrier; drives meet in a link in core, tested with the real drives.
- Core stays GUI-free; ids and the time enter a drive as inputs.
- The forge speaks open and closed only. `Snapshot`, `Link.base` and the three-way merge keep
  their binary `open`.
- The issues file has no version an older build checks: it reads a missing `open` as true and
  drops fields it does not know. Nothing written by this change may read wrongly there.
- The board file has a checked version (`board::model::SCHEMA_VERSION`): an older build leaves a
  newer file alone.
- Every visible change follows the `ui` skill: checked, its code reviewed, its contract lines
  updated, and handed to the owner to look at in the running app.
- Words follow `CONTEXT.md`. This design adds two terms to it (below) and uses no avoided word.

## Approaches considered

**Where the state lives.**

- *A six-valued enum in place of `open`.* Rejected: an older build reads every closed issue as
  open and its next sync reopens them on the forge; the sync's merge would have to learn states
  the forge cannot say.
- *A stage worked out from the board, the tasks and the pull request, nothing kept.* Rejected:
  it cannot be marked by hand, and every list of issues would have to read the tasks and the
  board.
- **Chosen: `open` stays, with two small fields beside it.** What an open issue is at, and what
  a closed one was closed as. One value in the model; the forge and every older reader keep
  seeing `open`.

**Who may change the state by itself.**

- *Any writer, "work only pushes forward".* Rejected: a start has to go back from In review to
  In progress, and a late report from an old run can overwrite a person's newer mark.
- **Chosen: a hold kept on the issue.** The work a person started is written on the issue under
  the file's lock; a report changes the state only while the issue still names that work.

**Who holds an issue.**

- *Worked out from the tasks at work and the live sessions.* Rejected: two starts can both read
  "nobody" before either task is kept, and a task cut off by a restart would lose its issue.
- **Chosen: the hold above**, taken before anything is made and kept across a restart.

**The Backlog.**

- *Every issue marked Ready that nobody holds.* Rejected: an issue enters it when a session
  closes or an agent marks it, which is the Backlog filling by itself.
- **Chosen: a list kept in `board.toml`**, which only a person adds to.

**The state of an issue on the board.**

- *Read off its column.* Rejected: columns are a person's (a planning workflow before the
  implementing one, a person's column between two workflows, a column that waits for *Start*),
  and their places say nothing reliable about the issue.
- **Chosen: the board's place and the issue's state are apart.** A run moves the state as any
  task's does; a column does not.

## Terms added to the glossary

- **State** (of an issue): where an issue stands, one of *New*, *Ready*, *In progress*, *In
  review* while open, and *Done* or *Dropped* once closed. Marked by a person, or moved by the
  work that holds the issue.
- **Hold**: the one piece of work, a task or a session, that an issue names as working it. Taken
  when a person starts the work, kept until that work is done or a person hands the issue on.
  Unrelated to a room or a team place.

## The design

### 1. The state

`LocalIssue` keeps `open: bool` exactly as it is, and gains:

- `open_as`: `New | Ready | InProgress | InReview`, read only while open, `New` when absent.
- `closed_as`: `Done | Dropped`, read only while closed, `Done` when absent.

The model answers one value, `State::Open(OpenAs) | State::Closed(ClosedAs)`, from
`LocalIssue::state()`; nothing outside the model reads the two fields. `open()` stays and stays
correct for every reader it has today (`Issues::workable`, the board's look, the duplicate-title
check, counts).

- Whenever the open bit changes, the side it lands on is set: opening sets `open_as` (to `New`
  unless the change names another), closing sets `closed_as` (to `Done` unless it names
  `Dropped`). A change that leaves the bit alone leaves the other side's field alone.
- One change, `Change::SetState { number, state }`, replaces `Change::SetOpen`. Every change
  that takes effect leaves a note (*Marked Ready*, *Closed as dropped*, *Reopened*); one that
  changes nothing writes nothing.
- **Sync** is untouched in shape. A change of the open bit made on the forge lands as today,
  through `LocalIssue::apply`, and by the rule above becomes `New` or `Done`, with today's
  *Reopened on / Closed on <forge>* note. A sync that changes no bit (a title edit, the echo of
  a close made here) changes neither field, so *In progress* and *Dropped* survive it, and so
  does resolving a conflict over another field. A forge's close reads as *Done*: it says the
  issue was closed there, not that the work was proven.
- An older build reads `open` and is right; when it writes, it drops the two fields, and the
  issue reads back as *New* or *Done*. That loss is accepted.

### 2. The hold

`LocalIssue` gains `held: Option<Hold>`:

```
Hold { by: Holder, since: u64 }
Holder::Task { task, run }          // ids as the tasks keep them
Holder::Session { conversation }    // None until the agent names it
```

Three changes, all decided under the file's lock, so the answer is the one on disk:

- **`Change::Take { number, by }`.** Refused while the issue is closed, and while it is held by
  other work (*#N is being worked by <what>*). Allowed when it is free, or held by the same task
  (a next run, a Retry: the run is replaced) or the same session. Taking sets `held`, moves
  `New`, `Ready` and `InReview` to `InProgress`, and leaves a note naming the task or session.
- **`Change::Report { number, task, run, ended }`.** Takes effect only while `held` names that
  task and run; otherwise it answers `Applied::Stale` and writes nothing. What it does:

  | The run ended | The hold | The state |
  |---|---|---|
  | Done | let go | `InProgress` becomes `InReview`; any other state is left as the person put it |
  | Done, the task marks done (section 6) | let go | closed as `Done`, unless a forge will close it (section 6) |
  | Failed, exhausted, out of time, agent or session gone | kept | unchanged |
  | Stopped by a person | kept | unchanged |
  | Taken over by a person | passes to `Holder::Session`, the run's session | unchanged |

  Each leaves a note carrying the task and run ids and, when the run opened one, the pull
  request's number and address, so the issue's history still leads somewhere once the task has
  aged out of the 200 kept.
- **`Change::Release { number }`.** A person's, unconditional on the file: `held` goes, with a
  note (*Handed on from <what>*).

**Marking by hand and the hold.** A person may mark any state. Marking `New` or `Ready`, or
closing, lets the hold go in the same change, so nothing that work reports later takes effect.
Marking `InProgress` or `InReview` keeps it.

**While the holder is at work** (its task queued, running or waiting, as the tasks say),
releasing, and a mark that would release, are refused with the words the board already uses:
*It is at work: Stop it first*, the task one press away. Once it is at rest the same press goes
through. A session that holds is never "at work" in this sense: it is the person's own, and
releasing it only ends its claim on the issue. (The conversation settled on a question that
stops the task and hands on in one press; refusing is the smaller build and the board's own
habit. The owner may ask for the one-press version.)

**Every start takes the hold first**, with the task's id, which the caller already mints before
anything is made (`start_task_as`), and before a worktree is cut:

- *Start task…* and the `start_issue` tool; the board's start and its next run; Retry, Resume
  and Extend of a task that names an issue; *Work here*.
- A start refused by the hold makes nothing and says why. The board's reads as its existing *Did
  not start*, with the reason, and offers *Start* again.
- A start that took the hold and then failed before its task was kept gives it back
  (`Change::Report` with a kind of its own, or `Release` scoped to that task; the builder's
  choice, as long as it is guarded by the task's id).
- A task that names an issue and is dismissed lets its hold go, by the same guarded change.

**The link.** `issues::link` grows the rules: from a task's start and from how its run ended
(`task::tasks::ending`), the change owed to its issue's file; from the tasks read at boot, what
is still owed. The carrier writes what the link answers through `onehand_issues::write`, as the
board's `CloseIssue` is carried today, and feeds a refused take back to whoever asked. No drive
holds another; the issues file's drive learns nothing of tasks beyond the ids in a change.

**At boot**, once the tasks and a project's issues are read, the link answers what a cut-off
write left owed, each guarded and so safe to repeat: a report for a task whose last run ended
while its issue still names that run; a release for a hold naming a task that is no longer
kept. **Nothing is taken at boot.** A hold is only ever taken by a start, so one a person let
go stays let go across a restart. A task from before this change, and one whose hold an older
build dropped by rewriting the file, has no hold until its Retry or Resume takes one, and is
refused there if other work took the issue meanwhile. That is accepted: nothing is at work
after a restart until a person presses, so no work runs unheld.

### 3. Which issue a task works

`Task` gains `issue: Option<IssueRef { project: ProjectId, number }>`, the project's own number,
never the forge's. It is apart from `Origin`, which says who started the task. `Task::issue()`
answers it, falling back to `Origin::Board` for a task kept before this change. It is set by the
board's starts, `start_issue` and *Start task…*, and a Retry, Resume or next run keeps it.
Briefs of older tool tasks are not parsed for a number.

### 4. Following the work

`issues::work` (core, no I/O) reads an issue, the tracked tasks that name it and the live
sessions, and answers:

- **the work in hand**: the holder's task or session; with no hold, the newest task on the
  issue, as its `task::Work`;
- **earlier work**: the other tasks on it, newest first, capped (a named cap, the rest
  counted), and the notes' archived lines for those no longer kept;
- **its pull request**, as last read.

The issue's views give `next_action` that work and the pull request as read, in place of today's
`None` and `PrSeen::Unread`; the acts the views already match exhaustively and do nothing for
(`ShowTask`, `OpenPullRequest`, `Review`, `Resume`, `Retry`, `Stop`, `Refresh` and the rest) are
carried out as the Tasks page carries them.

**The pull request is read once per look**, by one shared carrier for the Tasks detail and the
issue's detail: when the detail opens and on *Refresh*, keyed by task and run so an answer for
another selection is dropped. Core's `PrSeen` already tells unread, read and failed apart; the
Tasks detail starts passing it too. Nothing reads a pull request in the background.

**On screen** (through the `ui` skill, the contract lines in `docs/screens.md` and
`docs/ui-patterns.md` changed with it): the issue's detail says the work in hand where the
contract puts *what it waits on*, with its next action; a third chip beside *Description* and
*Activity* lists earlier work. A list row carries a mark for work at work or waiting on a
person. Ways back: a task's detail names its issue and opens it; a board row offers *Show
issue*; a session that holds an issue offers it from its header. All go through the existing
`Request::ShowIssue`, by project and number.

### 5. The Backlog a person fills

`Board` gains `backlog: Vec<Entry>` and `SCHEMA_VERSION` becomes 4; a version 3 file reads up
with an empty Backlog and everything else as it is. `board::backlog` and `board::taken` go.

- An issue enters the Backlog only by `BoardDrive::add`: *Add to board* on an issue (open,
  workable, on no entry), or *Add issue…* at the Backlog's head, a bounded picker of the
  project's open workable issues not on the board.
- The Backlog is an ordered list like a column's and never starts anything. *Move to <first
  column>* and a drag take an issue out of it as today; *Back to Backlog* puts an entry in it;
  *Remove from board* is offered on a Backlog row too.
- An issue is on one entry at most, the Backlog counted. A closed issue no task works is
  dropped from it by the look, as from a column.
- Being on the board is not a state and not a hold: an issue in the Backlog or in a person's
  column is free until a start takes it.
- A board removed and made again starts with an empty Backlog.

### 6. Starting from an issue, and going to done by itself

- ***Start task…*** on an issue, beside *Work here*: a dialog with the workflow to run (the
  library's, `builtin:issue` first) and, from the pull request that adds it, *Mark done when the
  run succeeds*, off unless ticked. It starts as `start_issue` does, a supervised task from the
  issue's brief, with no origin (a person started it).
- **`Task.finishes: bool`** keeps that choice, so a Retry, a Resume and a next run carry it.
  The run ending done then closes the issue as `Done`, in the same guarded report.
- **An issue kept in step with a forge is never closed by a run**, ticked or not: it goes to
  `InReview` and the forge's own close, which the pull request's merge makes, brings `Done` at
  the next sync. This is `board::after_end`'s rule, said once for the board and for every task.
  The dialog says so under the tick for such an issue.
- **On the board** nothing new is set up. A run that ends done in any column reports as every
  task's does: the hold let go, `InProgress` to `InReview`; its entry is marked done as today.
- **Entering Done is a change of its own**, `Change::BoardDone { number, task }`, asked by the
  board (its `CloseIssue` effect, renamed) whether the entry moved by itself or by a person, and
  whether or not a run just ended. It takes effect while the issue is open and is free or held
  by the entry's own task, whose hold it lets go; held by other work, or already closed, it
  changes nothing. It closes an issue the project's own tracker keeps as `Done`, and puts one
  kept in step with a forge at `InReview`, left open for the forge to close: today's rule
  (`board::after_end`). It is later than any mark a person made while the issue was on its way
  there, and stands over it, as the board's close does today. In pull request 3, before holds
  exist, it is the same change without the hold's part.
- **A person's close after a merge.** When the pull request read for an issue in `InReview` is
  merged, the issue's next action is *Mark done*.

### 7. Marking, lists and tools

- The issue's state badge opens the six states; *Close issue* and *Reopen issue* in the `⋯` menu
  give way to it. *Open* and *Closed* stay the two choices over a list, with their counts; a
  picker narrows *Open* by state.
- `list_issues` says each issue's state.

### Later, not in these pull requests

`#12` in the composer (a third completion trigger, with what a local number and a forge's mean
there), and tools for an agent to read an issue's body, leave a note and mark its state (with
what an agent's mark may and may not do to a hold). Each gets its own spec when taken up.

## Pull requests

Each lands alone and leaves the app whole. Each updates its owning documents (`docs/board.md`,
`docs/tasks.md`, `docs/control.md`, `docs/screens.md`, `docs/ui-patterns.md`, `CONTEXT.md`,
`docs/known-gaps.md`) for what it changes.

1. **Following the work.** Sections 3 and 4, with the work in hand being the newest task (there
   is no hold yet). No start and no state changes behaviour. Removes the known gap *The Issues
   views say nothing of the work on an issue*.
2. **The Backlog.** Section 5. Works on the binary state.
3. **The state.** Sections 1 and 7. Marking by hand only; the board's close on Done becomes
   closing as `Done`. No hold yet, so a mark asks nothing of the work.
4. **The hold.** Section 2 and *Start task…* without its tick: every start takes the hold,
   reports are guarded, the state moves with the work, handing on, the boot reconciliation.
5. **Going to done by itself.** The rest of section 6.

## Testing

Core first, as the drives' own tests and as flows across the link with the real drives
(`task::flows`). The sequences that must hold, each a test of its own:

- two starts on one issue at once: one takes it, the other is refused and makes nothing;
- the board's start against a tool's start on the same issue;
- a person marks Ready, or Dropped, while a run's success is on its way: the mark stands;
- a run of one column reporting after the next column's run began: stale, no effect;
- a restart between a task kept as done and its report: the report is made at boot, once;
- a Retry and a Resume after the issue was handed on: refused by the hold, or taking it when free;
- a take-over, then another start: refused while the session holds;
- releasing while the task is at work: refused; at rest: done;
- an issue handed on from a task still kept stays free across a restart;
- entering Done by itself and by a person's move, with a run just ended, with a task that
  failed, and with no task; and while other work holds the issue: nothing changes;
- a forge's close and reopen around a run's end; *Dropped* surviving the echo of its own close;
  a title conflict resolved with *In progress* kept;
- the bytes this build writes, read by the reader at `40013464`: every issue's `open` as meant;
- a version 3 board read up: columns, entries and Done as they were, the Backlog empty; no issue
  entering the Backlog by creating one, importing one, marking one, a task ending, a session
  closing, or a second boot.

Carriers get their contract tests; every visible pull request has its code reviewed and is
handed to the owner to look at, as the `ui` skill says.

## Known gaps kept

- **A sync comes round only while an Issues view is on the file.** An issue in review that the
  forge has closed reads *Done* at the next sync (a view opened, a change written, the app
  started), not when the merge happens.
- **A session that holds an issue says nothing of its progress**: its turns ending are not the
  work ending, so a person marks an issue a session worked.

## Left to the builder

- The shapes of the new types and where each rule sits inside `issues`, as long as the rules of
  section 2 are decided under the file's lock and the link is tested with real drives.
- The named caps (earlier work listed, issues offered by *Add issue…*).
- Every layout, word and mark on screen, within the contract and the `ui` skill, each change of
  contract text said in its pull request.
- How a start that failed gives its hold back.
