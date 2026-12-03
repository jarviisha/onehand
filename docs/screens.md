# Screens

What each region of the window holds and the order it holds it in, in the app and its feature
crates. It binds at the level written here, as `DESIGN.md` does; below it, the code and its tests
decide. `DESIGN.md` owns the principles, the window's frame, the transcript and the visual rules
these screens are drawn with; `docs/ui-patterns.md` the patterns they repeat; and a feature's own
document (`docs/tasks.md`, `docs/workflows.md`) its screens' detail. Code
never cites this file.

## Title bar

The library's `TitleBar` on the window's fill with no line under it, its whole width a handle to
move the window. Its start and its end grow alike from nothing, so the search stands at the bar's
centre and nothing in the bar moves with the workspace's name. At its start, the rail's toggle (a
panel at the left, its glyph in the foreground ink while the rail is shown and in the muted ink
while hidden, no fill at rest, its key in its tooltip, dispatching the command its key does), so
it stands in one place whatever the workspace is called; then a tile holding the workspace's initial on the accent fill,
standing apart and not pressable (none for a name with no letter), then the workspace's name in
medium weight and the content ink with a chevron (a name cut short said whole in its tooltip), a quiet button of its own at `.short()` and a tab stop of its own, which opens
the workspace menu (every workspace onehand keeps, most recently opened first and capped, then
*New workspace…*) when pressed and
on Enter. The window draws no menus of its own: every command is
the keymap's, and the platform's own menu bar holds them where there is one. Centred on the bar at a
fixed width, narrowing only when the window leaves the ends no room, the palette: the library's
edged field at `.short()` with no fill of its own, its edge alone parting it from the bar, with
its key's hint (`Ctrl+K` outside a terminal), with no search mark and its words at the meta size in
the regular weight, and a press in it selects words rather than moving
the window. While it holds the keyboard a list floats under it at its width, on the composer's
popup surface and rows: the sessions whose title or project holds every word typed (each with a
bot mark and its project on the right), then the projects whose name does (a folder mark),
going to the one picked; led by `>`, the window's own commands whose name does, each with its
key's hint, running the one picked where the keyboard was, as its key would. Up and Down move
the row, Enter takes it, a click takes one, Escape empties the field and gives the keyboard back.
It lists at most 50 and says *Showing 50 of N; type more to narrow*, and *No session or project
matches* or *No command matches* when nothing does. It does not narrow the rail. Toward its
end, the terminal's, the Workbench's and Settings' toggles, in that order, each an icon alone
(a panel at the bottom, a panel at the right, a gear), its glyph in the
foreground ink while what it shows is open and in the muted ink while closed, with no fill at rest,
its key in its tooltip, and dispatching the command its key does; Settings' opens Settings and,
pressed again, closes it onto the page or the session it was opened over;
the terminal's carries an `info` dot while its dock is closed over a shell running a command. At
its end, the window's minimize, maximize and close, drawn by the library where the
app decorates the window; its close asks first what the compositor's close asks (a workflow
being written). Nothing else. Nothing runs along the window's foot: the branch stands under the
composer, and a transient state is a toast.

## Rail

App chrome outside the dock, so a layout restore cannot lose it, on the window's fill with no edge
of its own beside the boxes. Top to bottom: *New session*, a row as a page's (its plus mark, its
words in semibold and the full ink, the key's hint at its end), which shows the page of the
keyboard's project, else the one on screen, ready to start a session there (in the folder of the
session on screen, as its key does), and
whose menu (*Start in*, each project's page ready for its own folder and, under the one it would start
in, an *In <branch>* per worktree of it on disk, ready for that worktree; *With agent*, that agent picked) opens from a chevron at
the row's end, shown on hover and on the keyboard's row, and on a right-click; *Overview*, *Tasks*
(a pill counting tasks that need attention, none at zero), *Issues*, *Workflows* and *Schedules*,
each filled while its page shows; *Sessions*, in semibold and the full ink, with a warning-ink *N
need attention* chip (shown above zero or while on, toggling that filter and back), a search button
that puts the keys in the title bar's palette, as its key does, and the filter menu (*By project*,
*All sessions*, *Needs attention*, *Recent activity*) over a hairline; the scrolling list, ending on
*Add project…* and, under it with no gap, *Add a project on a host…*, which opens the form naming
the host and its folder there. Settings is the title bar's, not the rail's. The rail is drawn as the library's sidebar draws its items: a row's name in the sidebar's
ink and its second line muted, the row under the pointer on the sidebar's accent fill, and the one
where the person is on the chosen fill, a step past it, in the content ink. A row's weight is its
kind's, chosen or not: a page row and a project row medium, a session's title regular, its second
line regular in the muted ink at the meta size. A neutral badge stands on the page's fill.

