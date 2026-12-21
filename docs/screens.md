# Screens

What each region of the window holds and the order it holds it in, what opens what and where a
key or a second press goes back to. It binds at the level written here, as `DESIGN.md` does. The
look is `DESIGN.md`'s and `docs/ui-patterns.md`'s; a feature's page is its own document's.

## Title bar

Code: `crates/app/src/shell/frame.rs`, `crates/app/src/palette.rs`, `crates/app/src/rail/workspace.rs`, `crates/app/src/keymap.rs`

- The workspace's name opens the workspace menu, on a press and on Enter: every workspace onehand
  keeps, most recently opened first and capped, then *New workspace…*. Its tile is not pressable.
- The palette (`Ctrl+K` outside a terminal) lists the sessions whose title or project holds every
  word typed, then the projects whose name does, going to the one picked. Led by `>`, the window's
  commands, each with its key, the one picked running where the keyboard was, as its key would.
- Up and Down move the row, Enter or a click takes it, Escape empties the field and gives the
  keyboard back. At most 50: *Showing 50 of N; type more to narrow*; *No session or project
  matches*; *No command matches*. A press in the field selects words rather than moving the window.
- The palette does not narrow the rail.
- The toggles, in order: the terminal's, the Workbench's, Settings'. Settings' opens Settings and,
  pressed again, closes it onto the page or the session it was opened over. The terminal's carries
  a dot while its dock is closed over a shell running a command.
- The window's close asks first what the compositor's close asks (a workflow being written).
- Nothing else. Nothing along the window's foot: the branch stands under the composer, a transient
  state is a toast.

## Rail

Code: `crates/app/src/rail.rs`, `crates/app/src/rail/`, `crates/core/src/chat/attention.rs`, `crates/core/src/workspace/drive.rs`

- Top to bottom: *New session*; *Overview*, *Tasks* (counting tasks that need attention, nothing at
  zero), *Issues*, *Workflows*, *Schedules*; *Sessions* with *N need attention* (a task's card
  counted under *Tasks* alone), its search and its filter menu; the list, ending on *Add project…* and *Add a project on a host…*. Settings is the
  title bar's.
- *New session* shows the page of the keyboard's project, else the one on screen, ready to start
  in the folder of the session on screen. Its menu: *Start in*, each project and, under the one it
  would start in, an *In <branch>* per worktree on disk; *With agent*, that agent picked.
- *N need attention* shows above zero or while on, and toggles that filter. The search puts the
  keys in the palette. The filters: *By project*, *All sessions*, *Needs attention*, *Recent
  activity*; all but the first are flat, the project in place of the agent.
- *By project* lists pinned projects first. A project row: the fold chevron, folder, name, git line
  (each count only above zero), the pin, and while folded its sessions' most urgent state.
  Narrowed, the branch or the host gives way before the name.
- A project is one row: its worktrees have no rows, their sessions listed under it.
- Its chevron alone folds it (not during a search). The rest of the row shows the project's page
  over its open sessions, which run on. Its `+` shows the page ready for its folder, a worktree's
  entry ready for that worktree. No session is made until a prompt is sent from the page.
- Its menu offers *Rename project…* after the pin's entry; the folder keeps its name. A local
  project offers *Offload to a host…*; an offloaded one *Run here again* while this machine holds
  its code, or, on a branch, while it is not fetched or updated.
- A host project's row names the host first; its git line shows once read over a live attach,
  never while a local project on the same path is in the workspace. Its marks for a host not
  connected, code held by a host, or a branch to merge are `docs/hosts.md`'s; all well, none.
- A session row: its state mark, title and `⋯` (always on the one shown), over `state · agent ·
  age`, a worktree's branch after the state, giving way first; *waiting Nm* while it needs input, a
  card or its run's approval; *Running · N in background · M subagents* while background work or a
  subagent outlives the turn, which keeps it running.
- Over a row lie *Stop* (only while a turn is in flight, never for background work alone), *Send the
  last prompt again* (failed) and *Close*. The keyboard lays them on any session but the one shown,
  so a row the keys only pass through stays still.
- A group lists six sessions, then *N more*. *No open sessions*; *No sessions match*.
- One mark per thing the person can do, none animated: failed and disconnected share one, both
  answered by trying again, their words telling them apart.
- A host session waiting for its host's busy sessions, or out of reach, is calm: never counted as
  needing attention; a waiting one is listed on the overview under *Working*.
- `↑`/`↓` move the row, `Enter` and `←`/`→` act on it, `Alt+↑`/`↓` step through sessions in its
  order. `Ctrl+Shift+B` hides the rail.
