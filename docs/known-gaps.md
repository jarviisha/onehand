# Known gaps in this build

What this build does not do, by choice or not yet, and why: an unwritten gap reads as a bug.

## Runs

- **A step's session lost while the run is elsewhere loses its context.** The next visit opens a
  new session, with a note, without what the agent knew or the lane's baseline of settings.
- **Resume is not offered for a run whose step's agent will not start.** It is a configuration
  failure; the way out is *Retry with current settings*.
- **A step waiting its turn cannot be told from one in hand.** The default agent reports each
  step pending until it ends.
- **A workflow being written is lost to a signal or a logout.** Closing a window asks first; GPUI
  has no hook to refuse a process ended from outside.
- ***Continue* is offered in a run's session too**, which does not know a run drives it: pressed,
  it is a person's prompt, after the run read the turn as failed.
- **A run takes its steps in a straight line.** No branching on a step's answer, no step that
  runs only sometimes, no two steps at once; the only ways back are a command's failure and a
  revision.
- **A default branch renamed on `origin` is not noticed** while the repository keeps the old name:
  pick the new one as *Base branch*.
- **No cap on concurrency across every task.** A task waits only for its place.
- **Removing a worktree**, unlike *Rename branch…*, holds no agent off.
- ***New branch here…* updates no submodule** by itself.
- **No arbitrary commands as tasks.** Only the project's check command, until a need shows.
- **No plain sessions on the Tasks page.** A card a plain session parks is signalled on the rail.

## Look and accessibility

- **Some status words and the focus ring fall under WCAG AA.** Fixing them means new values for
  the palette's status hues and ring (`HUE_INK`).
- **The desktop's wish for less motion is read once on macOS and Windows**, at launch. A choice
  in Settings goes back to the desktop only by taking `reduce_motion` out of the file, as does an
  older file holding `reduce_motion = false`, which now reads as a chosen Off.
- **A submenu's row is lettered a step larger, and a menu's group heading stands as tall as a
  row**, kept from their old toolkit; so is a long menu's scrollbar over a row's fill, not its
  words.
- **A wide table's scrollbar, while shown, takes presses on its last row's foot**: no lane.
- **A menu row made `.still(…)` cannot say why** (*Move up* on a workflow's first step);
  `menu_refused` can. `row_menu_items` rows and the Issues menus say theirs on hover.
- **A cut name is not said whole everywhere.** The rail, project pages, dock tabs,
  `named_row` rows, the Issues page and a board's task titles give it in a tooltip; the Issues
  tab's rows (wrapped to two lines), a workflow's, a plugin's and a file's name in their lists, a
  session's in the pane header and a page title do not yet.
- **A tooltip comes back only once the pointer leaves the control after a press.** gpui's tooltip
  cannot be asked again from outside.
- **A form dialog's body does not follow the keyboard.** In a short window, a field tabbed to below
  the cut stays out of view, and a refusal at the body's end is not scrolled to: a field never
  asks to be. A list inside the form scrolls the form with it.
- **An agent's row of actions outruns its box** at 150% zoom in a 720-wide window. Which actions
  go behind a menu is the owner's call.
- **The project page's head keeps its actions whole at the narrowest pane**, so the project's
  name and path are cut to a letter; a board task's trail cuts the project's crumb the same way.
- **Some window behaviour has no automated test**: Settings' drafts kept across leaving the page,
  a failed write said once, and focus handed back when a dialog closes. Checked by hand.

## Waiting and failing

- **Most failure toasts give their way out in words.** Only opening a local shell or a document,
  exporting a conversation and restarting a host's service offer *Try again*, which a document too
  large or not text fails again.
- **A toast takes no tab stop**: its close mark and *Try again* take the pointer only.
- **An icon button's spinner shows the moment its work starts**; a worded button draws none and
  refuses at once.
- **A waiting line that left the screen with its view shows at once** if the view comes back still
  waiting: a still line draws no frames, so nothing tells a place gone from one waiting quietly.
- **Of the waiting lines that do wait, only some keep their place.** The Issues page's
  issues, status words beside rows, menu and box notes, the workflows' foot and a
  host's folders take no place until shown, so what stands under them moves.
- **A few waiting lines share their key between windows** (a document index, the host folder
  list): two windows on one project can restart or borrow each other's wait. A composer popup
  closed while looking says so at once the next time it opens.

## Rail, transcript and composer

- **The Workbench's file tree has no search**, its editor no multi-cursor, folding, indent
  guides, auto-closing or block indent; an edit other than typing or deleting within a row
  measures every row again.
- **A level is the agent's closest mode, and a declared agent keeps its own.** Copilot has no
  *Auto*: it runs at Manual and says so. A declared agent's own modes cannot be picked; its
  session's list names the mode it runs in, the project page nothing.
- **Dragging a rail row has no edge autoscroll**, and the keyboard's row is not scrolled into view.
- **A launch restarts a rail session's age and loses an unsent prompt.** It opens one window.
- **A rail session row says nothing about the lines it changed.** The git status is the project's,
  shared by its sessions.
- **A lost adapter is said only by the rail's mark and its own transcript** (and the worker
  chip and remote chat). With the rail hidden or a panel maximized, a dead agent off screen is
  said nowhere: a desktop notice would repeat at every reconnection attempt; a header mark or a
  rate-limited notice would not.
