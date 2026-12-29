# DESIGN.md: onehand UI contract

The whole-app UI contract: the principles every view follows, the window's regions, the
transcript, and the visual rules every screen is drawn with. `docs/ui-patterns.md` holds the
patterns every screen repeats; a feature's own document its screens' detail. It binds at the level
written here; below it, the code and its tests decide.

Its values (each size, each colour) are the code's, written once and listed by the size census;
they change only when the owner asks. A departure from a rule is a bug, put right or recorded in
`docs/known-gaps.md` with its reason in the change that makes it.

## How a rule reads

Each rule has an id that is never reused: `T` tokens and type, `C` controls and icons, `K`
containers and composition, `L` layout under strain, `S` states and feedback, `W` keys and words.
`T` and `C` are here; the rest are in `docs/ui-patterns.md`, and `C-16` to `C-22`, on control
sizes and shared parts, stand there.

- **When** names the situation, never a screen. What only one screen can meet is written in the
  feature's own document where it has one, otherwise in `docs/screens.md`.
- **Then** is what to do. A table under a rule's title is part of its *Then*.
- **Unless** is the rule's own exception. There are no others.
- **Checked by** names what holds the rule, the strongest that can: **api** (only an
  `onehand_ui` builder can draw it; its tests hold it), **lint** (`clippy.toml`), **guard** (a
  source scan in `crates/app/src/guards/`, which sees only the spelling it looks for), **test**,
  **look** (the owner opens the changed view from the author's handover; until then the rule is
  unchecked, not passed), **owner** (taste, settled in the running app first), **review** (a
  reviewer who did not write the change, from the diff).

A rule's id stays out of the code (guard `code_carries_no_rule_id`); the rules point at the
tests, never the reverse. Where no rule decides, the same-role part
already in the app does (*Principles*, 4); where there is none, ask the owner.

## Principles

1. **The conversation is the centre while a session shows**, the only region that flexes. Docks
   start closed and open on demand. Beside the Workbench it keeps a minimum, times its zoom; too
   narrow for both, the Workbench takes the area under *← Conversation*, which steps it aside.
   Pages take the agent pane and put the docks away; a page opens over a session only when picked.