- A worker is listed under its lead, whatever project it runs in, in the order the lead opened
  them, never dragged; one level deep.
- The lead's row keeps its own state, age and place in *Recent activity*, never reading as failed
  for a worker that did, and counts *N workers need you*. A lead and its workers are listed and
  capped as one: a match on any lists the whole tree, which the cap never cuts.
- *Needs attention* and a folded project's badge read the most urgent of the lead and its workers
  (lost, failed, needs input, running, done unread, waiting for its host), on the lead's project.
- A worker stands for its lead's project: folding from its row folds it, *New session* beside it
  starts in it, closing the worker on screen shows its lead. A project row brought in for workers
  alone is left out, and goes with the last of them.

## Agent pane header

Code: `crates/app/src/chat/pane/header.rs`, `crates/app/src/chat/pane/history.rs`, `crates/app/src/chat/pane/worker_band.rs`, `crates/core/src/chat/model/background.rs`

- Left to right: the name; the dots menu; a spacer; *N in background*; past conversations; *Close
  session* (only while a session shows). The rail's and the docks' toggles are the title bar's.
- The dots menu: *Rename…*, *Export as Markdown…*; *Resume in this session…* and *New
  conversation*, refused mid-turn and while a run works in the session; *Restart the
  agent* and *Switch agent…*, refused while a run works there, a switch on a host too; *Delete conversation*, refused until the first turn ends;
  on a host's session *End on <host>…* after it.
- *N in background*, only while the agent has background work: each item's name, kind and age, a
  row stopping that item and never the turn; 12, then *N more*. When one ends the transcript keeps
  *Background work finished after 2m 14s: npm test*, an error, or *interrupted*.
- Past conversations are not offered on a host session.
- On a worker its standing comes first in that cluster: *<lead> is coordinating this worker* and
  *Back to lead* (*Its lead*, no button, while the lead is another window's); once the person has
  sent it a prompt, *You hold this worker* and *Give back to the lead* while that is offered.
- Over a page that names itself, no name and no dots menu. Over a project's page, no name, but the
  project's dots menu, less *New session* and *Open terminal*.

## Empty session

Code: `crates/app/src/chat/pane/greeting.rs`

- The composer under the heading is itself, holding what it always does; the header stays. The
  heading names no one.
- While the session connects or failed to, or a reconnect, the queue, staged files or a waiting
  card stands above the composer, the pane draws as with a transcript.

## A prompt's controls

Code: `crates/app/src/chat/transcript/user.rs`, `crates/app/src/chat/pane/fork.rs`, `crates/app/src/shell/fork.rs`, `crates/core/src/chat/model/fork.rs`

- Under a cut prompt, always: *Show all N lines* (*Show all* for one long line), then *Show less*.
- *Fork from here* only for an agent that says it forks; absent on the first prompt and after a turn
  that did not end on an answer whose id is kept (a tool step, an interruption, a failure).
- A fork opens beside the original, on the rail and on screen, named *Fork: <title>*, the prompt's
  text and attachments in its composer. One that cannot open is a toast, and its session goes.

## Subagent

Code: `crates/app/src/chat/transcript/subagent.rs`, `crates/app/src/chat/pane/float.rs`, `crates/core/src/chat/model/subagent.rs`

- Its line never opens in place. *n of N* steps through the same turn's subagents (the same card's,
  for a nested one); a nested one shows in the float in place of its parent, with a way back.
- The float's runs stop at 200, saying how many it left out.
- The chip shows while any subagent handed work since the last prompt runs or waits, and leaves
  when the last ends.
- A subagent's card is saved whole once ended; one working when the session closes is kept as
  *interrupted*.

## Step strip

Code: `crates/app/src/chat/pane/step_strip.rs`, `crates/app/src/task/approval.rs`, `crates/core/src/task/drive.rs`

- Only while a run drives the session on screen: the workflow's name, its steps (a schedule's
  prompt names none), then *Review…*, *Revise…* and *Continue* while it waits for approval,
  *Extend* while it is out of time, and *Stop* always. Only the step labels clip.
- *Revise…* refuses an empty note. A press the run no longer waits at shows the new answer rather
  than approving it unread.

## Composer

Code: `crates/app/src/chat/composer.rs`, `crates/app/src/chat/composer/`, `crates/app/src/chat/pane/turns.rs`, `crates/core/src/completion.rs`, `crates/core/src/chat/drive.rs`

- Its row: the field, `+`, *Fast*, model, effort, the workers' and subagents' chips, then *Send*,
  or *Stop* and *Queue* over a draft. Under it the branch, then the context and limit meters (absent
  for an agent that reports neither), *Switch agent…* while a limit refuses, *Plan*, *Permissions*.