- **The keyboard reaches into the transcript in part.** A cluster's line takes Tab; the other fold
  lines and the activity rows do not. All of it only while drawn: the list draws visible rows.
- **On X11 a touchpad scrolls as a wheel does**: GPUI tells the two apart on Wayland alone.
- **There is no search in the transcript**, deliberately: the removed one matched whole items and
  counted hits in blocks it did not draw. A rebuild needs per-occurrence offsets through the
  Markdown renderer, as cross-block selection does.
- **Only the agent's prose can be drag-selected.** Commands, output, diffs and the user's prompt
  carry a Copy instead; a prompt is drawn as typed on purpose.
- **A fenced code block has no header row and cannot fold on its own**, and its comment colour
  is not retinted. The language sits in the corner box; a block past its
  cap opens whole in a dialog.
- **`path:line:col` in agent prose is not clickable.** Only a tool card's path opens a file, with
  no line: ACP's diff carries no hunk offsets.
- **A subagent's words all read alike in its float**: its answer has no ink of its own.
- **A turn's closing summary has no renames, test results, undo or suggested commit**: the protocol
  carries none. Its *Deleted* is a guess: an emptied and a removed file arrive alike.
- **An exit status shows only for a command run through ACP's terminal extension**, or in a
  terminal of the agent's own that reports its exit (Codex); elsewhere the row says `failed`:
  the protocol carries no code, and parsing our own footer would break when its wording moves.
- **A shell command that deletes still offers *Allow once* as the primary.** Only the protocol's
  `delete` kind drops it; telling which commands destroy means guessing from shell text.
- **The completion popup has no argument step**: no chip for the chosen command, no Backspace
  back to the list, and `Tab` accepts rather than completing a common prefix.
- **An accepted mention is plain text, not a token**: no single-unit deletion, no hover with the
  full path.
- **`#N` in the composer is not a completion trigger.**
- **A fork splits the conversation, not the files.** Only a prompt forks; there is no switching
  between branches; a prompt of attachments only, a conversation saved before message ids were
  kept, and Copilot cannot fork.

## Agents and sessions

- **An app killed outright leaves its agents' children behind.** A quit ends every adapter's
  process group; a signal, logout or crash runs no quit, and what an adapter started (MCP
  servers) may outlive it and hold its worktree.
- **Agent activity is partial.** Copilot shows no context, limit, background work or subagent
  cards, and Codex no limit meter: their adapters do not report them. A subagent cannot be
  stopped or prompted on its own.
