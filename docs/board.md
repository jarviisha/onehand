# Board

A project's board lays the issues of its own tracker out as work, across columns a person defines.
A column is a person's or runs a workflow on each issue in it. One issue crosses the columns left
to right with one task, so its worktree, runs and history go with it. A board is set up in the
project's settings, and only for a project on this machine: a project on a host has none.
Its rules are core's, decided by `BoardDrive`.

## Columns and entries

Code: `crates/core/src/board/model.rs`, `crates/core/src/board/drive/columns.rs`

A board is its columns, in order, between the **Backlog** and **Done**, which are lists of their
own, not columns.

- **A column** has a stable id, a name, who works it (a person, or a workflow by id), when its run
  starts (on entry or on a press; workflow columns only), how a ready issue leaves (by itself or by
  a person), and an optional limit of at least 1, counting those waiting to move on.
- **An entry** is one issue's place in a column, in the person's order: the issue, its task once a
  workflow column took it, the run last asked for, when it entered, and whether its run there ended
  done. An issue is on one entry at most, Backlog and Done counted.
- **A new board** has *To do* (a person's, moving on by itself) and *Work* (the workflow picked,
  starting on entry, moving on by itself), and a team of 2.
- **The Backlog** holds issues a person added that no column holds, in their order. Only a person
  adds one: open, a brief can be made from it, on no entry. Being there holds nothing: the issue is
  free until a start takes it. The Backlog never starts anything, whatever the first column's
  start. A new or remade board starts with it empty.
- **Done** holds finished issues, newest first, 50 at most (`DONE_KEPT`).
- **What the board allows**: at least one column, unique ids, names given and unique whatever
  their case, limits of at least 1, an issue on one entry, and a run only in a workflow column. A
  change that would break this is refused.

## Starting and moving on

Code: `crates/app/src/board.rs`, `crates/core/src/board/drive.rs`, `crates/core/src/board/flow.rs`, `crates/core/src/board/drive/look.rs`

**A look** decides it all at once over the issues as just read:

- An issue closed or gone and worked by no task is dropped from the board, silently: that is what
  closing it asks. One with a task stays.
- **An entry is ready to move on** at once in a person's column, and in a workflow column once its
  run there ended done. A column moving on by itself moves each ready entry to the next column, or
  to Done from the last. Columns are taken last first, so room a move leaves is seen by the column
  before it; an entry moves at most once a look.
- **A column takes an entry while it holds fewer than its limit.** A move by itself into a column
  starting on entry also needs a team place and, when the workflow's first step is limited, room
  there (a run waiting for room and a start on its way counted). Without them it waits, saying so.