*By project* lists pinned projects first, a gap between projects. A project row: the fold chevron,
folder and name, its git line (branch, uncommitted changes, commits ahead and behind, each only
above zero and named in full on hover), the pin, and while folded its sessions' most urgent
state. On a project on a host the host's name stands first in the row's meta, in the meta ink, and its hover's last line reads `<host>:<path>`. Its git line follows
once read over a live attach, and is absent while a local project on the same path is in the
workspace. After the host's name a muted plug mark stands while the host is not connected, its hover
*Not connected to <host>; trying again* while it is being tried again, else *Not connected to
<host>*, or *<host> was attached from another machine* when another machine took it; nothing is
drawn while it is attached, being attached, never tried, or refused. An offloaded project's row is
a local one's; while its host holds the code a lock mark stands in its
meta, in the muted ink, its hover *<host> has the code until its sessions finish*, or in the
warning ink, *Bringing the code back from <host> stopped: something changed here meanwhile*. Nothing
marks it while this machine holds the code. One on a branch is never locked; while the host's
branch has commits its own does not, a merge mark stands in its meta in the muted ink, its hover
*onehand/<host> on <host> has N commits to merge*. Its menu reads *Offload to a host…* on a local project,
and *Run here again* on an offloaded one while this machine holds its code, or, on a branch,
while the branch is not being fetched or updated. A project is one row: its worktrees are no rows
of their own, their sessions listed under it. A project's row, and the project's dots
menu, offer *Rename project…* after the pin's entry: a dialog, *Name* starting on the name, Enter
or *Rename* renaming, refused while the name is blank; the folder keeps its own name. Its `+`
shows its page ready for the project's own folder; a worktree split off it shows the page ready
for that worktree. No session is made until a prompt is sent from the page.
Narrowed, the name keeps a minimum and the branch, or the host, gives way first. Its chevron alone
folds it (not during a search); the rest of the row shows the project's page, which then fills the
row, over whatever sessions it has open: they run on, and a session's own row shows it. `+` and `⋯` show on hover and on the keyboard's row, over the end of its
meta, which fades into them; right-click opens the same menu. A session row, indented under its project: its state mark, title and `⋯` (on hover, on
the keyboard's row, always on the one shown), and under them `state · agent · age` (a session in a
worktree of its project carries the branch mark and the branch's name after the state, in the meta
ink, the branch giving way first when the row narrows; *waiting Nm*
while it needs input, a card or its run's approval, the state's word in its ink while it waits on the
person; *Running · N in background · M subagents · agent · age* while background work outlives the
turn or a subagent works, which keeps the session running, as does the agent writing with no turn
open: it answers what it waited for by itself, and is running until it says that cycle ended or
falls silent, 3s for an agent that never says, 30s for one that does or after the last of its
background work ended, since its answer may take a while to start), over which the
pointer and the keyboard's row lay *Stop* (only while a turn is in flight, not for background work alone), *Send the last prompt again* (failed) and
*Close*; the keyboard's row lays them on any session but the one shown, whose conversation already
holds *Stop* and the way back, so a row the keys only pass through stays still. The other filters
are flat, the project in place of the agent. A group lists six sessions, then *N more*; an open
project with none says *No open sessions*, a search or filter with none *No sessions match*. Each
state has its own ink, and a mark per thing the person can do, none animated (running is a filled
dot): failed and disconnected share one, both answered by trying again, their words telling them
apart. The inks: failed or disconnected danger, needs input warning, running `info`, done unread
success, idle muted. A session on a host waiting for that host's busy sessions to finish is none of
these: an hourglass in the muted ink, its line *Waiting for <host> · agent · age*; it needs nothing
of the person, so it is not counted as needing attention, and the overview lists it under
*Working*. A session on a host that is out of reach, read from the laptop's copy, is calm too: a plug
mark in the muted ink, its line *Not connected to <host> · agent · age*, never counted as needing
attention; the mark's hover says *trying again* only while that is so, and the same signal named
elsewhere (a page naming the session, a folded project's badge) says *Not connected to its host*
alone. `Ctrl+Shift+R` on a waiting one asks the host's restart question, as its *Restart now* does. `↑`/`↓` move the list's row, ringed while the keys move it, `Enter` and `←`/`→`
act on it, `Alt+↑`/`↓` step through sessions in its order. The tree's order is the user's, set by
dragging; pinned projects stay on top and sessions never leave their project. `Ctrl+Shift+B`, and
the title bar's toggle, hide the rail completely, never to an icon column. It resizes between a
least and a most width (`PanelLayout::RAIL_MIN`, `RAIL_MAX`), on the window's fill.

A worker of a lead in the window is listed under that lead, whatever project it runs in: set in once
more than the lead's row, tied to it by a rule down from the lead's mark, in the order the lead
opened them, never dragged. Its line names its agent, in a flat list too. Nesting is one level: a
worker's own workers are rows of their own. The lead's row keeps its own state and age (and its
place in *Recent activity*), so a lead never reads as failed for a worker that did, and after its
state its line counts *N workers need you* (a worker needing input, failed or disconnected) in the
warning ink. A lead and its workers are listed and capped as one: every view, a search included,
lists the lead when it or one of its workers matches, and with it its whole tree, which the cap
never cuts. The *Needs attention* filter and a folded project's badge read the most urgent state of
the lead and its workers (by that order: lost, failed, needs input, running, done unread, then
waiting for its host, the calmest), the badge on the lead's project only, and *N need attention*
counts a worker waiting on the person; a session waiting for its host is never counted, since it
moves on by itself. A worker whose lead is in another window is a row of its own. A worker stands
for its lead's project: folding from its row folds that project, *New session* beside a worker on
screen starts in it, and closing the worker on screen shows its lead. Its row's menu reads *Restart
the host service…* in place of *Restart the agent*. A host session's row menu ends on *End on
<host>…*, in the danger ink, after *Close session*. A worker opened on a worktree runs on its
project's row, the worktree recorded in the project as the worker's when it did not hold it. A
project row brought in for workers alone, holding nothing but such workers, is left out, and shows
no row while one of them is on screen; closing the last session of a
project added for a worker or a run alone takes that project with it. Closing a lead asks whether its
workers close with it; when the lead closes alone or is lost, its workers are listed again under
their project, and under the lead again once its conversation is opened.

## Agent pane header

Left to right: the conversation's name, medium weight; a dots menu (*Rename…*, *Export as
Markdown…*; *Resume in this session…* and *New conversation*, both refused mid-turn and while a workflow run
works in the session, and
*Restart the agent*, refused too while a workflow run works in the session, as the rail row's
menu refuses it; *Delete conversation* in the danger tint, refused until the first turn ends,
and on a host's session *End on <host>…* in the danger tint after it); a spacer; *N in background*
(only while the session's agent has work running in the background: a menu of each item's name,
its kind and how long it has run,
each row stopping that one item and never the turn, 12 listed and then *N more*; when an item ends,
the transcript keeps a notice of how and after how long: *Background work finished after 2m 14s: npm
test*, an error when it failed, *interrupted* when the agent went away first); past conversations
(not on a host session, whose conversations are not kept on this machine) and *Close session* (only
while a session shows). On a worker, its standing comes first in that cluster, in the
header's ink and giving way before the name does: *<lead> is coordinating this worker* and *Back to
lead*, which shows the lead (*Its lead* and no button while the lead is a session of another
window); once the person has sent the worker a prompt, *You hold this worker* and *Give back to the
lead*, the button only while giving back is offered. The rail's and the docks' toggles are the title bar's. On the overview,
Tasks, Issues, Workflows, Schedules and Settings, which name themselves in their head, it carries no
name; none of these has a dots menu. As the pane narrows, the name gives way first, down to a
minimum. Without a session it carries no name, the page naming the project, but keeps the project's
dots menu, holding the project's actions but *New session* and *Open terminal*, which the page and
the header already offer.

## Empty session

While a connected session's transcript holds nothing and nothing stands above the composer, the
pane under the header holds a heading, *What are we building?*, bold at the display size and
centred, with the composer directly under it, the two centred together from top to bottom; the
composer is itself, as wide and holding what it always does. The first item moves the composer to
its foot under the transcript. The header stays as it is. While the session connects or failed
to, and while a reconnect, the queue, staged files or a waiting card stands above the composer,
the pane draws as it does with a transcript. The heading names no
one.

## A prompt's controls

Under a prompt cut at about ten lines, first and always shown: *Show all N lines* (*Show all* for
one long line), which opens it in place, then *Show less*. Then, shown while the prompt is pointed
at or one of them holds focus: copy, then *Fork from here* for an agent that forks (Claude Code, Codex). Fork is absent on the first
prompt, after a turn that did not end on an answer whose id is kept (a tool step, an interruption,
a failure, a conversation saved before this build), and while the agent has not said it forks.
Pressing it opens a new session on the same project and agent, beside the original on the rail and
on screen at once, named *Fork: <title>*, its transcript the original's up to just before that
prompt and the prompt's text and attachments in its composer. The original stays as it was; files
are not rolled back. A fork that cannot open is a toast saying why, and its session goes.

## Subagent

Where the agent hands work to a subagent, the transcript draws one line, which never opens in
place: a mark in the arrow's slot, the subagent's name, what it is doing (its step in hand,
shimmering), *waiting on you* in the warning ink while a permission or a question of its own waits,
or its state word (*done*, *failed* in the danger ink, *cancelled* and *interrupted* in the muted
ink), and at the end its tool steps and its time.

Pressed, the line opens the subagent's float over the pane. Its head holds the name, then the
state, steps and time; at its end *n of N* with the previous and next subagent of the same turn
(of the same card, for a nested one), a way back while a nested one shows, and Close. Under the
head comes the task it was given, two lines and *Show all*; then its own runs, as the
conversation draws them, capped at 200 with a line saying how many it left out. A nested
subagent is a line inside the float, and pressed it shows in the float in place of the one it is
in. The float is as tall as what it holds, at most three fifths of the pane; it stands at the pane's
top right, 440px wide, while the pane is at least 600px wide, and runs the pane's width under
that. Escape closes it while it holds the keys.

While any subagent handed work since the last prompt is running or waiting, a chip stands in the
composer's row: the subagent mark, then a count per standing in the rail's mark for it, most
urgent first, with no words (its tooltip says *N subagents: 1 waiting, 2 running*). Pressed, the
float opens on the most urgent. It leaves when the last of them ends.

A card reaches the saved transcript whole once it has ended, its length with it; one left
working when the session closes is kept as *interrupted*.

## Step strip

Under the header, only while a run drives the session on screen: the workflow's name muted, each
step's label between chevrons (done ones with a muted check, the current one in full ink; a
schedule's prompt names no step), then
*Review…*, *Revise…* and *Continue* (primary) while it waits for approval, *Extend* (primary) while
it is out of time, and *Stop* always. Only
the step labels clip. *Review…* reads the answer from the run; *Revise…* refuses an empty note; a
press the run no longer waits at shows the new answer, in the warning ink, rather than approving it
unread.

## Composer

A card edged in the field's edge, set off by its raised fill and lift; the caret alone shows
focus, and no line is ever added to it (a refusal is Send's tooltip, a failure a toast). The field, then the `+` menu,
*Fast* (its bolt alone, in the warning ink while fast: a toggle with no caret when its choices
read as on and off; else a picker with a caret, the value in force on its tooltip), the model and
effort chips, then the chips of the turn's helpers (below), then *Send*, or *Stop* (solid danger,
worded) and *Queue* over a draft. Under it the branch and the mode, stacked when narrow; just
left of the mode the context and limit meters, each a ring filled to its percent and the percent,
with no name (the tip says `Context: 84k of 200k tokens`, or each limit and when it resets; warning
ink from 80%, danger when refused, a full ring when a refused limit has no figure), absent for an
agent that reports neither (the limit's also while it is reported with no figure and nothing
wrong); while the
session's agent may use onehand's tools, *Controls onehand* stands before the mode, its bot mark
in the warning ink, and pressing it switches that off. At the strip's end, on a session of this
machine, *Cards*: its shield mark, muted at *Manual* and in the warning ink otherwise, and the
level's name; its menu (*Cards, this session only*) lists *Manual*, *Allow edits* and *Bypass*,
each with what it does, opens above the chip and changes this session alone; a level other than
*Manual* says its cost under the strip in the warning ink. *Allow edits* allows only a read or an
edit whose paths are all named and land, links followed, inside the session's folder (a link to
something not made yet is refused), and outside its `.git` and an
agent's settings folder (`.claude`, `.codex`, `.gemini`); anything else waits. A card answered so
is drawn answered and raises no notice. The `+` menu ends on *Agent controls
onehand* under a heading of its own, *This session*, checked while on. Each chip's
menu opens just above it, without its tooltip. Above the card, top down: one surface on the card's
fill, edge and lift holding a reconnect and the queue as lines, then the staged files as one row
of plates (below); then the slivers of the cards waiting behind, at most two; then one pinned
permission or question, the oldest, as wide as the card and its foot tucked under it (a
subagent's is titled `<name> asks permission` or `<name> asks: <question>`, its head ending on
*1 of N waiting* when more wait); a permission's command shows whole up to about ten lines, and
past them ends on *Show all N lines*, which opens it in place. The staged files' plates (a picture's preview,
pressed to open it whole in a dialog; a text file opening in the Workbench) fade where cut beside
*Show all N*. A picture attached to a sent prompt opens the same way. While the session on screen
leads workers, a chip stands in the card's row: the workers' mark, then a count per state that has
any, most urgent first, in the rail's mark and ink for it, with no words (its tooltip says *N
workers*, and *<name> needs you* for the most urgent worker waiting on the person). Pressed, it
lists the workers above it, each in its state's mark and named as the rail names it, in the order
the lead opened them; a worker picked there shows in the pane. Beside it stands the subagents'
chip, when the lead's own turn has any working. A worker's standing is in the header.
The `/` list opens on the composer's own commands under *Composer* (*model*, *effort*, *mode*,
*fast*, *attach*, *mention*, *clear*), each offered only where it can act; the agent's commands
follow. *clear*, picked there or sent alone as `/clear`, does what *New conversation* does: the
conversation stays on disk, to be resumed, and the session starts a fresh one with the same agent
and project; on a host, the host session it leaves is ended there. The row is not offered
mid-turn, while a workflow run works in the session or while the session leads workers, and
`/clear` sent then is refused with a toast (*Wait for the turn to end first*, or the run's or the
workers' reason), its words kept in the field rather than queued. Where the agent
advertises a `clear` of its own, the row is not offered and `/clear` goes to the agent.
*Run a workflow…* (the `+` menu, the keymap, the Workflows page's *Run…*) opens the launcher,
drawn as `docs/workflows.md` describes.

The composer is the input surface, a role of its own rather than a box or a field (`input` at
`radius_lg`, `theme::raised`, `composer_lift`). Its pickers (the model, the effort, the mode,
*Fast*, the branch) are `.short()` ghosts with a caret whatever they hold (*Fast* is its bolt
alone, lit in the warning ink while fast, as a mode switched on is, and as a toggle opens no
menu and carries none), where a picker elsewhere takes the secondary fill once set: each always
holds a choice, and a fill on every chip would crowd the field they sit under. Its popup is one
shell for `@`, `/`, the pickers, the `+` and branch menus and the attachment tray, on the
library's popup surface as the window's other menus: a pinned title on the `@` and `/` lists
and the tray alone, no key hints, a row's detail at its end, at most ten rows, grouped, then
how many more.

A card pinned over the composer (a permission, a question) takes the keyboard once, as it is
pinned, and only from nowhere, an empty composer (no words, no staged files) or the card answered
before it; never from a prompt being put together. A question's choices answer to their number on the card and to Alt with the
number anywhere in the conversation, and each row's `Kbd` names the Alt one, which works
wherever the caret is. The footer's answers answer to Alt anywhere in the conversation too: a permission's
Alt+Y once, Alt+A always, Alt+N deny (refusing once where the agent offers both refusals,
and only that button carries the key); a question's Alt+Enter on, Alt+S skip.
A question's forward answer (*Next*, *Send* on the last) refuses until the question showing
has an answer. On a multi-select none is an answer: moving on with nothing picked sends an empty
list, where *Skip* sends no answer for it. A card asking one pick-one question answers on the
pick, so its footer holds *Skip* alone, and *Send* beside it once an answer is typed; every
question card carries *Skip*, so passing on one never takes *Stop*.

## Docks

Each a region's box, as the agent pane is: the Workbench beside the conversation, the right half
of the `DockArea`'s centre, and the terminal, the bottom dock, under the two across their whole
width. Each opens on its own bar. The terminal is drawn no taller than leaves the conversation a
readable height (its dragged height kept). Maximizing the Workbench gives it the conversation's
room and leaves the terminal as it is.

- Bars as tall as the header, a mode's own bar under the Workbench's a step lower. The
  Workbench's, the terminal's and the Editor's, the `tab_bar`s the two draw, take one look: no
  fill of their own and a line under the bar (the Editor's alone has none: the file fades out
  under it), the tabs parted by space, not by lines, the open one a
  rounded fill (`secondary`) with its name in the content ink, every tab, tree row and shell row
  at the regular weight, the controls at the end.
- Their builders: the Workbench's strip, the terminal's and the Editor's are `tab_bar`s, the
  Editor's at `tokens::MODE_BAR_H`, naming only the file open now as a `tab_select` that drops
  down the project's tree. Any other bar inside the Workbench is a `workbench_strip`, padded
  `tokens::ROW_INSET` so its words and the tree rows' names read down one edge, with the line
  under it; the reader's bar is a `mode_strip`, `MODE_BAR_H` tall, and an issue's trail is one
  too. The conversation's header draws no line and keeps `px_3`.
- The Workbench's: *← Conversation* while it has the area, the modes as tabs (Editor, Markdown,
  Issues, Plugins only where a Claude Code agent is set up when the window opens, Neovim; a select
  where the bar is too narrow for the tabs, `MODES_MIN_W`), maximize, hide.
- The Editor's, on a bar of their own under the Workbench's: the link back to the tree while one
  shows at a time, then the file open now and no tab per file: its name (capped, the whole path on
  hover, the unsaved dot while it holds edits) with the picker's caret, dropping down the
  project's file tree under it (a tree of its own beside the one in the panel, its own folds, the
  open file picked, as tall as the tree up to a cap, then its own scroll), headed by a *Close
  file* row, the one way to close the file. A file picked there opens and closes the dropdown, as
  *Close file*, Escape and a press outside do. With no file open, nothing there. The other open
  files are reached through either tree; there is no list of them. The tree's toggle ends the
  bar, beside the tree it shows and hides. Under the bar, the file's top edge fades from the
  box's fill to nothing, over the file, in place of a line.
