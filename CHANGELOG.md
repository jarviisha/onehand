# Changelog

Notable changes to onehand, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

Versions are `0.x`, and `0.x` here means what it says: the config file, the on-disk transcript
format, the window layout and the keymap have all changed without migration and will again. A
minor bump may break any of them.

## [Unreleased]

### Breaking

- onehand is licensed under Apache-2.0 alone; the MIT option is gone. The vendored terminal
  keeps its upstream licences.
- Nothing an earlier build kept is moved or read in at launch any more: `pipelines/`,
  `pipeline-runs/`, workspace folders named in `state.toml`, workspace entries not yet projects,
  issues kept per workspace, and a board kept in `project.toml`. A workspace file's old `roots`
  shape reads as no projects, and a board file of version 1 to 3 is unreadable until removed.
- Nothing an earlier build wrote is renamed or filled in as it is read: an old `mode` in a step,
  schedule, run or conversation is the agent's own mode, sent as written, never a level; `cards`
  is no longer read as `permissions`; the written-out Claude default stays a declared agent, and
  the built-in default is the Claude Code preset; a keymap override under a renamed or retired
  id (`cycle_mode`, `run_pipeline`, `paste`) makes the keymap unreadable; a workflow is always
  written at schema version 2; a host's `Hello` must say `take`; and a `<run>-<uid>` handle is
  refused as any unknown handle is.
- The agent's mode chip is gone: *Permissions* and *Plan* replace it, in a session, on a project's
  page, in a workflow step and in a schedule. A step or schedule names `permissions` and `plan`;
  an older file's `mode` is read as the level and plan it means, and one no level means is kept
  as the agent's own mode. A run naming no level runs at *Manual*; a lead's worker opens at *Allow
  edits* and its answer says `permissions:`. On Codex, *Manual* is `read-only` and *Allow edits*
  `workspace-write`, where an earlier build left Codex in the mode it started in: a Codex workflow
  or schedule that edits by itself names *Allow edits* or above, or it stops at its first edit.
  The `cycle_mode` key binding is now `cycle_permissions`, an old binding still read.
- A project's board is kept in a file of its own, `projects/<id>/board.toml`, beside its
  `project.toml`. At the first start of this build each board is moved there, and the `board` key
  leaves `project.toml` once the file is written; an older build then sees no board.
- A board's tasks stay on it until a person removes them with *Remove from board*: a stop or a
  take over leaves the issue in its column, and the board's tasks cannot be dismissed. A task off
  the board that a person retries is theirs, and *No board* lets the board's tasks go. The board
  file moves to version 2, naming its tasks, at the first start; an earlier build cannot read it.
- The board page draws a board's own columns between the Backlog and Done, each issue's row with
  what it waits on and, where it waits on a person, its act drawn beside its menu; its moves are in
  the row's menu and by drag, between any columns. A column's head says how full it is and opens
  the column dialog; the page's head opens the columns in Settings. The page no longer draws a
  column per step of one workflow.
- A board's columns are defined in *Settings ▸ Projects ▸ Board*: added, edited, moved and
  removed there, each a person's or a workflow's, with when it starts, how an issue moves on and a
  limit. The box's *Workflow* menu now only makes a board; *Remove the board…* takes one away.
- A board's file moves to version 3, which keeps columns of any shape; an earlier build cannot
  read it. A board task whose start never landed now stays on the board as *Did not start*,
  rather than going back to the Backlog.
- A conversation records the project it belongs to. At the first start of this build each kept
  conversation is given its project, found by its folder, through git for a worktree, or through
  the task that ran there for one since removed; an older build still reads it, and a save made
  by one drops the project, which the next start of this build gives back while its folder can be
  found. A project's own page lists the conversations of a worktree since removed, and each
  conversation is listed on one row; resuming one of those runs where it ran, and is refused when
  that folder is gone.
- A project keeps one issues file, `projects/<id>/issues.json` in the config directory, which
  every folder of it and every workspace holding it reads. At the first start of this build the
  issues each workspace kept for the project and for its worktrees are brought in: an issue from a
  forge once, the copy changed last, with the notes of both; any other at its number, or after
  the highest number when its own was taken. Each file taken in stays where it was, renamed
  `.json.merged`, which an older build no longer reads.
- `pipelines/` in the config directory moves to `workflows/`, and `pipeline-runs/` to `tasks/`, at
  the first start of this build. The move can be cut short and run again, but there is no way back:
  an older build does not read what it leaves.
- Only one onehand runs on a config directory. A second launch hands the folder it was given to
  the running one, which opens it as a project in its front window, and exits; more windows still
  open in the one process.
- A board's Backlog holds only what a person adds, through *Add issue…* at the Backlog's head or
  *Add to board* in an issue's `⋯`; it no longer fills itself with the project's open issues, and
  it is empty after the upgrade. *Back to Backlog* keeps an issue on the board and *Remove from
  board* takes it off. The board file moves to version 4 the first time the board changes; an
  earlier build cannot read it after that.
- In a Telegram group on `remote.telegram.allowed_chats`, only members whose own ids are listed
  too reach the app. Before, every member of a listed group could prompt and answer permissions.
- A schedule whose tools let its agent open workers with *Open session* has to switch on *Open
  worker* instead: `open_session` now opens a session of the person's own, and a schedule's saved
  tools are not rewritten.
- onehand keeps every workspace itself, each in a folder of its own under `workspaces/` in the
  config directory: *Choose folder…*, *Unbind* and *Open workspace…* are gone, and the rail's
  workspace menu lists every workspace kept. At the first start of this build a workspace an
  earlier build kept in a folder of its own is copied in, its issues with it, and the folder is
  left as it was; tasks reporting into those issues follow the copy. A project's offload data moves
  to `projects/`. An older build reads none of this.
- The workspace file keeps one `[[projects]]` record per project, holding its pin, its check and
  its offload. A file in the old shape still reads, and is rewritten in the
  new one at its next save.
- onehand keeps every project itself, in `projects/<id>/project.toml` in the config directory,
  and a workspace's file names each folder's project. At the first start of this build every
  workspace's projects are brought in: the folders of one repository become one project, the
  others its worktrees, and one folder in two workspaces is one project. Each workspace file is
  copied to `onehand-workspace.toml.before-projects` before its first rewrite. A project's check
  command and build hosts move into its project file, and an offloaded folder's data moves from
  `projects/` to `offload/`. An older build still opens the workspaces, but sees none of this.

### Workflows and tasks

- A task to review has *Merge…*, on its row and beside its pull request: it shows the checks, the
  review and what stands in the way, then merges the commit shown, by the forge's own rules.
  An issue and *Push…* have it too, and *Close pull request…* closes one without merging it.
- *Merge…* on a draft offers *Mark ready*, which asks its reviewers; it is merged by a press of its
  own after.
- A run's new branch starts from the project's base branch, fetched first, and no longer from whatever
  branch the project folder stands on, whose commits went into its pull request. The base is the
  default branch of `origin` unless *Base branch* in *Settings ▸ Projects* names another; *From* in
  the launcher picks one for a single run, the current branch included. The pull request goes into the
  branch of `origin` it was told to start from, else into the default one as before.
- A run that cannot fetch its base does not start: the launcher offers *Start from the last copy*, and
  a board, a schedule or a tool says why. A project with no `origin` runs no workflow on a branch until
  its *Base branch* is set, or *From* picks one for that run.
- *Cancel* in the launcher stops a fetch under way and keeps what was written.
- A new worktree, from a project's page or the *New worktree* dialog, starts from the project's base
  branch too, fetched first, and no longer from whatever branch the project folder stands on. *From*
  beside the branch name picks another, the current branch included. While it fetches, *Cancel* calls
  it off; a base that cannot be fetched is said, with *Start from the last copy*. A project with no
  `origin` asks for a pick, or for its *Base branch*.
- The name of a branch the repository has already is refused in both, with *Open it as it stands*, rather than
  checked out without a word.
- *New branch here…*, in the branch chip's menu and in Settings ▸ Projects ▸ Worktrees, starts the next
  piece of work in a worktree at hand: a new branch from the project's base branch, checked out in the
  same folder, so installed packages and build output are kept. The old branch stays. It is refused,
  with the reason, while an agent or a task works there, while a session there holds an issue, and
  over files not committed or not saved; a file git ignores there is never written over.
- A board's workflow column hands its run what the task's run before it last answered, as the
  prompt variable `{handover}`, empty on a first run. A board task's detail labels each run by the
  column it ran in (*Run 2 · Ship*), and a held task between runs reads *on the board at
  <column>* on the Tasks page and in its detail. The project page's board link adds *· N waiting
  for you* for the board's own waits on a person, and leaves out each part at none. A board kept at
  version 2 is read as version 3, so its columns can be changed.
- A fourth built-in workflow, **Board team**, is made for a project's board: it plans, changes the
  code and passes the check on a branch, has a reviewer in a session of its own approve the change
  or send it back (one task at a time), then pushes, opens a draft pull request and repairs it
  until its status checks pass.
- A workflow step can carry a **limit**: at most that many tasks of a project at the step at
  once. A task that reaches a full step shows *Waiting for room at <step>* on the Tasks page and
  the board, keeps its place and its worktree, does not spend its working time, and goes on first
  in first out as room frees. A board's column head reads `<step> · <n> of <limit>`, and the board
  pulls from To do only while its first step has room. Set it in Settings ▸ Workflows; a file
  with one is written as schema 2. A restart brings such a run back cut off, and Resume asks for
  room again.