- **An agent waiting on a timer reads idle**, since it reports nothing while it waits. A step's
  never-ending background item (a server left running) holds the step until the run's timeout.
- **A background subagent that never ends holds later turns out of the saved transcript.** The
  file is append-only and a card is written once it ends; they are written at session close, and
  a crash before that loses them.
- **Only Claude Code or Codex entries sharing a session store switch in place**; others hand
  off. A switch back hands over all, not what is new; a host session cannot switch.
- **Only a session's agent leads.** An outside program may open sessions but not workers, having
  no session to own them by.
- **A worker is seen in the rail, the lead's chip and the pane**; inside the lead's conversation
  only as the notes onehand sends its lead.
- **A note to a lead starts a turn like a prompt does.** It is spaced and held at the top as one,
  its turn's end is told (badge, desktop, remote bridge) again, and the remote bridge's excerpt of
  the turn before can come up empty when a note goes the moment that turn ends.
- **News a lead was not listening for is not told later.** A card that started waiting, or a turn
  that ended, while the lead's tools were off or the person held the worker is not told once the
  lead takes it back; `session_state` still says it.
- **No tool answers a permission or approval**, on purpose; a card only by `review_verdict` and a
  lead's `answer_question` ([control.md](control.md)). Only `open_worker` cuts a worktree, for its worker alone. The cap of four sessions an agent may open holds
  for leads too.
- **An agent cannot mark an issue's state or leave a note through onehand's tools.**
  `list_issues` only reads.
- **The Plugins mode stops where Claude Code's command line does**: Claude Code only, no
  auto-update or roll-back, a scope once set cannot return to unset, plugins from managed
  settings are not listed, *Change scope* is an install plus a removal, the pending banner counts
  only this mode's changes, the catalog sorts by popularity only, and a submenu's title row draws
  the arrow cursor.
- **The Plugins mode comes with the window**: an agent added later brings it to the next window,
  since the Workbench builds its modes once.
- **The remote bridge does not stream the transcript.** A finished turn carries only the end of
  the last answer; the whole conversation is a feature of its own.
- **Only Telegram** implements `RemoteChannel`.

## Projects and Settings

- **A project onehand keeps is never deleted**; removing it from a workspace leaves its folder
  under `projects/`.
- **A project folder moved or renamed on disk is not followed**: it comes back as a new project.
- **Settings has no interface size**, no editor or terminal font size of its own, no density
  choice, no key recorder, no whole-configuration export or import, no MCP server management,
  and no search (none planned).
- **The task detail's review leaves the files to the timeline** below it.
- **The terminal has no `APP_KEYPAD`**: gpui does not tell a keypad key from the digit above it.
- **The terminal's cursor does not blink**, by decision: a timer repaint for every tab's life.

## Boards and issues

- **A board starts nothing when a window opens on its project**; it looks only on board, task and
  library changes, and only while a window holds the project.
- **A start landed but not yet asking for room is counted at no step**, so a look may start one
  run too many at the first step; the room ledger still makes it wait.
- **Only a copy of a built-in workflow takes a column's place**; a copy of the person's own leaves
  the column on the original.
- **A closed issue sent back to the Backlog from Done stays there** until *Remove from board*: the
  board keeps no entry state beyond its place.
- **A refused move is said after the drop**, and a column's rows do not scroll under a drag.
- **The board draws every column**, with no named cap; a board's columns are few by definition.
- **The column dialog's *Add* and *Save* never refuse before a press**, then say one problem at a
  time.
- **Settings says a column's gone workflow in muted ink**, not the board's warning ink.
- **A refused quiet button on a board row reads close to plain words.**
- **A forge's close reaches an issue at the next sync**: as the file is first read, then only while an
  Issues view is on it or its pull request merged.
- **A turn, *Resume* or *Extend* begun as *Finish work* or *Hand on* is written** works on a free issue.
- **A Retry stopped while queued holds its issue for a run never made**: *Hand on* frees it.
- **A forge probe failing at a board's read reads as no forge**, so an issue entering Done is
  closed here.