- *Permissions*, on a session of this machine: *Manual*, *Allow edits*, *Auto*, *Bypass*, for this
  session alone, each with its line; a level the agent's mode cannot carry says what it runs at.
  Shift-Tab steps through the first three, never onto *Bypass*. While the agent is looser than the
  level, the chip says *Lowering…*, then *Agent at <level>* if it refused or went there by itself;
  picking the level again puts it back. *Allow edits* never reaches outside the session's folder,
  nor into its `.git` or an agent's settings folder. *Plan*, on a preset's agent, a press flipping it.
- Above the card, top down: the reconnect and the queue; the staged files; at most two slivers of
  cards waiting behind; one pinned card, the oldest. A permission's command shows whole to about
  ten lines.
- The workers' chip, pressed, lists them in the order the lead opened them; one picked shows.
- The `/` list opens on the composer's own commands under *Composer* (*model*, *effort*,
  *permissions*, *plan*, *fast*, *attach*, *mention*, *clear*, *agent*), each only where it can act; the agent's follow. A popup
  shows at most ten rows, then how many more.
- *clear*, or `/clear` sent alone, does what *New conversation* does: the conversation stays on
  disk, a fresh one starts with the same agent and project. Mid-turn, while a run works there or it
  leads workers, it is not offered and `/clear` is refused with a toast, its words kept, not queued.
  `/agent <name>` switches, an unknown name kept. What the agent advertises is its own.
- *Run a workflow…* (`+`, the keymap, the Workflows page's *Run…*) opens the launcher
  (`docs/workflows.md`); *Agent controls onehand* ends `+` (`docs/control.md`).
- A pinned card takes the keyboard once, as it is pinned, and only from nowhere, an empty composer
  or the card answered before it; never from a prompt being put together.
- A question's choices answer to their number, and to Alt with it anywhere in the conversation. A
  permission: Alt+Y once, Alt+A always, Alt+N deny. A question: Alt+Enter on, Alt+S skip.
- A question's *Next* or *Send* refuses until the question showing has an answer. On a multi-select
  none is an answer (an empty list); *Skip* sends no answer.

## Docks

Code: `crates/app/src/shell/docks.rs`, `crates/app/src/workbench/panel.rs`, `crates/app/src/terminal.rs`, `crates/editor/src/`, `crates/issues/src/`, `crates/core/src/issues/`

- The Workbench's bar: *← Conversation* while it has the area, the modes (Editor, Markdown, Issues,
  Plugins only where a Claude Code agent is set up when the window opens, Neovim), maximize, hide.
- The Editor names only the file open now, no tab per file; its name drops down the project's tree,
  headed by *Close file*, the one way to close a file. There is no list of open files: either tree
  reaches them.
- The terminal's bar: the shell's name, `+`, maximize, hide. With more than one shell, a list down
  its right side, never saved: 30, then *N more*; `↑`/`↓` step, Delete closes, Enter picks and puts
  the caret in the grid. With one shell, no list.
- A list beside its detail: picking shows the detail; going back keeps it.
- A failed open or save is a toast; a file changed on disk, a Neovim that would not start and a
  listing that failed stand as a status line under the mode.
- The terminal's open state follows the project.
- Plugins: what runs and what waits on a restart stand under the list, so neither moves it.
- The Issues tab's filter bar, over the list and the issue: search, label, filters, *Clear filters*
  (the one way to clear them), *New issue*. The filters never wrap. A filter picked while the issue
  shows alone shows the list.
- Over its rows, *Open* and *Closed* with counts, then a state picker (*Any state*, *New*, *Ready*,
  *In progress*, *In review*). Under *Closed* it stays, keeping its pick, and refuses (*Closed issues
  have no open state*); a switch of project keeps it while the label goes. *Showing N of M open
  issues* while narrowed.
- Esc closes the form, else goes back from the issue to the list.
- A row ends on *working* while a *Work here* session is on the issue, then the work's mark: *A task
  is at work on it*, *Its task waits for its place*, *Its task needs you*.
- The issue, top down: a trail with its actions; its state and labels; the title; facts; where its
  work stands; a conflict; *Description*, *Activity N*, and *Work N* while any task has worked it.
- Its actions: the work in hand's; then *Open session* while a *Work here* session is on it, else
  *Work here* while it is free and no task works it, then *Start task…* while it is open. *In
  review* with a merged pull request puts *Mark done* first once no run works. *Hand on* is in ⋯
  alone. While its board can take it and has not accepted it, *Queue* takes the one button (refused,
  it is in ⋯ with why); *Add to Backlog* is in ⋯.