- Markdown's: the open document's name, then *Edit source*, then the documents list's toggle at
  the bar's end, beside the list it shows and hides. While the list and the reader are one at a
  time, the *Documents* link back stands at the bar's start instead of the toggle.
- The terminal's: the open shell's name at its start, then `+`, maximize, hide. While the dock
  holds more than one shell, a list of them runs down the box's right side beside the grid, at a
  fixed width, neither dragged nor saved, parted from the grid by a line down its left edge: a row per shell, its terminal mark, its name (numbered,
  capped, whole on hover), the live dot while it runs a command, and its close on hover and on
  the keyboard's row, the chosen one on the open tab's fill and brought into view; 30 rows, then
  *N more*. Each row is a tab stop: `↑`/`↓` step the rows, Delete closes one, and Enter or a
  press picks it, the caret going into its grid. With one shell there is no list.
- A list beside its detail (files, documents, issues) only while the dock holds both; else one at a
  time, the detail under a link back naming the list. Picking shows it; going back keeps it. Files
  and Markdown draw one tree row (`tree_row`); the tree stands on the right of the file or
  document it opens, parted from it by a line down its left edge, with no fill, and that file or
  document is its picked row, a changed file's letter in its state's ink at the row's end.
- A failed open or save in the Editor or Markdown is a toast; a file changed on disk, a Neovim that
  would not start and a listing that failed stand as a status line under the mode.
