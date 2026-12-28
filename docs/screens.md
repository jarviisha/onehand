# Screens

What each region of the window holds and in what order, what opens what and where a
key or a second press goes back to. It binds at the level written here, as `DESIGN.md` does. The
look is `DESIGN.md`'s and `docs/ui-patterns.md`'s; a feature's page is its own document's.

## Title bar

Code: `crates/app/src/shell/frame.rs`, `crates/app/src/palette.rs`, `crates/app/src/rail/workspace.rs`, `crates/app/src/keymap.rs`

- The workspace's name opens the workspace menu, on a press and on Enter: every workspace onehand
  keeps, most recently opened first and capped, then *New workspace…*. Its tile is not pressable.
- The palette (`Ctrl+K` outside a terminal) lists the sessions whose title or project holds every
  word typed, then the projects whose name does, going to the one picked. Led by `>`, the window's
  commands, each with its key, the one picked running where the keyboard was.
- Up and Down move the row, Enter or a click takes it, Escape empties the field and returns the
  keyboard. At most 50: *Showing 50 of N; type more to narrow*; *No session or project
  matches*; *No command matches*. A press in the field selects words rather than moving the window.
- The palette does not narrow the rail.
- The toggles, in order: the terminal's, the Workbench's, Settings'. Settings' opens Settings and,
  pressed again, closes it onto the page or the session it was opened over. The terminal's carries
  a dot while its dock is closed over a shell running a command.
- The window's close asks first what the compositor's close asks (a workflow being written).
- Nothing else, and nothing along the window's foot: a transient state is a toast.

## Rail

Code: `crates/app/src/rail.rs`, `crates/app/src/rail/`, `crates/core/src/chat/attention.rs`, `crates/core/src/workspace/drive.rs`

- Top to bottom: *New session*; *Tasks* (counting tasks that need attention, then *N to review*, nothing at zero),
  *Issues*, *Workflows*, *Schedules*; *Sessions* with *N need attention* (a task's card counted
  under *Tasks* alone), its search and filter menu; the list, ending on *Add project…* and *Add a
  project on a host…*.
- *New session* shows the page of the keyboard's project, else the one on screen, ready to start
  in the folder of the session on screen. Its menu: *Start in*, each project and, under the one it
  would start in, an *In <branch>* per worktree on disk; *With agent*, that agent picked.
- *N need attention* shows above zero or while on, and toggles that filter. The search puts the
  keys in the palette. The filters: *By project*, *All sessions*, *Needs attention*, *Recent
  activity*; all but the first are flat, the project in place of the agent.
- *By project* lists pinned projects first. A project row: the fold chevron, folder, name, git line
  (each count only above zero), the pin, and while folded its sessions' most urgent state.
  Narrowed, the branch or the host gives way before the name.
- A project is one row, its worktrees' sessions listed under it.
- A launch lists the sessions left open, but one never prompted or in a run. The one on screen
  connects; the rest do once shown.
- Its chevron alone folds it (not during a search); the rest of the row shows the project's page,
  its sessions running on. Its `+` shows the page ready for its folder, a worktree's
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
- Over a row lie *Stop* (while a turn is in flight, never for background work alone), *Send the last
  prompt again* (failed) and *Close*. The keyboard lays them on any session but the one shown.
- A group lists six sessions, then *N more*. *No open sessions*; *No sessions match*.
- One mark per thing the person can do, none animated: failed and disconnected share one, both
  answered by trying again; their words differ.
- A host session waiting for its host's busy sessions, or out of reach, never counts as needing
  attention.
- `↑`/`↓` move the row, `Enter` and `←`/`→` act on it, `Alt+↑`/`↓` step through sessions in its
  order. `Ctrl+Shift+B` hides the rail.
- A worker is listed under its lead, whatever its project, in the order opened, never dragged; one
  level deep.
- The lead's row keeps its own state, age and place in *Recent activity*, whatever its workers', and
  counts *N workers need you*. A match on either lists the whole tree, which the cap
  counts as one and never cuts.