- **A *Hand on* written in the one frame between a refused renewal's take and re-take is
  overwritten** (`holds::back_to_last_run`).
- **A task pushed out of the history cap while holding its issue lets go only at the next boot**
  (`link::owed_at_boot`); *Hand on* frees it sooner.
- **A start's hold, a board's or a session's, left by a crash and a restart in the same second,
  stays until the next boot** (`link::owed_at_boot` frees only a hold older than the boot).
- **A run taken over before its agent named its conversation leaves a hold nothing names**, until
  a person uses *Hand on*.
- **No Agent or Command columns.** A column is a person's or runs a saved workflow; no one-step
  column made on the spot, as the project's check is.
- **One board per project**, none spanning projects or repositories; none on a host.
- **No two runs at once on one issue.** A task is at one step of one run; a move is refused while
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

## Hosts and builds

- **A host terminal's tab gone with a lost connection returns only when the project is shown or
  the dock reopened.**
- **An open host terminal, even an idle shell, holds a service restart**; only *Restart now* ends
  that wait. The host counts terminals, not what runs in them, so a shell whose background job
  keeps its terminal open counts after it exits.
- **Two windows on one host project take the terminal from each other.**
- **Reader threads of a removed host project's tabs, or of a closed terminal kept open by a
  background job, stay blocked** until output, exit or detach.
- **Markdown, Neovim, Issues and Plugins are not offered on a host project.**
- **A git status past 30 s reads as none**, here as on a host, where most calls end then too. A
  clone waits 15 minutes, a branch mirror's merge 5.
- **A lost host is re-attached by itself only while something of it is shown**; otherwise the
  rail's mark reads *Not connected* without *trying again*.
- **A host not supported, or missing `onehand-host`, is not retried** and shows no mark.
- **A host's row says its attach only when it is lost or taken.**
- **A host's *Used by*, and the refusal to remove it, count the open windows' projects only.**
- **What a host check found is kept for this run only.**
- **The host menu reads a plain subset of `~/.ssh/config`**: `Include` globs `*` only, and
  `Match` hosts are not offered.
- **A host whose data directory was wiped can reuse a session id**, and a copy matched by length
  would take the new lines as the old session's; ids make it unlikely.
- **A host session restarting onto one the host still runs is blank for a moment**, until replay.
- **A replayed session's durations read short**, and a turn mixes this machine's clock with the
  host's.
- **A new host session given up while it opens still starts** an idle agent on the host.
- **A host session cannot be forked, gets no attachments, and cannot continue a past
  conversation**: each needs files this machine has and the host does not.
- **onehand's own work does not reach a host or offloaded project** (`ProjectRoot::runs_here`): no
  tool, workflow, task, issue, schedule, worktree, check command or Telegram.
- **The permission bypass changes only while the host is attached**; the *Permissions* chip is missing
  without saying why.
- **A workspace file holding a local and a host project on one path shares the window's per-path
  state between them** (fold, order, terminal, Workbench buffers, git status). New ones are
  refused; old files keep both. Fixing it means keying that state by host and path.
- **The laptop's copies under `hosts/`, a build folder under `~/.onehand-build`, and hand-off
  files in `.onehand/continued/` are never pruned.** A hand-off file holds the whole
  conversation; a tool that ignores nested `.gitignore` sees it.
- **Builds:** a build over ssh has no automated test; Windows hosts build through `cmd.exe` only
  (another default shell, PowerShell, Git bash or Cygwin fails the first step or cannot be
  checked), recognise a missing program in English only, cannot build a name holding `%` or `"`,
  and take a few seconds more; a Linux host whose login shell is not POSIX cannot be checked; a
  stopped build may leave what it started running; only the command has a limit; a build blocked
  on a full stderr pipe before checkout waits; no page lists builds.