- *Queue several*, on the list's head while a project has a board, chooses issues to queue (K-33).
- A new issue's form, on a project with a board, offers *Create and queue*; a queue the board refuses
  after the save says *Saved #N, not queued: <why>*.
- *Start a task*: *Mark done when the run succeeds* is off as it opens. Enter presses nothing.
  While it starts, *Cancel*, ✕ and Esc refuse.
- The state picker, here and on the Issues page, is the one way to change the state: no *Close
  issue*, no *Reopen issue*. Picking the current one writes nothing. While a holding task is at work,
  *New*, *Ready*, *Done* and *Dropped* refuse (*It is at work: Stop it first*).
- On a host project the Workbench offers the Editor (with Files) alone; both docks say *Attaching to
  <host>…* or a failure with *Try again* until the host answers.

## Pages without a session

Code: `crates/app/src/chat/pane/project_page.rs`, `crates/app/src/workspace_page.rs`, `crates/app/src/schedules_page.rs`, `crates/app/src/shell/issues_page.rs`, `crates/core/src/workspace/page_starts.rs`, `crates/core/src/project/worktrees.rs`

- No agent set up: `docs/agents.md`. Tasks: `docs/tasks.md`. A board: `docs/board.md`. Workflows:
  `docs/workflows.md`. Host and offloaded projects' pages: `docs/hosts.md`.
- A project's page, top down: its head; *What are we building?* over the page's composer; *Start
  in*, *Plan* and *Permissions*; *Past conversations*; *Worktrees*. It scrolls as one.
- The head: name, path and git line (the path cut before the git line, a host's from its middle),
  then *Builds*, the board link (*Board · N running · M to do · K waiting for you*, zero parts left
  out) and *Run check*.
- The page's composer: the field, `+`, the agent chip (the first agent while none is picked or the
  pick is gone), then what that agent offered when a session of it last came up, each on what was
  then in force; *Agent's default* before any has. Picking another agent drops the picks. A pick no
  longer offered is not sent: *<group> <value> is no longer offered; the session runs on the agent's
  default*.
- *Send* refuses while nothing is written or staged (*Write a prompt first*), while a staged file
  cannot be read, while the branch fails its rule, and while a worktree is being made.