- *Needs attention* and a folded project's badge read the most urgent of the lead and its workers
  (lost, failed, needs input, running, done unread, waiting for its host), on the lead's project.
- A worker stands for its lead's project: folding from its row folds it, *New session* beside it
  starts in it, closing the one on screen shows its lead. A project brought in for workers alone
  has no row, and goes with the last of them.

## Agent pane header

Code: `crates/app/src/chat/pane/header.rs`, `crates/app/src/chat/pane/history.rs`, `crates/app/src/chat/pane/worker_band.rs`, `crates/core/src/chat/model/background.rs`

- Left to right: the name; the dots menu; the conversation's issue (*#42*, to the
  Workbench); *N in background*; past conversations, not on a
  host; *Close session*.
- The dots menu: *Rename…*, *Export as Markdown…*, *Switch to Detailed* or *Compact*
  (`Ctrl+T`); *Resume in this session…* and *New conversation*, refused mid-turn
  and while a run works there; *Restart the agent* and *Switch agent…*, refused while a run works
  there, a switch on a host too; *Delete conversation*, refused until the first turn ends; on a
  host's session *End on <host>…* after it.
- *N in background*, only while the agent has background work: each item's name, kind and age, a
  row stopping that item and never the turn; 12, then *N more*. When one ends the transcript keeps
  *Background work finished after 2m 14s: npm test*, an error, or *interrupted*.
- On a worker its standing comes next: *<lead> is coordinating this worker* and
  *Back to lead* (*Its lead*, no button, while the lead is another window's); once the person has
  sent it a prompt, *You hold this worker* and *Give back to the lead* while that is offered.
- Over a page that names itself, no name and no dots menu; over a project's page, only the
  project's dots menu, less *New session* and *Open terminal*.

## Empty session

Code: `crates/app/src/chat/pane/greeting.rs`

- The heading names no one.
- While the session connects or failed to, or a reconnect, the queue, staged files or a waiting
  card stands above the composer, the pane draws as with a transcript.

## A prompt's controls

Code: `crates/app/src/chat/pane/marks.rs`, `crates/app/src/chat/pane/prompt_list.rs`, `crates/app/src/chat/transcript/user.rs`, `crates/app/src/chat/pane/fork.rs`, `crates/app/src/shell/fork.rs`, `crates/core/src/chat/model/fork.rs`

- Under a cut prompt, always: *Show all N lines* (*Show all* for one long line), then *Show less*.
- Each prompt's mark in the left margin, none for onehand's notes: a press, or `Ctrl+Shift+↑`/`↓`,
  puts it at the top.
- `Ctrl+P`, *Go to a prompt…* in the dots menu or the arrow where marks are cut lists the
  prompts, at the one read: type to narrow, `Enter` goes.
- *Show earlier messages*, over the first one and first in that list while more are on disk, reads
  some 2,000 items before, from the start of a turn; what is read stays.
- *Fork from here* only for an agent that says it forks; absent on the first prompt and after a turn
  that did not end on an answer whose id is kept (a tool step, an interruption, a failure).
- A fork opens beside the original, named *Fork: <title>*, the prompt's
  text and attachments in its composer. One that cannot open is a toast, and its session goes.

## Subagent

Code: `crates/app/src/chat/transcript/subagent.rs`, `crates/app/src/chat/pane/float.rs`, `crates/core/src/chat/model/subagent.rs`

- Its line never opens in place. *n of N* steps through the same turn's subagents (the same card's,
  for a nested one); a nested one shows in the float in place of its parent, with a way back to
  where the parent was left.
- The chip shows while any subagent handed work since the last prompt runs or waits.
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
  session alone, each with what it means on its agent; a level the agent's mode cannot carry says
  what it runs at. Shift-Tab skips *Bypass*. A looser agent shows as *Lowering…* or *Agent at
  <level>*. *Allow edits* never reaches outside the session's folder, nor into git's, an agent's or an
  editor's settings, hooks or `.mcp.json`. *Plan*, on a preset's agent, a press flipping it.