- **What waits in a column starting on entry is started**, within the same team and room.
- **An issue entering a workflow column** gets a new task when none works it, else a next run of
  its task ([workflows.md](workflows.md#starting-queueing-and-resuming)): that column's workflow,
  from its first step, on the task's worktree.
- An entry done in a column a person moves on waits there, its row offering the move.

**A person** acts on an entry by row menu or drag, one rule for both. Start, every move, Back and
Remove refuse while its task works (*It is at work: Stop it first*) or its start is on its way (*It
is starting: wait for it to start*); a refusal is said in a notification.

- **A move** puts the issue in another column, before a row or last, or in Done; from the Backlog,
  *Move to <first column>*. Refused into a full column (*<column> is full*). A person's move counts
  the limit alone, so an issue moved into a column starting on entry then waits for the team.
  Within its column an issue keeps what it did; into another it starts afresh, its task kept; moved
  back into a workflow column it passed, it gets a next run on the same worktree, commits and pull
  request as they are. Every move is followed by a look.
- **Start**, on an entry of a column starting on a press, or one whose start did not land, goes
  past a full team (the team caps only what the board starts by itself). It makes a new task when
  none works the issue or its task was never kept, else a next run.
- **Back to Backlog** puts it from a column or Done into the Backlog, before a row or last, its task
  kept and what it did in its column forgotten; within the Backlog it reorders.
- **Remove from board** takes it off from anywhere; the task stays as history.

**A start is written before it is asked for**: the entry is written with its task and run, and the
start asked only once that write answers; a failed write puts the board back and starts nothing. A
start on its way counts as running, held in memory only.

- **A start refused** before a run was made (no brief, issue held by other work, no worktree, no
  place, another branch checked out, its worktree removed, no window holding the project) is said
  in a notification, *Could not start #N from the board: <why>*, and its row reads *Did not start*,
  offering *Start*. Nothing retries it by itself. Every start and next run takes the issue first, so
  two starts on one issue never both run: the later reads *#N is being worked by another task*.
- **A task that could not start once made** (no agent, no session) fails as an unwatched task does,
  with no second notification, and holds its issue in its column.
- **An entry naming a missing task**, with no start on its way, reads as a start that did not land.

**The team** is how many of the board's runs work at once, 1 to 8. A run waiting for room counts:
it holds a worktree and a place. Step limits only narrow a look, never raise the team.

- **A task out of time gives its place back** once its agent is at rest: the cancelled turn has
  ended and its leftover work (a background build, a subagent, what the agent says after) is over.
  Until then it counts. At rest it also lets go of a limited step's room, keeps its issue, worktree
  and column, stays under *Needs attention*, and the board looks again.
- **Extend on a board task waits for a team place** when the team is full: it reads *Waiting for a
  team place*, queued, not needing attention. Places go to waiting extends first, oldest first, and
  nothing the board starts by itself starts while one waits. Given a place it asks a limited step's
  room again, then carries on in the same session. An Extend pressed before the run rests goes on at
  once in the place and room it still holds, as does one whose task no column holds.

## When a run ends

Code: `crates/app/src/board.rs`, `crates/core/src/board/drive.rs`

- **A run's end is the board's** when a workflow column's entry names its task with a run asked
  there; a Retry or Resume from the Tasks page counts too. Any other task's end moves and closes
  nothing.
- **A run ending done** marks its entry done; the look after moves it on.
- **Entering Done closes the issue as *Done***, by itself or by a person, whether or not a run just
  ended. An issue kept in step with a forge and linked there is left open at *In review*: the pull
  request's merge closes it there, and the next sync brings *Done* (one never published there closes
  as *Done*). The same rule as a task finishing its issue. Entering Done stands over any mark a
  person made on the way; an issue already closed is left alone, and nothing closes it again later,
  since a person may have reopened it.
- **A task a person stopped or took over stays in its column**, holding its issue; its team place
  frees and the board looks again. A task that ended unfinished (failed, ran out, timed out, lost
  its agent or session) stays too, under *Needs attention*, and the board does not look on its
  account: a shared cause would likely end the next the same way.
- **A board task's end is unwatched**, like a schedule's: said on the Tasks page, asking for no
  window. A done board run closes its session, its conversation under past conversations; one that
  did not finish keeps its session in the rail.

## When it looks

Code: `crates/app/src/board.rs`, `crates/core/src/board/drive/look.rs`, `crates/core/src/board/drive/seen.rs`

When a column, an entry or the team changes or a board is made; a start lands, a board run ends
done, or a person stops or takes one over; room frees at a step, whoever held it; a task out of
time comes to rest, or Extend is pressed on one; the tasks are read at boot; and whenever the
workflow library is read (boot, and each reload after a workflow is saved or deleted), since a
column's workflow may only now be on offer.

Moves into a person's column or Done need no window; a start goes only while a window holds the
project. Opening a window does not look ([known-gaps.md](known-gaps.md)).

## The page

Code: `crates/app/src/board_page.rs`, `crates/app/src/board_page/`, `crates/core/src/board/line.rs`, `crates/core/src/board/offers.rs`

*Board* in a project's dots menu, or the link on the project's page, opens it. Its head says the
project and team, with *Edit columns* (the project's settings). Columns stand side by side:
*Backlog*, the board's own, *Done*. They scroll sideways (wheel over the gaps or heads, or the
scrollbar at the foot); each column scrolls its own rows. Each draws at most `BOARD_SHOWN` rows and
says how many more it left out; every column is drawn. A column head is its name and count (*n of
limit* with a limit); its `⋯` offers *Edit column…* and, while its workflow is on offer, *Edit
workflow*.

**The Backlog's head** ends in *Add issue…*: a menu of addable issues, the first `ADD_SHOWN` (50) as
`#N` and title (cut to width, whole in the tooltip), then *N more: add them from the issue*, or *No
open issue to add*. While the issues are read, or could not be, it refuses with why in its tooltip,
and a line at the page's foot says *Reading the issues…* or why it failed, in the danger ink.
Picking one adds it last; it needs no page open. An issue's own `⋯` offers *Add to board* too while
its project has a board. An empty Backlog says *No issues yet*. A Backlog row is always its issue's
(no task acts there); a task its entry names goes with the issue to its next column.

**A row** is an issue's until a task works it, then the task's, which it opens. Its line:

| Where it stands | Its line |
|---|---|
| In a person's column | `#N · <age>`, since it entered |
| Starts on a press, not started | *Waiting for Start* |
| Starts on entry, not started | *Waiting for a team place* |
| Its start on its way | *Starting* |
| Its run here under way, or ended | the Tasks page's words for its task |
| Done here, moved on by a person | *Done here* |
| Done here, the next column full | *Waiting for room in <column>* |
| Its start never landed | *Did not start*, warning ink |
| Not started, its column unable to start it | why (*Its workflow, <id>, is gone*, or the workflow's reason), warning ink |

It offers, each with why it refuses:

- **Show issue**, first, never refused: the issue in the Workbench's Issues mode.
- **The act its line names**, a quiet button beside its `⋯` and first among its moves: *Start*
  (waiting for Start, or did not start), or *Move to <column>* / *Move to Done* (done here, moved on
  by a person).
- **The moves**: next column, previous, Done, each other column, then *Move up* and *Move down*,
  refusing at the ends.
- **Back to Backlog**, then **Remove from board** in the danger ink.
- A task's row puts the Tasks page's acts first, *Show task* leading, but not *Dismiss*: a board
  task is let go of from the board.

A start its column cannot make refuses with the reason; refused moves stay listed, so the menu
keeps its shape. A Backlog row offers *Show issue*, *Move to <first column>*, *Move up*, *Move down*
and *Remove from board*; a Done row *Show issue*, *Back to Backlog* and *Remove from board*, after
*Show task* on a task's row.

**Dragging** does what the menus do (they stay for the keyboard). Every row drags but one whose task
works: onto a row it lands just before it, elsewhere on a column last, on the Backlog back there
(before the row it lands on, else last, task kept), on Done into Done. A drop that changes nothing
writes nothing; a refused drop says why in a notification.

## Setting it up

Code: `crates/app/src/settings/projects/board.rs`, `crates/app/src/shell/board_settings.rs`, `crates/app/src/shell/board_columns.rs`, `crates/app/src/workflows_page/board.rs`, `crates/core/src/board/drive/columns.rs`

*Settings ▸ Projects ▸ Board*:

- **Making a board**: with none, a *Workflow* menu of the library (*Board team* is the built-in
  made for a board); picking one makes To do plus a column running it. A workflow that works in the
  checkout cannot run on a board (several tasks work at once; a checkout holds one): the reason is
  said under the menu and nothing is made.
- **Its columns**, a row each, at most 20 listed: name over who works it (*A person*, *Runs
  <workflow>*, *(gone)* after a workflow no longer on offer) and how it starts, moves on and holds
  where that differs from the first choice. Each row has *Move up*, *Move down*, an edit mark (the
  column dialog), *Edit workflow* while on offer, and *Remove*, which removes an empty column without
  asking and refuses one holding issues (*Move its N issues out first*). *Add column…* opens the
  dialog empty.
- **The column dialog**: *Name*; *Work*, *A person* or *A workflow* (with its *Workflow* menu);
  *Starts*, *When it enters* or *When Start is pressed*, with a workflow; *Moves on*, *By itself* or
  *A person moves it*; *Limit*, empty for none. *Add* or *Save* refuses in the form, which stays: no
  name, a limit not a whole number of at least 1, no workflow, one not on offer or one a board
  cannot run, a name another column has, or turning a column to a person's while a task works there
  or a start is on its way. A column that stops running a workflow forgets what its issues did
  there. A workflow swapped for another reaches only runs that start after.
- **Team**: 1 to 8. Lowering it stops none. Written once the changing stops, and at quit.
- **Removing it**: *Remove the board…* asks (*Remove the board from <project>?*); columns and
  entries go, the issues stay open in no list, started tasks run on as the person's own, and a board
  made later starts with none of them.
- **Editing a workflow**: *Edit workflow*, on the page or in Settings, opens the Workflows page on
  it, asking first when the form there holds unsaved changes. A built-in opens read-only with
  *Duplicate to edit*; that duplicate, saved the first time, replaces the built-in in every column of
  that board running it, all else kept, and a toast says *<project>'s board now uses <copy name>*.
  Only a copy of a built-in does: a person's own workflow is edited in place, and a copy of it
  leaves the board alone. No other board changes, and the page forgets the board on any save, once
  another workflow is opened, or when the form closes.

## Across the columns

Code: `crates/core/src/board.rs`, `crates/core/src/task/history.rs`, `crates/app/src/task/listing.rs`, `crates/app/src/chat/pane/project_page.rs`

- **A task the board holds** is one a column's entry names: the history cap passes over it and it
  cannot be dismissed. One in Done is history like any other ([tasks.md](tasks.md)).
- **Handing over**: code goes by the task's worktree; words by one prompt variable, `{handover}`,
  what the previous run last answered ([workflows.md](workflows.md#prompts)). A person's edit
  between columns is seen as a retry sees it: the new run's first mark records the work as it is.
- **The task detail** labels each run *Run N · <column>*, and its line, like its Tasks page row,
  starts *on the board at <column> · <workflow>* in place of *from the board* while it is not at
  work, so a long ending cut short never hides it.
- **The project page's link** reads *Board · N running · M to do · K waiting for you*, each part left
  out at zero: N runs holding a team place, M first-column issues no task works yet, K other entries
  offering a person an act (an issue waiting for Start in a first column counted once, under M).
  These are the board at rest by design: not *Needs attention*, not counted on the rail.
- **A worktree is never removed unasked**: *Remove worktree…* after the merge, as for any task.
  Entering Done or leaving the board removes nothing.

## What is kept

Code: `crates/core/src/board/file.rs`, `crates/core/src/board/model.rs`, `crates/core/src/board/drive/seen.rs`

- **`board.toml`**, beside the project's `project.toml`, holds the board whole: `schema_version`
  (4), `team`, columns with their entries in order, the Backlog, and Done. *Remove the board…*
  removes it. Starts on their way and the drive's view of the tasks are memory only.
- **A file of a newer version, or of an unknown shape**, is not read: the page and Settings say
  why, and nothing writes over it.
- **A board task** is an ordinary task with `Origin::Board { project, issue }`. Where it stands is
  the board file's alone; its run keeps the column it started in and its hand-over.
- **A restart** keeps every column and entry and looks again once tasks and library are read. A run
  under way comes back cut off, under *Needs attention*, for the person's Resume, not counted as
  running. Nothing resumes by itself.
- **Earlier files are still read**: versions 2 and 3 at once as version 4 (version 3 with an empty
  Backlog, the file staying version 3 until the first change); version 1 starts nothing until the
  tasks are read, then takes them up and is written as version 4. A board an earlier build kept in
  `project.toml` moves to `board.toml` at first start, the key dropped only once the file is
  written; a board file already there wins. What older builds then see is in `board::file`.

## Not built

- **Agent and Command columns.** A column is a person's or runs a saved workflow; no one-step
  column made on the spot, as the project's check is.
- **One board per project**, none spanning projects or repositories; none on a host.
- **Several runs at once on one issue.** A task is at one step of one run; a move is refused while
  its run works.
- **No move log.** When an issue entered its column is kept; time spent in earlier ones is not.
- **No named outputs across workflows.** `{handover}` is the only word one column's run hands the
  next; `{output.<id>}` reaches only the run's own steps.
- **No branching.** An issue moves only to the next column; column order and a person's move cover
  the rest.
- **No agent runs the board.** Starting, team, limits and moving on are the engine's, in core; no
  coordinator agent, no rule in a prompt.
- **Only a person puts an issue on the board.** An agent writes one with `create_issue`; no tool
  adds or moves one.
- **The board's tasks are the ones it started.** A task started otherwise (launcher, schedule,
  `start_issue`, *Run check*) is not on the board, even running a column's workflow, and its issue
  stays where it was.
- **No column merges.** The line ends at a pull request or a person's approval; merging is the
  person's, or a later forge step's.