- Plugins: the search and filters a filter bar, its marketplaces the bar's choices; a row's actions on hover and on keyboard focus, its
  ⋯ menu also on a right-click (refused while another change runs), its switch always; what runs
  and what waits on a restart under the list, so neither moves it.
- The Issues tab: one filter bar over the list and the issue both, as tall as the strip over it,
  with a line under it: the search, a bare field with no clearing cross filling the bar's height
  and framed by the bar's lines above and below, with no line between it and the label picker
  (text running past its end fades into the filters, always standing at the field's end), the
  filters centred in the bar, while the search, a label or a state is set *Clear filters*
  (secondary, the one way to clear them), and *New issue* (its `+` and its word, primary,
  secondary while the form holds that) at the end; when narrow the search shrinks to its floor, then the label picker
  gives way (its name truncating), *New issue* keeps only its `+` (its name in its tooltip), and
  the filters never wrap, so nothing in the bar is ever cut off; a filter picked while the issue shows alone shows the list. Over
  the rows, *Open* and *Closed* with their counts, then at the row's end, in a slot as wide as
  its widest pick, a picker narrowing the open issues to one state (*Any state* while it
  narrows nothing, then *New*, *Ready*, *In progress*, *In review*), ending a line of its own
  under the switch where the list is too narrow for both; it stays while *Closed* is chosen,
  keeping its place and its pick for the return, and refuses (*Closed issues have no open
  state*); *Clear filters* clears it, and a switch of project keeps it while the label goes;
  the list is never narrower than the switch with its counts whole; *Showing N of M open issues* at the list's end
  while it is narrowed, *No issues match* when nothing is left. `↑`/`↓` step the list as on the
  Issues page (where the list shows alone, the first press opens the row picked); Esc closes the
  form, else goes back from the issue to the list where the two show one at a time. A row's meta
  line ends on *working* while a *Work here* session is on the issue, then, after a `·`, on the
  work's mark: one shape in the row's muted ink while a task works it or waits for its place, the
  two told apart only by their words (*A task is at work on it*, *Its task waits for its place*,
  its tooltip and accessible name), and a bell in the warning ink while it needs a person (*Its
  task needs you*); a closed issue whose work is over carries none.
- The Issues tab's issue: a trail (project › reference, linked to its forge, or *Draft*) with its
  actions (the next one secondary, one other a ghost, ⋯; here and on the Issues page, *New
  issue* holds the view's primary);
  its tags (its state, a picker naming it in its words, *New*, *Ready*, *In progress*,
  *In review*, *Done* or *Dropped*, on the set picker's fill with its caret; then labels); the title, large; one line of facts; where its work
  stands, when a task works it (what it waits on, in the warning ink while it needs a person and
  muted once the work is over and the issue closed; *Closed while its task still works* over it
  for a closed issue whose task is still active; then, in meta text, the task's workflow and where
  it stands in it, *<workflow> · step N of M*, kept on one line, and its pull request's line once
  read); a conflict, when
  there is one; then the chips: *Description* (the body as a document, the files it names),
  *Activity N* (the history) and, while any task has worked the issue, *Work N*: the task in hand,
  then the earlier ones newest first, each its workflow over how it stands in the Tasks page's
  words and when it last moved (*Needs attention · 5m ago*), its words whole in its tooltip,
  pressed to show the task, capped with *and N more*; a task no longer kept is not listed, and its
  runs' notes, which carry the task and run ids and the pull request, stay in *Activity*. The work in hand is the task holding the
  issue; while a session holds it, its work line says *A session holds it* and its actions
  *Open session* (while that session is known). Its actions are the ones
  the work in hand offers, then *Open session* while a *Work here* session is on the issue, else
  *Work here* while the issue is free and no task is at work on it, with *Start task…* after it
  while the issue is also open. On an issue *In review* whose work's pull request was read
  merged, *Mark done* comes first, however its run ended, once no run is at work; it marks the
  issue *Done* as the state's picker does. While the issue is held, ⋯ holds *Hand on*, never a
  button of its own, which lets the issue go; it refuses (muted, *It is at work: Stop it first*
  in its tooltip) while the holding task is queued, running or waiting, *Stop* then among the
  actions, and never for a session. *Start task…* opens a dialog, *Start a task*, holding the
  keyboard, which opens on the picker: the issue's title, whole, over a muted sentence saying what
  it starts; *Workflow* (a picker of the workflows that work on a branch of their own, *Work an
  issue* first and picked, refusing with the blocking note's words while none is on offer); the
  picked one's description; *Mark done when the run succeeds*, a switch with its words, off as the
  dialog opens and locked while nothing is on offer or the task starts, which the task keeps so its
  run ending done closes the issue as *Done*; under it, for an issue a forge closes, the muted line
  *A forge closes this issue when its pull request merges; the run leaves it in review.*; a refusal
  in the danger ink, standing over the footer as its blocking note while no such workflow is on
  offer; then *Cancel* and *Start*, its primary, which refuses while no workflow is picked or none
  is on offer and spins while the task starts. Enter presses nothing. While it starts, *Cancel*, ✕
  and Esc refuse; it closes once the task is kept, and what refused it stays said on it. Sections
  are parted by space, not rules. ⋯ ▸ *Open in Issues* opens it on the Issues page. Here and in the
  Issues page's issue panel alike, the state's picker opens the
  six states, the four open ones, a separator, then *Done* and *Dropped*, the current one checked;
  picking one marks it, picking the current one writes nothing; while a task holding the issue is
  at work, the marks that would let it go (*New*, *Ready*, *Done*, *Dropped*) refuse (muted,
  *It is at work: Stop it first* in their tooltip); ⋯ holds no *Close issue*, and a
  closed issue's actions no *Reopen issue*: the picker is the one way to change the state. A
  conflict's lines keep saying open and closed, the forge's words. While its project has a
  board, ⋯ offers *Add to board*, which puts it last in the Backlog; it refuses (muted, the
  reason in its tooltip anywhere on the row) while the board cannot be read (*Its board cannot be
  read: …*), the issue is on the board (*On the board*), or it cannot go on one (closed, or
  brought in from a forge no longer in step). A project with no board offers none.
- Hiding a dock keeps its buffers and processes; the terminal's open state follows the project.
- On a project on a host, the Workbench offers the Editor (with Files) only, and says *Attaching to
  <host>…* or a standing failure with *Try again* until the host answers; the terminal dock shows
  the host's terminals, with the same waiting line while it attaches.
- On an offloaded project the Workbench and the terminal dock are this machine's, as on any local
  project. While its host holds the code, the editor's buffers are read only, *Save* writes
  nothing, Neovim and the shells take no typing, and each says under it, in the muted ink, *<host>
  has this project's code until its sessions finish; edits are off meanwhile*. A Files row's
  right-click menu holds *Send to <host>*, whoever holds the code; a toast says *Sent <name> to
  <host>* or why not.

## Pages without a session

- Their kinds: the overview, Tasks, Schedules, Workflows' cards and Settings are column pages
  (the overview, Tasks, Workflows' cards and Schedules at `PAGE_WIDE`; a workflow opened from
  its card takes a page of three columns of its own); a project's page, a task and an issue
  read in full are column pages at `PAGE_PROSE`; Issues is the one list page.
- With no agent set up, the pane shows neither the project page nor the no-project line, but one
  centred column in meta text: *No agent is set up*, then per built-in agent either *<agent> is on
  this machine* with *Add* (secondary) when it is installed, or how to install it (its command in
  the code face), *Then restart onehand, or add another agent in the settings*, and
  *Open the agent settings* (secondary), which opens Settings on Agents.
- A project's page, reached by its row or with no session open, shows, from the top: a head (the project's name, its path and git line
  under it on one line, the path cut from its start (a host's from its middle, so the host's name
  stays) before the git line is cut, the path whole in its tooltip, then at the end the *Builds* chip, the board link on a project with a board (*Board · N running · M to do · K waiting for you*, each part left out at zero, so *Board* alone or *Board · 2 to do*; its tooltip *Show the project's board*) and *Run check* (spinning while a check runs)); then *What are we building?*,
  bold and centred, over the page's composer: an edged card as the session's, its field, then
  `+` (a menu: *Attach files…*, the native picker; *Mention a file* and *Run a slash command*,
  which type `@` and `/` from code), the agent chip (*Agent*, each configured agent, the one picked ticked; the first while none is
  picked or the one picked is gone), then what that agent offered when a session of it last
  came up: its model and effort as pickers headed by the group's own name, its fast switch as the
  session's bolt, its mode headed *Mode*, each starting on what was then in force; *Agent's
  default*, muted, while no session of it has come up, and dropped when the room the chips leave
  cannot hold it whole. The card's `+` and pickers open their menus above their chips, as the
  session composer's do, and their tooltips below them; the strip's under the card open below.
  The card's pickers and the strip's are cut on an ellipsis inside the card and the pane when their row runs short, each saying its words whole in its tooltip. What the chips show (picked there, or
  what was last in force where the agent still lists it as a choice) is set on the session as its
  agent comes up, the model first, before its first prompt; a pick the agent no longer offers is
  not sent, and the session says *<group> <value> is no longer offered; the session runs on the
  agent's default*. Picking another agent drops what was picked. Then Send, the page's one primary, refused while nothing is
  written or staged (*Write a prompt first*), while a staged file cannot be read (*<file> could not
  be read — remove it*), while the branch below fails its rule, and while a worktree is
  being made; Enter sends, Shift+Enter a newline. Under the card, *Start in*: a chip naming
  where the session runs, *Project folder*, a worktree's branch or *New worktree*, whose menu
  lists *Project folder*, each recorded worktree on disk (capped at 20, *N more not shown*) and,
  on a repository whose sessions run here, *New worktree…*; picked, a *Branch name* field stands
  beside the chip (on a line of its own under it when the strip is short of room) and takes the caret, its rule's refusal said under it in the danger ink as it
  is typed. At the strip's end, on a project on this machine (a host's is the host's switch,
  below), *Cards: <level>*, its menu (*Cards,
  this project's default*) setting the level a session sent from the page starts on; a level
  other than *Manual* says its cost under the strip in the warning ink. *Continue in a new
  session…* on a past conversation puts it over the card as a line, *Continues “<title>”*, with
  *Summarise first* (a switch, off) and a ghost × (*Start fresh instead*), the agent chip on the
  conversation's agent; on send the conversation is written as Markdown to `.onehand/continued/`
  in the session's folder (a `.gitignore` of `*` beside it keeps git from seeing it; *Writing out
  “<title>”…* meanwhile, a failure standing under the card) and the first prompt is the person's
  words, then a line naming the file (and, with *Summarise first*, asking for a summary of it
  first); the new conversation keeps the title it continued. A file dropped on the card or pasted into it is staged, as the picker stages one, in
  the session's tray over the card, and goes with the first prompt; `@` lists the project's files
  and folders (read again each time the page shows; none on a host) and `/` the commands its
  agent last offered, in the session's own list floated over the card (it hangs from the card's
  top, as wide, and closes on a press elsewhere), walked and taken with the same
  keys, Enter taking a highlighted row before it sends; the session's own rows of `/` (its mode,
  its options) are not offered on the page; a cut tray counts what it left
  out (*N more not shown*) where a session's opens *Show all*, and while the page is locked its
  plates cannot be removed. A first prompt the agent could not take, or held for an agent that
  never came up, comes back with its files into that session's composer. What is written, staged and
  picked is kept per project while the person is elsewhere. Send
  cuts the worktree first when one is asked for (*Making worktree <branch>…* meanwhile; a
  failure stays under the card in the danger ink, the words kept), then starts the session in
  the place picked, run by the agent picked, off screen, the words its first prompt: the page
  says *Starting <agent>…*, the words locked, until the agent is up, then shows the session if the
  person still stands on the page (else it waits on the rail as any session does) and empties the
  draft. An agent that never comes up leaves no session: the page says why under the card, the
  words kept, a host's or an offloaded project's session as one here, over the host's attach.
  Then, in one column at every width, the box *Past conversations* with its count, its rows the
  overview's (age, title, then items and agent at the edge, led by *Continued from <title>* for
  one that continued another; the items and agent are shown whole or not at all, dropped where the
  row cannot leave the title its least width (its own whole width, or about twenty characters for
  a longer one) and, for one that continued another, beside it the words *Continued from* whole,
  or, where more, the room that keeps the title its least once what it continued takes its share
  of up to two fifths of the row (so beside a long title they go somewhat sooner); what it
  continued is itself dropped, whole, where it and the title's least do not both fit; the title is
  cut on an ellipsis in whatever room it has and says itself whole in its tooltip; then a `⋯` on
  hover holding *Resume*, on a page whose sessions run here *Continue in a new session…*, and
  *Delete…*, the same on a right-click), capped, its wait and empty lines inside it:
  every one of the project, in whichever of its folders it ran, and one that ran in a folder it
  no longer holds (a worktree since removed) has its *Resume* say the folder is gone; under
  it, for a project on this machine, the box *Worktrees* with the count of those its project
  records: a row each (its branch, under it its folder and *N sessions* running there, or
  *Removing…* while a removal is judged or runs, at its end *New session*, which picks it under *Start in*, and a `⋯` holding
  *Remove worktree…* in the danger ink, gone while removing), one git no longer lists reading
  *Missing* with *Forget* in their place, then each checkout git lists that holds the project's folder and no
  project records, *Not in this project*, with *Add to this project*; capped at 20 with *N more not
  shown*, *No worktrees* at none, *Reading git's worktrees…* while git is read and *git's
  worktrees could not be read: <why>* when it fails, the recorded rows drawn either way (a folder
  outside git that records none shows no box); an offloaded project folder's box is as a local
  one's, its worktrees running here or on their own; then *New
  worktree…* (refused on a folder that is no repository whose sessions run here). *Remove worktree…* asks *Remove worktree <branch>?*,
  saying the folder is deleted and whether its branch goes with it (merged, unless git keeps it)
  or is kept, and
  refuses while the checkout has uncommitted files, something of onehand's (a session, a shell,
  an unsaved file) or a process uses it, another project has a folder in it, or a task keeps it as
  its worktree, listing each; judged again when answered, a toast says
  what was removed and what was kept. What the project is set to is in Settings' *Projects*.
  The page scrolls as one.