- Above the card, top down: the reconnect and the queue; the staged files; at most two slivers of
  cards waiting behind; one pinned card, the oldest. A permission's command shows whole to about
  ten lines.
- The workers' chip lists them in the order opened; one picked shows.
- The `/` list opens on the composer's own commands under *Composer* (*model*, *effort*,
  *permissions*, *plan*, *fast*, *attach*, *mention*, *clear*, *agent*), each only where it can act; the agent's follow. A popup
  shows ten rows at most.
- *clear*, or `/clear` sent alone, does what *New conversation* does: the conversation stays on
  disk, a fresh one starts in the same session on the agent, model, effort, fast, *Plan* and
  *Permissions* it had (a worker's or a host's at *Manual*). Mid-turn, while a run works there or it leads workers, it is not offered and `/clear`
  is refused with a toast, its words kept, not queued.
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

Code: `crates/app/src/shell/docks.rs`, `crates/app/src/workbench/panel.rs`, `crates/app/src/terminal.rs`, `crates/editor/src/`, `crates/changes/src/`, `crates/core/src/changes/`, `crates/issues/src/`, `crates/core/src/issues/`

- The Workbench's bar: *← Conversation* while it has the area, the modes (Editor, Changes, Markdown, Issues,
  Plugins only where a Claude Code agent is set up when the window opens, Neovim), maximize, hide.
- The Editor names only the file open now, no tab per file; its name drops down the project's tree,
  headed by *Close file*, the one way to close a file. No list of open files: either tree
  reaches them.
- Changes: what the checkout differs by, *Uncommitted*, *Against <base>* or *Since the session
  started*, the pick kept for the window; *Collapse all*; *Refresh*. Under them *N files · +a −b*
  (*at least* while some are not counted) and whose changes: the whole checkout's. Then a row a file, by path (200, then how many more), each opening its lines beneath; an
  open one's path opens it in the Editor, and *Copy* takes its diff.
- It reads only while it shows: at once as it comes to show, a turn ends or the window comes
  forward, then every 2 seconds, slower where a read is slow or the window is behind. What comes in
  is shut and moves nothing being read; the file scrolled through keeps its header at the top; one
  opened before carries a dot once it is written again. `↑`/`↓` go file by file, the page keys scroll.
  A failed read keeps the last answer, and says so when it stands.
- The terminal's bar: the shell's name, `+`, maximize, hide. With more than one shell, a list down
  its right side, never saved: 30, then *N more*; `↑`/`↓` step, Delete closes, Enter picks and puts
  the caret in the grid.
- A list beside its detail: picking shows the detail; going back keeps it.
- A failed open or save is a toast; a file changed on disk, a Neovim that would not start and a
  listing that failed stand as a status line under the mode.
- The terminal's open state follows the project.
- Plugins: what runs and what waits on a restart stand under the list, so neither moves it.
- The Issues tab's filter bar, over the list and the issue: search, *Open* or
  *Closed*, work, label, *Clear filters* (the one way to clear them). The filters never wrap. A
  filter picked while the issue shows alone shows the list.
- Over its rows, *New issue* and *Queue several*; the rows fade out under these and the sync line.
  The work picker (*Any work*, *Not queued*, *Waiting to start*, *At work*, *Delivered*, *Needs you*,
  *Failed*) stays under *Closed*, keeping its pick, and refuses; a switch of project keeps it
  while the label goes. *Showing N of M open issues* while narrowed.
- Esc closes the form, else goes back from the issue to the list.
- A row says where its work stands, in the issue's own line, and ends on a mark: at work, waiting for
  its place, or needing you.
- The issue, top down: a trail with its actions; *Open* or *Closed* and labels; the title; facts; where its
  work stands; a conflict; *Description*, *Activity N*, and *Work N* while any task has worked it.