- **Build placement:** a folder is pinned by hand only; no host is picked for one by its load
  (*Automatic*), and no list shows every folder with where it builds.
- **Host protection:** Windows hosts have no slots and no supervisor; the supervisor watches the
  command only (not the push, checkout or artifacts) and is no guarantee; a build waiting for a
  slot has pushed already; a cache off the build folder's disk is unwatched; at most 64 slots;
  daemons a command starts (sccache, Gradle) are stopped with it.
- **Routed builds:** Linux to Linux only; an agent started while nothing was routed never reaches
  the shim, and a shell profile putting a toolchain first defeats it; the local build cache is
  left as it was; Settings' suggestions are read once per folder per window; `build_on_host`
  builds the project folder, never a worktree, returns the last 200 lines, and cannot be stopped.
- **A shim killed outright** (SIGKILL) leaves a routed command it ran here under its folder's
  build lock running unlocked. **A shim whose onehand binary is gone** refuses every command it
  shims, routed or not, until onehand restarts. **A broken project file** refuses routed programs in
  every folder no readable project claims, until it is mended.

## Offloaded projects

- **The copy back:** a file touched but unchanged stops it, since the manifest is size and time;
  a commit made here meanwhile loses its ref to the host's; every copy checksums every file,
  `.git/objects` included; objects are never pruned on the way back.
- **A backup holds this machine's versions, not a way back**: restoring is by hand, backups are
  never cleared, skip links to folders and `.git/logs`.
- **A past conversation from before the offload opens readable, but cannot be carried on.**
- **A prompt queued behind a turn can be refused by the host** when the code came back meanwhile;
  sending it again sends the code first.
- **A locked shell drops what is typed and what a program asks the terminal.**
- **Removing an offloaded project stops its code coming back**; offloading again brings it back.
- **Offloading is per window**: another window's project on the folder still runs here.
- **A key handed to the host whose answer was lost** stays held here until the code comes back.
- **An agent that leaves its host's branch gets no turn-end commit**, and *Update host from
  laptop* refuses until it is back; the host account's git config (`merge.ff=only`, hooks) can
  refuse it too.
- **A branch mirror holds only this folder's last commit's history**: no other branches, tags or
  `origin`. Its ref here and the mirror are never pruned.
- **A sync mode changes only through *Run here again*** and offloading again.
- **The branch count waits for the next check**; showing the page does not fetch.
- **A host another machine attached is not re-attached by the offload check** this run.
- **Offloaded projects are checked one after another**, so one that hangs holds the rest.

## Carriers not yet tested

- `SaveTitle` (written on the ordered writer's own thread, which GPUI's test scheduler does not
  wait for); deferred work other than teardown; a command called off while it runs; a host's real
  attach, so also a host project page letting go of its wait as it is listed again.
- A window's waits let go of as a past conversation takes a session's place: tested by hand (the
  rig's host has no wait). The issue work's note on a real shell (its rule is tested in core).
- The flows drive a task in the shell's order (`Flow::drive`), not through a shell, and do not
  reach a check, a command step, the forge steps, or a session's saves and telling.

## What the app still keeps

Everything a person or a tool does goes through a drive in core, except:

- Which window a workspace opens in (`open_or_focus`) is the shell's.
- A workspace named in a window is remembered in the recents by the window's carrier
  (`Effect::Remember` → `RecentsDrive::named`): the drives have different owners.
- The bodies of `perform_now` that read a window or start async work are the tools' carrier's.
- The keymap's save goes through `saves::write_config`: the keymap is the front end's.
- Who asked to be told where a task's request landed (`Tasks.told`) is a channel back to the
  caller, which no effect carries.
- `hosts::attach_waiting` waits out a busy host in `HostDrive`'s carrier; the outcome is core's
  (`HostFailure::after_attach`).
- Some view state sits in core's models (the panels' layout, the active Editor tab), and views read
  the clock for the ages they draw (`chat::now_secs()`); no drive decides by either.