- The *Builds* chip, in a project page's head before *Run check*, is drawn for a project on this
  machine that builds on at least one Linux host, and only when this machine runs Linux: a
  picker at the head's control size reading *Builds: This machine*, *Builds: <host>*, *Builds:
  This machine (hosts off)* while builds on hosts are off for the machine, or *Builds: This
  machine (<host> not answering)* in the warning ink after a routed run found the picked host not answering, until
  one reaches it again. Its menu: the label *Builds*, *This machine* and each Linux build host
  up to 20, then *<n> more not shown*, the pick checked (while the switch is off too); a separator; *Build on hosts*, checked while
  on, which turns the machine's switch. A pick refused, or a switch the file would not take,
  is said in a toast, the switch put back. The palette's command *Toggle builds on hosts*
  turns the same switch.
- A project on a host shows the same head, its path written `<host>:<path>` (never shortened to
  `~/`), its git line once read over a live attach (none while a local project on the same path
  is in the workspace), and *Refresh* (a quiet icon) in the head; its composer's *Start in*
  offers its folder alone; under it one box,
  *Sessions on <host>* with its count, in place of *Past conversations*, and neither *Tasks*,
  *Schedules*, which are this machine's: a row per session the host keeps in that
  folder, newest first (its agent, then *started 3m ago* or *started just now*, and *running*, in
  the running ink while mid-turn, or *ended* at the edge), a press attaching to it in the pane, or
  showing the session already attached to it there, and a `⋯` on hover, its right-click the same:
  *Attach*, then, unless it ended, *End on <host>…* in the danger ink; capped at 50 with *N more on this host*.
  *Attaching to <host>…* with a spinner while it waits; *No sessions on <host> for this folder
  yet* at none; a failure says why as a status line in the danger ink with *Try again*
  (secondary) beside it; a host on another service build with sessions mid-turn says *Waiting for N
  sessions on <host> to finish before restarting its host service onto this build* as a status
  line in the muted ink with *Restart now* (secondary) beside it, and lists again once it is
  done (*Attaching to <host>…* meanwhile); a host found out of reach while it waits ends the wait
  on the failure, with *Try again*. A host that cannot be attached shows the list kept on this
  machine, through the same rows and cap: a muted status line *Not connected to <host>* (with *;
  trying again* while that is so), the failure's words under it in the muted ink, and *Try again*
  (secondary) beside them; with nothing kept for the folder the box says *No sessions kept on this
  machine for this folder*. Its composer's *Cards* chip, once the host has said it over a live
  attach, is the host's switch for the folder: *Cards, this folder on <host>*, its two rows
  *Manual* and *Bypass* each with its line as on this machine, and while *Bypass* the strip's cost
  line reads *The host answers every card itself: an agent can do anything the host's user can on
  <host>, git push and deleting files included*. The rail marks it neither on nor off.