- *Start in*: *Project folder*, each recorded worktree on disk (20), and on a repository whose
  sessions run here *New worktree…*, which adds a *Branch name* field. *Plan* (a preset's agent) and
  *Permissions: <level>* set what a session sent from the page starts with.
- *Continue in a new session…* puts *Continues “<title>”* over the card, with *Summarise first*
  (off) and *Start fresh instead*. The new conversation keeps the title.
- What is written, staged and picked is kept per project while the person is elsewhere.
- *Send* cuts the worktree first, then starts the session off screen: *Starting <agent>…*, the words
  locked; once up it shows the session if the person still stands on the page, else it waits on the
  rail. An agent that never comes up leaves no session, the page saying why, the words kept. A first
  prompt the agent could not take comes back into that session's composer.
- *Past conversations*: every one of the project, whichever folder it ran in; *Resume*, *Continue in
  a new session…* where its sessions run here, *Delete…*. One whose folder is gone says so.
- *Worktrees*, on this machine: a row per recorded worktree, its *Builds:* picker where *Builds*
  shows (*Follow project*, *This machine*, each Linux build host; a pin reads where it goes, as the
  chip does), *New session* picking it under *Start in*, and *Remove worktree…*; *Missing* with *Forget*; *Not in this project* with *Add to this
  project* for a checkout of the folder no project records. 20; no box outside git.
- *Remove worktree…*, on a worktree no task keeps (a task's is removed from the task:
  [tasks.md](tasks.md#removing-a-worktree)), asks, saying whether the branch goes (merged only), and
  refuses while anything uses the checkout (uncommitted files, a session, a shell, an unsaved file,
  a process, another project, a task), listing each; judged again when answered.
- *Builds* shows only for a project here that builds on a Linux host, or keeps a pick or pin whose
  host went, and only when this machine runs Linux. It reads the pick: *Builds: This machine*,
  *Builds: <host>*, *(hosts off)*, *(<host> not answering)*, *(cannot reach)*, *(removed)*,
  *(<words> ran here)*.
  Its menu: *This machine*, each Linux build host; *Project folder*, the folder's own pin (as a
  worktree's picker); then *Build on hosts*, the machine's switch, also
  the palette's *Toggle builds on hosts*.
- The overview: *Waiting on you* (waiting, failed, finished or lost), *Working*, *Projects*,
  *Recent conversations*, *Open issues* (its project picker kept), each listed once.
- *Schedules*: a project picker; a row per schedule, with its switch. Read again every minute. A
  row's text opens the form; *+ New schedule* refuses with no project. The form's back, and Esc, ask first over
  changes; problems stand along its foot, none on a new form nobody has changed.
- *Issues*: *Refresh* and *New issue* in the head; search, *Open* and *Closed*, the state picker (as
  the tab's), project and label pickers, *Clear filters*. Columns *Issue*, *Title*, *Labels*,
  *Project*, *Updated*, labels and project dropped first. *Showing N of M open issues*.

## Settings

Code: `crates/app/src/settings.rs`, `crates/app/src/settings/`, `crates/app/src/shell/settings_page.rs`, `crates/core/src/config/drive.rs`

- The nav, in order: Appearance, Workspace, Agents, Hosts, Projects, Connections, Shortcuts.
- One at a time where there is no room: a row, or a way in (*Project settings…*, *Open the agent
  settings*), shows the sub-page alone under *Settings* (back). Back shows the nav, the same row
  picked, the keyboard on Settings; Esc does neither.
- Appearance: the theme (*System*, *Light*, *Dark*) and *Reduce motion*.
- Projects: one project whose sessions run here, a worker's row aside, picked by *Project*, the last
  picked while the window has it, else the first. A project's dots menu offers *Project settings…*
  after *Copy project path*.
- Then one box holding, in order: *Check command*; *Build hosts*; *Routed commands*, its dialog
  suggesting the commands the folder offers and it does not route yet
  (`RoutedCommand::suggested`);
  *Worktree folder* (*Beside the repository* or a folder). After it, the *Board* box
  (`docs/board.md`).
- Agents: the first row is *Default*; then each installed built-in with no entry and *Add agent…*.
  An entry naming a preset this build does not know offers only *Delete…*.
- Workspace: *Name*; *Storage folder*, shown for a backup, never chosen; *Other workspaces*; last
  *Delete workspace*, asking first; its projects and their issues stay kept.
- Hosts, a row each; *Add a host* takes an SSH alias or `user@machine` and checks it before it is
  kept:

  | A host | Its row says | Its actions |
  |---|---|---|
  | Declared | its system, what its check found, *Builds only* on a host that runs no sessions, what is wrong, what puts it at risk, *Used by <projects>* | *Builds…* on a Linux host that builds; *Check*; *Remove…*, refused while a project of an open window runs or builds on it |
  | Named but not declared | *Not declared* | *Check* only |
- Connections: each connector with *Check again*; *Outside control* (`docs/control.md`); *Telegram*:
  its switch, the bridge's state, the token, *Allowed chats* (*No chat is allowed yet; the bot
  answers nobody*), the last five ignored chats with *Allow*. A token saved or deleted restarts the bridge, keeping what each chat pointed
  at and followed.
- Shortcuts: the window's commands, then a group per place (the rail's list, a page, a card, the
  composer) in the keymap's order, then the terminal's fixed keys.

### A new setting

Where a setting lives is decided by whose it is; what it means stays in its feature's document.

| Whose it is | Its page | Kept in | Code |
|---|---|---|---|
| The person's, in every window and workspace: the theme, the agents, the hosts, the connections, a key | Appearance, Agents, Hosts, Connections, Shortcuts | `onehand.toml` | `crates/core/src/config.rs`, `crates/core/src/config/drive.rs` |
| One workspace's: its name | Workspace | the workspace's `onehand-workspace.toml` | `crates/core/src/config/workspace.rs`, `crates/core/src/workspace/drive.rs` |
| One project's: the check command, build hosts, routed commands, the worktree folder | Projects | the project's `project.toml` | `crates/core/src/project/file.rs`, `crates/core/src/project/drive.rs` |
| A project's board | Projects, the *Board* box | `board.toml` beside `project.toml` ([board.md](board.md#setting-it-up)) | `crates/core/src/board/file.rs` |
| A credential, such as a bot token | its connection's | its own owner-only file, or an environment variable; never `onehand.toml`, which settings write into and people paste into reports | `crates/core/src/config/secret.rs` |

- What onehand remembers unasked (the workspaces opened, most recent first) is not a setting: no
  page sets it.
- A file without the setting still loads, the setting at its default. `onehand.toml` is written
  back as a difference: a person's comments, and keys a newer build wrote, stay.
- A change shows at once and is saved after, in order, unless a form that writes a file waits on
  its *Save*; a save that fails puts it back and says so once (`S-04` to `S-06`, saves of one thing).