- Its actions: the work in hand's; *Open session*, or *Resume session* once closed, while a session
  holds it; *Work on issue…* while it is free, then *Start task…* while it is open; a merged pull
  request puts *Close issue* first. *Finish work*, *Hand on*, *Close issue* and *Reopen issue* are else
  in ⋯, refusing while the holder works. While its board can take it and has not accepted it, *Queue* takes the one button (refused,
  it is in ⋯ with why); *Add to Backlog* is in ⋯.
- *Queue several*, on the list's head while a project has a board, chooses issues to queue (K-33).
- A new issue's form, on a project with a board, offers *Create and queue*; a queue the board refuses
  after the save says *Saved #N, not queued: <why>*.
- *Link a pull request*: its number or address, those found, *Close issue when merged*, as they stand.
- *Start a task*: *Close issue when finished* is off as it opens. Enter presses nothing.
  While it starts, *Cancel*, ✕ and Esc refuse.
- On a host project the Workbench offers the Editor (with Files) alone; both docks say *Attaching to
  <host>…* or a failure with *Try again* until the host answers.

## Pages without a session

Code: `crates/app/src/chat/pane/project_page.rs`, `crates/app/src/schedules_page.rs`, `crates/app/src/shell/issues_page.rs`, `crates/core/src/workspace/page_starts.rs`, `crates/core/src/project/worktrees.rs`

- No agent set up: `docs/agents.md`. Tasks: `docs/tasks.md`. A board: `docs/board.md`. Workflows:
  `docs/workflows.md`. Host and offloaded projects' pages: `docs/hosts.md`.
- A project's page, top down: its head; *What are we building?* over the page's composer; *Start
  in*, *Plan* and *Permissions*; *Past conversations*. It scrolls as one, that list also in place.
- The head: name; a line of path, git line and board link (*Board · N running · M to do · K waiting
  for you*, zero parts left out), the path cut first, a host's from its middle; then *Builds* and
  *Run check*.
- The page's composer: the field, `+`, the agent chip (the first agent while none is picked or the
  pick is gone), then what that agent offered when a session of it last came up, each on what was
  then in force; *Agent's default* before any has. Picking another agent drops the picks. A pick no
  longer offered is not sent, and that is said.
- *Send* refuses with no issue, words or file (*Write a prompt first*), while a staged file
  cannot be read, while the branch fails its rule, and while a worktree is being made.
- *Start in*: *Project folder*, each recorded worktree on disk (20), and on a repository whose
  sessions run here *New worktree…*, which adds *Branch name* and *From*. *Plan* (a preset's
  agent) and *Permissions: <level>*, said for the picked agent, set what the session starts with.
- Over the card, one or neither: *Continues “<title>”*, with *Summarise first* (off) and *Start
  fresh instead*, the title kept; *Works #N “<title>”* (`docs/tasks.md`), with *Show prompt* and ✕.
- What is written, staged and picked is kept per project.
- *Send* cuts the worktree, then starts the session off screen: *Starting <agent>…*, the words
  locked; once up it shows if the page still does, else waits on the rail. An agent that never comes
  up leaves no session: the page says why, the words kept, *Start in* on the worktree cut. A first
  prompt it could not take returns to that session's composer.
- A new worktree, here or in its dialog, starts from *From* (`docs/workflows.md`): *Fetching
  <branch>…* with *Cancel*, *Start from the last copy* if that fails. A branch that exists here is
  refused, with *Open it as it stands*. `crates/core/src/project/split.rs`
- *Past conversations*: every one of the project, whichever folder it ran in, unboxed, ten
  in view and scrolling in place, the next 20 listed as the scroll nears the last; *Resume*, *Continue in
  a new session…* where its sessions run here, *Delete…*. One whose folder is gone says so.