- An offloaded project shows a local project's head, its path this machine's, with *Refresh*
  in it; its composer's *Start in* offers its folder alone; under it *Sessions on <host>* as on a host project, for the sessions in
  its mirror; then *Past conversations*, those it had here before it went, which open readable;
  then the box *On <host>*: where the code is (*The code is here; it goes to <host> with the next
  prompt*, *<host> has this project's code until its sessions finish; edits are off meanwhile*,
  *Sending the code to <host>…*, *Bringing the code back from <host>…*, or, in the warning ink,
  *<host> keeps the code until bringing it back is settled*), *Last moved <when>* under it in the
  muted ink, and a move that failed in the danger ink; under it, while a copy back stands stopped,
  the box *Bringing the code back stopped*: *These changed on this machine while <host> held the
  code:*, then what changed, a line each, files first and then refs in words (*HEAD*, *Branch
  <name>*, *Tag <name>*, *What is staged*, *The repository's settings*), at most 50 (*N more not
  shown*), then *Check again* and *Take the host's code…* (both secondary, refusing while the
  code moves; *Check again* spins while it checks). *Take the host's code…* asks *Take <host>'s
  code over these changes?*, naming the backup folder, and toasts where the backup is; then
  its composer's *Cards* chip is the host's switch for its mirror, as on a host project. No check command. On a branch the box *On <host>* reads instead *Sessions on <host>
  work on onehand/<host>; this folder stays yours*, then, once counted, *onehand/<host> has N
  commits this branch does not* (or *has nothing this branch does not*), a failure in the danger
  ink, *Update host from laptop* (secondary, spinning while it runs, refusing while the branch is
  fetched), and under it in the muted ink *Merges this folder's last commit into onehand/<host>;
  what is not committed stays here*; no stopped box.
- The offload form, from *Offload to a host…*: the title *Offload <project> to a host*, a switch
  *Into this folder* / *On a branch* (the first by default), a muted line saying what the picked
  way does (its new sessions on the host, its files, terminal and git here, its open sessions
  closed; and either the code coming back into the folder when the host's sessions finish, edits
  waiting meanwhile, or the branch it works on, named from *Host*, started from the last commit,
  fetched here for the person to merge), *Host* with the
  menu of hosts beside it, as the host project form's; *Cancel* and *Offload*, which refuses until
  a host is named and while a session here is mid-turn (*Wait for N sessions here to finish*), and
  reads *Sending <project> to <host>…* while the code goes. What failed stands under *Host* in the
  danger ink.
- A prompt to a session of an offloaded project while this machine holds the code waits in the
  composer while the code goes up: the transcript says *Sending the code to <host>…*, *Send*
  refuses with the same words, and the prompt goes once the host holds the code. A failure is a
  toast, *Sending the code to the host failed*, the prompt left in the composer.
- *Workspace overview* shows, under its head (*Overview*), across all projects, the boxes *Waiting
  on you* (sessions waiting, failed, finished or lost) and *Working*, each session's row its mark,
  its title beside it, then its project and state at the end; then *Projects*, a box, its heading
  inside, holding a grid of tiles that fill only under the pointer (not drawn without projects), then the
  boxes *Recent conversations* and *Open issues* (its project picker kept while the page is left),
  each conversation and each project's issues listed once however many rows the project has.
  The head stays in place; the boxes scroll under it as one.
- *Schedules*: a head (*Schedules*, with how many are on and off), the project picker at the end
  of the row under it, as Tasks', the two kept in place; then one box, *Schedules*, with its count: a row per schedule as a task's
  row, parted by hairlines, its name over when it runs (in words where a quick choice says it,
  else the expression; one that does not parse in the warning ink), its project and when it runs
  next (or *off*), then what its last look said in the warning ink; its switch at the row's end,
  its tooltip saying what a press does. Capped, saying how many more. *Reading the schedules…*
  before the first read; a read that failed says why in the warning ink; *No schedules yet, kept
  in* the path in the code face, or *No schedules match* while a project is picked. Read again
  every minute, its next times with it. The page takes the keys while it shows. *+ New schedule* is
  its primary (refusing with no project). A row's text opens the schedule in the form.
- *A schedule's form*, in place of the list, under a trail (*Schedules* to go back, Esc too, asking first
  while it holds changes, › the schedule's name): a head (the name, *New schedule* until named; when it runs and its
  project; ⋯ with *Delete…* for one saved, *Cancel*, *Save* the primary, refusing with the first
  problem); then *Name*, *Project* (a picker) and *On*; *What it starts* (a switch: *A session with
  a prompt*, its *Prompt*, or *A workflow on a brief*, its *Workflow* picker, *Title* and *Brief*,
  each kind keeping what was typed); *The agent* (*Agent*, *The first agent* by default; *Mode* and
  each setting the agent offers as a row of choices, *Agent's own* first, *Check the agent* while
  nothing is known); *Tools* (a switch per tool, *None given* at none; *Labels*); *When* (the quick
  choices in one track, *Every N hours*, *Every day*, *On weekdays*, *Every week*, *Expression…*,
  the fields each takes, the expression in the code face and the next three times, or why it does
  not parse in the warning ink; *When it was missed* and *When the last run is still going*, each
  a switch). Problems in a bar along the page's foot, none on a new form nobody has changed.
