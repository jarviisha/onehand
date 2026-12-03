# Known gaps in this build

What this build does not do yet, and why: a missing feature nobody wrote down reads as a bug in
the ones that exist. What workflows and tasks do not do is listed at the end of
[workflows.md](workflows.md#not-built), [tasks.md](tasks.md#not-built) and
[board.md](board.md#not-built).

- **A step's session lost while the run is elsewhere takes its context with it.** The run goes on
  and opens a new session at the step's next visit, saying so in a note, but what the agent knew
  of the earlier visit is not carried over. A lane's baseline of settings is not kept either: a
  Resume reads it from the new session.
- **Resume is not offered for a run whose step's agent will not start.** It fails as a session not
  started does, a configuration failure whose way out is *Retry with current settings*.
- **Some status words and the focus ring fall under WCAG AA.** The status hues and the ring are
  the library's, which the app's palette leaves alone. For text: status ink, a tint's words and a
  diff line's sign on some surfaces they land on, held at `HUE_INK` in `crates/ui/src/palette/setup.rs`.
  For a control: the focus ring, the library's grey. Fixing them means giving the palette hues
  and a ring of its own.
- **Some window behaviour has no automated test**: Settings' drafts kept across leaving the page,
  a failed write said once, and the keyboard handed back when a dialog closes. The app runs
  window tests through gpui's harness (the terminal dock, the Workbench panel, dialogs, saves and
  Settings among them), but none covers these; they are checked by hand.
- **A submenu's row is lettered a step larger.** The library draws it itself, past `menu_row`,
  at its own size, so *Change scope* in the Plugins mode's ⋯ stands a step over the rows around
  it. Fixing it means submenus of the app's own. For the same reason a group's heading in a menu
  stands as tall as a row: the library sets that height on every row drawn as an element.
- **A form dialog's body does not follow the keyboard.** In a window too short for the form, its
  body scrolls with the wheel, but Tab to a field under the cut leaves that field out of view,
  and a refusal or a blocking line said at the body's end appears there without being scrolled
  to. A list inside the form (a host's folders) scrolls the form with it under the wheel. The
  library's inputs never ask to be scrolled into view, and gpui hands a wheel to every box that
  scrolls under the pointer.
- **A long menu's scrollbar lies over the ends of its rows.** The library lays the thumb over a
  scrolling menu's rows itself (a session's history, the Issues page's label filters), where
  every other scrolling region keeps a lane clear for it. Fixing it means a menu of the app's own.
- **A refused menu row cannot say why** where its menu is built from the library's rows: *Move
  up* on a workflow's first step is drawn refusing without its reason, which its place has to say.
  A row's `⋯` (`row_menu_items`, a board row's moves among them) and the Issues menus say theirs on a
  hover (`menu_refused`).
- **A cut name is not said whole everywhere.** The workspace's name, a project's and a
  session's row on the rail, a past conversation's title on a project's page, the overview's rows
  and project tiles, and a dock's tabs say their name whole in a tooltip, and the
  rows `named_row` draws (the Tasks page's, the Schedules page's and a board's) say theirs too. The
  names cut elsewhere have none yet: an issue's in the Issues mode, a workflow's, a plugin's and a file's in their lists, a
  session's in the pane's header and a page's title in its head. Each needs its row or its label
  given the name as its tooltip, beside what the row's own tooltip says.
- **A tooltip of a row or a mark comes back only once the pointer leaves it.** After a press it
  stays away until the pointer leaves the control, not as soon as it moves from where it was
  pressed: gpui's own tooltip, which these use, counts the one kept away as shown and offers no
  way to ask again from outside. The library's controls follow the rule as written.
- **An issue renumbered when a project's issues were brought together keeps nothing of its old
  number.** Issues an earlier build kept per workspace and per folder were merged into one file
  per project, and an issue of onehand's own whose number was taken took the next one; what named
  it by its old number (another issue's body, a note) still says the old one.
- **An app killed outright leaves its agents' children behind.** A quit ends every adapter's
  process group, and what its agent started under it, such as MCP servers. An app killed by a
  signal (Ctrl+C in the terminal running `make dev`, a logout, a crash) runs no quit, and installs
  no signal handler. Its adapters, each in a group of its own, go when their stdin closes, but what
  they started may outlive them and hold the worktree it worked in.
- **A project onehand keeps is never deleted.** Removing it from a workspace leaves its folder in
  `projects/` in the config directory, so adding its folder on disk again finds its name and the
  rest back; nothing yet deletes a project, and its folder there stays when no workspace holds it.
- **A project folder moved or renamed on disk is not followed.** The project is kept by an id, not
  by its folder, but nothing yet points it at the folder's new place: the moved folder comes back
  as a project of its own.
- **A fork splits the conversation, not the files.** What the agent changed after the point stays
  on disk. Only a prompt forks: not an answer, a tool step or a subagent card, and there is no
  switching between branches inside one conversation. A prompt of attachments only has no
  controls under it, so no fork; a conversation saved before message ids were kept offers none.
  Copilot does not fork.
- **The Workbench's file tree has no search.** A file in a closed folder is reached by opening the
  folders above it.
- **Dragging a rail row has no edge autoscroll**, and the keyboard's row in the rail is not
  scrolled into view. A project past the bottom of a full rail has to be scrolled to first.
- **A session's age on the rail starts again at every launch.** It counts from when the session
  took its present state, and that moment is kept in memory only: an archive records when a
  conversation last changed, not when it last changed state.
- **A rail session row says nothing about the lines it changed.** No source reports a diff per
  session: the git status is the project's, shared by every session working in it.
- **The keyboard barely reaches into the transcript.** Its fold lines and activity rows take no
  focus, so a block opens by pointer only. Its buttons (Copy, the show-more controls, a diff's
  path) take Tab, but only while drawn: the transcript is a `gpui::list` that draws the rows on
  screen, so a tab order through it skips what is scrolled away. The pinned cards and the
  composer take the keyboard whole.
- **A subagent's words read as the agent's do in its float.** The float draws them with the
  transcript's own renderer, at its size and ink, rather than a step smaller with only its last
  answer in the foreground.
- ***Continue* is offered in a run's session too.** A session does not know that a run drives it,
  so a turn a run's agent ended at a limit shows *Continue* as any other does, the same reach as
  *Send the last prompt again* in the rail. The run has already read the turn as failed; pressing
  it is a person's prompt in that session.
- **The platform's reduced-motion preference is not read.** *Reduce motion* in Settings ▸
  Appearance holds still what moves on its own, but it starts off whatever the desktop asks.
- **Most failure toasts still give their way out in words.** Opening a local shell, opening a
  document, exporting a conversation and restarting a host's service offer *Try again* on the
  toast, kept on what failed (the folder, the project, the text). The rest say what failed and
  why, and where there is something to do say so in words: among them a shell on a host, a file
  in the editor opened or saved (its failure names the file but not the buffer), a worktree
  made or removed, a task saved or dismissed, a conversation forked, saved or deleted, the
  workspace saved or created, a settings write, a workflow saved or imported, a schedule saved,
  and the board's and the issues' writes. A document too large or not text still offers *Try
  again*, which fails the same way.
- **A toast that waits on its button cannot be reached from the keyboard.** Its button and its
  close mark take no tab stop, and the close mark shows only under the pointer, so a failure
  that offers a way out stands until the pointer answers or closes it.
- **An icon's spinner shows the moment its work starts.** The library draws it in the frame
  a button starts loading, in place of the icon: *Sync now* and the ⋯ of an issue or a task, a
  host's refresh. A worded button draws none: it keeps its colours and refuses at once.
- **Some waiting lines still show at once:** *Opening the file…*, *Opening the session…*,
  *Connecting…* (a session's and Telegram's), *Attaching to …*, the Overview's tiles' *Looking for
  open issues…*, the board's *Reading the issues…* and the offload box's *Reading what was
  kept…*.
- **Of the lines that wait their moment, only some keep their place.** The reading lines of the
  files, documents, plugins, schedules, recent conversations and the Issues tab hold their place
  while due and their content for their least. The Issues page's and the Overview's open issues
  hold their content but take no place until shown, as does the rest (a status word beside a
  row, a menu's or a box's note, the workflows' foot, a host's folders), so
  showing moves what stands under them; the workflows' foot and a host's folders line stay
  their least beside what came meanwhile.
- **A few waiting lines share their key between windows.** A project's worktrees read is keyed
  by view, but a document index's and the host folder list's are not: two windows on one project
  reading at once can start each other's wait again or borrow each other's line. A composer's
  popup closed while it says it is looking says so at once the next time it opens on a look.
- **A step waiting its turn cannot be told from one in hand.** The default agent reports every
  step as pending until it ends, so pending reads as running, and a step that is truly queued
  shimmers with the rest.
- **There is no search in the transcript**, and the removal was deliberate rather than pending. It
  matched whole *items* and never occurrences, so a word said ten times in one answer was one hit
  with no mark on the word itself, and a hit in text a block had truncated was counted, scrolled to
  and still not on screen. Worse, the two halves disagreed about what the transcript *is*: the pass
  read the whole model while the render plan drops a parked permission or question, which are drawn
  above the composer — so a query matching one was counted in "3 of 7" and Next moved the number and
  nothing else. Rebuilding it means per-occurrence offsets through the markdown renderer, which is
  the same span machinery a drag-selection across blocks would need; the two should be built
  together or not at all.
- **A lost adapter is reported by the rail's mark and its own transcript alone.** The transcript
  ends on a *Disconnected* notice with the Restart key, a worker's lead counts it in its workers
  chip, and the remote chat hears of it where one is set up; the conversation header used to carry the same condition in words, and the badge
  that did went with everything else that row was saying twice. It is deliberately kept off the
  desktop too — an agent that has stopped answering is a standing condition rather than news, and
  a notification for one would fire again on every reconnection attempt. So with the rail hidden
  (`Ctrl+Shift+B`) or a panel maximized, a dead agent in a session not on screen is announced
  nowhere in the window. The two ways out, neither taken yet, are to put
  the mark back on the header for that one condition — not the whole badge, since what the badge
  otherwise said is on the running line already — or to let this one kind of news reach the desktop
  after all, which means deciding how often it may repeat.
- **The completion popup has no argument step.** A command that takes one is accepted like any
  other and leaves the caret after it; there is no chip for the chosen command, no trailing chevron
  saying an argument is coming, and no Backspace-returns-to-the-list. `Tab` accepts the highlighted
  row rather than completing the common prefix. `Up`/`Down` wrapping and `Tab` are bound
  `ChatComposer > Input` and claimed only while a list is open, since gpui's dispatch reaches the
  focused input before any outer wrapper; `Enter`, `Esc` and a click reach the list through the
  composer's own handling.
- **An accepted mention is plain text, not a token.** It inserts the whole path, so a long one is
  as wide as it reads; there is no single-unit deletion and no hover carrying the full path. That
  needs the input to own a span it treats atomically, which `Input` does not offer.
- **A shell command that deletes still offers *Allow once* as the card's primary.** A permission
  card drops its primary only for the protocol's `delete` kind. `rm -rf` reaches it as a command
  of the `execute` kind, and telling which commands destroy would mean guessing from shell text.
- **An exit status only exists for a command run through ACP's terminal extension.** The protocol
  carries one nowhere else, so an adapter reporting a failure as a plain `tool_call` has no code to
  give and the row says `failed` rather than `exit N`. Recovering it from the output was considered
  and refused: the code is in the footer this app itself appends, so parsing it back is parsing our
  own wording, and a number got that way is wrong the first time the wording moves. `ToolItem`
  carries it instead, lifted off the terminal at the one moment both are in hand — the turn-end
  flatten, after which the terminal is gone. `mock_terminal_agent.js` exits 101 on purpose so the
  path is reachable without breaking a real build.
- **What a turn's closing summary cannot say, and where the data would have to
  come from.** The summary is the block a finished turn ends on: the files it wrote, its `+N −M`
  and how long it took. *Renames* are absent because ACP's diff section is `{path, old, new}`
  and carries no second path — an adapter reports one as a delete and an add,
  so a fourth verdict would be one `turn_changes` could never return. *Test and
  lint results* are absent because nothing in the protocol is structured: a run
  is a `tool_call` whose output is text, so counting passes means parsing
  `cargo`/`jest`/`pytest` prose, which is a rule that is wrong the first time a
  tool changes its wording. The place for it is the ACP layer — a structured
  result on `ToolCall`, filled either by an adapter that knows what it ran or by
  a declared per-tool parser — not a scan of the transcript. *Undo* is absent
  because nothing in the app writes files back: the first `old` of each path in
  a turn is the snapshot it would need, so the missing half is a write path plus
  a second snapshot for undoing the undo, and both belong in core beside
  `editor::save_blocking` rather than in a renderer. A *suggested commit
  message* is absent for a different reason — writing one means asking the
  model, and the mechanical sentence a renderer could manage ("Update 3 files")
  is worse than none; there is no commit path for a turn's work either, only `gitstat`'s read
  (a host's branch mirror commits what a turn left, but on the host, not here).
  And `Deleted` is a **guess**: a file emptied and a file removed arrive as the
  same thing, a diff section whose new text is empty, so the letter on the row
  reads the commoner of the two while the counts and the bar stay right either
  way.
- **The remote bridge does not stream the transcript.** A finished turn carries the *end* of the
  agent's last answer (`Chat::answer_tail`) and nothing else: no tool cards, no diffs, no reasoning,
  nothing mid-turn. That excerpt is there because "finished a turn" alone is a notification whose only
  content is that there is content — it costs a walk back to the machine to find out whether anything
  needs doing — and the close of an answer is where it says what it did. Carrying the whole
  conversation is a different feature with its own questions (what a tool card becomes there, what a
  diff looks like, what happens to an answer longer than a message), and half of it would be worse
  than none.
- **Only Telegram.** The layer underneath is general and `RemoteChannel` is what a second one would
  implement, but nothing else does. There is no Discord adapter and no HTTP endpoint.
- **Only the agent's prose can be selected with a drag.** The one selectable thing in the
  transcript is what goes through `TextView`, which is a *markdown* renderer — so a command, an
  output, a diff and the **user's own prompt** are all plain elements a drag slides straight past.
  Neither of the two could simply be routed through it. A diff's three columns are layout and
  markdown has no notion of them; and a prompt is drawn *as typed* on purpose, so rendering it would
  turn `**/*.rs` into bold and a backtick into a code span — the transcript misquoting the person
  who wrote it. Each carries a Copy for the whole of what it holds instead, the prompt's sitting
  outside its bubble rather than over the one short sentence it is offering.

  **Two ways out exist, and both were weighed and declined for now.** The component library does
  ship a selectable plain-text control — `Editor` (and `Textarea`) with `.readonly(true)`, which
  *"keeps the normal appearance and still can be focused, selected and copied, it only rejects the
  changes made by the user"* — and with `.appearance(false)` and no explicit height it would sit in
  a bubble and grow with its text. What it costs is an `Entity<EditorState>` per prompt cached on
  the session (beside the `TextViewState` it already keeps for each block of prose), a click on a
  prompt taking focus off the composer, and selection that still stops
  at each block's edge — a diff stays unselectable either way.

  The thorough one is `gpui_base::TextSelectionHandle` with `TextSelectionRegistration` /
  `TextSelectionRun`: a document-wide selection spanning arbitrary elements, which is what
  `TextView` itself is built on, on top of `TextLayout::index_for_position`. It keeps the diff's
  columns, needs no per-message state and steals no focus, and costs one custom element: a hitbox,
  runs projected from a `TextLayout`, and the highlight painted behind the glyphs. For plain text
  the library already ships that element, `gpui_base::SelectableText`, which joins one selection
  across elements through `with_handle`; a diff's columns would still need their own.
- **`path:line:col` tokens in agent prose are not clickable.** The transcript renders prose through
  a cached markdown `TextViewState` and does not scan it for path tokens. Only a tool card's path
  header opens a file, and it carries no line — ACP's diff payload has no hunk offsets, and core
  reads a tool call's `locations` only as paths, on a permission request, for its Cards level. Core holds no parser for
  these tokens either: the feature is the detection pass, and a parser written ahead of it is a
  guess at an interface nobody has designed.
- **A fenced code block inside prose has no header, and cannot fold independently.** What the
  renderer opens to a caller is one `StyleRefinement` for the container and one closure for a box it
  pins to the top-right corner itself — so the surface (edge, corner, padding, size, leading) is
  ours, and a header *row* carrying a file path, a language and a copy is not: there is no slot
  above the code to put one in, the copy's position is written by the library, and
  `TextViewStyle::code_block` is one style for every block with nowhere to keep per-block fold
  state. The language is said in the corner box instead, since that is the only slot there is.
  A block past its height cap says there how many lines it holds and opens them whole in a
  dialog, because a block cannot scroll in place inside the transcript's list without taking the
  wheel from the conversation.

  **Owning the block is reachable and costs selection.** `TextView::markdown_block_parser` runs
  *before* the built-in conversion and can intercept `mdast::Node::Code`, and
  `markdown_block_renderer` then draws it — that is the supported hook, and `SyntaxHighlighter` is
  public so highlighting survives. What does not is selection: the element that carries it,
  `gpui_base`'s text `Inline`, is private, so a hand-rolled block keeps the drag only through the
  custom selection element described above. Trading a header for the ability to select code is
  the wrong way round.

  **The comment scope cannot be retinted either.** `TextViewStyle::highlight_theme` is a public
  field, but `ThemeStyle::color` inside it is private with no setter and no constructor — reachable
  only by round-tripping through its `Deserialize`, which means writing a colour literal back in,
  and a literal is the one thing the theme exists to stop.
- **The terminal has no `APP_KEYPAD`.** The numeric keypad's application mode is unimplemented,
  because gpui does not report a keypad key differently from the digit above it. The keys work; they
  always send the ordinary form. The rest of the required full-screen terminal behaviour is present.
- **The terminal's cursor does not blink**, by decision — it would mean a repaint on a timer for the
  life of every tab, in a view that otherwise draws only when bytes arrive.
- **The Plugins mode stops where the command line does.** It manages Claude Code's plugins only —
  no other agent's, so there is no agent picker and no per-agent enabling. There is no auto-update
  switch and no roll-back, since the command line offers neither and the mode writes none of
  Claude Code's files; for the same reason a scope once set on or off cannot be set back to saying
  nothing short of editing its `settings.json`. A plugin installed by managed settings is not
  listed, because the listing names a scope this build does not read. *Change scope* is an install
  and a removal, not one step. The pending banner counts only changes made in this mode, so one
  made from a terminal is not announced. The scope *Install* remembers lasts for the session. The
  catalog carries no dates and no component list before install, so there is no sort but
  popularity and no filter by kind. And the title row of a submenu (*Change scope ▸*, *Turn on for
  ▸*) draws the arrow cursor: the menu row that answers the pointer can only reach what goes inside
  a row, and a submenu's row is the library's own.
- **Settings has no interface size**, and no editor or terminal font size of its own; no
  Comfortable / Compact density; no recorder that takes a pressed key combination (a shortcut is
  typed as text); and no export or import of the whole configuration. Managing MCP servers
  would be a group of its own on Connections. There is no search across Settings, and none is planned.
- **An agent's row of actions outruns its box when the agent pane is zoomed in the narrowest
  window.** At 100% the Agents page alone holds *Make default*, *Test*, the edit mark and
  *Delete…* on one line; at 150% in a 720-wide window it does not. Fixing it means putting the
  least needed of them behind a menu when the row is short of room, and which go there is the
  owner's call.
- **The task detail's review leaves the files to the timeline.** Its *Awaiting approval* draws the
  answer and the two answers, not what the step under review changed or the check: those are the
  visits just below it, each opening onto its files.
- **A workflow being written is lost to a signal or a logout.** The app ends when its last window
  closes, and closing a window over an unsaved workflow asks first; a process ended from outside
  (a signal, the session logging out) asks nothing, since GPUI gives no hook that can refuse it.
- **The Plugins mode comes with the window, not with the agent list.** A window offers Plugins
  when a Claude Code agent was set up as it opened; one added later brings it to the next window.
  The Workbench builds its modes once per window, and nothing in it removes or adds one after.
- **Agent activity is partial.** Copilot shows no context, limit or background work, and Codex no
  limit meter, because their adapters do not report them. A subagent shows as a card in the
  transcript and in the rail's count, not in the background list, and one cannot be stopped or
  prompted on its own. Copilot shows no subagent cards.
- **An agent waiting on a timer reads idle.** An agent that ends its turn to wake later, or to
  wait on an event, reports nothing while it waits, so the rail says idle until it writes again.
  An item of background work a step starts that never ends, a server left running, holds that step
  until the run's timeout, since the step is judged only once the agent's work is done; one an
  earlier step started does not.
- **A background subagent that never ends holds later turns out of the saved transcript.** A card
  is written only once it has ended, and the file is only ever added to, so every turn after a
  card still working waits for it. They are written when the session closes, the card as
  interrupted; a crash before that loses them.
- **Only a session's agent leads.** An outside program may open sessions but never workers, since
  it has no session to own them by; owning what it opened for as long as its connection lasts is
  not built.
- **A worker is seen in the rail under its lead, in the lead's chip and in the pane as any
  session**, never inside the lead's conversation.
- **No tool answers a card, a permission or an approval, and none cuts a worktree.** Both are on
  purpose: only a person answers what an agent parked, or the *Cards* level a person set on that
  session, and the lead cuts its worktrees with git. The one exception, `review_verdict`, is
  stated in [control.md](control.md).
  The cap of four sessions a session's agent may open is not raised for leads either.
- **A host terminal's tab gone with a lost connection comes back only when the project is shown
  or the dock opened again.**
- **An open host terminal holds a restart onto a new service build, an idle shell too, and only *Restart
  now* ends that wait here.** The host counts its terminals, not what runs in them, and a laptop
  waiting on a host has no attach to list or close them by: they close from a laptop on the
  host's service build, or by exiting on their own. A shell whose background job keeps its terminal open
  counts after the shell has exited.
- **Two windows on one host project take the terminal from each other:** a newer watch wins and
  the other window's tab ends.
- **After a host project is removed, its tabs' reader threads stay blocked** until the terminal
  prints, exits or the attach ends.
- **A background job that keeps a closed terminal's PTY open keeps its reader thread on the
  host.**
- **Markdown, Neovim, Issues and Plugins are not offered on a host project.** Markdown would need
  its document index walked on the host; Neovim, Issues and Plugins are this machine's.
- **Most host calls time out after 30 s**, so a git status slower than that reads as no status.
  A clone waits 15 minutes and a branch mirror's merge 5.
- **A lost host is attached again by itself only while a session read from the copy or the
  project page's kept list is shown for it,** and by the Workbench for the files it shows. A host
  lost with nothing of that on screen is tried again when something on it is shown, and the rail's
  mark then reads *Not connected to <host>* without *trying again*.
- **A host that is not supported, or whose `onehand-host` is missing, is not tried again,** and
  its project row shows no mark. Trying again cannot change it; a person's Restart or *Try again*
  does after the binary is there.
- **A build over ssh is covered by no test.** The suite builds on the host `local`, through `sh`,
  and checks the lines a Windows host is sent as text; a build over ssh was tried by hand against
  a Linux host and a Windows one, and is not run by CI.
- **A Windows host builds through `cmd.exe` only.** One whose OpenSSH default shell was changed
  is asked in words that shell does not read, and its build fails at the first step.
- **On a Windows host a missing program is recognised in English only.** Its exit code is 1, as
  any failure's; on a Windows speaking another language the build fails as plainly, without
  *<program> is not on <host>'s PATH for ssh*.
- **A folder or artifact whose name holds `%` or `"` cannot be built on a Windows host.**
- **A build on a Windows host takes a few seconds more than its command,** each step starting a
  shell there and the push a PowerShell.
- **A stopped build's command may leave something running on the host.** On a host without
  `setsid` only the command itself is ended, not what it started; a stop during the checkout, before
  the command starts, ends nothing; on a Windows host nothing is ended. Nothing lists what was left.
- **An agent started while no project routed anything never reaches a routed command.** Its
  `PATH` is set as it starts, and with nothing routed the shim folder is left off it. An agent
  started with the folder on its `PATH` reaches a new program at once: every change to the routed
  commands writes the folder again.
- **A shell profile that puts a toolchain's folder first again defeats the shim.** A file the
  agent's shell tool reads, holding `export PATH="$HOME/.cargo/bin:$PATH"`, puts the real program
  ahead of the shim, and nothing is routed for that agent.
- **A routed build leaves the local build cache as it was,** so the next local `cargo run`
  rebuilds here what the host built.
- **Routed builds go from a Linux machine to a Linux host only.** The shim is POSIX `sh`, and
  another system would compile other code for the same project.
- **Settings' suggested routed commands are read once per folder per window,** so a `Cargo.toml`
  added later is not offered until another window opens or onehand starts again.
- **`build_on_host` builds the project's own folder,** never a worktree: an agent in a worktree
  of its own runs `onehand --build` from its shell. Its answer carries the last 200 lines, not
  the lines as they come, and no tool can stop a build once asked.
- **Only a build's command has a limit.** Making the folder, the push and the artifacts' way back
  wait as long as ssh does once connected. An agent whose own tool call gives up first leaves the
  build running, and a second ask by a tool or `--build` is refused as already running until it
  ends; a routed command waits for it instead, as long as a build's command may run.
- **A build's folder on a host is never pruned.** `~/.onehand-build` there keeps one per working
  folder, a removed worktree's included, until a person deletes it.
- **No page lists builds.** One is seen where it was asked: a terminal, or a tool's answer.
- **A build whose command prints more than a pipe holds on stderr before its code is checked
  out** waits; nothing a build does prints there before the command starts.
- **What a check found of a host is kept for this run only.** The file keeps the system; the
  programs found are asked again when a person presses *Check*.
- **A Windows host whose ssh shell is Git's bash or Cygwin's is declared Windows and asked in
  `cmd.exe`'s words,** which that shell does not read: its build fails at the first step.
- **A host's row says how its attach stands only when something is wrong:** lost or taken. Live
  and attaching are not said there.
- **A host's *Used by*, and the refusal to remove it, count the open windows' projects only.** A
  host a closed workspace names can be removed, and is listed again, not declared, when that
  workspace opens.
- **A Windows host whose default shell is PowerShell cannot be checked:** the probe's first line
  is written for a POSIX shell and `cmd.exe`. Nor can a Linux host whose login shell does not
  read POSIX words (fish, tcsh): its check fails saying so.
- **The laptop's copies are never pruned.** A copy of a session the host has long since dropped,
  or of a project removed here, stays under `hosts/` until a person deletes it.
- **A hand-off file stays in `.onehand/continued/` until a person deletes it.** It holds the whole
  conversation, tool output included; git ignores it, but a tool that does not read a nested
  `.gitignore` (a container's build context, a copy) still sees it.
- **A past conversation is not continued in a new session on a host's or an offloaded project's
  page.** The hand-off file is written on this machine, where a session on a host cannot read
  it; writing it through the host's attach would fix it.
- **The permission bypass is changed only while the host is attached:** the page draws no *Cards*
  chip until the host has said where it stands, and says nothing of why it is missing. A permission card offering no grant waits for a person
  even with the switch on.
- **A host whose data directory was wiped can reuse a session id.** A session's copy is matched to
  the host's journal by length alone, so the new one's lines after the old copy's last seq would
  be taken for the old one's. The ids are `<seconds>-<n>`, so a collision is unlikely.
- **A workspace file that already holds a local and a host project on one path still shares the
  window's state for that path between them.** Adding the second of two such projects in a window
  is refused (two hosts on one path too), but a file written before that keeps both. Their fold, the
  keyboard's row, the session order `Ctrl+Tab` cycles and the terminal dock's open state are kept
  by path alone, so folding one folds the other. Pins and check commands are kept per host and path. The Workbench's per-path state is shared too: removing either project
  forgets, and counts in its unsaved warning, the other's Editor buffers and Files tree, and a
  file reopened from the other side's tab shows that machine's text (a save still goes only to the
  machine the buffer was read from). The window's git status is keyed by path as well, so the host
  project gets no git status while the local one is in the workspace. Fixing it means keying that
  state by the pair, as the workspace file is.
- **A replayed session's durations read short, and one turn can mix two clocks.** A thought's or a
  tool's elapsed time is measured as it arrives, so a replay that delivers a whole turn at once
  reads it as taking no time, and a tool's settle time is when the replay reached it. A prompt
  typed here is stamped with this machine's clock and the entries after it with the host's. The
  journal keeps each entry's second, so the fix is measuring those from the times the replay says
  rather than from when they arrive.
- **onehand's own work does not reach a host project or an offloaded one**
  (`ProjectRoot::runs_here`). No tool lists or reaches it, and no
  workflow, task, issue, schedule, worktree or check command runs on it; the
  Telegram bridge does not offer it either. Each reads files, runs git or starts a process on this
  machine, and needs the host to do that work instead.
- **Attachments are not sent to a host.** A prompt goes without them, and the transcript says so:
  an attachment is a path on this machine, which the host cannot read. Sending them means
  copying them to the host first.
- **A host session cannot be forked**, *Not on a host yet*: a fork opens a new agent session from
  the old one's history, which on a host means a fork the host service carries out on its own
  journal and agent.
- **A host session restarting onto a session the host still runs is blank for a moment.** The
  transcript is drawn from the journal alone, and the copy is yielded only once the host's replay
  begins, so it is empty until then. Keeping the old one on screen meanwhile would draw every item
  twice once the replay lands.
- **A new host session given up while it opens still starts.** The open is sent at once and the host
  starts the agent anyway, so a session closed before it was up leaves one idle agent on the host,
  listed on the project's page and attachable again. Cancelling an open needs a call the host
  service does not take yet.
- **A clone running past 15 minutes reads as failed on the laptop while git may go on.** The
  laptop gives up waiting after `CLONE_WAIT`, but the host service sets no deadline of its own on
  `git clone`, so the clone can finish there, leaving the folder, which the form's next *Clone*
  then refuses as already there. A host-side deadline, or a call to cancel one, would close it.
- **The host menu reads a plain subset of `~/.ssh/config`.** An `Include` globs only `*` in the
  file name, not `?` or `[]`, and the hosts of a `Match` block are not offered; an alias ssh would
  resolve that way is typed instead.
- ***Send to <host>* takes one row.** The Files tree has no multi-selection; a folder carries
  everything under it. What it sent is not remembered, so a file git ignores is not kept in step.
- **The manifest is each file's size and modification time.** A file touched without being
  changed stops a copy back as a change would; hashing the files would close that.
- **A commit made here while the code comes back loses its ref.** A file saved meanwhile is put
  back and stops the copy, but nothing under `.git` is: the commit keeps its objects, and the ref
  takes the host's.
- **Every copy reads every file on both ends** (`rsync --checksum`), `.git/objects` included, so a
  big repository's copy up and back takes a while each time; skipping the objects from the
  checksum is the way out if it is felt.
- **`.git` objects are never pruned on the way back.** A commit only this machine had keeps its
  objects, and so does one the host dropped; `git gc` here clears them.
- **A backup holds this machine's versions, not a way back.** Restoring one after *Take the host's
  code* is copying its files over by hand; backups are never cleared. A backup skips a link to a
  folder, and does not keep `.git/logs`.
- **A past conversation from before a project was offloaded opens readable, but its agent cannot
  carry it on:** it resumes on the host, which has no record of it, and fails there. A new session
  is the way to go on.
- **An offloaded project's prompt queued behind a turn can be refused by the host** when the code
  came back at that turn's end before the queued prompt went: the transcript says to send it
  again, and sending it again sends the code up first.
- **A locked shell drops what is typed, and what a program asks of the terminal too** (a cursor
  query, say), which a program waiting on its answer notices. The lock is at the writer, which
  both pass through.
- **Removing an offloaded project from the workspace stops its code coming back.** What its host
  holds stays in the mirror, the key with it; offloading the folder again brings it back as any
  copy back does.
- **Offloading is per window.** A folder offloaded in one window is locked in every window holding
  it, but another window's project on it still runs its sessions, workflows and runs here. One
  folder open in two windows is rare; refusing the offload then is not built.
- **A key handed to the host whose answer was lost** leaves this machine holding it as far as it
  knows: the next prompt finds the host holding it and goes without sending, so edits made here
  meanwhile reach the host only once the code has come back (it stops on them, safely).
- **An agent that leaves its host's branch gets no turn-end commit.** A branch mirror whose HEAD
  is on another branch, or mid-merge, cherry-pick or rebase, is left as the agent left it, and
  *Update host from laptop* refuses until it is back on its branch.
- **The host's own git settings can fail *Update host from laptop*.** The merge runs with the
  host account's global git config, so a `merge.ff=only` or a hooks path set there can refuse it.
- **A branch mirror holds only the history of this folder's last commit:** the laptop's other
  branches, its tags and its `origin` are not there, so an agent cannot fetch or push from it.
- **The host's branch's ref here is never pruned,** nor the branch mirror: *Run here again*
  leaves both.
- **A sync mode changes only through *Run here again*** and offloading again.
- **The branch count on a project's page waits for the next check** (a turn's end, or the 30 s
  check); showing the page does not fetch.
- **A host another machine attached is never attached again by the offload check,** for this
  run, even after that machine lets it go: a project whose code it holds stays locked until
  *Check again* or anything else attaches to it.
- **Offloaded projects are checked one after another,** so one copy, or one attach to a host out
  of reach, that hangs holds back the checks of the others. The code comes back at a turn end or
  the 30 s check, not at an attach.
- **A front end still keeps a little of what happens next.** Everything else a person or a tool
  does goes through a drive in core; these stay in the app, each for the reason given:
  - Which window a workspace opens in (`open_or_focus`: the one showing it, else a new one) is
    the shell's.
  - A workspace named in a window is remembered in the recents by the window's carrier, which
    carries `WorkspaceDrive`'s `Effect::Remember` as `RecentsDrive::named`: the two drives have
    different owners, a window and the process.
  - The bodies of `perform_now` that read a window or start async work are the tools' carrier's;
    where a call lands and what it is refused for are core's.
  - The keymap's save goes through `saves::write_config`: the keymap is the front end's.
  - Whoever asked to be told where a task's request landed (`start_off_screen`, which onehand's
    tools call) is kept by the tasks' carrier (`Tasks.told`): it is a channel back to the caller,
    which no effect carries.
  - `hosts::attach_waiting` waits out a busy host and attaches again in `HostDrive`'s carrier,
    for the terminal dock, the Workbench and the folder list; what a failed attach comes to is
    core's (`HostFailure::after_attach`).
- **Some view state is kept in core's models**: the panels' layout in the workspace file
  (`WorkspaceDrive::layout_mut`), and which Editor tab is on screen (`RootEditors::active`). No
  drive decides anything by either.
- **The app's views read the clock themselves** for the ages they draw (`chat::now_secs()`); no
  drive reads those ages.
- **Smaller things the refactor into drives left:** the workflow engine's tests assert one
  variant of our own enums with `matches!` (`workflow/tests.rs`), outside the drives and links the
  whole-match rule holds; and `connector::memory::Forge`, the forge kept in memory, is
  `cfg(test)`, as nothing outside core needs it.
- **A board starts nothing when a window opens on its project.** A board is looked at when its
  columns, entries or team change, when a start lands or a run of it ends, when room frees, when
  the tasks are read at boot and whenever the workflow library is read, and it starts only while a
  window holds the project; a project no window held at those moments waits for the next one.
  Looking when a window opens means a look from the shell as it is built.
- **A start landed but not yet asking for room is counted at no step.** A look counts the starts
  on their way against a workflow's first-step limit only until their task is kept, and the task
  asks for room a moment later, so a look in that gap may start one run too many at the first
  step. The room ledger still holds, so the extra run waits for room; it is not run over the limit.
- **Only a copy of a built-in workflow takes a column's place.** A copy of the person's own
  workflow, saved from a column's *Edit workflow*, leaves the column on the original; it is set in
  the column dialog. Their own is edited in place, so a copy of it is taken as a new workflow, not
  the column's.
- **A closed issue sent back to the Backlog from Done stays there for good.** *Back to Backlog*
  keeps the entry's task, and a look drops a closed issue only when no task is kept on its entry,
  so the entry is never dropped; moved on to a workflow column it never starts, as its issue is
  closed. *Remove from board* takes it off. Telling such an entry apart means the board knowing an
  entry's state beyond where it stands, which it does not keep yet.
- **A refused move on the board is said after the drop, not while dragging.** The line and the
  fill mark where a dragged issue would land, but not that the column there is full: the
  notification comes once it is dropped. A column's own rows do not scroll under a drag held
  near their top or bottom, only the board sideways.
- **The board draws every column.** Each column caps its rows, but nothing caps how many columns
  stand side by side, and the page does not say when there are many; Settings lists 20 and says
  how many more. A board of a few columns is what a person defines, so no cap was named yet.
- **The column dialog's *Add* and *Save* never refuse before a press**, and then say one problem
  at a time. The form is read as a column only on a press (`board_columns::read_column`), and what
  the drive refuses (a name another column has) is known only once it is asked. Saying every
  problem as it is typed means reading the form against the board on each change.
- **Settings says a column's gone workflow in the muted ink**, as *Runs <id> (gone)* in the row's
  line, not in the warning ink the board page uses for it. The row's line is one string in one ink;
  saying part of it in another means a line of parts.
- **A refused quiet button on a board row reads close to plain words.** The row's one act (*Start*,
  *Move to <column>*) is a quiet button, and refused it loses most of what marks it as a button.
  It also stands beside the title whole, so a long act keeps the title short.
- **The project page's head keeps its actions whole at the narrowest pane.** The board link and
  *Run check* keep their words, so at 720 wide the project's name and path are cut to a letter. A
  link that shortened its words when narrow would leave the name its room. A board task's detail
  is squeezed the same way: its trail's last crumb, *on the board at <column> · <workflow>*, keeps
  its room and cuts the project's crumb to nothing, the column read whole on the line under the
  title.
- **An issue *In review* reads *Done* at the next sync, not at the merge.** A sync comes round only
  while an Issues view is on the file, so the forge's close of an issue left *In review* shows when
  a view is opened, a change is written or the app starts. Syncing in the background means a clock
  of its own for every synced project.
- **A session that holds an issue says nothing of its progress.** Its turns ending are not the
  work ending, so the issue stays *In progress* until a person marks it or hands it on.
- **A session says nothing of the issue it holds.** The issue leads to its session (*Open
  session*), but the session's header does not lead back to the issue; a task's detail and a board
  row do.
- **An older build that rewrites an issues file drops every issue's state and hold.** The open bit
  is kept as it was, so it reads every issue as open or closed rightly, and the issue reads back
  here as *New* or *Done*, held by nothing; a run's later report on it is stale. The file has no
  version an older build checks, so it cannot be told to leave the file alone.
- **An older build that rewrites the tasks file drops a task's choice to finish its issue.** The
  task reads back as not finishing, so its run ending done leaves the issue *In review* rather than
  closing it as *Done*; a person marks it.
- **A failing forge probe at a board's read reads as no forge.** The board probes for its forge
  once, as it reads the issues, and an entry entering Done carries what that probe found. When it
  failed, an issue kept in step with that forge is closed here as *Done*, and the next sync pushes
  the close to the forge; it is not held at *In review*. Telling a failed probe from no forge means
  the read carrying a third answer.
- **A *Hand on* can be undone by a renewal the tasks refuse in the same moment.** A Retry, Resume
  or Extend takes the issue before the tasks' drive answers; refused there, the issue is taken
  again for the run the task last made (`holds::back_to_last_run`). A *Hand on* written between
  that take and the re-take, in the one frame they lie apart, is overwritten, and the task holds
  the issue again. Closing it means the re-take naming the run the first take replaced, so the
  file can tell a hold handed on since from its own.
- **A task pushed out of the history cap while it holds its issue lets go only at the next boot.**
  The cap removes the task without a give-back, and the hold stays until a boot finds it held by a
  task no longer kept (`link::owed_at_boot`); *Hand on* frees it sooner. The cap passes over a
  board's tasks but not over a task holding an issue; giving the hold back means the cap's removal
  writing to the issues file, as a dismissal does.
- **A run taken over before its agent named its conversation leaves a hold nothing will name.**
  The issue passes to a session with no conversation, which no session goes on to name, and the
  hold stays until a person lets it go with *Hand on*. Its window closing does not give it back,
  as that session was the run's, not one *Work here* started. Naming it means the take-over
  waiting for the conversation, or watching that session for it as *Work here* does.
- **An agent cannot mark an issue's state or leave a note through onehand's tools.** `list_issues`
  only reads titles and states; a person writes the state and the notes, or the work that holds
  the issue does.
  Writing them from a session means tools that go through the same marks a person's do, which a
  session's agent has not been given.
- **`#N` in the composer is not a completion trigger.** Typing `@` or `/` opens a list; an issue
  is named by its number written out, and nothing offers the project's issues as one is typed.