- A workflow step can be a **review**: an agent, in a session of its own, judges the work of an
  earlier step and approves it or sends it back with a note. A send back returns the run to that
  step, or to another earlier one the review names, carrying the note, and counts as a miss, so a
  reviewer and a developer who never agree end the run exhausted. A review is not an approval: no
  person is waited on. Edit one in Settings ▸ Workflows; a file with one is written as schema 2.
  On a project's board, a column whose step is a review sends tasks back on its own.

- A workflow takes a brief through named steps: agent steps judged by gates onehand checks itself,
  command steps, approvals, and forge steps that push the commit the check passed on, open a draft
  pull request and repair it until its status checks pass. Three ship read-only; the rest are
  edited, imported and exported in Settings ▸ Workflows, and carry an id and a version.
- Every run belongs to a task, kept as history (the newest 200 finished per project), with each
  step visit pinned as a commit under `refs/onehand/`. One task works in a checkout at a time; the
  rest queue.
- A Tasks page lists what needs attention, runs, queues and has finished, opens a task's detail
  with each visit's output and diffs, and offers Resume, Retry (from an earlier step too) and
  Dismiss. A project's check command runs as a task of its own.
- A project can have a board: bind a workflow with a worktree place in Settings ▸ Projects and
  set its team size (1–8). The board page shows the project's open issues as the Backlog, an
  ordered To do, one column per step of the workflow, and Done. Moving an issue to To do lets
  onehand start it, in order, while fewer than the team size of the board's tasks run; a done
  task closes its issue. To do is kept through a restart and pulled again.
- On a project's board, issues drag: from the Backlog to a place in To do, within To do, and back
  to the Backlog. *Edit workflow* in the board's head, *Edit step* in a step column's `⋯`, and
  *Edit workflow* in Settings ▸ Projects ▸ Board open the board's workflow on the Workflows page.
  A built-in workflow's duplicate saved from there becomes that board's workflow, its team and
  To do kept.
- An agent step can name an agent of its own (`agent` in the workflow file, or *Agent* in the
  editor). The run works that step in a session of that agent, opened in the rail without taking
  the pane the first time the run reaches the step, kept for the run and named for the task and
  the step; steps naming none share the run's session. A person prompting any of them takes the
  run over. A session of a step lost while the run is elsewhere is replaced at the step's next
  visit, with a note; one that cannot start fails the run, with *Retry with current settings*. The
  preflight checks every agent a workflow names. A workflow naming a step's agent is saved as
  schema version 2, which an older build lists as unreadable.
- An agent step can name the agent's mode and config options (model, effort, fast…), set before
  each visit's first prompt and recorded on the visit. A value the agent does not offer blocks the
  start, or fails the run at that step; it never runs on something else.

### Issues

- Issues come from the forge (GitHub, through `gh`) or are kept in onehand, in a new Issues mode of
  the Workbench, optionally in step with the forge both ways.
- Unattended runs are gone: no trigger label is looked for, no issue is claimed or told how a run
  went, and the Issues views no longer show the work, pull request or review of an issue. A
  `[unattended]` table or a project's `unattended` key left by an earlier build is ignored and
  dropped at the next save, and a task an earlier build kept for an issue reads as a workflow task.
- An issue shows the task working it, what that task waits on, its pull request and earlier work,
  with the task's actions beside them, then *Open session* while a session holds it,
  else *Work on issue…* unless a task is at work on it. A list row marks an issue whose work is at work,
  waits for its place or needs a person. A task's detail names its issue, and a board row offers
  *Show issue*, each opening the issue. A task's detail reads its pull request, shows it in its way
  out, and reads it again after a failed read and once a Retry starts a new run. The `start_issue`
  tool's task keeps the issue it was started on.