- *Board* (a project's, from its dots menu and the link on its project page): a head (*Board*, then
  the project and *team of N*, *Edit columns* at its end, opening the project's settings); columns
  of one width side by side: *Backlog*, the board's own columns in their order, *Done*. They scroll
  sideways (a wheel over the gaps or the heads, or the scrollbar along the foot), and each column
  scrolls on its own, as tall as the page at most. Each draws 50 rows and says *N more not shown*.
  A column's head is its name, then how many it holds, muted (*n of <limit>* when it holds a
  limit), with a `⋯` holding *Edit column…* and, on a workflow column whose workflow is on offer,
  *Edit workflow*. A workflow gone, or one a board cannot run, is said by the column's rows, or, in
  an empty column, by its note in the warning ink in place of *Nothing here*. A row is an issue's (its title over `#N · <age>` in a person's column, or
  over what it waits on in a workflow column: *Waiting for Start*, *Waiting for a team place*,
  *Starting*, *Done here*, *Waiting for room in <column>*, *Did not start* in the warning ink, or
  why its column cannot start it, *Its workflow, <id>, is gone*, in the warning ink), or a
  task's once a task works it (its title over the Tasks page's words for it, opening it when
  pressed). A row waiting on a person draws its one act as a button beside its `⋯`: *Start*, *Move to
  <column>*, *Move to Done*. Its `⋯` and right-click offer, in order, *Show task* and the Tasks page's
  acts but *Dismiss* (with a task), *Show issue*, that act, *Move to <next>*, *Move back to <previous>*, *Move to
  Done*, *Move to <column>* for each other, *Move up*, *Move down*, then *Back to Backlog* and *Remove from
  board*, the last in the danger ink; while its task works the moves are listed refusing,
  and one into a full column refuses. The Backlog holds the issues a person added, in their order, each
  its issue's row (its title over `#N`), even when its entry keeps a task; its head ends in *Add
  issue…*, a short ghost button opening a menu of the project's open issues not on the board (`#N`
  in a slot of one width, and the title, cut to the menu's width, whole in its tooltip), 50 at
  most, then *N more: add them from the issue*, or *No open issue to add*; while the issues are
  read, or could not be, it refuses, saying why in its tooltip, and a line along the page's foot
  says how the read stands (*Reading the issues…*, or why the file could not be read, in
  the danger ink) while rows show `#N` for their titles. Picking one adds it last. An empty Backlog
  says *No issues yet*. A Backlog row's `⋯` offers *Show
  issue*, *Move to <first column>*, *Move up*, *Move down*, then *Remove from board* in the
  danger ink; a Done row's offers *Show task* (with a task), *Show issue*, then *Back to Backlog*
  and *Remove from board*. *Show issue* shows the issue in the Workbench's Issues mode. Every row
  drags, its title following the pointer, but one whose task works and those of Done: onto a row it lands just before
  that row, onto a column elsewhere last, onto the Backlog back there (before the row it lands on,
  else last, its task kept), onto Done into Done.
  Where it would land is marked while it is held: a line in the `ring` ink along the top of the
  row it would land before, or under a column's last row where a drop puts it last (not past the column's cap, where the
  last row drawn is not its last); none where a
  drop there would leave the issue where it is. A column or the Backlog with no rows, and Done, fill
  with the hover step instead. Held near the board's left or right edge, within it, it scrolls the
  board that way until it leaves the edge or the board ends. A refused
  drop says why in a notification. Empty columns say so (*Nothing here*, *Nothing done yet*); a board on a host says
  why instead of its columns, and a project with none, *This project has no board*.
- *Tasks*: a head (*Tasks*), the project picker at the end of the row under it, the two kept in
  place; then four boxes two by two,
  *Needs attention*, *Running*, *Queued*, *Finished*, each with a count, an empty line and a cap,
  its rows parted by hairlines; with no task in any of them (and none removed), *No tasks yet*, or
  *No tasks match* while a project is picked, centred in their place. A row is the title
  over workflow, step or outcome and project, its actions by state (*Open session*, *Stop*,
  *Resume*, *Retry…*, *Dismiss*) in a `⋯` on hover and on a right-click, under *Needs attention*
  also drawn as buttons beside it; its text opens the task's detail, a page of its own at the
  prose width: a trail, the title over its line of facts (the issue it works, by its forge's reference
  where its brief closes one there, else `#N`, a link showing the issue in the Workbench's Issues
  mode, or saying in a notification why it cannot: *Its project is not in this window*, *Issue
  <the link's words> is not kept here any more*; then after a `·` the row's, a board task's
  between runs led by *on the board at <column>*, wrapping beside the issue); then *Awaiting
  approval* or *Out of time* in a page's box, its mark and title in the warning ink, *Way out*
  (core's `way_out`: on an ended task, and on a done one that opened a pull request, drawn while
  core says something or a pull request was read; what it says, then the pull request in one line,
  `pull_request_said`, a link opening it, cut at the card with its words whole on hover, its place
  kept while it is read; then *Retry with current settings…* or, after a read that failed,
  *Refresh*), and the runs on a vertical stepper: the last run's box titled *Run N*, or *Run N ·
  <column>* for a run a board started in a column, then *Earlier runs*, each row led by the same
  label.
- *Issues*, a list page (`docs/ui-patterns.md`, *List pages*): a head (*Issues*, then *Refresh*
  and *New issue*, its primary, at the end); the row under it (the search, then *Open* and
  *Closed* as choices, each its count in a badge after its word, and on their line the state
  picker (narrowing *Open* only, refusing under *Closed* as on the Issues tab); then pickers
  for project and label and *Clear filters* at the row's end, wrapping once under the
  choices when narrow), the two kept in place;
  the rows a table under a head naming each column (*Issue*, *Title*, *Labels*, *Project*,
  *Updated*) in the meta ink, drawn only while there are rows;
  a row is its state mark (open in the success ink, closed in the closed ink, the state's name,
  *Ready* or *Dropped*, in its tooltip and accessible name), reference, title,
  priority, the work's mark (the Issues tab's marks and words, standing alone after the priority
  with no `·`) and note, then its labels, project and age in slots at the end, the labels and project
  dropped first; *Showing N of M open issues* at the foot. *Reading the issues…* until the first
  read lands; *Refresh* spins while it reads. *No issues yet* or *No issues match* when empty.