- *Builds* shows only for a project here that builds on a Linux host, or keeps a pick or pin whose
  host went, and only when this machine runs Linux. It reads the pick: *Builds: This machine*,
  *Builds: <host>*, *(hosts off)*, *(<host> not answering)*, *(cannot reach)*, *(removed)*,
  *(<words> ran here)*.
  Its menu: *This machine*, each Linux build host; *Project folder*, the folder's own pin (as a
  worktree's picker); then *Build on hosts*, the machine's switch, also
  the palette's *Toggle builds on hosts*.
- *Schedules*: a project picker; a row per schedule, with its switch. Read again every minute. A
  row's text opens the form; *+ New schedule* refuses with no project. The form's back, and Esc, ask first over
  changes; problems stand along its foot, none on an untouched new form.
- *Issues*: *Refresh* and *New issue* in the head; search, *Open* and *Closed*, the work picker (as
  the tab's), project and label pickers, *Clear filters*. Columns *Issue*, *Title*, *Labels*,
  *Project*, *Updated*, labels and project dropped first. *Showing N of M open issues*.

## Settings

Code: `crates/app/src/settings.rs`, `crates/app/src/settings/`, `crates/app/src/shell/settings_page.rs`, `crates/core/src/config/drive.rs`

- The nav, in order: Appearance, Workspace, Agents, Hosts, Projects, Connections, Shortcuts.
- With no room for both, a row or a way in (*Project settings…*) shows the sub-page alone under
  *Settings* (back). Back shows the nav, the same row picked, the keyboard on Settings; Esc neither.
- Appearance: the theme (*System*, *Light*, *Dark*), the transcript's view and *Reduce motion*.
- Projects: one project whose folder is here, a worker's row aside, picked by *Project*, the last
  picked while the window has it, else the first; also from a project's dots menu.
- Then one box: *Check command*; *Build hosts*; *Routed commands*, its dialog suggesting those the
  folder offers and it does not route; *Base branch*; *Worktree folder* (*Beside the repository*
  or a folder). After it, *Worktrees*, then the *Board* box (`docs/board.md`).
- *Worktrees*, of a project folder on this machine, offloaded or not (an offloaded one shows this
  alone): a row per recorded worktree, its *Builds:* picker where *Builds* shows (*Follow project*,
  *This machine*, each Linux build host), *New session*, and what follows;
  *Missing* with *Forget*; *Not in this project*, *Add to this project*; then *New worktree…*. 20; no box outside git.
- *Remove worktree…*, not of a task's ([tasks.md](tasks.md#removing-a-worktree)), asks, saying whether
  the branch goes (merged only); refused while anything uses the checkout (files uncommitted or
  unsaved, a session, a shell, a process, another project, a task), each listed;
  judged again when answered.
- *New branch here…*, also in the branch chip's menu, of a worktree a person made or added that runs
  here: a branch from *From* in the same folder, for no issue; the old one stays. Refused while an
  agent or task works there, a session there holds an issue, or files are uncommitted or unsaved.
  `crates/core/src/project/in_place.rs`
- *Push…*, in the branch chip's menu of a session that runs here, not a run's: `origin` is read, then
  the branch, its address, *Goes straight to <branch>* for the base branch, the commits that go (50,
  then how many more) and how many files stay. *Push* sends the newest listed, not one made since;
  a toast says what landed. Refused, never forced, while `origin` has commits the branch lacks. An
  agent may go on working. Under them, on a forge: *Updates #<n>, <title>*, or *Open a draft pull
  request into <branch>*, off until ticked, its title and text begun from the commits. *Stop* ends it,
  and `origin` is read to say whether it has it.
  `crates/core/src/push.rs`
- *Pull*, under it: what `origin` added to the branch, brought here, and *Stop pulling* while `origin`
  is asked. Refused while an agent or task works there, a file is unsaved, one not committed is in its
  way, or both sides have commits of their own. A toast says how it went. `crates/core/src/pull.rs`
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
| The person's, in every window and workspace: the theme, the transcript's view, the agents, the hosts, the connections, a key | Appearance, Agents, Hosts, Connections, Shortcuts | `onehand.toml` | `crates/core/src/config.rs`, `crates/core/src/config/drive.rs` |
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