- An issue is open or closed, and its work says the rest in one line, the same in the list, on the
  issue and in the `list_issues` tool: what holds it, a start its board has to come, or what was last
  delivered on it, whether a task or a session did it (*Working on Verify*, *You stopped it at
  Verify*, *Finished, no pull request*, *Review #81 on GitHub*, *#81 merged*). An older task that
  failed no longer speaks over newer work. *Close issue* and *Reopen issue* are in the issue's `⋯`,
  refused while its work goes on, and *Close issue* is the button once its pull request merged. A
  picker beside the label's narrows open issues by their work: *Not queued*, *Waiting to start*, *At
  work*, *Delivered*, *Needs you* or *Failed*. The history says what closed an issue: you, its board,
  its task or its forge.
- Entering Done on the board closes an issue with no pull request. One with a pull request stays open
  for its merge, and one linked to the forge its project is kept in step with is left to that forge.
  An issue opened again can be queued from Done, and its work starts afresh.
- A start that fails no longer costs an issue what was delivered before it: its pull request stays at
  hand beside why the start failed, and goes only once the new work begins. Its merge no longer
  closes the issue from the moment new work is asked for, even when the asking is refused.
- An issue file that carried more states reads rightly: open or closed as it was, and accepted only
  if it was *Ready*. One left *In review* gets its result and pull request back at start while its
  task is kept and nothing was said on it since; that merge closes nothing by itself. An older build
  reads the file rightly too and, when it writes, forgets what was delivered.
- The Issues tab's list is now at least 16.5rem wide.
- An issue's pull request is read by itself, every two minutes while a window holds the project and
  as the issue is opened, so its line says *Review #81*, *Merge #81* once approved with nothing in its way, or that it merged,
  with *as of 5m ago* and why while the forge cannot be reached. Its merge closes a local issue when a person
  asked for that: *Close issue when finished* on the task, or *Close issue when merged* in the issue's
  `⋯`. An issue linked to a forge is synced instead, and says while it is *still open on GitHub*, asking again
  every two minutes.
- *Finish work* looks for the pull request the session opened on the issue's own branch and links it.
  *Link pull request…* in the issue's `⋯` names one by hand, by its number or address.
- The Tasks page lists done tasks whose pull request is open under *To review*, and the rail counts
  them beside the tasks that need attention. With none it says *Nothing to review* only once every
  pull request was read, and otherwise that it is reading, what could not be read, or that a pull
  request stands as last read. Under tasks already listed it says while more are being read.
- An issue closed while it stands in a column of the board, its task at rest, goes to Done.
- An issue is held by the task or session a person started on it. A second start that names it,
  a task, *Work on issue…* or a board pull, is refused with *#N is being worked by another task* or *by
  a session*. A run's end moves the issue only while the run still holds it: done leaves it free
  with its result, a failed or stopped run keeps it held, and a take over hands it to the session.
  A dismissal and the start of the app settle what a run's end still owed; the start takes no hold.
  The issue says who holds it, *Hand on* in its `⋯` lets it go while the holding task is not at
  work, and *Start task…* chooses a workflow, `builtin:issue` first, and starts a task on it. An
  older build that rewrites the issues file forgets the holds.
- *Start task…* can close the issue once its work is finished: *Close issue when finished*, off
  unless ticked, is kept on the task, so a Retry, a Resume and a next run carry it. A run that opened
  a pull request leaves the issue open for its merge, and an issue a forge closes is left to it,
  ticked or not. Nothing closes an issue on a merge by itself yet. A task a board, a schedule
  or a tool starts never closes its issue; an older build that rewrites the tasks file forgets the
  choice.
- A board says what its runs may do: *Runs may* under Team in Settings ▸ Projects ▸ Board offers
  three levels, and *Everything* under *More*, after a consent. A new board asks for it with
  nothing chosen; a board an earlier build made runs at *Ask for everything* until one is chosen.
  Each level's line says what it means for the project's agent. Every run on the board, a Resume,
  a Retry and a next run run at the board's level at that moment: a step, a saved session level or
  a pick above it is held down and said so, a raw mode above it fails the run, and a lowered level
  is in force by the next step. A board run's questions always wait for a person. The workers a
  board run opens are held at the board's level too, and a switch an agent files under
  permissions (Copilot's *Allow All*) stays off below *Everything*.
- A run coming back from review or a card (Continue, Revise or Extend) waits for a team place
  like a new one, and goes first; in a column with a limit, a run resting on a card gives its place
  up. A new workflow column's limit is twice the team.
- A board starts an issue only once a person accepted it. *Queue*, on an issue, in the new issue
  form (*Create and queue*) or on a board row, puts it last in To do and accepts it as the
  person saw it; moving it into To do or a workflow column accepts it too. An issue whose title or
  body changes on its forge after that waits again, its row saying *Not accepted:
  changed since you queued it*. A person's *Start* needs no acceptance, and a task already working
  an issue moves on whatever it reads. An issue an earlier build put in To do, or left waiting for a
  team place, waits there, *Not accepted: Queue to run*, until it is queued. *Queue several*, on the
  Issues list and page, chooses many and queues them at once, each row that cannot go saying why.
  An issue's *Add to board* is now *Add to Backlog*.
- What a board needs from you is said where you look. A run waiting on a card says what it is
  about on its board row and issue, *Asks: …* or *Wants to: …*; one whose board lowered its level
  says *Lowering to …* until the agent takes the mode; a done run that opened a pull request says
  *Pull request #N opened*, and the task's detail links it before the forge is read. A card in a task's session is counted once on the
  rail, under Tasks. The board page offers *Resume all* while tasks are cut off: each resumes,
  oldest first, as team places free, after runs coming back and before new starts.
- An issue whose text changed since the task holding it started says so on its facts line and row,
  and offers *Retry with current text*: a new run from the first step on what it reads now.
- Two sessions can no longer start on one issue, and an issue whose session was cut off while
  starting is free again after a restart. An issue handed on while its session starts stays so.
- An issue a session holds says how that session goes, in whichever window it is: starting, working,
  needing you, failed, stopped or closed, with *Open session* or *Resume session*, and its row rings
  the bell while the session needs you. *Finish work*, in its `⋯`, keeps the session's result
  and frees the issue in one press, refused while the session works. The session's header names the issue it
  holds and opens it. Closing the session, or starting a new conversation in it, says the issue is
  still held, with *Show issue*. A session that only worked an issue earlier no longer stands on it:
  it stays in *Activity*.
- *Work on issue…* replaces *Work here*: it puts the issue on its project's page, where you pick the
  agent, where it starts and what to add, read the whole prompt with *Show prompt*, and send. The
  issue is taken only then, and sent as it reads at that moment. In a new worktree, on a branch
  named after the issue, the agent commits its work; anywhere else its changes stay uncommitted.
  Pushing and the pull request stay yours. A start that comes to nothing frees the issue and keeps
  what you wrote, and says when the board may start the issue next.
- A page whose agent never came up in a worktree it cut starts in that worktree at the next *Send*,
  rather than being refused for a branch that exists.

### Hosts

- The release tarball carries `onehand-host`, a service without a window that runs sessions on
  another machine reached over SSH. It keeps them going while nobody is attached, and keeps each
  one's transcript as a journal it replays when a laptop attaches again. onehand installs and
  updates it on the host itself.
- A project can live on a host: *Add a project on a host…* on the rail names the host and the
  folder there. Its sessions run on the host and show in the chat pane, read back from the
  host's journal with their times; its page lists the host's sessions on that folder. A host
  on another build with sessions mid-turn is waited on until they finish, then restarted onto
  this build; *Restart now* asks before stopping them. Files, the editor, git and the
  terminal on a host, and onehand's tools, workflows, tasks, issues and unattended runs for a
  host project, are not built yet.
- Hosts are declared: Settings gains a *Hosts* page that adds a host by name, asks it over ssh
  what it is and what it has (`git`, `tar`, `cargo`, `rustc`, `dotnet`), and keeps it in
  `onehand.toml` as `[[hosts]]`. A host that is not Linux on x86_64, a Windows one included, can
  be declared but runs no sessions: the host-project and offload forms never offer it.
- A project can build on a Linux host instead of this machine. Its page names its build hosts
  and what each brings back; `onehand --build <host> -- <command>` sends the folder as it
  stands, runs the command there with its output coming back as it prints, and brings the named
  paths back when it exits 0. A session's agent has the same as the tool `build_on_host`. It
  needs only `git`, `tar` and the toolchain on the host, and nothing of onehand's.
- A project builds on a Windows host too, through its `cmd.exe`: the same flag, tool and page,
  with the command a `cmd.exe` line.
- An agent's build runs on the project's build host without being told: a project names its
  routed commands (`cargo build`, `dotnet test`) in Settings ▸ Projects, its page's *Builds* chip
  picks the host, and a shim on the agent's `PATH` hands each such command to the running onehand,
  which builds it there and brings back what it wrote. A host that does not answer builds here,
  saying so; *Build on hosts*, or the palette's *Toggle builds on hosts*, switches it off for the
  whole machine. Linux to Linux only.
- A stopped build ends its command on the host, and what it started where the host has `setsid`.
- Nothing attaches to a host declared as one that only builds, however it is asked: a project
  that named it before, or a workspace file written by hand, is told why.
- Putting the offload form away no longer stops a send of the code under way: it runs to its end,
  and what went is kept for the next offload.
- A routed build whose host does not answer, or whose project file cannot be read, is refused with words saying why, instead of building on this machine unasked. One build of a folder runs at a time, a routed command run here included.
- A Linux build host is protected from filling up and hanging: it runs a set number of builds at once (one unless changed), refuses a build while its disk is under what it keeps free (10 GiB unless changed), and stops a build whose disk falls under it. *Builds…* on a host's row in Settings sets both, and a host without `flock` is refused unless marked unprotected. Checking a host warns when its builds share the system disk.
- Each folder of a project, its own or a worktree, can be pinned to one of its build hosts or to this machine, from the *Builds* chip and each worktree's row. Removing a build host leaves the pins naming it marked removed, and their builds refused, until another is picked.
- A build that slips off its build host is said instead of passing unseen. An agent that runs a routed program by its path (`/usr/bin/cargo build`) hears of it on its next prompt, whatever the agent, with the way to build here: asking for *This machine*. A build no route matches (`cargo check` where only `cargo build` routes) runs here and shows on the *Builds* chip as *(cargo check ran here)* until a route takes it. Settings now suggests routing `cargo check`.

### The window

- *Push…*, in the branch chip's menu, puts a session's branch on `origin`: it shows the commits
  that would go and how many files stay, then sends exactly those, also while an agent works. It
  never forces: where `origin` has commits the branch lacks, it says so and sends nothing. *Stop*
  ends a push under way, and `origin` is read to say whether it had it. It names the pull request
  the push updates, or opens a draft once the push landed, worded from its commits.
- *Pull*, under it, brings what `origin` added to the branch here, while nobody works in the
  checkout. It never merges, rebases or writes over a file not committed: where that would take
  one, it says so and changes nothing.
- Rows and boxes look and answer alike everywhere: a hovered row has the small corner, a chosen shell
  takes the selected grey, a row with nothing to open no longer lights up, a Settings group has the
  edge of any box on a page, and a subagent's window lifts off the page in the dark palette too.
- Dialogs, menus, toasts, tooltips and tabs look and answer alike everywhere. A dialog's width and
  controls follow what it is for: a step's answer, a prompt and *Send it back* open wide, *New
  worktree* as a form. A menu's rows are a little taller, a menu longer than the window scrolls
  inside it, and a row that cannot act says why on a hover. Toasts and tooltips are lettered as
  the controls they speak of and float as menus do. Words on every dock's bar start over the rows
  under them.
- Enter in a dialog presses the button the keyboard is on, or the main one from a one-line field,
  and nothing otherwise; a dialog to read closes by Esc. An Enter held from before a question
  opened never answers it.
- Closing a dialog by Esc, its close mark or *Cancel* asks before dropping a prompt, a note, a
  workflow's input or a pull request's text that was changed.
- Tab reaches a toast's *Try again* or *Show issue* and its close mark, and an issue's
  *Description*, *Activity* and *Work*; the keyboard goes back where it was once the toast goes.
- Tab goes on from the terminal's and Neovim's own controls, where it used to stop: only the grid
  itself keeps it for its program.
- A worktree removed with its branch kept is told as a warning. A build choice that is refused
  says what failed.
- Tab also stops at the rail's two *Add project* rows, a workflow's steps and the attached files
  that open, each with the focus ring; Enter opens them. Taking a file off by key leaves the keys in the
  prompt.
- With no project, or no agent, what the pane says stands in its middle, not against its top edge; a
  screen reader hears the page that shows as the one held down.
- A code block or a table read whole in its dialog scrolls again where it is taller than the dialog.
- The Workbench has *Changes*, after Editor: every file of the checkout that differs from its last
  commit, from where its work left the project's base branch, or from where it stood when the
  session on screen was sent its first prompt, whoever changed it, each opening its lines in place.
  *Since the session started* takes only what was committed in this checkout since: after a switch
  to a branch, a merge or a pull that brings in other commits it says so and shows nothing.
  It reads only while it shows and keeps up by itself: a file that comes in is shut and moves
  nothing being read, and one opened before carries a dot once it is written again. It changes
  nothing: no staging, no discarding. Not on a host project.
- A diff that leaves out a single line says *1 unchanged line*, no longer *1 unchanged lines*.
- A project's page lists every past conversation, ten in view and more as they are scrolled, and
  no longer its worktrees: they are in Settings ▸ Projects, an offloaded project's too.
- *New conversation* and `/clear` keep what the session was set to: its model, effort, fast, *Plan*
  and *Permissions*, where the level went back to the project's. A worker's still opens at *Manual*.
- A list starts its rows' words where its title does: the Tasks and Schedules pages, a
  board's columns, a host's sessions, a task's earlier runs and the resume picker.
- A launch lists the sessions that were open in the workspace's window again, under their
  projects, in their order and by their names, and shows the one that was on screen. Only that one
  connects; the others do when shown. A session never prompted is not listed again, nor is one a
  run was working in; a worker comes back with its lead. The workspace file holds them, under
  `[[projects.sessions]]`.
- Lists, boxes, rows and dialogs that played the same part across the window now look and behave
  as one. A list cut at its cap says so in one way everywhere, its count agreeing with its noun
  (*1 more step not shown*, *4 earlier visits not shown*). The line in an empty or loading box,
  the box that lists, a dialog's title, size and buttons, a page form's problems and a menu's
  removal are each drawn once. Rows the pointer could open but the keyboard could not now take
  Tab, Enter and Space: the resume picker, a task's earlier runs, visits and changed
  files, and the files an issue names. A past conversation's row on a project page keeps its facts whole or drops them whole, and says what
  it continued in its tooltip.
- A host's sessions on a project page and the folders in *Add a project on a host* are rows
  pressed whole: anywhere on the row, or Enter while the keyboard holds it, opens it, a long name
  is cut before the facts beside it, and a session's acts stay behind its `⋯` and a right-click.
- Under the window, everything the app draws goes through one crate of its own, so a change to
  how it is drawn changes that crate alone. Nothing is meant to look different.
- *Reduce motion* in Settings ▸ Appearance holds still what moves on its own: the shimmer over
  what runs, the spinners, and the dialogs, popovers and toasts as they open and close. It is kept
  as `reduce_motion` in `onehand.toml`.
- A button says what it does: a question card's last answer reads *Send*, and the larger prompt
  dialog's *Use prompt*. Words on screen join their clauses with a comma, a semicolon or a colon
  rather than a dash.
- Text sits on one scale of sizes and weights. A page's title and a dialog's are a step larger
  than the text around them and bold, as are an issue's or a task's title and *What are we
  building?*, so the name of the whole stands over the headings of the boxes under it. A heading
  in an answer, a document or an issue's description takes one of those sizes rather than one of
  its own, and a confirmation's title letters as every other dialog's does.
- A project's page is where its sessions start. A project's row on the rail shows its page
  even while it has sessions open, and every *New session* lands there
  with its place and agent picked; no session is made until a prompt is sent. The page carries a
  composer under *What are we building?*: the agent, its model, effort and fast switch as a
  session of it last offered them (kept across launches in `agents-seen.toml`), files to attach,
  `@` and `/`, and under it *Start in* (the project's folder, a worktree, or a new worktree cut on
  send), *Plan* and *Permissions*. A session starts off screen and shows once its agent is up; one that never
  comes up leaves nothing on the rail, and the page says why, its words kept.
- *Permissions*, one list for every agent: *Manual*, *Allow edits* (a read or an edit inside its
  folder, its git and agent settings aside), *Auto* (the agent's own review, where it has one) or
  *Bypass*. Each level puts Claude Code, Codex and Copilot in their closest mode, never a looser
  one, and onehand answers the cards that level allows; a declared agent keeps its own mode, named
  in the list. *Plan* is a switch of its own beside it. A project keeps a default for the sessions
  sent from its page; every other session starts on *Manual*, and Shift-Tab steps through the
  levels below *Bypass*. The list and a project's page say what each level means on the agent it is
  for. On a host's page the chip is the host's own switch, which sets the host's sessions'
  mode too. A level a development build kept as *Cards* is read as it was.
- A past conversation continues in a new session, with its agent or another: *Continue in a new
  session…* on its row; the conversation is handed over as a Markdown file in
  `.onehand/continued/`, which git ignores, optionally asking for a summary first.
- A session switches to another agent entry and keeps its conversation: *Switch agent…* in the
  conversation menu, `/agent <name>`, or the composer's strip while a limit refuses the agent's
  prompts. Two entries of one agent sharing a session store (two Claude Code accounts) carry on in
  the same session; any other pair hands the conversation over with the next prompt. A target that
  will not start or is not logged in goes back to the agent before, saying why.
- A project's settings (check command, build hosts, worktree folder) move to Settings ▸ Projects,
  reached from *Project settings…* in its menu; the page no longer lists tasks or schedules.

- A project's page lists its worktrees: each it records with its sessions, *New session* and
  *Remove…*, which deletes the checkout only when nothing would be lost and keeps a branch that is
  not merged; checkouts git lists that the project does not record, to add; recorded ones git no
  longer lists, to forget; *New worktree…*; and the folder its new worktrees go in, a workflow
  run's included. A worktree a task removes is forgotten by its project. Its *New
  session* caret starts one in a worktree.
- A project is one row in the rail: its worktrees are no longer rows of their own, and a session
  running in one carries the branch mark and the branch's name on its line. *New session* starts
  beside the session on screen in its folder, its menu offers *In <branch>* for each worktree, a
  worktree split off a project opens with a session in it, and the Workbench, the terminal and the
  git badges follow the folder of the session on screen. A workspace file written by an earlier
  build opens with each project's entries folded into one row, pinned when any was.
- A lead is told when its worker's turn ends, a card waits on a person there or its agent is lost:
  a note to the lead's agent, drawn as a remark in its conversation and sent once its own turn is
  over, so it no longer asks the worker's state again and again.
- A lead reads what its worker said last with `read_worker`, the last 8000 characters at most,
  under a line naming the turn and how it stands. The turn-end note quotes the end of the
  worker's last message, 600 characters at most, and points to `read_worker` for the rest.
- `open_worker` with `isolation = "worktree"` cuts a worktree and branch
  (`onehand/worker-…`) from the project's HEAD for the worker alone, named in its answer; an
  open that fails removes it again.
- `close_worker` with `remove_worktree` removes the worktree cut for the worker and its merged
  branch; git keeps one with work in it, and the answer says what went.
- `send_prompt` with `when = "queue"` keeps a lead's turn until the worker's running one ends;
  `"steer"` stops that turn first. The lead is told in a note when a queued turn cannot go.
- A lead answers its worker's question with `answer_question`, by the card number its note gives,
  which now says what the question asks and its choices. A permission stays the person's.
- `open_worker` takes `permissions`, never above the lead's own level; a worker opened without
  one runs at *Allow edits*, lowered to the lead's level, so a lead at *Manual* opens its workers
  at *Manual*.
- Stopping a lead's turn stops the turns it handed its workers, except one waiting on you.
- A worker whose tools you switch on may open workers of its own, two levels deep at most; it
  closes only after them.
- `wait_worker` waits up to 45 seconds for a worker's turn to end and answers with its reply.
- `list_agents` says each agent's models as it offered them when it last ran.
- A lead's worker opened on a worktree runs on its project's row, nested under its lead, and a
  worktree the project did not hold is recorded in it as the worker's. A project brought in for
  workers alone leaves with its last one.
- onehand's tools name a project by its name, its folder or one of its worktrees' folders:
  `open_session` and `open_worker` named by a worktree start there, and `list_projects` lists a
  project's worktrees.
- A pick-one setting (the theme, an agent dialog's kinds, a schedule's days, a Plugins or Issues
  switch) is one filled track with no edge, the chosen value raised off it.
- A project has a name of its own: *Rename project…* on its row's menu and its page's dots menu
  renames it in every window holding it, and its folder keeps its own name.
- A subagent is one line in the conversation: its name, what it is doing or how it ended, its
  steps and its time. Pressed, its own conversation opens in a panel floating over the pane, with
  the previous and next subagent a press away and Escape to close it. While subagents work, a chip
  in the composer's row counts them by how they stand.
- What a step opens into is one box that never grows past sixteen lines: the rest scrolls inside
  it, with its scrollbar on the box's edge, and a line under it says how many lines there are and
  opens them whole. A command reads whole above its output, which opens at its end. A new file is
  shown plain, without a green fill on every line. A turn's changes name one file in one line,
  and several with their counts lined up at the right; *Show every diff* is gone.
- A turn that was stopped says so: one *Stopped* line, its running steps marked *stopped* in quiet
  ink rather than *failed* in red, and *Stopped after …* under the answer. A turn the agent ended
  at its output or request limit, or by refusing, is a calm card saying which, with *Continue*
  after a limit to have the agent carry on; it still counts as a failed turn in the rail. A failed
  step's exit code stops being red once its turn is over.
- While a turn works, the conversation says each thing once. What runs is told by its own words,
  in the present tense (*Running*, *Reading*, *Editing*), with a band of brighter ink crossing
  them; the turning marks are gone, and every row keeps the mark of its kind of work. A step
  that runs past ten seconds shows its own clock. The line under a live turn keeps the clock and
  the count (*2 running*) and no longer repeats the running command. A thought that took under a second reads *Thought*, and a file
  outside the project is named from `~`.
- *Delete workspace…*, in Settings ▸ Workspace, closes the window and removes the workspace and
  the issues it keeps, after asking; its projects stay on disk. Refused while a task works one of
  its issues.
- The agent pane, the Workbench and the terminal are each a box with a hairline edge and 6px
  corners on the window's fill, parted by a gap. The Workbench now stands beside the conversation
  rather than in the right dock, so the terminal runs under both. On the light palette the boxes
  are white on a grey window.
- The title bar opens on the workspace (its initial in a tile, then its name, which opens the
  workspace menu) and the rail's toggle; the search no longer has a fill. Gone: onehand's mark
  and name, the in-window File, View, Go and Session menus (every item was a key already), the
  line under the bar, and the status bar along the foot.
- The rail opens on a *New session* row with its key; its workspace bar and *Hide the rail* button
  are gone, as is the conversation header's rail button.
- An empty session greets with *What are we building?* over the composer, centred in the pane.
- The Editor's bar shows the open file alone; its name opens the project's tree in a dropdown,
  with *Close file* at its head. The Files and Markdown trees stand on the right of what they
  open, their toggles at the bar's end; lists beside their detail are parted by a line.
- The Issues tab's filter bar is as tall as the mode tabs, its search a bare field fading into the
  filters, *Clear filters* filled (its icon alone when the tab is narrow). *Open* and *Closed* are
  a picker among them, which *Clear filters* sets back to *Open*, and *New issue* stands over the
  list, whose rows fade out under it and the sync line. Searching or filtering in a narrow tab
  leaves an issue being written in front.
- The terminal lists its shells down its right side when it holds more than one, each with its own
  live dot; its top bar names the shell open.
- Controls take 4px corners and containers 6px; badges are slimmer, still edged in their hue.
- The conversation now sits on the deepest surface, and the rail, the Workbench, the terminal and the
  bars a step over it, the other way round from before: on the dark palette the conversation is
  `#181818` under `#1f1f1f` chrome, on the light one a pale grey under white.
- The whole interface is redrawn in one look: a Default Light and Default Dark palette with a
  blue primary (the terminal keeps its own sixteen ANSI colours), its corners,
  its edged buttons and fields, and its tags for states and labels, at an editor's density: 13px
  text (12px for code and the transcript's record), 26 and 22px controls, 24px rows, 35px bars.
- The window draws its own frame: a title bar holding onehand's mark and name, File, View, Go and
  Session menus (each item a command the keymap already binds and showing its key), the search
  over sessions and projects, moved up from the rail, and the terminal's and the Workbench's
  toggles, lit while their dock is open (a dot on the terminal's while a command runs behind its
  closed dock); and a status bar with the branch. The conversation's header no longer carries the
  dock buttons.
- The rail's workspace strip opens the workspace menu wherever it is pressed, and *New* fills its
  row.
- The rail is drawn as a sidebar. The transcript is flat: the prompt in a grey bubble,
  folding blocks bare with no box or rule, a run of answered cards under one hairline, a remark
  or an error as a divider across the column. A waiting permission or question is a neutral
  card, its tone in its mark and title, as wide as the composer and tucked under it, the ones
  behind peeking over it; a failed turn and a task's approval take the same neutral shape.
- A prompt stands on a stronger grey with the time it was sent over it. The agent's answer and its
  latest words are the brightest text in the transcript, and what it says on the way turns quieter as
  soon as it goes on working. A thought opened to be read takes the quiet ink it was meant to.
- A conversation is read in one of two views, switched in its menu, in Settings ▸ Appearance or
  with `Ctrl+T`. *Compact*, the new default, keeps all the work of a turn in one block that is open
  while the agent works and closes to a line as its answer comes in (*Worked for 3m 12s · edited 2
  files*), the answer staying where it is. *Detailed* shows every step in the order it happened, as
  before. `onehand.toml` keeps the choice as `transcript`.
- A mark for each prompt stands down the left of the conversation: a press goes to that prompt, a
  hover says what it asked, and a failed turn's is red. `Ctrl+Shift+↑` and `Ctrl+Shift+↓` go to the
  prompt before and after; both can be rebound. `Ctrl+P`, or *Go to a prompt…* in the conversation's
  menu, lists the prompts: type to narrow them, `Enter` goes to one. Where not every mark fits, an
  arrow at that end says how many more there are and opens the same list. A keymap that already
  gives `Ctrl+P` to something else is not read until one of the two moves.
- A long conversation can be read back to its beginning: *Show earlier messages*, over the first
  message shown and first in the list of prompts, reads some 2,000 items before in, where the
  transcript used to say only that older messages are not shown.
- An opened stretch of work stands no taller than half the pane: its steps scroll inside it, fading
  at the edge where more lies past, with a scrollbar only while the pointer is over it. It follows
  the work while you are at its end and stays put once you scroll up, counting what is new at its
  foot. However long the work, every step of it can be scrolled to, in a subagent's float too, which
  opens at the end of work still going. It stays open between two steps, closing once the agent
  writes on or stops. A touchpad's scroll stays in
  the box or the conversation it began in. A step opened inside shows ten lines, *Open* the rest.
- The conversation scrolls from the keyboard: the arrows, `Page Up` and `Page Down`, `Home` and `End`
  while the caret is outside the composer, and `Escape` goes back to it. `Tab` reaches the line of a
  stretch of work, where `Enter` opens or closes it and the same keys scroll its box first, as they
  scroll a subagent's float while it holds the keyboard. All seven can be rebound.
- A long conversation stays quick with its work open: a frame builds only the steps about to be
  seen, and new words lay out only the turn they are in.
- `Ctrl+C` in the composer, or in any field with nothing of its own selected, copies what is selected
  in the window.
- A prompt longer than ten lines is cut under a fade, with *Show all N lines* beneath it to read it whole.
- Pages open under breadcrumbs, a row's actions sit behind a `⋯` that a right-click opens too,
  Settings groups stand in boxes, the Issues list has a table head, and a task's runs and a
  workflow's steps are steppers. The Workbench's modes, the terminal's shells and the editor's
  files sit on tab bars, the terminal flush with its dock as the Workbench is.
- Schedules start work by the clock while onehand is open: a session with a prompt, or a workflow
  on a brief, on a project, with its own agent, mode, model, tools and issue labels, at the times a
  cron expression names. A time missed while onehand was closed runs once when it opens, or is
  skipped; one that finds the last run still going is skipped or queued; each as the schedule says.
  Every start is a task that says it came from its schedule, and its end is a desktop
  notification. Kept in `schedules.toml`, listed and switched on or off on the *Schedules* page
  (and a box on each project's page), and made, edited and deleted there in a form.
- onehand is an MCP server on its socket. With *Outside control* on in Settings ▸ Connections (off
  by default), a program run as you lists projects, agents, workflows and tasks, opens a session
  on a project with a first prompt, starts a workflow on a brief or on one of a project's issues
  (off screen, waiting its turn as any task does), stops a task and opens a file in the Workbench.
  `list_issues` and `create_issue` read and write a project's own issues, never writing an open
  title twice. `read_workflow` and `save_workflow` hand a workflow over as TOML and take it back,
  checked as the editor's *Save* checks it; a shipped workflow is only copied. The same tools reach a session's own agent when *Agent controls onehand* is on in the
  composer's `+` menu, off by default; the status row says so while it is. No tool
  answers a card, a permission or an approval.
- A Plugins mode in the Workbench manages Claude Code's plugins per project and globally.
- Settings is one paged modal: Appearance, Workspace, Agents (with a default agent and a test),
  Connections, Workflows and Shortcuts. Shortcuts are edited there and persisted under `[keymap]`.
- An agent is added and edited in Settings ▸ Agents through a dialog, opened by *Add agent…* or a
  row's edit mark, rather than in a form under the list.
- The transcript reads the agent's work as one line per stretch, and a turn ends on the files it
  changed. The composer is one surface above the conversation.
- The rail keeps the user's order, splits into two lists, and fades a name that runs out of room.
- `Ctrl+Shift+O` starts a new session on the current project with the default agent, and
  `Shift+Tab` in the composer steps through the session's modes.
- Terminal tabs size to their names and scroll; the terminal caches rows and coalesces redraws.
- The interface font is Be Vietnam Pro, shipped inside the binary in place of Inter.
- Copilot is a built-in agent: `copilot --acp`, found on first launch and offered in Settings. Its
  unattended runs ask before each step unless `unattended.mode` names *Autopilot*.
- The interface is drawn by onehand's own parts on GPUI alone; no UI library is linked any more.
  Code is highlighted in the dark colours of gpui-component 0.8, and Markdown in the reader, an
  issue and a review is spaced its way: paragraphs further apart, more room above a heading,
  links underlined. Code blocks have no edge and name no language.
- The Workbench editor shows, edits and colours code, finds and replaces (`Ctrl+F`, `Ctrl+H`) and
  indents a new line to suit the code around it. It no longer has several carets, folding, indent guides or
  brackets closed as you type, and `Ctrl+[`, `Ctrl+]`, `Ctrl+.` and the `Ctrl+Alt` and `Shift+Alt`
  arrows do nothing in it.
- Raw HTML in Markdown reads as its words: tags are dropped, `<br>` breaks the line and `<img>`
  shows its image.
- The window's minimise, maximise and close buttons take the same Lucide marks as every other
  icon, and a text box's scrollbar is the app's own, with no spring at its ends.
- *Reduce motion* follows the desktop's setting (Linux, macOS, Windows) until it is switched in
  Settings, and the switch shows what is in force.
- The Workbench editor sets code at the code size and zooms with its panel; `[font].monospace`
  now reaches code blocks in rendered Markdown too.
- Every button drawn as an icon alone tells a screen reader what it does, in the words of its
  tooltip: the header's, the rail's, the strips', the Workbench modes' and the dialogs' close.
- An image or file pasted into the composer is attached however the paste arrives, its field's
  right-click *Paste* included. Shortcuts no longer lists *Paste text / attach image or file*:
  the composer takes the field's own `Ctrl+V`, and a key saved for it under `[keymap]` is dropped.
- A line runs under the Workbench's strip, parting its modes from the strip a mode opens on.
- The Workbench is lighter: Files and Markdown rows stand at a 24px pitch with the name centred,
  rows and the Workbench's bars sit further in from the dock's edges, a line parts each region's
  head from its content, an issue row writes its label in the label's ink instead of a badge (a
  long label now shortens instead of running out of the row), and the editor's line numbers rest
  in the muted ink.
- A line runs down the rail's edge and the Workbench's, and the terminal's block is edged in one.
- The Issues tab and Plugins read less cramped: an issue's activity, its conflicts and what came
  before are set at the panel's text size and spaced further apart, as is a plugin's description
  and the lists in its details.
- The Editor's tab bar and the Markdown reader's bar are a step lower than the Workbench's strip.
  Editor tabs no longer shrink when crowded: the newest that fit stay, the current file among
  them, and the older ones are in an *N more* menu after them.
- Tasks, Issues, Workflows, Schedules and Settings start alike: the page's name at the
  size of the chrome around it with a line under it saying what the page is for, a hairline, then
  its search and filters, staying in place while the rest scrolls. The buttons, search and filters
  there are the small size, so they never outweigh the page's name. Issues still spans the whole
  pane; the others share one column width, Schedules widened to it.
- Every text field and search sits on a fill of its own with no edge until it takes focus; the
  composer is unchanged.
- Menus are lettered at the size of the chrome around them, a step smaller than before.
- The composer's menus (`+`, model, effort, mode, branch) look like the window's other menus: the
  same surface and edge, no title over them, and a row's detail at its end. The `@` and `/` lists
  keep their title.
- The waiting permission and question cards stand on the composer's own fill under a hairline, so
  the row under the keys, the row under the pointer and the taken one read apart in both themes.
  A permission's answers say *Allow once*, *Always allow* or *Deny*, the agent's own wording in
  their tooltips, so they stay on one line.
- Claude Code and Codex sessions show the work their agent left running in the background: an
  *N in background* button in the agent pane's header lists each item with how long it has run, and
  pressing one stops it without stopping the turn. Under the composer, a meter says how full the
  context is, and for Claude Code another says how close the account is to its 5-hour or weekly
  limit. Copilot sends none of this and shows none of it.
- Claude Code and Codex sessions draw each subagent as a card in the transcript, where the agent
  handed work off: its name and state, the first line of its task, and, while it works, its latest
  3 steps. Once it ends it folds to its state and step count, opened by a press. Its permission
  requests and questions pin above the composer under its name, and the rail counts the subagents
  a session has working. A session closed mid-subagent keeps the card as interrupted.
- Claude Code and Codex sessions offer *Fork from here* under a prompt: a new session on the same
  project, its history the conversation's up to just before that prompt and the prompt in its
  composer to send again or rewrite. The original conversation is left as it is, and files are not
  rolled back.
- A session whose agent opens workers is their lead: the rail lists its workers under its row,
  whatever project they run in, and the lead's row keeps its own state and counts *N workers need
  you*. A worker opens in the agent pane as any session, its header naming the lead that
  coordinates it, with *Back to lead*. A chip in the lead's composer row counts its workers by how
  they stand; pressed, it lists them, and a worker picked there shows. Writing to a worker takes it
  from the lead; *Give back to the lead* in its header returns it. Closing a lead
  asks first whether its workers close with it; closed alone, it puts them back under their own
  project until its conversation is opened again, which takes them back as they stand.
- A permission card shows its command whole up to about ten lines, then *Show all N lines*,
  rather than in a box that scrolls.
- A worker is named for what it works on when its lead gives a name, else for its folder, never
  for the first words of its lead's prompt.
- A session's agent opens workers with `open_worker`. `open_session` now opens a session the
  person holds as their own, in the rail and beside any session already on the project, for a
  session's agent as for an outside program, so asking an agent for a new session no longer
  gives a worker refused on its own folder.
- The rows of the Tasks and Schedules pages, a board and an issue's Work tab are drawn one way:
  a name cut short is said whole in its tooltip, and Enter or Space opens a row the keyboard is
  on, a board's task and an issue's task included. A board row waiting on a person keeps its `⋯`
  beside its answer. Where a row is too narrow, the answers after its first go into its `⋯`
  rather than squeezing its title away.
- Words that lead somewhere else read as links: the files an issue names, a file's path over its
  part of a diff in the chat, an issue's number on its forge (now reached with Tab), *Open session*
  in an issue's Activity tab, and a project page's way to its board, which moved to the line under
  the project's name. The commands suggested for a routed command, which only fill the field, are
  buttons.
- A long tooltip on a button wraps rather than running past the window.
- Buttons, fields, badges, menus and dialogs now look one way wherever they stand. A button at work
  keeps its width, a long name on one is cut rather than pushing its neighbours, and the words of a
  button that removes something are easier to read in both palettes.
- In an agent's question, an answer you took keeps its mark and the row the keys rest on has a fill of
  its own, so the two are told apart.
- A dialog stands on the popups' fill, its fields apart from it, and a neutral badge shows its edge on a
  chosen row.
- In a narrow window the chips under a project page's prompt no longer shrink to a few letters all
  at once: *Fast* goes first, then the effort, and the model turns into its mark. The model's menu
  always offers the effort and *Fast* too.
- A button or a tag says its words in a tooltip only where they are cut; one drawn whole no longer
  repeats itself on a hover. The issue a project's page works says its title whole.
- A menu whose button leaves the window as it narrows closes, rather than coming back by itself when
  there is room again.
- The way back from a detail shown alone (*← Issues*, *← Settings*) is a filled button, so it
  starts on the edge the content under it does.

### Remote bridge

- The Telegram bridge is set up and watched from Settings ▸ Connections: switched on and off, its
  bot token saved (to `telegram.token`, owner-only, never to `onehand.toml`), replaced or removed,
  its allowed chats added and removed, all in force at once. The page says what the bridge is
  doing (connecting and why it is retrying, connected as which bot, stopped and why, with *Try
  again*) where it used to say so only on stderr. A new token keeps what each chat pointed at and
  followed.
- The bridge starts even with no chat on `allowed_chats`, answering nobody; the chats that write
  to it unanswered are listed in Settings with who wrote, and *Allow* lets one in.

### Fixed

- A workflow step's *Answered* gate no longer passes on something the agent said on the way: only an
  answer passes it. An agent that finished without one is asked for the answer alone and told not to do
  its work again, and a run that never gets it says that a *Retry* does the step again.
- *Copy* at the foot of a turn hands over the whole answer, not its last paragraph. A turn that was
  stopped, cut short or failed while the agent was writing offers the unfinished words, and says so. One
  that ended on work, with no words after it, offers nothing and says *no final answer*. Where the
  agent marks its answer, as Codex does, that mark decides.
- A notification, the chat on Telegram and a lead reading its worker are given that answer too, and
  not a line that came after it. Where there is none, the last words come under *no final answer; last
  said:*.
- A turn that was stopped or failed still says so after a resume that replays the conversation, and
  keeps its length.
- What an agent says by itself after its turn has ended, answering a background command, no longer
  takes *Copy* and the length off the answer before it, nor changes that turn's plan. It is kept as a
  stretch of its own, with its own, and still is after a restart or a resume. An earlier build skips
  the line that marks it.
- *Rename branch…* renames the branch its chip names: in a session on a worktree it used to rename the
  project folder's instead. It is not offered on a task's or a worker's branch, whose work is found
  by that name. Quitting while a branch is being renamed keeps the worktree's record right.
- *Rename branch…* is refused while an agent or a task works in that checkout, naming it, where it
  used to change the branch under them. While a branch is being renamed, a prompt to a session there
  stays in the composer, and a task waits for its place.
- *Finish work* finds the pull request of an issue renamed since its worktree was cut, or worked on a
  branch of any name: the worktree keeps which issue its branch was cut for, and *Rename branch…*
  keeps that with it. A branch that only reads like the issue's title is no longer linked by itself:
  the issue asks *is #N its pull request?*, as it now does for one open from any other branch.
- A pull request says the same everywhere: a task's detail and an issue's read it at the address its
  run recorded, not by a branch that may have been used again, and what one of them reads is what
  *To review*, the issue lists and the board go by. One left open there is read again every 2 minutes.
- git stuck on a folder that does not answer no longer holds back every badge of the window, or a
  run, for good: each git command has a limit, is asked to end before it is killed so it leaves no
  lock behind, and says it ran out of time. A clone on a host is stopped there at 15 minutes.
- Looking at what is uncommitted, as a run does at each step and a worktree's removal does, no longer
  takes the lock an agent's own commit needs.
- What git says when it fails no longer shows a sign-in kept in a remote's address.
- A task that is stopped, fails, is dismissed or is handed on no longer leaves its issue accepted to
  run, so a board does not start another one by itself: *Queue* it again. A session handed on leaves
  the issue accepted, and the board looks at once.
- *Hand on* and a mark of an issue's state refuse while the session holding it works or waits, as they
  do for a task, and change nothing when other work took the issue meanwhile. An entry moving into
  Done no longer lets go of a later run of its task.
- A lead's worker no longer works past its level: an agent that stays looser refuses the open or the
  turn, saying where it is. Telegram's `/options` and a lead's answers say *Agent at Bypass* too.
- A workflow's run stops at a step, saying why, when its agent stays looser than the step's
  *Permissions*, instead of prompting it at *Bypass* with nobody watching.
- *New conversation* and `/clear` start at the project's own *Permissions* default instead of always
  at *Manual*. A worker's still starts at *Manual*.
- *Permissions* no longer says a level the agent is not held at. Until the agent takes a lower
  level the chip says *Lowering…*, and *Agent at Bypass* if it refused; picking the level again
  asks again. An agent that loosens its own mode no longer raises the session's level.
- Shift-Tab no longer steps onto *Bypass*, which allowed whatever was waiting on the way back to
  *Manual*. *Bypass* is picked from the list.
- *Allow edits* never answers a permission with *Always allow*; one offering nothing narrower waits.
- *Allow edits* also waits for you on `.mcp.json`, `.copilot`, `.husky`, `.vscode` and
  `.github/hooks`, whose files decide what runs.
- Two tasks started in the same instant no longer share an id, and so a hold.
- A wide table in an issue, a Markdown document or an answer waiting for approval scrolls sideways,
  as one in a conversation does, instead of losing its last columns. A scrollbar along the table's
  foot shows under the pointer and while it scrolls.
- A menu's words no longer run past its edge. Each row stays on one line and a long name ends on
  `…`, said whole in its tooltip; a menu is as wide as its rows need, up to a bound that follows
  the zoom, so a right-click menu in a zoomed panel holds its rows too. The words at a row's end
  (a key, *Stop*, how long ago) stand clear of a long menu's scrollbar, and the pointer covers a
  row to its very end. Recent workspaces' names are cut where the menu ends rather than at 24
  characters.
- A Codex session's shell command shows its output and exit code in its card; the card was empty.
- A shell row's close in the terminal dock no longer stands past the row's fill on a hover:
  it is held at a tree row's control size, clear of the row's edges.
- A conversation no longer goes blank while a question is held at the top of the panel: the
  room kept under the turn, with any cards pinned over the composer, could fill the whole list,
  which then drew no row at all, a frame at a time as a turn's steps folded or for good.
- Page forms, dialogs and Settings letter their controls' words at the size of the fields beside
  them: a form's buttons, pickers and segmented choices, a switch's words and a setting's plain
  value (such as *Beside the repository*) had stood a step or two larger. A switch's words now
  flip it, and wrap in a narrow box instead of running past its edge.
- The tooltips of the title bar's toggles, the rail's search, the Workbench's and the terminal's
  fill-the-window and hide buttons and a session's close button show their key again, and so do the
  *Restart the agent* menu rows and the lost-link line in the transcript. They had lost it whenever
  another tooltip had been drawn, or nothing had.
- On a project's page, the composer card's `+`, agent and model and effort pickers open
  their menus above their chips, as a session's composer does, instead of over the *Start in*
  and *Permissions* chips under the card.
- A long workspace name no longer moves the title bar: in a window narrower than about 1000 px it
  is cut sooner, instead of pushing the search off the bar's centre and the toggles out of the
  window. Its tooltip now always says the name whole, a short one too.
- A past conversation's title on a project's page keeps its room: its "N items · agent" line is
  shown whole or not at all, and dropped where the row cannot leave the title its whole width or
  about twenty characters, whichever is less, and beside it the words "Continued from" for one
  that continued another, so a short title keeps it beside it in a narrow pane. The title is cut
  in whatever room it has, and says itself whole in a tooltip. What a conversation continued is
  never cut inside its words "Continued from": where they do not fit beside the title, it is not
  shown.
- A project's page holds together at a large zoom in a narrow pane: its path and branch stay on one
  line, the path cut from its start (a host's from its middle) and said whole in its tooltip, and
  the composer's agent, *Start in* and *Permissions* pickers are cut inside the card and the pane instead
  of running past them, each saying its words whole in its tooltip; a new worktree's branch field
  goes onto a line of its own when the strip is short of room.
- A list that outgrows its box scrolls instead of squeezing its rows: the Issues list in the
  Workbench lost its titles under a scrollbar once it held more issues than fit, and the rail, the
  file tree, the documents list, the palette, the completion menu and the other scrolled lists were
  built the same way.
- A scrollbar no longer lies over what it scrolls: a board column's thumb runs down the card's
  edge beside its rows, and the dialogs that show a code block, a table or a step's answer whole
  keep theirs in the dialog's margin.
- A table in a zoomed conversation no longer breaks the widest words of each column onto two
  lines while it has room to spare.
- A long answer in the badge of a settled question or permission is cut short inside its box
  instead of running out of it.
- onehand opens in well under a second again with many old conversations kept. Every start asked
  git once per conversation whose folder no project holds, each call taking at least a twentieth
  of a second, and held the first window back by ten seconds or more.
- Enter in a dialog's field does what its main button does: renaming a conversation, a branch or
  a project, a new worktree, the workflow launcher, a project on a host, an offload, a build host
  and an agent. It used to close the dialog and throw away what was typed.
- A question's typed answer counts while an input method is still composing it, so *Next* and
  *Submit* no longer stay refusing over words written in Vietnamese.
- A step still running while its agent writes on below it (work handed to a subagent, a command
  left running) no longer has the blocks after it drawn over its growing output.
- A run waiting on its pull request's status checks keeps waiting when a forge answer it did not
  ask for lands; before, the run could stop looking at its checks for good.
- A worktree removed while the window it was asked from closed is kept with its task, and its
  button no longer waits for good (#319). A removal's judgement, or a review's read, whose window
  closed meanwhile lets its button go at once.
- *Look for an issue now* refused at once (no project switched on, the cap reached, a run already
  starting) says why in its window; before, the warning was dropped.
- *Answer the pull request review* asks about the task and the project's check as they are once
  the review is read, and two quick presses open one question, not two. A Retry on a check that
  never ran does nothing.
- A run whose progress could not be saved says so in its window, once until a save succeeds;
  before, it was only logged.
- Work on an offloaded project that crashes says *Something went wrong here; try again* instead of
  leaving the folder locked.
- A session restarted starts with no unread badge.
- A worker opened by a lead's tools has its 120 seconds counted from the call, and the cap of four
  counts the sessions a lead's tools opened in every window, not only the lead's own.
- A program outside onehand that asks to open a worker is told at once that only a session's agent
  can, rather than first hearing that no window is open or that the project is on a host.
- Going back to the header's history keeps the live session running out of sight until a past
  conversation is chosen, and picking one takes the picker down at once; a history still loading
  for a session restarted or closed meanwhile shows nothing.
- A session resuming a kept conversation shows as opening while the file is read, rather than
  holding the window.
- A session waiting on a busy host's sessions is no longer announced as a lost agent when its
  stream ends.
- A removed project takes its worktree and branch forms with it, and a git status still being read
  no longer brings its status back; an order put back after a failed write tells a local and a
  host project on one path apart.
- A failed note on an issue a session took up is said in its window, once; before, it was only
  logged.
- A fork whose project left the workspace while its conversation was read says so.
- *End on <host>*, once confirmed, reaches the host even when its window is closed before onehand
  has reached the host.
- A host session opened from a project page with no agent set up says a session needs an agent.
- A saved conversation whose agent is no longer set up is refused and said, and its folder is not
  added back; one live in another window is shown there instead of resumed a second time here.
- *Open session* of a task with no session, *Run workflow…* on the Issues page for a project no
  longer in the workspace or on a host, and *Run check* with a host project or no project selected
  each say why nothing happened.
- A folder handed over by a second launch, or a tool's call, that arrives while onehand is still
  starting is taken up as soon as its first window is up, rather than up to 50 ms later.
- What *Test* found beside an agent shows in every window's Settings, and a second *Test* while one
  runs starts nothing.
- A tool's new issue, and an unattended run's or a session's note that it took an issue up, show at
  once in every Issues view of the file, the Issues page included, and reach the forge of a file
  kept in step at once; a tool's issue whose title is already open writes and sends nothing.
- An issues file kept in step syncs five minutes after its last sync, once however many views are
  on it, and a sync pressed by hand puts the next one back. An unattended run's search or claim
  that synced the file counts as that last sync, and what it brought shows in the views at once.
- Working an issue whose project left the workspace, or in a workspace keeping no issues, says why.
- A save in the Editor that wrote nothing, because the file changed on disk or is gone, is said
  under that project's files only; before, its line stood over whichever project was on screen.
- A file still being read when its project was removed no longer brings that project's tabs back.
- The Telegram bridge no longer lists or reaches a session whose project runs on a host or is
  offloaded to one. Before, a prompt sent to an offloaded session went without the project's code
  and was refused, and sending it again from Telegram never helped (#308).
- Restarting a session while its last turn is still being saved no longer loses that turn when
  the save then fails: the restarted session writes the whole conversation at its first save.
- A conversation's title taken from its first prompt no longer ends on half of a backtick pair.
- The rail between a workflow's step dots draws again.
- A session shown for the first time takes the keyboard in its composer once it connects,
  instead of leaving typing to go nowhere until the composer is clicked.
- A draft put back in the composer, on switching back to a session or in a fork, keeps the caret
  after its last character.
- A subagent's steps are no longer mixed into the agent's own: each is kept in the subagent's card.
- A session whose agent still runs work in the background reads *Running* on the rail, not idle.
- What an agent writes after its turn has ended, when background work reports back, is saved to
  disk; before, it waited for the next turn's end and was lost if onehand closed first.
- A session reads *Running* while its agent answers, by itself, the background work it waited on,
  and from the moment that work ends; before, it read idle and stayed so while the agent wrote.
- A workflow step whose turn leaves background work or a subagent running is judged once that work
  and the agent's answer to it are done, not at the turn's end.
- A password on a running command's line no longer shows on the line under a live turn; the
  block above it already masked it.
- A question card asking one pick-one question carries *Skip* (and Alt+S, Esc), so passing on it
  no longer takes *Stop*, which ended the whole turn.
- A turn that failed closes on *Failed after Ns* instead of *Processed in Ns*.
- Commands that ran side by side are timed once: a stretch of them no longer reads longer than
  the turn it ran in.
- A tooltip no longer appears over a row or a mark just pressed while the pointer rests there, on
  the rail, in the Issues list and the transcript.
- A built-in workflow's Kind and Target pickers and its switches refuse a press, as its fields
  already did, instead of looking live and doing nothing.
- A workflow's description and an issue's title cut to two lines end on an ellipsis instead of
  stopping mid-word.
- The Issues, Tasks and Schedules pages' filters stand at the search's height, and a count of zero
  on *Open* or *Closed* no longer takes its state's colour.
- A conversation's header names its agent before the first prompt, as the rail does; *Recent
  conversations* counts what it holds; boxes stand evenly apart whether two to a row or stacked.
- Settings ▸ Shortcuts names each command in a plain sentence (*Show or hide the rail*), and says
  where a group's commands work once, on the group, rather than on every row.
- Config keys and a project's path are set in the monospace face, and the new-issue form says what
  it is for once.
- Settings ▸ Shortcuts groups the commands by where they work, the rail's list, each page, each
  card and the composer, instead of listing the pages' and cards' commands under *Composer*.
- The rail joining a workflow's steps is drawn in a box edge's ink, so it shows; in the hairline
  ink it was all but lost on the page.
- The *More* and *Refresh* buttons on the Workflows, Issues and schedule pages, and a step
  setting's remove, are drawn whole; they had shrunk to a dot or a sliver.
- A question card's long choice wraps clear of its Alt key instead of running under it.
- A wide Markdown table in an answer keeps its columns readable and scrolls sideways inside the
  column instead of squeezing every column to fit. Under every table, Copy takes it as Markdown and
  *Open* shows it whole in a dialog as wide as the window allows.
- A long failure from the agent (a connection error, say) wraps inside its banner instead of running
  out past the conversation's column.
- A text drag stays in the place it began: one begun in the conversation no longer runs on into the
  Workbench's Markdown, and one begun there no longer runs back into the conversation.
- A Retry pressed on an issue's task while an unattended search or a pick was looking at that issue
  no longer has the issue claimed under it, spending its review request or opening a second branch.
  The issue keeps its label for the next look, and a pick or *Look for an issue now* says it is
  being worked. An issue an older task of which is still working is never claimed either.
- An agent's file write that names no content is refused instead of emptying the file.
- An adapter that answers a turn with an error and exits says why, instead of only that it exited.
- Releasing an agent's terminal stops a command that ignores the hangup, and what it started.
- A transcript line torn by a crash no longer swallows the next save's first message; a save that
  fails is carried by the next one; a line this build cannot read is never rewritten away.
- A save keeps the config's permissions and writes through a symlink.
- An unattended claim whose comment fails still runs, instead of leaving the issue taken and idle.
- A run's report says it could not start only when it never worked, not when it failed after a
  resume.
- Close or Restart pressed mid-turn and cancelled works again on the next press.
- A lost adapter settles the steps it left running, and a step saved running comes back stopped.
- A turn the agent ended on a refusal or a limit is a failed turn, and a run fails on any failed
  turn instead of judging work that was never done.
- A fork's pull request on the run's branch name is never taken for the run's own.
- An adapter runs in a process group of its own and goes with everything it started.
- Reading the git status takes no lock, so an agent's commit does not trip over it.
- A folder cut at the file tree's cap is counted in its "more not shown".
- An agent left by its adapter gets a moment to finish before what is left of the group is killed.
- A picture goes inline only to an agent that says it reads pictures, and as a link otherwise.
- A file read asked for a range of lines gets that range.
- A method onehand does not serve is answered as missing, and a session the agent did not name is a
  failed start.
- A free unattended slot is filled at once rather than at the next tick, and labelled issues are
  read oldest first so the oldest are never the ones past the list's limit.
- A cancelled turn the agent never ends lets go of its slot after 30 seconds.
- Stop waits for a push, a pull request or a draft being taken out of draft in flight, and no pull
  request is opened after it.
- Publishing an issue that timed out says it may have been created, so it is not published twice.
- Each project's issues file has its own lock, so one slow sync holds no other project.
- The maximize key never blows up a panel that is off screen; a removed project's check field goes
  with it; a file opened from a maximized conversation is shown; and a session that cannot start
  leaves the panels on the project the rail selected.
- A large edit's diff is bounded by its size on the UI thread, and a card's +N/−M always matches
  the rows it draws.
- A closed step no longer reads its whole output on every frame; Copy on a read or a search takes
  every line, not the sixty shown; and ACP events already waiting are applied in one update.
- Settings writes only the agent or shortcut it changed, so an entry added to `onehand.toml` by hand
  while the app runs survives the next save.
- A `state.toml` that will not parse is kept as `state.toml.bad` before recents start over.
- Closing a terminal tab no longer holds the window while its shell is stopped, and an agent's
  terminal is never hung up after its process was reaped.
- Telegram keeps at most 20 messages waiting on a slow network; older ones are dropped and counted
  in one message per chat.
- An allowed chat written with spaces around its id hears announcements too.
- Tasks read at start come before any added meanwhile, and none is listed twice.
- Stopping a queued task is recorded in the run's history like any other stop.
- A step the agent announces twice is one card.
- A folded step stays folded on the right card after a resumed conversation's replay is dropped.
- A label holding a comma, a quote or a leading dash syncs as one label.
- A run's branch skips a name whose worktree folder is still on disk, and a branch past `-99` is an
  error rather than a guess.
- A file whose name is not UTF-8 gets its git badge and counts in a run's work.
- On macOS, removing a worktree sees a shell or Neovim working in it.
- One tool output keeps at most 1 MiB in the transcript and says how much more there was.
- A declared agent that is not logged in is told how in the agent's own words, when it gives any.
- *Continue* on a workflow's approval strip no longer crashes the app.
- An agent that marks its config groups with ACP's `category` (`model`, `thought_level`) gets the
  model and effort chips whatever it names them.
- A config naming an agent this build does not know loads: the entry is kept with its id, said to
  be unsupported, and refuses to start. Before, the whole file was set aside for defaults.
- A settings save writes only what it changed: comments, formatting and keys from a newer build
  stay in `onehand.toml`.
- A button's focus ring is drawn inside its edge, so no scroll area or dialog cuts it off, and it
  shows only when the keyboard was used last: a dialog opened with the mouse shows none.

### Project

- Built-in plugins are composed at compile time from three ordered lists; the startup registry is
  gone. GitHub moved out of core into a connector plugin.

## [0.1.0] - 2026-09-07

First release. Everything below is new, so it is grouped by what it is rather than listed as one
wall of additions.

### Sessions and agents

- Every session is an [ACP](https://agentclientprotocol.com) agent, rendered as a native chat.
  Claude Code over `npx` is the default; the adapter command is configuration, so anything that
  speaks the protocol can take its place.
- A workspace groups project roots, and a root runs as many concurrent sessions as it is asked to.
  Sessions connect lazily — a workspace with a dozen roots does not launch a dozen agents at boot.
- Agent-run commands come back over ACP's terminal extension and render inline in the transcript.
- Permission requests and multiple-choice questions are answered from cards in the transcript.
- Agent-advertised pickers — mode, model, effort — are drawn in the composer.
- `@` mentions files and `/` opens the agent's own slash commands; images and files pasted onto the
  composer become attachments.

### The window

- A session-first left rail: every project row lists its sessions, each named by its conversation,
  each carrying a mark of its own shape while it is busy, waiting, finished unseen or disconnected.
- A Workbench dock with four modes — a quick editor with tree-sitter highlighting, the project's
  file tree with git status, a live Markdown reader, and Neovim in a real PTY.
- A terminal dock, one login shell per tab, whose open state is remembered per project.
- A status bar carrying only what nothing else on screen carries: the project, its branch and change
  count, the running agent, unsaved buffers and each panel's zoom.
- Per-panel zoom, two directions of maximize, and a keymap in an exact `Ctrl+Shift` namespace so
  plain `Ctrl` keys stay usable inside a PTY. The Help dialog is the whole keymap.
- Light, dark and system appearance, following the desktop while set to system.
- Multi-window: one window hosts one workspace, and opening a workspace already on screen focuses
  the window showing it.

### Persistence

- Every conversation is a directory: metadata rewritten whole, items appended, images stored by
  content hash. Written at the end of every turn, so a crash costs the turn in flight.
- Conversations can be resumed, renamed, exported as Markdown and deleted. Nothing is ever deleted
  on the app's own initiative.
- Panel arrangement, the recents list and per-workspace settings persist; sessions respawn.

### Remote bridge

- An optional Telegram bridge for when nobody is at the machine, off unless the config asks for it.
  The token is read from an environment variable or a file of its own, never from the config file.
- A chat is told about a session only after it follows one, and a chat not on `allowed_chats` is
  answered with nothing at all.
- `/sessions`, `/use`, `/follow`, `/unfollow`, `/status`, `/stop`, `/options`, `/archive`, `/open`,
  `/away` and `/here`; anything else is a prompt for the bound session.
- Parked permissions and questions go out with inline buttons and can be answered from the chat.

### Terminal

- A vendored grid plus the interaction layer upstream never had: scrollback, selection, copy and
  paste, bracketed paste, mouse reporting with a `Shift` bypass, cursor shapes, focus reporting,
  terminal replies going back to the PTY, and `OSC 52` writes.

### Project

- Built-in features are plugins registered once at startup behind a versioned Rust contract.
- `onehand-core` carries the GUI-free half and depends on no UI framework, enforced by a test.
- CI runs formatting, core tests, app tests and clippy with warnings denied.

[Unreleased]: https://github.com/jarviisha/onehand/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/jarviisha/onehand/releases/tag/v0.1.0