- *Workflows*: a column page as wide as boxes side by side, holding the workflows as cards. Its
  head reads *Workflows*, how many under it, *+ New workflow*, its one primary, and a ⋯ holding *Import…*;
  under it a search, matching a workflow's name and description, kept while the page is left; the
  two kept in place, the cards scrolling under them.
  The cards stand under *Yours* (the person's own) and *Built in* (the shipped), four to a row
  while the page holds them and fewer as it narrows, down to one. A card is a box: the
  workflow's name, its description cut at two lines, a short mark per step in its kind's ink (an
  agent's turn the primary ink, a command muted, an approval warning, what goes to the forge success),
  and a foot with where it works and how many steps, *Run…* and a ⋯ (*Duplicate* and *Export…*
  on any that reads, *Delete…* on the person's own). An unreadable one names its file and says
  *Cannot be read: …* in the warning ink, its ⋯ holding *Delete…* alone. Hover raises a card's
  edge and never fills it; the keyboard rings it, and Enter opens it, as pressing its body does.
  *Run…*, *Export…* and *Delete…* act from the card; *Duplicate* opens the copy. The grid is
  capped and says so; while the search narrows it, *Showing N of M workflows*, or *No workflows
  match*.

  A card opens its workflow on a page of its own: a trail (*Workflows*, back, › its name) over its head (its name, how
  many steps and where it works under it, *Run…*, which refuses until it is saved, a ⋯ with
  *Duplicate*, *Export…* and *Delete…*, then *Cancel* and *Save*, the head's primary, which
  refuses with the first problem and spins while it writes), then three columns parted by hairlines, each scrolling
  apart. The first holds the workflow's own fields: *About* (name and description), *How it runs*
  (where it works, a picker naming the choice over a menu of both; misses allowed; timeout), each
  pair of fields stacking where the column cannot hold both, then what a prompt may use. The second holds *Steps*, in a box, as it decides what a run does: its count and
  *Add step* with its menu of kinds on its title row, then the steps down a rail. A step reads
  as a numbered dot on a rail that joins it to the next (the open one's dot filled), then its
  name, its kind, where its failure goes back to (*on failure ↑ N*), and its first problem; its
  line's ⋯ moves or removes it. The third holds the one step open, its line marked as picked:
  its head names it (*Step N · its name*, its kind) and steps to the one before or after (↑ and
  ↓ too, never while a field holds the caret) or closes it (Esc closes it before the editor);
  then its kind, id and label on one line, then its kind's fields (an agent step's prompt
  growing with what is written, *Write larger…* under it opening it in a dialog the width of a
  page, with what a prompt may use, *Cancel* and *Use prompt*). With none open it says *Pick a step to
  change it*. Where the three do not fit, the first two stack into one column; where two do not
  either, the steps stand alone and an open step takes their place under *Steps* (back). Going
  back to the cards over unsaved changes asks first. Along the page's foot, the whole width,
  stands what the editor has to tell: the problems (a name clash among them), each a line, on the
  danger tint led by the warning mark, from the first change on; or, on a shipped workflow, *Built
  in, read-only: duplicate it to change it* on the primary's tint led by the info mark. A shipped
  workflow opens read-only, *Duplicate to edit* its primary, with no *Save* or *Cancel*; an
  unreadable file of the person's own opens why, with *Delete…*.

## Settings

Settings is a page named in its own head, as the workspace pages are, over a nav column with
Appearance, Workspace, Agents, Hosts, Projects, Connections and Shortcuts (rows as the rail's page rows, a
step under a list row), and beside
it the sub-page, untitled (its nav row names it), opening on its scope as a badge and a hint, its
groups in the library's setting-page shape: each a box with an edge, its semibold heading and the
line about it at the top inside. The nav and the sub-page stand side by side only while the room
under the head holds the nav beside a readable page; else one at a time: the nav alone, the room's
whole width, and a row picked there, or a way in that opens a sub-page (*Project settings…*, *Open
the agent settings*), shows the sub-page alone under *Settings* (back) and its name. Back shows the
nav again, the same row picked and the keyboard on Settings; Esc does neither. Every button there is secondary:
Settings holds no primary. The Appearance page, its scope *App*, holds the theme's track
(*System*, *Light*, *Dark*) and *Reduce motion*. The Projects page, its scope *Project*, shows one project of the
window whose sessions run here, a worker's row aside: *Project*, a menu of them (capped at 50,
*N more not shown*), the one last picked while the window still has it, else the first; then one
box with its *Check command* field, *Build hosts* (one row per host the project builds on, at
most 20, its name over what a build brings back and, when it names one, the folder that lands
under, *target/release/app, into out/linux*, or *Brings nothing back*; an edit mark and
*Remove…*, which asks *Stop building on <host>?*; *No build hosts* with none; then *Add build
host…*: a dialog, *Host* with the menu of declared hosts, *Artifacts*, one path a line, and
*Into*; *Cancel*, then *Add* or *Save*, and what refuses it is said in the form) and *Worktree
folder* (the folder new worktrees go in, or *Beside the repository*, with *Change…* and, while
one is set, *Beside the repository*). Under *Build hosts*, *Routed commands*, headed *What an
agent's build runs on the build host, and what comes back*: one row per command, at most 20 and
*N more not shown* past them, its words over what it brings back, the paths joined with `, `, or
*Brings nothing back*; an edit mark and *Remove…*, which asks *Stop routing <words>?*; *No routed
commands* with none; then *Add routed command…*: a dialog, *Add a routed command to <project>*
(*A routed command of <project>* for an edit), led by *Suggested:* and the commands the
project's folder offers and it does not route yet, each a link that fills *Command* (`Cargo.toml`
offers *cargo build*, *cargo test* and *cargo clippy*; a `*.sln` or `*.csproj`, *dotnet build* and
*dotnet test*); *Command*, *Artifacts*, one path a line; *Cancel*, then *Add* or *Save*, and what
refuses it, the drive's words included, is said in the form. A second box, *Board*. With no board,
*Workflow*: a menu of the library's workflows (capped as the Tasks page's menus are, *N more not
shown*); picking one makes a board of To do and a column running it, a workflow a board cannot run
refused with its reason under the menu and nothing made. With a board, *Columns*, headed
*Backlog comes first and Done last; issues move left to right*: a row per column, at most 20 and
*N more not shown* past them, its name over who works it (*A person*, *Runs <workflow>*) and,
joined by ` · `, *starts on a press*, *moves on by a person*, *holds N* where they apply; at its end
*Move up* and *Move down* (refusing at the ends), an edit mark, *Edit workflow* on a workflow
column whose workflow is on offer, and *Remove* in the danger ink, refusing with *Move its N
issues out first* while it holds issues and removing an empty one without asking; then *Add
column…*. *Add column…* and the edit mark open the column dialog (*Add a column to <project>*,
*A column of <project>* for an edit): *Name*, *Work* (*A person*, *A workflow*), *Workflow*, a
menu, with a workflow, *Starts* (*When it enters*, *When Start is pressed*) with a workflow,
*Moves on* (*By itself*, *A person moves it*), *Limit*, empty for none; what refuses it above the
footer in the danger ink; *Cancel*, then *Add* or *Save*. Then *Team*, a track of 1 to 8 with
*Tasks working at once. Lowering it stops none: no more start until fewer than N run* under its
title, and *Remove the
board…* in the danger ink, which asks first. A board this build cannot read shows why, alone: it is
never written over, nor taken away. With no such project it
says *No project here runs on this machine*. A project's dots menu, on the rail and over its page, offers *Project
settings…* after *Copy project path* for such a project, opening this page on it. Under the
Agents page's rows, each built-in agent installed on the
machine with no entry of its own gets a line, *<agent> is on this machine*, with *Add* at its end,
then *Add agent…*; the first row carries the *Default* badge. *Add agent…* and a row's edit mark
open the agent form as a dialog (*Kind*, *Name*, *Command* and *Arguments* for another agent,
*Environment*; *Cancel*, then *Add* or *Save*), which a close drops. An entry naming a preset
this build does not know shows its `preset` line, *Not supported by this build of onehand* under it,
and only *Delete…*. The Workspace page holds, in its first group, the workspace's *Name* and its
*Storage folder*: the folder onehand keeps it in, in mono, shown so it can be found for a backup
and never chosen; then *Other workspaces* with *New workspace…*; and last *Delete workspace*, its button in the
danger ink, asking before it closes the window and removes the workspace; its projects, and their
issues, stay kept.
The Hosts page lists each declared host, at most 50 and then *N more not shown*: its name; under
it its system (*Linux x86_64*) and, once checked, what the check found, the two programs a build
needs by name and each toolchain with its version (*git, tar, cargo 1.99.1*), or *Checking…* while
one runs; then, in the muted ink, *Builds only* on a host that runs no sessions, a Windows one or a Linux
one of another architecture, and *Builds only; nothing builds on it yet* on a system this build
does not know; then, in the warning ink, what is wrong: why its check failed, *git is not installed*,
or for a host sessions run on the rail's own *Not connected to <host>* or *<host> was attached
from another machine*; and last *Used by <projects>*. Each row ends with *Check*, and a declared
one with *Remove…* in the danger ink, which asks *Remove <host>?* and refuses, saying which, while
a project uses the host. A host a project names that nobody declared carries the *Not declared*
badge and only *Check*. With none, *No hosts yet*. Under the list a group, *Add a host*: one field
(*An alias from your SSH config, or user@machine*), the menu of SSH aliases not yet declared, and
*Add*, which refuses with *Name the host* or *<host> is already declared*; the field empties at
the press and the line under it says *Checking <host>…*, then, should the check fail, *<host> was
not added: …* in the danger ink.
The Connections page lists each connector and who it acts as, with *Check again*, then an
*Outside control* group: what a program may and may never do, the socket's path in mono, and one
switch; then a *Telegram* group: its switch, *Let a Telegram bot reach onehand*; what the bridge
is doing (*Off*, *No bot token*, *Connecting…* and, while it retries, why, *Connected as
<bot>*, or *Stopped: …* with *Try again*), in the muted ink at rest and the warning ink when it
needs the person; *Token*: *Read from $<variable>* when the environment holds it, else *Saved in*
its file's path in mono with *Replace…* and *Delete…* (asking *Delete the bot token?*), else a
masked field and *Save*, with *Cancel* back to the saved one while replacing it, what was typed
kept until it is written and a write that failed said under it in the warning ink; *Allowed
chats*, at most 50 and *N more not shown*, a group's id marked *(group)*, each with *Remove*, or
*No chat is allowed yet; the bot answers nobody*, then a field and *Add*, which refuses with *A
chat id is a number* or *<id> is already allowed* and keeps an id as Telegram writes it; and,
while the bridge runs and a chat wrote and was ignored, *Ignored: messaged the bot and got no
answer*, the last five, each *<who> · <chat id>* with *Allow*, a group's row saying *Allow lets
member <id> in too*, and *N older not kept* once more wrote. A field's *Save*, *Add* and
*Cancel* take the field's height. A token saved or deleted starts the bridge again and keeps
what each chat pointed at and followed.
The Shortcuts page lists the window's commands first, then a group for each place the rest work
in (the rail's list, a page, a card, the composer), in the keymap's order, and last the terminal's
fixed keys; a group says where its commands work, and a row says so only where it differs.

## Persistence

The layout is saved as `PanelLayout`'s five fields alone: the Workbench's dragged width and
whether it is open, the terminal's height and whether it is open, and the rail's width; never as
the library's `DockAreaState`. The terminal's shell list keeps its fixed width and saves nothing.