2. **Content leads; navigation recedes.** Neutral surfaces carry the layout; hue is for meaning
   only ([`T-20`](#t-20-a-hue-on-screen-means-something)). Attention is earned: the signals that call
   for the person (a state's hue, a count or badge of what waits, a dot, weight past what the role
   takes) mark only what needs them or has just changed, so a view at rest is calm. Hierarchy and
   identity are not attention: a heading keeps its weight, a list its muted count, a label its
   kind's hue. Nor is a mode switched on: the control that switches it may carry a state's hue on
   its own mark while the mode is on, and nowhere else. Every colour is a theme token, legible on
   its actual surface in both modes.
3. **Mono for machines, sans for people.** Code, paths, terminal output and diffs use
   `mono_font_family`; anything a person wrote uses the default family.
4. **Same role, same treatment.** Across app and feature crates, equivalent rows, headers and
   controls share size, spacing, corners and states.
5. **Say nothing twice.** A fact already on screen near what it describes is not repeated in a
   badge, a bar or a title.
6. **Bounded, and say so.** Every list has a named cap, and when the cap cuts something off, the
   screen says how many were left out.
7. **Calm and immediate.** What a person changes shows at once; the work behind it follows.
   Nothing moves for show: the motions are a `Spinner` on work still running and, in the
   transcript, the band crossing the words of what runs, beside what `onehand_ui`'s own overlays
   and controls do ([`C-10`](#c-10-a-parts-own-marks-are-its-builders)), and they stand still when the person asks for less motion.
   `docs/ui-patterns.md` (*Immediate feedback*, *Motion*) holds how.

## Layout

Code: `crates/app/src/shell.rs`, `crates/app/src/shell/render.rs`, `crates/app/src/shell/frame.rs`, `crates/app/src/shell/workbench_slot.rs`, `crates/core/src/config/workspace.rs`

One window hosts one workspace. The title bar and the rail stand on the window's fill, unboxed.
Every other region is a box of its own on that fill ([`T-15`](#t-15-regions-part-by-the-gap)): the agent pane and the Workbench side
by side, the Workbench the right half of a split in the dock's centre, and under both,
across their whole width, the terminal, the bottom dock. The diagram is plain ASCII and
box-drawing, so it stays aligned in any mono font.

```
┌────────────────────────────────────────────────────────────────────────────────────┐
│ rail W Workspace v            [ Search sessions ^K ]           term wb set  _ [] x │
│ + New session ^N ┌────────────────────────────┐ ┌────────────────────────────────┐ │
│ Tasks         2  │ Title (...)     past close │ │ Editor Markdown ...   max hide │ │
│ Issues           │ workflow > step >     Stop │ │ open file v               tree │ │
│ Workflows        │                            │ │                                │ │
│ Schedules        │                            │ │                                │ │
│                  │        agent pane          │ │           Workbench            │ │
│ Sessions  Q 2 v  │      (centre, flexes)      │ │     (beside the agent pane)    │ │
│ ──────────────── │                            │ │                                │ │
│ v project  main  │ ┌──────── composer ──────┐ │ │                                │ │
│   o session      │ │ +  Fast  model    Send │ │ │  open file              tree   │ │
│     Idle . agent │ └────────────────────────┘ │ │                                │ │
│ + Add project... │   branch             mode  │ │                                │ │
│                  └────────────────────────────┘ └────────────────────────────────┘ │
│                  ┌───────────────────────────────────────────────────────────────┐ │
│                  │ shell 1                                          +  max hide  │ │
│                  │ terminal (bottom dock, under both boxes)       shell 1        │ │
│                  │                                                 shell 2       │ │
│                  └───────────────────────────────────────────────────────────────┘ │
└────────────────────────────────────────────────────────────────────────────────────┘
```

The regions, and nothing else; what each holds, in what order, and where it leads is
`docs/screens.md`'s, or a feature's own document's for its page:

- **Title bar**: the rail's toggle, the workspace's name and its menu, the palette over sessions,
  projects and commands (centred, standing still whatever the name), the terminal's, the
  Workbench's and Settings' toggles, and the window's own controls where the app decorates it.
  The window draws no menus of its own: every command is the keymap's.
- **Rail**: app chrome outside the dock, so a layout restore cannot lose it; from *New session*
  through the pages to the sessions. Hidden, it is gone, never an icon column. The tree's order
  is the person's, by dragging; pinned projects stay on top, and a session never leaves its
  project.
- **Agent pane header**: the conversation's name, its menu and the session's controls, a worker's
  standing among them; chrome alone over a page that names itself in its head.
- **Step strip**: a run's steps under the header, while it drives the session on screen.
- **Empty session**: *What are we building?* over the composer, both centred, while a connected
  session holds nothing; the first item puts the composer at the foot.
- **Composer**: the input surface under the transcript, and what waits pinned above it. Nothing is
  ever added inside it: a refusal is *Send*'s tooltip, a failure a toast.
- **Docks**: the Workbench beside the agent pane and the terminal under both, each a box opening
  on its bar. The terminal never takes the conversation's readable height; maximizing the
  Workbench takes the conversation's room alone. Hiding a dock keeps its buffers and processes.
- **Pages without a session**: a project's page, Tasks, Issues, Workflows, Schedules and
  a project's board. Issues is the one list page. Column pages: Tasks, Workflows' cards and
  Schedules at `PAGE_WIDE`; a project's page, a task and an issue read in full at `PAGE_PROSE`. Two pages are neither and keep a layout of their own: a
  project's board, its columns side by side, scrolling sideways, each column scrolling its own
  rows (`docs/board.md`); and a workflow opened from its card, three columns of its own that
  stack where they do not fit (`docs/workflows.md`).
- **Settings**: a page of its own, a nav column beside the sub-page it shows while there is room,
  else one at a time. It holds no primary.
- **Persistence**: the layout saves `PanelLayout` alone, never the dock's own state; the
  terminal's shell list saves nothing.
- **Nothing else in the title bar, nothing along the window's foot, and no right toolbar.**
  Transient status goes in a toast; modals are `Dialog`s.

## Transcript

Code: `crates/app/src/chat/transcript.rs`, `crates/app/src/chat/transcript/`, `crates/app/src/chat/viewport.rs`, `crates/core/src/chat/model.rs`, `crates/core/src/chat/steps.rs`

- **Two sides.** The user's prompt is a `PromptBubble` at the right edge, the time it was sent
  over it where that is known (its date too on another day), cut at ten lines under a fade with
  *Show all N lines*. Everything the agent produces starts on one shared left axis. Nothing else is
  right-aligned. *Fork from here* opens a new session holding the transcript up to that prompt; the
  original stays and files are not rolled back.
- **What was said stands out** ([`T-04`](#t-04-neutral-text-takes-one-of-four-inks-by-role)): prompts, answers and the agent's latest words
  in `said`. Its words turn muted in place, at once, when work follows them, and not for a turn
  being over; an adapter's own warning is muted throughout. Code and tables keep the content ink,
  as does what a subagent says in its float.
- **A centred reading column**, narrowed on small panels; what is wider scrolls inside its well.
  The scrollbar runs on the panel's edge down to the composer.
- **A mark per prompt in the left margin**: the one read is longer, a failed turn's in danger ink.
- **One turn, many blocks**: prose, thoughts, plans, activity clusters (tools only), commands,
  diffs, a subagent's line, answered permissions and questions (a line each, a run of them sharing
  one hairline edge), notices (a remark is a divider: words centred between two hairlines),
  errors, the files the turn changed, and while it runs the running line: a mark that never turns
  (a pulse while the agent works, a bell while it waits on the person, a pen while it writes), its
  clock, *N running*, and what the agent says it is doing. A workflow's steps, a stopped turn and
  onehand's note to a lead about its worker are notices, never prompts; what a note quotes folds
  under it behind *Show details*.
- **Two views of the work**, every window's at once. *Compact*, the default, holds a cycle's work
  (steps, thoughts, the words said on the way) in one block under one line, *Working for 12s*, then
  *Worked for 3m 12s · edited 2 files*, with the answer under it. The block is open while the agent
  works and closes as the answer is in, which stays where it is. It stays open while there is no
  answer, until the next prompt, and for a reader scrolled up or who opened a row in it.
  *Detailed* shows every step in its order. A switch moves nothing the reader opened or was reading.
- **Folding blocks open from one line**, the chevron first, with no box, edge, fill or rule: what
  they hold sits indented under the line's words. What is worked on is open until the agent
  writes on or stops, not closing between two steps, the plan stays open, and a reader's fold wins.
- **An opened block, or cluster in Detailed, is held to a ceiling**, 25rem or half the pane, set in from its line at both
  edges. Its rows fade where more lies past an edge, and its bar shows only while the pointer is
  over it. At its end it follows what arrives; once the reader scrolls up or opens a row in it,
  nothing arriving moves it until they are back at its end: a mark at its foot counts it, *3 new
  rows*, and a press goes there. Its line takes Tab: Enter opens or closes it; the arrows, Page Up
  and Down, Home and End scroll its box, and at the box's end the conversation; Escape goes back to
  the composer. In a block, and in a subagent's float, which scrolls and takes the keys the
  same way, a cluster's rows are the box's own.
- **No more than 200 rows of a box or a float stand at once, and all can be reached**, each step
  of an opened *Read 300 files* being a row of its own. At a cut
  end stands *Show 100 earlier rows*, or *later*, and beside it how many are left out where one
  press does not bring them all. A press on it, or scrolling to within a box's height of that end,
  puts 100 in there and takes 100 out at the other; the row at the reader's top edge does not move,
  nor when a stretch of rows closes and opens again by itself. A held scrollbar thumb moves no
  window until it is let go.
- **A scroll passes two regions at most, the pane and one box.** A wheel moves what is under the
  pointer, and at a cluster's end the next notch moves the pane. A touchpad's or finger's gesture
  stays with the one of the two it began in, its momentum included: a cluster's end stops it. Over
  a cluster it goes along its larger axis alone, and sideways moves only the step's box under it.
  A step's box outside a cluster keeps every scroll over it, at its ends too.
- **What a row opens into is one box, never taller than sixteen lines** (`DETAIL_OPEN_H`): a
  command's output, a read's or search's lines, a file's content, a diff. A command stands on top,
  cut at four lines with *Show all N lines*. The lines scroll inside in both directions, the bars
  on the box's right edge and foot; a command's opens at its end, a read's or search's at its
  start. In an opened cluster the box scrolls sideways alone: it shows ten lines, a command's last
  and any other's first, fading at every cut, and counts the files it does not name. A box holding more than it shows says how many
  lines and offers *Open*, a dialog showing them whole. A new file is its content, numbered, with no sign. Copy floats in the top corner.
  Nothing inside a box grows it.
- **A subagent is one line, read apart in a float.** The line: its mark, name, what it is doing,
  *waiting on you* while its own card waits, or how it ended (*done*, *failed*, *cancelled*,
  *interrupted*), then its steps and time. Pressed, its transcript opens in a float drawn by the
  transcript's own renderer: a head (name, state, steps, time; *n of N* through the turn's
  subagents; a way back from a nested one; Close), its task cut at two lines, and its runs, opened
  at their end while it works. The float reads the pane, never the window: at most three fifths of its height, at its
  top right while it is wide enough, else across it. It is not modal; Escape closes it while it
  holds the keys. While any of the turn's subagents works, a chip in the composer's row counts
  them per standing, most urgent first (waiting on the person, failed, running, done, stopped),
  and opens the float on the most urgent.
- **A turn's changes say each file once**: one line a file (what happened, its path, its counts),
  its chevron opening its diff; several under a head, *N files changed*. A finished turn ends on
  Copy (its whole answer) and how long it took: *Failed after …* or *Stopped after …* where it
  failed, or was stopped or cut short, Copy then handing over the words it broke off in. A turn
  that went on working after its last words has no Copy and says *no final answer*. What the agent
  does by itself after a turn ends on its own, and leaves the turn's where it was.
- **How a turn ended is said, not alarmed.** A cancel, whoever asked, leaves one *Stopped*
  divider, and a step it caught running reads *stopped*, its cluster counting *N stopped*. Only a
  cancel stops a step; anything else ending one unsettled (a lost agent, a turn that moved on)
  fails it. A turn the agent cut short (an output or request limit, a refusal) is the neutral card
  with no alarm: what stopped it and what that means, and after a limit *Continue*, asking the
  agent to carry on, while no prompt has followed. It is still a failed turn to the rail and to
  whatever drives the session. A failed step's *exit N* (or *failed*) is in the danger ink only
  while its turn runs.
- **Errors are calm, and calmer once past.** An error, and the failure a turn ended on, is the
  pinned cards' neutral shell, flat: the alert mark in the danger ink, *Turn failed* where a turn
  ended on it, the words, what it attached folded under *Show details*; a lost agent's names the
  key that restarts it. A failed turn holds until a prompt goes out; a restart does not answer it.
  Once a later prompt moves past, it turns muted, a settled *N failed* drops the danger ink and a
  refusal's badge is neutral. An error that failed no turn (answering a *Stop*, a resume that fell
  back) is past at once.
- **Its rows are lines, not list rows**: as tall as their text, raising their ink under the
  pointer rather than a fill, led by a mark in one slot that names the kind of work in every state
  (nothing moves as it settles), and taking no focus. **What runs is told by its words**, never a
  turning mark: a present-tense verb and what it acts on, *Thinking…*, a cluster's or a plan's
  item in hand, a subagent's doing, each crossed by a narrow band of the foreground ink. A step is
  named by one verb and one path wherever it is named. An opened cluster's line says only what has
  settled (*Working* while nothing has); a pending step reads as running, and one running ten
  seconds shows its clock. A plan's mark never turns: a check once done, a ring for the item in
  hand, a dash for one not begun. A path reads from the project's root, and from `~` outside it.
  One copy control and one show-more control serve every block; a prompt's Copy and *Fork from
  here* show while it is pointed at or a control holds focus.
- **A table keeps its columns readable**: each as wide as its text down to a floor; past that the
  table scrolls sideways in its own track while the wheel stays the conversation's, a bar over its
  foot while the pointer is there or it has just scrolled. Under every
  table, Copy (as Markdown) and *Open*, a dialog showing it whole.
- **The pinned cards** (a permission, a question) share one neutral shell ([`T-12`](#t-12-what-wraps-a-block-of-information-takes-radius_lg)), the tone only in
  the mark and the title. Waiting, they stand on the composer's fill and lift, as wide as it,
  their foot tucked under it, without motion; at most two waiting behind peek over the top as
  slivers, the head saying *1 of N waiting*. The transcript's end clears them as it clears the
  composer. Back in the history the shell is flat on the page's fill. A card is a head, a body that
  scrolls, and the answers at `.short()`, the dismissing one a quiet ghost.
  - A choice is a bare row, a radio or checkbox drawn in ink at its head and its Alt number as a
    `KeyCap`, at least a field's height, in a list scrolling between two hairlines. A typed answer is
    a field under the list, two lines tall at rest and growing (Shift+Enter a newline); it shows
    what an input method is still composing.
  - A permission's command sits in a well. Its answers say their kind, *Allow once*, *Always
    allow*, *Deny*, *Always deny*, the agent's words in the tooltip; the agent's words stand on the
    button only for a kind the protocol does not name, or two answers of one kind. Each footer
    answer shows its key, which reaches the card from anywhere in the conversation.
  - The card holds the one primary while it shows, but for a permission for work that deletes
    (the protocol's `delete` kind): no answer is primary, its grants say their words in the danger
    ink ([`C-09`](#c-09-danger-is-a-word-and-a-fill-only-to-end-or-confirm)), and Enter grants nothing. A question card always ends on *Skip*; one asking a
    single pick-one question answers on the pick, its primary only for a typed answer.

## Type, space and shape

#### T-01 Text takes the size its role takes

| Role | Size |
|---|---|
| Meta, hints, counts, a small label | `.text_xs()`, `muted_foreground` when meta |
| A caption inside a small object, a badge's words | `MICRO_TEXT`, a step under meta |
| Machine text | `CODE_TEXT`, mono |
| Chrome: a panel's rows, boxes, forms and strips, menu rows, a `.tall()` control's words | `CHROME_TEXT`, a step under `text_sm` |
| A control's words (`.short()`) | `.text_xs()` |
| Reading text: the transcript, the composer's field, a document | the chrome size on the reading leading: the transcript's `TEXT`, else `CHROME_TEXT` |
| The transcript's record: activity, thoughts, notices, a card's question | `TEXT_SM`, a step under reading |
| A heading in reading text | another role's size, never its own: `HEADING_TEXT`, `TITLE_TEXT`, then the body's (`doc_heading`) |
| A surface's title: a page's head, a dialog's | `TITLE_TEXT`, a step over chrome |
| The title of one thing read in full (an issue, a task) | `.text_lg()` |
| The empty session's heading, the display size | `.text_xl()` |

- Checked by: test `the_sizes_are_the_listed_ones`; lint for a size no role takes (`.text_sm()`,
  `.text_base()`, `.text_2xl()` and up); review for the role.

#### T-02 Weight says what kind of thing the words are

| Role | Weight |
|---|---|
| What is read: a body, meta, a second line, a control's words, a session's title | regular |
| The name of one thing among its like: a list row's name and the column read down it, a page row, a project's row, a name in a header, a field's title, a badge's words | `font_medium` |
| A group's heading: a box's or card's title, a form group's heading, a section label, the rail's workspace row and *Sessions* head, a transcript card's or notice's title; a search's matched run in a menu row | `font_semibold` |
| A whole surface's title: a page's, a dialog's, one thing read in full, the display heading | `TITLE_WEIGHT`, bold |

- When: a name, a title or a heading has to stand apart from the text around it.
- Then: its role's weight, nothing heavier than a surface's title. Neighbouring levels never
  differ by medium against semibold alone: size, ink or place differs too. Line height is gpui's,
  but `LEADING` for reading text and `LEADING_TIGHT` for a wrapped title.
- Unless: a heading or bold words in reading text keep their renderer's weight.
- Checked by: guard `a_heavy_weight_is_written_in_one_place` (gpui has no bold builder); review.

#### T-03 A row's weight is its kind's, never its being chosen

- When: a navigation row or a tab is the chosen one.
- Then: its fill alone says so ([`T-23`](#t-23-the-chosen-item-stands-on-the-selected-grey)); its weight stays its kind's.
- Checked by: look.

#### T-04 Neutral text takes one of four inks, by role

- When: text stands on a neutral surface (reading surface, dock, rail, floating surface, well).
- Then: `foreground` for content and the current location; `theme::meta_ink` for a detail beside
  a name on its line (folder, number, kind); `muted_foreground`, still readable, for labels,
  counts, hints, placeholders and a row's second line ([`K-03`](docs/ui-patterns.md#k-03-each-part-of-a-row-a-box-or-a-strip-takes-its-ink) says which part takes
  which). A conversation has one more, `said`, a step over content: a prompt, an answer or the
  words standing where one would, and the agent's latest words. No fifth.
- Checked by: tests `the_inks_read_on_every_neutral_surface`, `what_was_said_stands_over_the_content`,
  `the_middle_ink_reads_and_stays_between_the_two_it_divides`; review.

#### T-05 Text on a fill takes the ink paired with that fill

- When: text stands on a fill.
- Then: a button's variant, a badge's tone and `onehand_ui`'s controls set their own; a chosen
  row `chosen_ink`.
- Checked by: tests `the_primary_word_reads_on_the_primary_fill`, `a_tint_reads_on_its_own_fill`.

#### T-06 Text that carries meaning takes its semantic ink

- When: text says a state, names what runs, is code in prose, or is a link.
- Then: `status_ink()`, `info`, `hue_ink` respectively; a link the ink of the words round it,
  underlined.
- Checked by: test `status_ink_is_readable_on_every_surface_it_lands_on`; review.

#### T-07 A quieter ink is a mixed step, never an alpha

- When: text or a mark has to read quieter than its neighbours.
- Then: a step mixed from two tokens (`mix_oklab`), never alpha on it or its container:
  see-through text reads differently on every fill.
- Unless: what a cut draws ([`L-02`](docs/ui-patterns.md#l-02-what-runs-past-its-room-is-cut-and-the-cut-says-so)).
- Checked by: review.

#### T-08 The interface and mono faces ship with the app

- When: text is drawn in either face (*Principles*, 3).
- Then: both ship with the app (`onehand_ui::fonts`), so text looks and centres the same everywhere;
  `[font].monospace` may name another installed mono family.
- Checked by: review.

#### T-09 Space takes one of gpui's steps

- When: a gap, an inset or a padding is set.
- Then: one of `0p5`, `1`, `1p5`, `2`, `3`, `4`, `6`, `8`, picked by the relationship ([`K-05`](docs/ui-patterns.md#k-05-a-gap-follows-the-relationship)), not
  by one screenshot. A named space equals one; `0`, `auto`, `full` and a line's `px` are allowed.
- Unless: geometry that lines up with something else, listed with what in the guard.
- Checked by: guard `a_space_is_on_the_scale`.

#### T-10 A size is in rems, has a name, and is written once

- When: a size the steps lack is needed.
- Then: a named rem constant with its reason in its doc comment, in `onehand_ui::tokens` once a
  second module needs it, else beside its use. Fixed chrome heights stay outside the zoom wrapper.
- Unless: what zoom must not reach is in pixels: a stroke, a shadow, a bound measured against the
  window, an inset cancelling a pixel inset, a grid that zooms on its own (the terminal).
- Checked by: guard `a_size_is_written_once_in_a_constant`; test `the_sizes_are_the_listed_ones`.

#### T-11 What a person presses takes `radius`

- When: a part is pressed, picked or typed in: a control, a field, a menu, rail or tree row, a tab
  and the open tab's fill, a chip, a choosable item's hover or chosen fill.
- Then: `radius`.
- Unless: a part joined to its container's edge takes its corner there; a control's small parts
  keep its half corner ([`C-10`](#c-10-a-parts-own-marks-are-its-builders)).
- Checked by: test `corners_are_four_for_controls_and_six_for_containers`; review.

#### T-12 What wraps a block of information takes `radius_lg`

- When: a part wraps information or several actions: a well, a box on a page (`card_box`), a
  card, the input surface and what is pinned or waiting on it, a popup, a floating panel, a
  dialog, a toast, a settings group, a region's box.
- Then: `radius_lg`.
- Checked by: test `corners_are_four_for_controls_and_six_for_containers`; review.

#### T-13 Only a dot or a status mark is `rounded_full`

- When: a corner is fully rounded.
- Then: the part is a dot or a status mark; another small mark (a letter tile) takes `radius`.
- Checked by: review.

#### T-14 A badge is the shared builder's

- When: a tag stands on its own (a state, a count, *Default*).
- Then: `badge` in the `BadgeTone` that says its meaning, `count_badge`, or `label_badge`, whose
  hue comes from the label. No caller mixes its colours.
- Unless: in a line of meta text a label is its kind's ink (`label_ink`), unframed.
- Checked by: api; review for the tone.

#### T-15 Regions part by the gap

- When: a region of the window is drawn.
- Then: a box in a hairline (`border`) on the window's fill, its own fill a step off it, parted
  from its neighbours and the window's edge by `REGION_GAP`.
- Checked by: tests `the_regions_stand_a_step_apart`, `a_box_stands_apart_from_the_window`; look
  for the hairline and the gap.

#### T-16 Lines part content inside a region

- When: two parts inside one region have to be told apart.
- Then: a 1px `border`: under a strip; down a list's side facing its detail; under a page's head.
  A list page's line over its foot is `faint_rule`, so the edge-to-edge list reads as one
  surface. A box on a page takes `border_strong`; a settings group keeps the hairline.
- Unless: a folding block has no edge (*Transcript*).
- Checked by: review.

## Colour and state

The palette is onehand's own, light and dark under one set of rules. Pairs under WCAG AA are in
`docs/known-gaps.md`; the palette's tests hold each at what it reaches.

#### T-17 A colour is a theme token, read at the call site

- When: anything is given a colour.
- Then: `cx.palette()`'s slot for the role ([`T-21`](#t-21-a-role-takes-its-token)). A step no slot holds is derived from the slots
  in `onehand_ui`'s palette or `onehand_ui::ink`, contrast asserted there, mixed with `mix_oklab`
  so both modes derive it by one rule. A hex literal in a view is a bug: no theme switch reaches it.
- Checked by: lint (colour constructors banned outside the palette); guard
  `a_colour_is_written_in_the_palette_alone`.

#### T-18 The palette is written once

- When: a palette value is added or changed.
- Then: in `onehand_ui`'s `palette` (`crates/ui/src/palette/setup.rs`), which writes every slot
  of both modes, status hues and the ring included; every part reads that one palette.
- Unless: a program's colours are its own: the terminal's sixteen stay VS Code's
  (`onehand_terminal_ui::ansi`). Chart series and label kinds take the palette's base hues (`red`, `blue`...).
- Checked by: test `the_sizes_are_the_listed_ones` (lists every hex slot); owner for the value.

#### T-19 Surfaces are neutral greys, a visible step apart

- When: a surface is filled.
- Then: reading content is the anchor, on the reading surface; the title bar and rail sit a step
  off it on the window's fill. Dark: the reading surface is the deepest, a charcoal clear of
  black, every region's box on it, the window's fill a step over, a floating surface a step over
  the page, told apart by fill and edge. Light turns it over: white boxes on a pale grey window. A
  nested container inherits its surface unless it is a well, a selection or floating content.
- Checked by: tests `the_regions_stand_a_step_apart`,
  `a_floating_surface_stands_off_what_it_floats_on`.

#### T-20 A hue on screen means something

- When: a part takes a hue rather than a grey.
- Then: it says a state, a link, a label's kind or code in prose, or it is the primary action, the
  palette's one blue; or it is the mark of a control that switched a mode on (*Principles*, 2).
  Focus and selection are greys.
- Checked by: test `hover_stays_neutral`; look.

#### T-21 A role takes its token

| Token | Use |
|---|---|
| `background` / `foreground` | every region's box and its text |
| `window` | the window's fill: title bar, rail, gaps between boxes |
| `well` / `muted_foreground` | quiet fills (every well), meta text |
| `bubble_fill` / `said` | a prompt's bubble; what was said in a conversation |
| `border` | every hairline: a region's box, a settings group |
| `border_strong` | a field's edge, a box's on a page |
| `ring` | keyboard focus ([`T-24`](#t-24-keyboard-focus-is-the-ring-drawn-only-when-the-keyboard-moved-it)); the input surface under a dragged file; where a dragged item lands |
| `selected` | the selected grey: the chosen item, the keys' row in a popup, an open tab, a ghost chosen or open |
| `link` | a link button's words; a link in prose takes the ink round it |
| `info` | what runs |
| `list_hover` | hover on a pickable row (on the rail `window_hover`); a whole drop target (an empty board column, the Backlog, Done) |
| `primary` | the single primary action in a view |
| `status_ink()` | danger, warning and success text; `closed` for what is over and settled |
| `popover` | floating surfaces |
| `secondary` | a button's own fill, a document's code on a dock |

- `theme::dock_surface`, `theme::meta_ink`, `theme::raised`, `chosen_fill` and `chosen_ink` say
  their roles in their doc comments.
- Checked by: review.

#### T-22 Hover is a fill, a neutral step from the surface under it

- When: the pointer is over something pickable.
- Then: a row takes `list_hover` (rail: `window_hover`); a ghost a wash of ink, seen on any surface; a
  secondary button its pointed-at step, the selected step being a chosen row's alone. Hover
  changes a fill, never an ink or a layout ([`K-04`](docs/ui-patterns.md#k-04-hover-changes-a-fill-never-an-ink-or-a-layout)).
- Checked by: test `hover_stays_neutral`; look.

#### T-23 The chosen item stands on the selected grey

- When: one item among several is chosen, or the keys rest on a row inside a popup.
- Then: `chosen_fill`, solid and a step past hover (a row's fade and its controls are painted in
  it), its name in `chosen_ink`; in a popup `selected`. A hovered selected row stays recognisable.
  A list that also holds a choice marks it with a check, apart from the keys' row
  (`picker_row`).
- Checked by: tests `the_chosen_row_reads_and_stands_off_a_hovered_one`,
  `each_state_is_told_apart`; look.

#### T-24 Keyboard focus is the ring, drawn only when the keyboard moved it

- When: a control holds keyboard focus.
- Then: `ring`, inside the control's edge, only while the keyboard was the last thing used.
- Unless: a field and the input surface show focus by the caret alone, their `border_strong` edge
  unchanged; a list whose arrow keys move the selection draws no ring ([`K-17`](docs/ui-patterns.md#k-17-a-list-pages-keys-move-the-selection-itself)).
- Checked by: tests `focus_moved_without_the_keyboard_shows_no_ring`, `its_ring_is_whole_when_cut`; look.

#### T-25 At most one primary in a view

- When: a view offers actions.
- Then: at most one takes `primary`, and a page that only sets values has none. Where layers
  stack, what waits on the person holds it while it shows (a floating item, an open form, a pinned
  card, an approval); what it covers steps down to `secondary`.
- Checked by: review.

#### T-26 A group is shown by one device, not three

- When: parts that belong together have to read as a group.
- Then: one device: a box on a page a border, a region's box a fill in a hairline, a well or a
  bubble a fill, an ordinary section nothing ([`K-01`](docs/ui-patterns.md#k-01-the-container-follows-the-contents-role)). A border, a contrasting fill and a shadow
  are never combined just to make a group visible.
- Unless: the part is a layer that floats over what it covers (the composer and the cards pinned
  above it, a menu, a popover, a dialog); its lift says it stands above, not that it is a group.
- Checked by: review.

#### T-27 One control carries a lift

- When: a pick-one track is drawn.
- Then: a sunk `well` fill with no edge, the pick raised a step lighter under a tight lift (the
  page fill by day, the selected step by night). No
  other control is lifted.
- Checked by: test `a_segment_pick_is_raised_off_its_track`.

## Components

Code: `crates/ui/`

#### C-01 Draw with `onehand_ui` before building

- When: a control, an overlay or a container is needed.
- Then: an `onehand_ui` builder or type (`crates/ui/src/lib.rs` lists them), else gpui's
  own elements, else a builder of your own. A second place drawing the same thing inline
  lifts it into a shared builder in that change.
- Unless: the app owns what its parts do not draw: the transcript renderers, the terminal
  panel, per-panel zoom, the input surface's popup.
- Checked by: review, for the builder reached for and the order. The guards
  (`no_toolkit_crate_is_in_the_lock`, `no_source_names_the_toolkit`) hold only that no toolkit
  is there to reach for instead.

#### C-02 A button is made by `action`, a field by the field builders

- When: a button or a field is drawn.
- Then: `action`; `text_input`, `search_input`, `text_area`. They set the pointer and the corner.
- Checked by: lint (`cursor_pointer` banned outside them); review for a button drawn by hand
  and for a field.

#### C-03 A field is unchanged by focus

- When: a field stands in a form, a dialog, a page's top or a search.
- Then: edged in `border_strong` on the page's fill, unchanged by focus ([`T-24`](#t-24-keyboard-focus-is-the-ring-drawn-only-when-the-keyboard-moved-it)); a search adds its mark and
  a clear mark, which takes the pointer only.
- Unless: a search standing on a bar is drawn as that bar's entry.
- Checked by: look.

#### C-04 A button names its variant by its role

| Variant | Role |
|---|---|
| `primary` | the one commitment in a decision area ([`T-25`](#t-25-at-most-one-primary-in-a-view)) |
| `secondary` | an ordinary action beside it; a set picker's trigger; every button on a page that only sets values |
| `danger`, `removes` | `C-09` |
| none: a ghost | a familiar command in a toolbar, strip or row; an unset picker's trigger |
| `quiet_muted`, `quiet_warning` | a ghost beside louder ones; one standing for what waits on the person |
| `link`, `words_only` | words in a line of text; a tab's name, framed by its tab |

- Then: one variant, the last asked for; a tone has no spelling of its own, so none contradicts
  another. A pick-one track is `switch` ([`T-27`](#t-27-one-control-carries-a-lift)), a filter chip `choice`.
- Checked by: api, test `every_role_takes_the_table_colours`; review for the role.

#### C-05 A control that cannot act refuses, and says why

- When: a button cannot act now.
- Then: `.refuses(Some(why))`: no press, the arrow cursor, `why` as its tooltip, nothing else
  ([`S-11`](docs/ui-patterns.md#s-11-a-press-that-cannot-act-yet-refuses-and-says-nothing-else)).
- Unless: a switch or a field is `.locked(…)`; a menu row is `.still(…)`, or `menu_refused` with
  its reason.
- Checked by: review (`Action` has no `disabled`; a control drawn by hand is not held).

#### C-06 A ghost never starts a line alone

- When: a ghost button would start its line with nothing before it.
- Then: it takes the secondary fill (a form's picker, a fold toggle): unfilled, its padding sets
  its words in from the text's edge and nothing shows where it begins.
- Unless: a ghost ending a line or centred on it.
- Checked by: look.

#### C-07 A ghost is known by where it stands

- When: an action stands beside a sentence (a finding, a notice, a status line).
- Then: the secondary fill; a ghost there reads as more text. Ghosts belong in strips, toolbars,
  footers and row action slots, beside other controls.
- Checked by: look.

#### C-08 An action with a menu of alternatives is one control

- When: an action has a menu of other ways to do it.
- Then: `split_action`: the action and its caret half joined edge to edge, one variant and
  height, inner corners square, parted by a seam in the colour of the surface under them. A caret
  never stands as a button apart beside the action it qualifies.
- Unless: a caret ending a picker or a tab, after its words.
- Checked by: review.

#### C-09 Danger is a word, and a fill only to end or confirm

- When: an action destroys something.
- Then: a word in the danger ink (`.removes()` on a button). The danger tint fills two buttons
  only (`.danger()`): *Stop* while a turn runs, and the one confirming a removal in its modal ([`S-13`](docs/ui-patterns.md#s-13-a-removal-that-cannot-be-undone-asks-first)).
- Unless: nothing that destroys nothing takes the danger ink.
- Checked by: review.

#### C-10 A part's own marks are its builder's

- When: an `onehand_ui` control or overlay draws a part itself: a refusing or loading button's
  alpha, a picker's caret, a badge under the pointer, a switch's thumb, its overlays' motion, the
  `sm` radius of its small parts in a control (`KeyCap`, checkbox, its tabs), an open dropdown's
  pressed trigger.
- Then: it stays as its builder draws it; a call site does not restyle it.
- Unless: where a mark vanishes on a fill the app draws on, the builder draws it in ink
  (`choice_mark`).
- Checked by: review.

#### C-11 A control's size names its role, and the role follows the room

- When: a control is given a size.
- Then: one of two: `.tall()` where there is room and the person reads and types
  what it holds (a page's form, a dialog's form at `DIALOG_FORM`); `.short()` in dense chrome, so
  a control never outweighs what it acts on. An icon alone is square at its row's height.
  `.tall()` is the ceiling; [`C-16`](docs/ui-patterns.md#c-16-each-role-takes-its-component-and-its-size) maps roles to components and sizes.
- Unless: inside a fixed object smaller than a row of controls (an attachment's plate, a
  thumbnail) an icon-only control takes `.on_plate()` and a caption `MICRO_TEXT`. Elsewhere
  `.short()`, `.short_icon()` and the meta size are the floor; `.on_plate()` is for an icon alone.
- Checked by: review; test `the_sizes_are_the_listed_ones` for `CONTROL_H` and `FIELD_H`.

## Icons

#### C-12 Every icon is an SVG from the icon set

- When: an icon is drawn.
- Then: an `onehand_ui::Icon` drawn with `glyph` (`crates/ui/src/icon.rs` says where a shape
  comes from and how one is added). Never a Unicode or emoji glyph.
- Checked by: api (test `every_icon_names_a_served_path`); guard
  `no_pictograph_stands_in_for_an_icon` for a glyph in quoted words; review for the shape.

#### C-13 An icon takes its ink from what it says

- When: an icon is given a colour.
- Then: at rest `muted_foreground`; carrying state, a semantic token; beside text, that text's.
- Checked by: look.

#### C-14 An icon's size and slot are its role's

- When: an icon stands in a row, a control or a line of text.
- Then: beside text, its line's size through `Glyph::beside_meta` or `beside_chrome`, which hold
  any optical correction. Icons down a column share one slot (`mark_slot`), so the labels after
  them start on one edge.
- Checked by: api (`beside_meta`, `beside_chrome`); review for a size set through `Styled`; look
  for the slot.

#### C-15 An icon is added only when it helps

- When: an icon is about to be added.
- Then: only when it helps recognition or names an action with no visible text. No icon on a tile of its own.
- Checked by: review.
