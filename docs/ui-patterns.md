# UI patterns

The patterns every screen repeats, in the app and its feature crates: how a screen is built,
how it holds under strain, and how it behaves while it waits, fails, refuses or removes.
`DESIGN.md` owns the window's frame, the rules `T` and `C` and how a rule reads;
`docs/screens.md` what each region holds, and a feature's own document its pages. Code never cites this file.

## Rules by id

Each id leads to its rule; the rules stand below by topic, so an id's number says nothing of
where it stands.

| Id | Rule | Under |
|---|---|---|
| [`C-16`](#c-16-each-role-takes-its-component-and-its-size) | Each role takes its component and its size | Control sizes |
| [`C-17`](#c-17-one-size-one-measure-corrected-in-its-wrapper) | One size, one measure, corrected in its wrapper | Control sizes |
| [`C-18`](#c-18-one-row-of-actions-one-height) | One row of actions, one height | Control sizes |
| [`C-19`](#c-19-the-hit-area-is-not-the-icon) | The hit area is not the icon | Control sizes |
| [`C-20`](#c-20-some-components-keep-their-own-geometry) | Some components keep their own geometry | Control sizes |
| [`C-21`](#c-21-under-zoom-parts-line-up-by-centring-never-by-matching-a-number) | Under zoom, parts line up by centring, never by matching a number | Control sizes |
| [`K-01`](#k-01-the-container-follows-the-contents-role) | The container follows the content's role | Choose the container |
| [`K-02`](#k-02-on-a-page-each-group-stands-in-a-box-and-nothing-inside-it-is-boxed-again) | On a page each group stands in a box, and nothing inside it is boxed again | Choose the container |
| [`K-03`](#k-03-each-part-of-a-row-a-box-or-a-strip-takes-its-ink) | Each part of a row, a box or a strip takes its ink | Hierarchy |
| [`K-04`](#k-04-hover-changes-a-fill-never-an-ink-or-a-layout) | Hover changes a fill, never an ink or a layout | Hierarchy |
| [`K-05`](#k-05-a-gap-follows-the-relationship) | A gap follows the relationship | Spacing and density |
| [`K-06`](#k-06-equal-relationships-keep-equal-gaps-and-parts-share-their-axes) | Equal relationships keep equal gaps, and parts share their axes | Spacing and density |
| [`K-07`](#k-07-density-follows-the-task) | Density follows the task | Spacing and density |
| [`K-08`](#k-08-a-row-is-row_h-and-grows-for-a-second-line) | A row is `ROW_H`, and grows for a second line | Spacing and density |
| [`K-09`](#k-09-a-strip-names-at-its-start-and-acts-at-its-end) | A strip names at its start and acts at its end | Strips |
| [`K-10`](#k-10-every-page-names-itself-in-its-head) | Every page names itself in its head | Pages |
| [`K-11`](#k-11-a-page-is-a-column-page-or-a-list-page-by-what-it-holds) | A page is a column page or a list page, by what it holds | Pages |
| [`K-12`](#k-12-a-pages-top-stays-while-the-rest-scrolls-under-it) | A page's top stays while the rest scrolls under it | The top of a page |
| [`K-13`](#k-13-a-pages-head-holds-its-actions-in-one-order) | A page's head holds its actions in one order | The top of a page |
| [`K-14`](#k-14-the-row-under-a-pages-head-is-its-search-then-its-filters) | The row under a page's head is its search, then its filters | The top of a page |
| [`K-15`](#k-15-a-column-page-takes-one-of-three-widths) | A column page takes one of three widths | Column pages |
| [`K-16`](#k-16-a-list-page-takes-the-panes-whole-width) | A list page takes the pane's whole width | List pages |
| [`K-17`](#k-17-a-list-pages-keys-move-the-selection-itself) | A list page's keys move the selection itself | List pages |
| [`K-18`](#k-18-filters-stand-in-one-order) | Filters stand in one order | Filter bars |
| [`K-19`](#k-19-a-box-groups-one-thing-on-a-page) | A box groups one thing on a page | Boxes |
| [`K-20`](#k-20-a-box-that-opens-what-it-shows-is-pressed-on-its-body) | A box that opens what it shows is pressed on its body | Boxes |
| [`K-21`](#k-21-a-row-is-drawn-by-its-builder-and-its-fills-stand-off-the-edges) | A row is drawn by its builder, and its fills stand off the edges | Lists |
| [`K-22`](#k-22-two-fills-never-touch) | Two fills never touch | Lists |
| [`K-23`](#k-23-a-row-inside-reading-content-is-a-line-not-a-list-row) | A row inside reading content is a line, not a list row | Lists |
| [`K-24`](#k-24-a-rows-actions-show-when-the-row-is-the-one-in-hand) | A row's actions show when the row is the one in hand | Lists |
| [`K-25`](#k-25-rows-in-a-box-are-parted-by-hairlines) | Rows in a box are parted by hairlines | Lists |
| [`K-26`](#k-26-every-list-has-a-named-cap-and-says-why-it-is-short) | Every list has a named cap, and says why it is short | Lists |
| [`K-27`](#k-27-a-list-stands-beside-its-detail-only-while-the-container-holds-both) | A list stands beside its detail only while the container holds both | List and detail |
| [`K-28`](#k-28-a-forms-input-is-a-field) | A form's input is a `field` | Forms |
| [`K-29`](#k-29-a-form-says-what-blocks-it-beside-its-submit) | A form says what blocks it, beside its submit | Forms |
| [`K-30`](#k-30-a-dialog-is-sized-by-its-role-titled-and-footed-by-its-own-builders) | A dialog is sized by its role, titled and footed by its own builders | Dialogs |
| [`K-31`](#k-31-a-dialog-that-starts-a-run-says-what-the-run-is-before-its-fields) | A dialog that starts a run says what the run is before its fields | Dialogs |
| [`K-32`](#k-32-a-detail-shows-one-thing-in-full) | A detail shows one thing in full | Details |
| [`L-01`](#l-01-the-window-is-never-smaller-than-720-by-480) | The window is never smaller than 720 by 480 | Window |
| [`L-02`](#l-02-what-runs-past-its-room-is-cut-and-the-cut-says-so) | What runs past its room is cut, and the cut says so | Cuts |
| [`L-03`](#l-03-a-controls-words-stay-on-one-line) | A control's words stay on one line | Under strain |
| [`L-04`](#l-04-a-long-name-never-moves-its-neighbours) | A long name never moves its neighbours | Under strain |
| [`L-05`](#l-05-a-control-with-a-fixed-place-keeps-it) | A control with a fixed place keeps it | Under strain |
| [`L-06`](#l-06-a-rows-trailing-slot-keeps-its-width) | A row's trailing slot keeps its width | Under strain |
| [`L-07`](#l-07-a-row-of-actions-stays-on-one-line) | A row of actions stays on one line | Under strain |
| [`L-08`](#l-08-the-last-item-stands-off-its-containers-end) | The last item stands off its container's end | Under strain |
| [`L-09`](#l-09-what-scrolls-keeps-a-lane-beside-its-scrollbar-and-its-rows-their-height) | What scrolls keeps a lane beside its scrollbar, and its rows their height | Under strain |
| [`L-10`](#l-10-content-wider-than-its-container-scrolls-or-reflows-never-clips-silently) | Content wider than its container scrolls or reflows, never clips silently | Under strain |
| [`L-11`](#l-11-a-popup-never-covers-the-field-it-serves) | A popup never covers the field it serves | Under strain |
| [`L-12`](#l-12-a-split-or-a-stack-reads-its-container-never-the-window) | A split or a stack reads its container, never the window | Under strain |
| [`L-13`](#l-13-a-name-that-is-cut-is-said-whole-in-its-tooltip) | A name that is cut is said whole in its tooltip | Under strain |
| [`L-14`](#l-14-a-dialog-never-runs-past-the-window) | A dialog never runs past the window | Under strain |
| [`S-01`](#s-01-a-state-change-keeps-the-layout-around-it) | A state change keeps the layout around it | Waiting |
| [`S-02`](#s-02-content-on-its-way-is-one-meta-line) | Content on its way is one meta line | Waiting |
| [`S-03`](#s-03-an-action-in-flight-shows-on-the-button-that-started-it) | An action in flight shows on the button that started it | Waiting |
| [`S-04`](#s-04-a-change-a-person-can-take-back-shows-in-the-frame-it-is-made) | A change a person can take back shows in the frame it is made | Immediate feedback |
| [`S-05`](#s-05-saves-of-one-thing-run-one-at-a-time-in-the-order-made) | Saves of one thing run one at a time, in the order made | Immediate feedback |
| [`S-06`](#s-06-a-save-that-fails-puts-back-the-one-change-and-says-so-once) | A save that fails puts back the one change, and says so once | Immediate feedback |
| [`S-07`](#s-07-work-that-leaves-the-machine-is-never-drawn-as-done-before-it-is) | Work that leaves the machine is never drawn as done before it is | Immediate feedback |
| [`S-08`](#s-08-nothing-moves-for-show) | Nothing moves for show | Motion |
| [`S-09`](#s-09-an-empty-view-says-so-in-one-meta-line) | An empty view says so in one meta line | Nothing to show |
| [`S-10`](#s-10-a-failure-of-something-a-person-started-reaches-the-screen-once) | A failure of something a person started reaches the screen, once | Failing and refusing |
| [`S-11`](#s-11-a-press-that-cannot-act-yet-refuses-and-says-nothing-else) | A press that cannot act yet refuses, and says nothing else | Failing and refusing |
| [`S-12`](#s-12-a-toasts-kind-is-what-it-means) | A toast's kind is what it means | Toasts |
| [`S-13`](#s-13-a-removal-that-cannot-be-undone-asks-first) | A removal that cannot be undone asks first | Confirming a removal |
| [`S-14`](#s-14-waiting-that-ends-at-once-never-shows) | Waiting that ends at once never shows | Waiting |
| [`S-15`](#s-15-what-moves-on-its-own-stands-still-when-the-person-asks) | What moves on its own stands still when the person asks | Motion |
| [`W-01`](#w-01-every-key-that-does-something-is-a-command) | Every key that does something is a command | Keys and focus |
| [`W-02`](#w-02-a-control-bound-to-a-command-shows-its-key) | A control bound to a command shows its key | Keys and focus |
| [`W-03`](#w-03-a-tooltip-stands-for-what-is-under-the-pointer-one-at-a-time) | A tooltip stands for what is under the pointer, one at a time | Keys and focus |
| [`W-04`](#w-04-a-layer-opens-with-focus-inside-it-and-gives-it-back) | A layer opens with focus inside it, and gives it back | Keys and focus |
| [`W-05`](#w-05-enter-in-a-dialogs-one-line-field-presses-its-primary-action) | Enter in a dialog's one-line field presses its primary action | Keys and focus |
| [`W-06`](#w-06-a-plain-key-never-fires-while-a-field-holds-the-caret) | A plain key never fires while a field holds the caret | Keys and focus |
| [`W-07`](#w-07-sentence-case-and-no-period-on-a-short-line) | Sentence case, and no period on a short line | Words |
| [`W-08`](#w-08-a-label-ends-on-an-ellipsis-when-its-action-asks-first) | A label ends on an ellipsis when its action asks first | Words |
| [`W-09`](#w-09-each-verb-says-what-goes) | Each verb says what goes | Words |
| [`W-10`](#w-10-on-screen-words-are-the-glossarys) | On-screen words are the glossary's | Words |
| [`W-11`](#w-11-what-the-pointer-reaches-the-keys-reach) | What the pointer reaches, the keys reach | Keys and focus |
| [`W-12`](#w-12-a-button-says-what-it-does) | A button says what it does | Words |
| [`W-13`](#w-13-counts-units-and-separators-read-one-way) | Counts, units and separators read one way | Words |

## Layout

### Choose the container

#### K-01 The container follows the content's role

| Content | Container | Separation |
|---|---|---|
| Related settings | Box | The settings group: one edge, its heading inside at the top |
| A group inside a form | Plain section | Heading, shared text axis and section gap |
| A group on a page: one thing's facts, a list, a status, what a thing is set to | Box | One outer edge in a control's edge, no fill; no nested boxes for its fields |
| Repeated items to scan or pick | List or table | Stable columns and row states; table hairlines |
| Repeated items opened one at a time, each with actions of its own | Grid of boxes | A gap; a box's edge raised on hover, never a fill |
| Code, output or a diff | Well | Quiet fill; overflow stays inside it |
| One selected item read in full | Detail | Title, metadata, content; no extra enclosing card |
| A temporary choice or confirmation | Menu, popover or dialog | Floating surface and lift |

- When: content is given a container, in the app or a feature crate.
- Then: choose by role, in the least decorated container that says each relationship. Never
  add a card, a badge, an icon or a fill to look finished.
- Unless: the transcript and the input surface keep their own treatments (`DESIGN.md`,
  `docs/screens.md`, or the feature's own document).
- Checked by: review.

#### K-02 On a page each group stands in a box, and nothing inside it is boxed again

- When: a page holds several groups.
- Then: each stands in a box, read as one object; what groups inside it (a form's fields, a
  box's rows) takes the plain treatments.
- Checked by: look.

### Hierarchy

#### K-03 Each part of a row, a box or a strip takes its ink

The neutral inks of [`T-04`](../DESIGN.md#t-04-neutral-text-takes-one-of-three-inks-by-role), on a neutral surface:

| Where | Full ink | Middle ink | Muted ink |
|---|---|---|---|
| A row in content: a page, a Workbench list, a menu | its name | the detail on its line: a folder, a number, a kind | its meta, trailing or on a line under it; the label over a run of rows |
| Navigation: the rail, a section nav | the current location, in its fill's paired ink; every other row at rest in the sidebar's ink | none | a row's second line |
| A box, a detail | its title, its content | none | its count, its line of facts |
| A page's head | its name, bold at the title size | none | its line under it, at the meta size: what the page is for, then its facts |
| A strip | what it names | none | a count beside the name |

- Checked by: look.

#### K-04 Hover changes a fill, never an ink or a layout

- When: the pointer is over a list row.
- Then: its fill changes ([`T-22`](../DESIGN.md#t-22-hover-is-a-fill-a-neutral-step-from-the-surface-under-it)), never its inks or layout. Weight follows the role ([`T-02`](../DESIGN.md#t-02-weight-says-what-kind-of-thing-the-words-are)),
  never urgency: what needs the person says so in its state's ink and a word.
- Unless: a line row answers by its ink ([`K-23`](#k-23-a-row-inside-reading-content-is-a-line-not-a-list-row)).
- Checked by: look.

### Spacing and density

#### K-05 A gap follows the relationship

| Relationship | Default |
|---|---|
| Compact metadata; a tightly coupled mark and label | `gap_1` |
| Icon and label in a row the app draws; adjacent controls; parts within a box | `gap_2` |
| Row inset | `px_2` |
| Strip inset; box padding | `px_3` (in the Workbench `tokens::ROW_INSET`, a tab bar's tabs a step in from its ends and apart, so fills never touch); `p_3` |
| A box whose body scrolls inside it | `p_4`, room for the scrollbar's thumb |
| Form fields | `gap_4` |
| Page sections; page outer padding | `gap_6`; `px_8` `py_6` |
| A list page's inset | `px_6` |
| A tree row's inset; its fill off the dock's sides; its pitch, fill and room around the fill; its step per level | `tokens::ROW_INSET`; `tokens::ROW_GUTTER`; `tokens::TREE_ROW_H`, `TREE_ROW_FILL`, `TREE_ROW_ABOVE`/`BELOW`; `tokens::TREE_INDENT` |
| A live grid (a terminal) | `px_3` `py_2` |
| Inside the Workbench: parts of one group; groups | `gap_3`; `gap_6` |
| Entries of a chrome list (an activity log, a list of skills) | `gap_2` at least |

- When: two parts are spaced.
- Then: the default here before another legal step ([`T-09`](../DESIGN.md#t-09-space-takes-one-of-gpuis-steps)). Smaller steps are for a component's
  internals; the largest for a deliberate major grouping, not a second page padding.
- Checked by: tests `tree_row_fill_is_odd_and_rows_stack_at_the_pitch`,
  `words_stand_inside_the_fill` for the tree's; review.

#### K-06 Equal relationships keep equal gaps, and parts share their axes

- When: a view is laid out.
- Then: equal relationships keep equal gaps across screens; groups stand further apart than
  their parts. Titles, row labels and field labels share consistent text axes, and text under
  a title shares its axis. Marks down one column (icons, state dots) share a centre line in
  slots of one width; a number or a time in a column takes a fixed-width slot.
- Checked by: look.

#### K-07 Density follows the task

- When: text is sized or a panel is crowded.
- Then: chrome and lists are compact, forms leave room for labels, prose keeps its reading size
  and `LEADING`. A line that is content (an activity entry, a fact's value, a row's
  description) takes `CHROME_TEXT`; `.text_xs()` is for meta beside something (a time, a
  count, a hint, the label over a run of rows). A crowded panel never shrinks its font, icons
  or hit targets: it uses overflow, wrapping and list-and-detail.
- Unless: a list page's rows are a density of their own ([`K-16`](#k-16-a-list-page-takes-the-panes-whole-width)).
- Checked by: look.

#### K-08 A row is `ROW_H`, and grows for a second line

- When: a row is drawn.
- Then: one line is `ROW_H`; a second line makes `ROW_H` a minimum, the row growing to fit at
  shared padding and leading, never clipping. Multi-line peers align their labels and second
  lines.
- Checked by: tests `every_history_row_keeps_its_height_and_its_trailing_slot`,
  `a_row_grows_for_each_line_and_never_wraps_one`; look for a second line.

### Control sizes

#### C-16 Each role takes its component and its size

`crates/ui/src/control_size.rs` says what each size measures in each component.

| Role | Component | Size |
|---|---|---|
| A page's head and the row under it: actions, search, filters' choices and pickers, both halves of a split action | Button, Input | `.short()`, so they never outweigh the name |
| An icon-only button in a page's head | Button | `.short_icon()`, square at `CONTROL_H` |
| An icon-only button in a page's form | Button | `.tall_icon()`, square at `FIELD_H` |
| A page's form: fields, pickers, switch, buttons (its *Save* and *Cancel* in the head take the head's size) | Button, Input | `.tall()` |
| A form in a dialog at `DIALOG_FORM`: fields, pickers, footer | Button, Input | `.tall()` |
| A dialog that asks one thing: fields and footer; a dock's filter bar: search, choices, pickers | Button, Input | `.short()` |
| Every other worded button: a strip's, a box's, a row's, a secondary action in dense content, a tab, a fold toggle, a pinned card's answers | Button | `.short()` |
| Every other icon-only button: a strip's, a row's, a copy control, a split action's caret, a send button | Button | `.short_icon()`, square at `CONTROL_H` |
| A field in a strip, the rail or the title bar | Input | `.short()`, as tall as the buttons beside it |
| An icon in a button | Icon | the library's size for the button's size |
| An icon leading a label the app draws: a row, a menu item | Icon | `.small()` |
| A state's mark leading a row's label; a mark in a line of meta text | Icon | `.xsmall()` |
| A badge: a tag standing on its own | Tag | micro words on a slim inset, edged in its own hue ([`T-14`](../DESIGN.md#t-14-a-badge-is-the-shared-builders)) |
| A label in a line of meta text | text | its kind's ink (`label_tint`), the line's one truncating part; the row's quieter ink on the selected fill |
| A checkbox, a switch | Checkbox, Switch | `.small()` beside chrome text, at the library's geometry |
| A row: one line; two lines | drawn by the app | `ROW_H`; at least `ROW_H` ([`K-08`](#k-08-a-row-is-row_h-and-grows-for-a-second-line)) |
| A strip along the top of a region | `strip` | `BAR_H` |
| A mode's own bar under a dock's strip | `mode_strip` | `MODE_BAR_H` |

- When: a control is sized ([`C-11`](../DESIGN.md#c-11-a-controls-size-names-its-role-and-the-role-follows-the-room)).
- Then: the size its role takes here. `.tall()` is the ceiling (`FIELD_H`); a page gives a
  field room by its width, never a larger control.
- Checked by: test `the_sizes_are_the_listed_ones` for the heights; review for the role.

#### C-17 One size, one measure, corrected in its wrapper

- When: a component's size comes out wrong.
- Then: correct it in its shared wrapper (`Short`, `Tall`), never at the call site. A button's
  `.short()` is the library's extra small held at `CONTROL_H`, `.tall()` its small held at
  `FIELD_H`, words at `CHROME_TEXT`; a field is the library's small at both heights;
  `.short_icon()` the library's small icon held square at `CONTROL_H`.
- Checked by: review.

#### C-18 One row of actions, one height

- When: controls stand in one row of actions (buttons, split actions, fields, pickers,
  choices, lone icons).
- Then: all take the size of the row's leading role, so tops and bottoms meet, even a control
  whose role takes another size elsewhere.
- Unless: components keeping their own geometry ([`C-20`](#c-20-some-components-keep-their-own-geometry)) stand apart, centred.
- Checked by: tests `the_title_bar_controls_share_one_height`,
  `a_page_heads_actions_share_one_height_and_one_line`.

#### C-19 The hit area is not the icon

- When: a button holds an icon.
- Then: a worded `.short()` button carries the extra small icon; a lone icon at `.short_icon()`
  the small one, its box no larger than a worded peer's. Nothing is enlarged to fill its box.
- Checked by: review.

#### C-20 Some components keep their own geometry

- When: a badge, a checkbox, a switch or a key cap stands in a row of controls.
- Then: it is centred (`items_center`), never stretched to the controls' height. Spacing inside
  a library control is the library's; between controls, `gap_2`.
- Checked by: look.

#### C-21 Under zoom, parts line up by centring, never by matching a number

- When: a part drawn in rems stands beside a library part sized in pixels (a switch's track and
  thumb, a field's inner padding, the library's table rows).
- Then: centre them; parts equal at 100% part at another zoom.
- Checked by: look, at a zoom other than 100%.

### Window

#### L-01 The window is never smaller than 720 by 480

- When: the window is sized.
- Then: it keeps the rail's minimum beside the conversation's (`WINDOW_MIN`). Its regions are
  `DESIGN.md`'s.
- Checked by: test `the_sizes_are_the_listed_ones`.

### Strips

#### K-09 A strip names at its start and acts at its end

- When: a strip stands along the top of a region.
- Then: `strip`: `BAR_H`, `px_3`, parts `gap_2` apart, at the chrome size; what it names at the
  start in full ink, its controls at the end as ghosts at their control sizes (`strip_control`
  for a lone icon, named through `.named(..)` for tooltip and accessible name). Filters stand
  below the header, with the content they filter. Every bar inside a region's box draws a line
  where it ends.
- Unless: a control showing a region the strip's own panel hid may lead (the way back to a
  list, a list's toggle). A bar whose content fades out under it draws no line, nor does the
  conversation's header.
- Checked by: look.

### Cuts

#### L-02 What runs past its room is cut, and the cut says so

- When: content is longer than its room.
- Then: a folded or bounded block of reading content, a name too long for its navigation row,
  and content running under a pinned surface end on a fade from the clear surface to the solid
  one. Text in a row with no fade truncates on an ellipsis. Nothing else is see-through.
- Checked by: tests `a_long_workspace_name_stays_inside_its_slot`,
  `a_long_project_name_truncates_and_its_tail_keeps_its_width` for the bound; look for the cut.

### Under strain

These rules hold a view together when its content is long, its container narrow, its zoom
large or its list overfull. Each came from a fault seen in the app.

#### L-03 A control's words stay on one line

- When: a control holds words.
- Then: they never wrap; short of room, they truncate or give way ([`L-07`](#l-07-a-row-of-actions-stays-on-one-line)).
- Checked by: test `a_page_heads_actions_share_one_height_and_one_line`; look, since only the
  real font shows where a line breaks.

#### L-04 A long name never moves its neighbours

- When: a name of unknown length stands in a row or a bar beside other parts.
- Then: it takes the room left (`min_w_0`) and is cut ([`L-02`](#l-02-what-runs-past-its-room-is-cut-and-the-cut-says-so), whole in its tooltip by [`L-13`](#l-13-a-name-that-is-cut-is-said-whole-in-its-tooltip));
  its neighbours never shrink, grow or move.
- Unless: the name is alone on its line.
- Checked by: tests `a_long_workspace_name_leaves_the_toggles_in_place`,
  `a_long_page_title_leaves_its_actions_in_place`.

#### L-05 A control with a fixed place keeps it

- When: a control's place is something a person learns (a bar's toggles, a centred search).
- Then: its bounds stay the same whatever stands beside it, at every window width, inside the
  window.
- Checked by: tests `a_long_workspace_name_leaves_the_toggles_in_place`,
  `the_palette_stays_at_the_centre_whatever_the_name`.

#### L-06 A row's trailing slot keeps its width

- When: a row holds a name and trailing facts or actions.
- Then: the trailing slot keeps its width while the name truncates, and hover actions move
  nothing: they lie over the trailing facts, hiding them while shown, or fill a held slot.
- Checked by: tests `every_history_row_keeps_its_height_and_its_trailing_slot`,
  `a_rows_facts_stand_whole_beside_its_cut_name`.

#### L-07 A row of actions stays on one line

- When: a row of actions is short of room.
- Then: its words shorten, or the least needed actions go behind a menu; it never wraps.
- Unless: where a cut label would hide what a press grants (a pinned card's answers), the
  answers wrap whole onto a second line before a label is cut.
- Checked by: tests `answers_give_way_last_first_and_whole_before_the_title_does`,
  `answers_that_do_not_fit_wrap_whole`.

#### L-08 The last item stands off its container's end

- When: a list or a column ends inside a box or a region.
- Then: its last item stands off the end by the list's inset, as its first does the start.
- Checked by: test `the_last_row_stands_off_the_end_of_its_box`.

#### L-09 What scrolls keeps a lane beside its scrollbar, and its rows their height

- When: content scrolls.
- Then: a lane on the scrolling side stays clear of words, controls and row fills:
  `tokens::SCROLLBAR_W`, or the box's own inset (`p_3` at least) where the scroll's frame
  reaches the box's edge. Rows scroll, never squeeze: a scrolling box is a plain box with the
  column inside, never a flex column.
- Checked by: guard `a_scrolling_box_is_not_a_flex_column`; test
  `rows_in_a_scrolling_box_keep_a_lane_beside_its_scrollbar`.

#### L-10 Content wider than its container scrolls or reflows, never clips silently

- When: columns or content are wider than the container.
- Then: it scrolls sideways, every column at its own width, or reflows, as its pattern says.
  Nothing is cut off out of reach.
- Checked by: test `columns_past_the_width_scroll_sideways_and_keep_their_width`; look at the
  narrowest window.

#### L-11 A popup never covers the field it serves

- When: a list or a menu opens for a field or a control.
- Then: it opens beside it (under a field, just above a control at the window's foot), the
  field in view.
- Checked by: test `the_palettes_list_opens_below_its_field`; look.

#### L-12 A split or a stack reads its container, never the window

- When: a view chooses side by side or one at a time, or how many boxes a row holds.
- Then: it measures its own container: a narrow dock in a wide window still stacks.
- Checked by: test `a_list_and_its_detail_share_a_container_only_when_both_fit`.

#### L-13 A name that is cut is said whole in its tooltip

- When: the name of a thing a person can open or pick (a workspace, a project, a session, a
  file, a task, an issue) is cut, by characters or by room ([`L-04`](#l-04-a-long-name-never-moves-its-neighbours)).
- Then: its tooltip says it whole, before any words on what a press does.
- Unless: text that is not a name (a description, a line of facts) is cut without one.
- Checked by: tests `the_workspace_hint_says_the_name_whole_before_what_a_press_does`,
  `a_projects_hover_carries_every_part_the_row_cut`; look, with a hover, elsewhere.
  `docs/known-gaps.md` lists where it does not hold yet.

#### L-14 A dialog never runs past the window

- When: a dialog holds more than the window has room for.
- Then: it stays inside, its body scrolling under a title and footer that stay in view; its
  buttons go in the library's footer (`.footer(..)`), never at the end of its body.
- Checked by: look at the smallest window ([`L-01`](#l-01-the-window-is-never-smaller-than-720-by-480)); review for the footer.

### Pages

#### K-10 Every page names itself in its head

- When: a page takes the agent pane.
- Then: `page_head`, in the body: its name bold at the title size, over the boxes' headings;
  one muted meta line under it (what the page is for, then its facts); its actions at the end;
  a hairline under the whole where the page's content starts. The pane's header carries chrome
  alone; a box's heading names its own content.
- Checked by: tests `a_long_page_title_leaves_its_actions_in_place`,
  `a_page_head_with_no_actions_gives_the_title_the_row`.

#### K-11 A page is a column page or a list page, by what it holds

- When: a page is laid out.
- Then: a **column page** holds fields, boxes or one thing read in full; a **list page** one
  long list to scan, filter and pick from. The kind sets width and density, never the head.
- Checked by: review.

### The top of a page

#### K-12 A page's top stays while the rest scrolls under it

- When: a workspace-wide page (one the rail's navigation rows open) or the settings page is
  drawn.
- Then: `page_top`: the head, then any row of search and filters, inset `px_8` `pt_4`, parts
  `gap_3` apart, in the body's column (the whole pane on a list page; from the nav column's
  edge on the settings page). The head's hairline parts it from the content, the body's top
  inset holding what scrolls clear of it. A table's column names scroll with its rows.
- Unless: a page reached from one of these (one thing's page, a form, a project's page)
  scrolls as one column under its trail back.
- Checked by: look.

#### K-13 A page's head holds its actions in one order

- When: a page's head holds actions.
- Then: all `.short()`, one height; icon-only ghosts before the creating action. That is the
  view's one primary ([`T-25`](../DESIGN.md#t-25-at-most-one-primary-in-a-view)), its plus and what it makes (*+ New schedule*), stepping down to
  `secondary` while a form it opened, or an item floating over the list, holds it.
- Unless: a page that only sets values has no primary, every button secondary, its peer
  groups each in a box with its heading inside.
- Checked by: test `a_page_heads_actions_share_one_height_and_one_line`; review.

#### K-14 The row under a page's head is its search, then its filters

- When: a page has a search or filters.
- Then: the search first (`page_search`: `.short()`, its cap's width unless the row runs
  short), then the choices and filters ([`K-18`](#k-18-filters-stand-in-one-order)) at the row's end, search or not; the row wraps
  when narrow.
- Checked by: look at the narrowest window.

### Column pages

#### K-15 A column page takes one of three widths

- When: a column page is laid out.
- Then: the body scrolls as one centred column, `px_8` `py_6`, sections `gap_6` apart, at
  `PAGE_NARROW` (one column of fields or rows), `PAGE_PROSE` (an editor, one thing read in
  full) or `PAGE_WIDE` (boxes side by side, a list in a box); the same kind of page, the same
  width. The pane header is inset `px_8` too. A page's own sections put their nav column at
  its start.
- Checked by: test `the_sizes_are_the_listed_ones` for the widths; review.

### List pages

#### K-16 A list page takes the pane's whole width

- When: a list page is laid out.
- Then: its top is [`K-12`](#k-12-a-pages-top-stays-while-the-rest-scrolls-under-it)'s. The list is inset `px_6`, fills on that edge, words on the top's
  `px_8`. Rows are one line at `.text_xs()`, no lines between: the name and the column read down
  the list in `font_medium`, the rest regular. Trailing slots drop, least needed first, when
  the name runs out of room. Rows hold their place while read. The foot, under a full-width
  `faint_rule`, says *Showing N of M <things>*.
- Checked by: look.

#### K-17 A list page's keys move the selection itself

- When: a list page holds the keyboard.
- Then: the arrows move the selection, its fill marking the keys' place with no ring ([`T-24`](../DESIGN.md#t-24-keyboard-focus-is-the-ring-drawn-only-when-the-keyboard-moved-it)).
  Nothing is open on arrival. A picked item floats over the list's right side, its width
  dragged for the session, focus left on the list so the arrows keep stepping; its close
  control and Esc close it. Filters, search, selection, open item and scroll are kept while
  the page is away.
- Checked by: review.

### Filter bars

#### K-18 Filters stand in one order

- When: something filters its content.
- Then: on a page, in the row under the head after the search ([`K-14`](#k-14-the-row-under-a-pages-head-is-its-search-then-its-filters)); in a dock, a bar led by
  its search. All `.short()`, in order:
  - where the content splits into a few counted states, those first, each a `choice`, the
    shown one filled, its count a `badge` after its word in the state's hue (neutral at zero);
  - the filters at the row's end, each a `picker` with its caret, labelled by what it is set
    to: a muted ghost at its start, on the secondary fill once it narrows;
  - where more than one thing narrows and one is set, *Clear filters* last (a ghost on a page,
    the secondary fill in a dock), resetting the search and every filter, not the choices.
  A page's row wraps under the choices; a dock's bar never wraps, its search shrinks. A dock
  bar over both a list and its detail leaves out the choices, which stand over the list's rows
  under the bar's line. The foot says how many show of how many match; choice and search are
  kept while the view is away.
- Checked by: look.

### Boxes

#### K-19 A box groups one thing on a page

- When: a group stands on a page ([`K-02`](#k-02-on-a-page-each-group-stands-in-a-box-and-nothing-inside-it-is-boxed-again)).
- Then: `page_card`, or `list_box` for a box that lists, edged at `radius_lg` with no fill, its
  title row a fixed height. Boxes pair side by side while the measured column holds two
  (`pair`), and stack otherwise ([`L-12`](#l-12-a-split-or-a-stack-reads-its-container-never-the-window)).
- Checked by: api for the box and its title row; look for where boxes stand.

#### K-20 A box that opens what it shows is pressed on its body

- When: a box in a grid opens the thing it shows.
- Then: it takes the pointer, raises its edge to the muted ink on hover (no fill), rings on
  focus and opens on Enter. Its actions stand in its foot and keep their own presses. A row
  holds as many as the measured column fits at their least width, up to four, a short last
  row keeping the column's width.
- Checked by: look.

### Lists

#### K-21 A row is drawn by its builder, and its fills stand off the edges

- When: a list row is drawn.
- Then: the builder of its role: `named_row` (opened from its words), `lead_row` (pressed
  whole), `fold_row` (opens what is under it), `pick_row` (picked by its list's keys),
  `tree_row`; `ROW_H` ([`K-08`](#k-08-a-row-is-row_h-and-grows-for-a-second-line)), hovered and chosen by [`T-22`](../DESIGN.md#t-22-hover-is-a-fill-a-neutral-step-from-the-surface-under-it) and [`T-23`](../DESIGN.md#t-23-the-chosen-item-stands-on-the-selected-grey). On a region's bare surface
  its fills stay off the region's edges: by `tokens::ROW_GUTTER` in a dock's tree, the list's
  padding in another dock list, the inset on a list page.
- Unless: rows in a box are its parts, fills and hairlines running to its edge ([`K-25`](#k-25-rows-in-a-box-are-parted-by-hairlines)). The few
  rows no builder fits (the rail's, a table's, a tile, the Plugins rows) are listed with their
  reason in the guard and draw from `row_parts`.
- Checked by: guard `rows_are_drawn_by_their_builders`; test
  `a_project_row_stays_inside_the_rail`; look for the fills.

#### K-22 Two fills never touch

- When: a list's row can be selected, or choices stand in a pick-one track.
- Then: a hovered row beside the selected one stays parted: a tree's fills by
  `tokens::ROW_GUTTER` inside the pitch, another list by a gap; a track's choices likewise
  (`switch`: filled, edgeless, at the role's height, choices 3px in from its rim, `gap_0p5`
  apart).
- Unless: a list where nothing is ever selected may run its hover fills together.
- Checked by: test `tree_row_fill_is_odd_and_rows_stack_at_the_pitch`; look.

#### K-23 A row inside reading content is a line, not a list row

- When: a row stands in reading content (a fold line, an activity row).
- Then: it is as tall as its text, takes no focus, and answers the pointer by raising its ink,
  never a fill, which would tile the column. Its actions are the block's (one copy, one show
  more).
- Checked by: look.

#### K-24 A row's actions show when the row is the one in hand

- When: a row has actions of its own.
- Then: they follow what the person must do next, behind a `⋯` shown on hover, on the
  keyboard's row and always on the current one; a right-click opens the same list (`RowAct`),
  naming the row's own press, a removal last in the danger ink. A row whose actions hide at
  rest is a tab stop.
- Unless: a row waiting on the person draws its answers as buttons beside its `⋯`
  (`RowAct::answer`); a `pick_row`, whose open content holds those actions, lays none.
- Checked by: api (`named_row`, `lead_row` and `fold_row` take a focus handle and draw the
  slot); look, with a hover and with the keyboard on the row.

#### K-25 Rows in a box are parted by hairlines

- When: rows stand inside a box.
- Then: `list_box` or `ruled` (`list_rows` in a settings group) parts them by hairlines. A
  table in a box: a hairline under every row, under a head row in meta text on the page's
  surface, rows square at the row inset. Trailing facts reach the box's edge.
- Unless: a list page's table keeps its rows unlined ([`K-16`](#k-16-a-list-page-takes-the-panes-whole-width)).
- Checked by: api; look for a table.

#### K-26 Every list has a named cap, and says why it is short

- When: a list is drawn.
- Then: it stops at a named cap and says why in meta text, in words `onehand_core::cut` makes:
  past the cap, how many more (`Cut`: `cut_line`, `Menu::cut`, `ListBox::cut`), under the
  list, or above a history read newest last (`Cut::above`); narrowed by a search or a filter,
  how many of how many (`shown_of`).
- Checked by: guard `cap_words_are_made_in_one_place`; test `cut_words_agree_with_their_count`;
  review for a new list's cap.

### List and detail

#### K-27 A list stands beside its detail only while the container holds both

- When: a list and its picked item's detail share a view.
- Then: `list_detail` sets them side by side while the measured container holds both, else one
  at a time, the detail under a `back_link` naming the list. Picking shows the detail; going
  back keeps the list's place. A prose detail is a column up to `PAGE_PROSE`, centred with
  equal gutters, widening as the list hides; its scroll spans the detail, the bar on its edge.
- Checked by: tests `a_list_and_its_detail_share_a_container_only_when_both_fit`,
  `the_detail_mirrors_the_lists_range_across_the_container`.

### Forms

#### K-28 A form's input is a `field`

- When: a form holds an input.
- Then: a `field`: title in chrome text, optional hint under it in meta text, `gap_2` to the
  control; fields `gap_4` apart. The input is `text_input`, at a control's corner and its
  place's size ([`C-16`](#c-16-each-role-takes-its-component-and-its-size)), as are the form's buttons, pickers and switch.
- Checked by: review.

#### K-29 A form says what blocks it, beside its submit

- When: a form cannot be sent.
- Then: its submit, the one primary, refuses with its reason as tooltip ([`C-05`](../DESIGN.md#c-05-a-control-that-cannot-act-refuses-and-says-why)); the problems
  stand above it, `problem_line` in a dialog, `problems` in a page's form. A new form shows
  none until its first change; one opened on something (a file, a copy, an import) at once.
- Unless: a page form whose submit stands in the head sets them along the page's foot
  (`problems_bar`), a standing note there in `note_bar`.
- Checked by: api for how they are drawn; review for when they show.

### Dialogs

#### K-30 A dialog is sized by its role, titled and footed by its own builders

- When: a dialog holds fields or something to read.
- Then: `Dialog::size` by role (`DialogSize::Question` at the library's width, `.short()`
  controls; `Form` at `DIALOG_FORM`, `.tall()`; `Viewer`; `Table`), inside the window. Title
  row `DialogBody::titled` (or `form`, its body scrolling); blockers above the foot
  (`problem_line`); foot `dialog_actions` at the fields' size, the danger word standing in the
  primary's place, a third action on the secondary fill ([`C-06`](../DESIGN.md#c-06-a-ghost-never-starts-a-line-alone)).
- Unless: a question without fields (a retry, a removal) is an alert ([`S-13`](#s-13-a-removal-that-cannot-be-undone-asks-first)), titled by
  `Alert::title` without a close mark; a start that fails is said once, in an error toast.
- Checked by: api; tests `a_dialog_role_never_runs_past_the_window`,
  `dialog_actions_stand_in_order`; review for the control sizes.

#### K-31 A dialog that starts a run says what the run is before its fields

- When: a dialog starts a run.
- Then: at `DIALOG_FORM`, sections (what runs, where it works, what stands in the way, what the
  person adds) parted by hairlines (`sections`). The branch it cuts stands in a well beside its
  branch mark. Each thing found before the start leads with its mark: a warning in the danger
  ink if it blocks, an information mark in meta ink if it only tells; an action beside one
  takes the secondary fill ([`C-07`](../DESIGN.md#c-07-a-ghost-is-known-by-where-it-stands)).
- Checked by: review.

### Details

#### K-32 A detail shows one thing in full

- When: one thing is read in full.
- Then: a trail naming where it sits, its actions beside it (one primary, one other, `⋯`);
  title in `text_lg` bold; one meta line of facts; what it waits on; its tabs. No enclosing
  card ([`K-01`](#k-01-the-container-follows-the-contents-role)).
- Unless: where another control holds the view's primary, the detail's next action is
  secondary and its other a ghost.
- Checked by: review.

## Behaviour

### Waiting

#### S-01 A state change keeps the layout around it

- When: a view changes state (waiting, loaded, empty, failed).
- Then: titles, content axes and action slots stay put; feedback sits on the affected content
  or action, never restyling the page. A state is said by a word or a mark as well as colour,
  and a quieter state stays readable.
- Checked by: look at both states.

#### S-02 Content on its way is one meta line

- When: a read runs before content can show.
- Then: `waiting_line` where it will appear, naming the work on an ellipsis (*Reading the
  workflows…*); `ListBox::waiting` in a box that lists. A panel never sits blank once its line
  is due ([`S-14`](#s-14-waiting-that-ends-at-once-never-shows)).
- Checked by: api for the line; review for its words.

#### S-03 An action in flight shows on the button that started it

- When: a press starts work still running.
- Then: `.loading(true)` on that button, refusing a second press, its label kept. A `Spinner`
  stands only in a line or a control already on screen.
- Checked by: review.

#### S-14 Waiting that ends at once never shows

- When: a read or an action may finish before a person could read that it started.
- Then: its line ([`S-02`](#s-02-content-on-its-way-is-one-meta-line)) or spinner ([`S-03`](#s-03-an-action-in-flight-shows-on-the-button-that-started-it)) shows only after a fifth of a second, and then stays
  two fifths at least; until then the place stays empty at its content's geometry ([`S-01`](#s-01-a-state-change-keeps-the-layout-around-it)). The
  button refuses a second press at once.
- Checked by: review; `docs/known-gaps.md` lists where it does not hold yet.

### Immediate feedback

#### S-04 A change a person can take back shows in the frame it is made

- When: a person renames, pins, folds, reorders, filters, picks or sets a shortcut.
- Then: it shows at once; the save runs after, off the UI thread.
- Unless: a form that writes a file waits on its *Save*.
- Checked by: review.

#### S-05 Saves of one thing run one at a time, in the order made

- When: several changes to one thing are saved.
- Then: one writer per file runs them in order, so no older save lands over a newer; a closing
  window's last save and saves queued at quit go through it, waited for up to a bound. The rule
  is core's (`onehand_core::saving`: `Saving` for one value, `Saves` for several in one file);
  the app keeps the spawn and the toast.
- Checked by: the tests of `onehand_core::saving`.

#### S-06 A save that fails puts back the one change, and says so once

- When: a save fails and no later save carries that thing.
- Then: the screen returns to the last value known saved and says so once, in an `error` toast
  (*Renaming the session failed: <why>*). Each thing a write carried returns alone to its own
  last saved value, not the file; a write that lands moves that value forward. An agent
  refusing a pick it applies (a mode, a model) is its failed save.
- Unless: a later save carrying the thing supersedes the failure. An act (closing an issue,
  adding a comment) is superseded by nothing: each failure is said once and the screen reloads
  the file. A dragged size and a dock's open state are never put back, so the layout does not
  move under the pointer; the failure is still said.
- Checked by: the tests of `onehand_core::saving`; review.

#### S-07 Work that leaves the machine is never drawn as done before it is

- When: an action reaches git, the network or an agent, or takes its time.
- Then: it waits on its button ([`S-03`](#s-03-an-action-in-flight-shows-on-the-button-that-started-it)) until answered.
- Checked by: review.

### Motion

#### S-08 Nothing moves for show

- When: a state changes.
- Then: a hover, a selection, a fold or a new state lands in its own frame. No size or
  position animates; nothing pulses or slides to call the person (ink and a word do).
- Unless: a `Spinner` on running work ([`S-03`](#s-03-an-action-in-flight-shows-on-the-button-that-started-it)); the band of brighter ink crossing the words of
  what runs in the transcript, which asks for nothing; the library's own overlays and
  controls; a field's caret.
- Checked by: review.

#### S-15 What moves on its own stands still when the person asks

- When: the person has turned on *Reduce motion*.
- Then: every self-running motion [`S-08`](#s-08-nothing-moves-for-show) allows stands still: a `Spinner` shows its still mark,
  the band is not drawn, the words keep their ink; the library's dialogs, popovers, sheets and
  toasts open and close unanimated. An app-drawn motion goes through gpui's `with_animation`,
  which reads the flag, or asks `cx.reduce_motion()`.
- Unless: a field's caret.
- Checked by: tests `the_band_crosses_the_text_then_rests`,
  `a_failed_motion_write_puts_it_back_and_says_once`; review for an app-drawn motion.

### Nothing to show

#### S-09 An empty view says so in one meta line

- When: a list, a box or a panel has nothing to show.
- Then: `meta_line` at the list's place, left-aligned (`ListBox::empty` in a box), sentence
  case, no period; centred (`hint`) when it fills the panel. *No <things> yet* when there never
  were any; *No <things> match* when a search or filter hides all; *Nothing <state>* for a
  status box. A page whose boxes all list one kind, all empty, says so once, centred, in their
  place.
- Unless: an empty state blocking every action in the window may add under its line what
  fixes it: commands in the code face and one secondary button to where it is fixed, centred.
- Checked by: api for the line; guard `no_local_meta_line_helpers`; test
  `a_flat_list_names_no_projects_and_says_when_nothing_matches`; review for the words.

### Failing and refusing

#### S-10 A failure of something a person started reaches the screen, once

- When: an action a person started fails.
- Then: an `error` toast, *<What> failed: <why>*: once, a toast or a line, never both, never a
  log line alone. Where the person can act from here (retry, open the faulty setting, sign
  in), the toast carries that one way out as its button and stays until answered or closed.
- Unless: a condition standing until answered (a save refused as the file changed on disk, an
  editor that would not start) is a `status_line` under the view in its state's ink, cleared by
  what answers it; its way out stands beside its words on the secondary fill ([`C-07`](../DESIGN.md#c-07-a-ghost-is-known-by-where-it-stands)).
- Checked by: review; `docs/known-gaps.md` lists where it does not hold yet.

#### S-11 A press that cannot act yet refuses, and says nothing else

- When: a control cannot act now.
- Then: it refuses with its reason as tooltip ([`C-05`](../DESIGN.md#c-05-a-control-that-cannot-act-refuses-and-says-why)). No toast, no line.
- Checked by: lint ([`C-05`](../DESIGN.md#c-05-a-control-that-cannot-act-refuses-and-says-why)); review.

### Toasts

#### S-12 A toast's kind is what it means

- When: transient news is shown.
- Then: `window.push_notification` with the UI crate's `toast` (`crate::toast` in the app,
  which forms a failure and trims the period), one sentence, no trailing period: `error` when
  an action failed; `warning` when done only in part, or something now needs the person;
  `success` when a long or background action finished that the screen does not show; `info`
  for news that asks for nothing.
- Checked by: test `a_toast_is_one_sentence_without_its_period`; review for the kind.

### Confirming a removal

#### S-13 A removal that cannot be undone asks first

- When: an action takes data off disk, ends a process or throws unsaved work away.
- Then: it asks through `Confirm` (`crates/ui/src/confirm.rs`), the app and feature crates
  alike: the title asks, naming the thing (*Remove <name> from the workspace?*); the
  description says what goes and what stays; the buttons read *Keep*, then the danger word, the
  asking control's verb. A lesser way ahead stands between, secondary (*Keep*, *Close the lead
  only*, *Close all*), and Enter then answers the danger word; with that word alone, Enter
  closes the question. The control starting a removal is a word in the danger tint ([`C-09`](../DESIGN.md#c-09-danger-is-a-word-and-a-fill-only-to-end-or-confirm)).
- Unless: what can be undone or resumed goes ahead unasked (stopping what offers *Resume*,
  taking an item off a queue, unbinding a key, closing what reopens), unless it also ends what
  cannot be: closing an issue a run works on asks (*Close <title>?*), as it ends the run.
- Checked by: review.

### Keys and focus

Keyboard focus and its ring are [`T-24`](../DESIGN.md#t-24-keyboard-focus-is-the-ring-drawn-only-when-the-keyboard-moved-it).

#### W-01 Every key that does something is a command

- When: a key acts.
- Then: it is a rebindable command in the keymap (`crates/app/src/keymap.rs`); `on_key_down`
  is for typing only.
- Checked by: test `every_menu_item_is_a_command` for a menu's items; review for a key.

#### W-02 A control bound to a command shows its key

- When: a control dispatches a command that has a key.
- Then: its tooltip shows the key (a `Kbd`); a field shows a `Kbd` at its end. A label never
  spells a key.
- Unless: answers whose keys reach them from elsewhere carry theirs beside their words, in the
  button's ink.
- Checked by: look, with a hover.

#### W-03 A tooltip stands for what is under the pointer, one at a time

- When: a tooltip could show.
- Then: a key, a press, or a dialog or sheet opening or closing puts it away; the control just
  pressed shows none until the pointer moves, so none covers the menu it opened. What a row's
  hover actions lie over shows no tooltip while the pointer is on them.
- Checked by: look, with a hover after a press.

#### W-04 A layer opens with focus inside it, and gives it back

- When: a dialog, a popup or a floating panel opens or closes.
- Then: it opens focused on its first field, else its primary action. Esc closes the innermost
  layer only, asking first if a form in it holds unsaved changes; on closing, focus returns to
  what opened it, or the conversation if that is gone. Focus never stays on what is not drawn.
- Unless: a panel floating beside the list it was picked from leaves focus on the list ([`K-17`](#k-17-a-list-pages-keys-move-the-selection-itself)).
  A page is a place, not a layer: Esc leaves it be.
- Checked by: review.

#### W-05 Enter in a dialog's one-line field presses its primary action

- When: Enter is pressed in a dialog.
- Then: in a one-line field it presses the primary action, doing nothing while that refuses or
  works; refused input keeps the dialog open, saying why.
- Unless: a multi-line field keeps Enter for a new line; Enter on a focused button presses
  nothing.
- Checked by: review.

#### W-06 A plain key never fires while a field holds the caret

- When: a region handles a key with no modifier.
- Then: it never fires while a field in the region holds the caret; Esc hands the keys back to
  the region.
- Checked by: review.

#### W-11 What the pointer reaches, the keys reach

- When: a view offers an action or a place to go.
- Then: the keys reach it: by a command ([`W-01`](#w-01-every-key-that-does-something-is-a-command)), its list's keys ([`K-17`](#k-17-a-list-pages-keys-move-the-selection-itself)), or Tab, which walks a
  region's controls in reading order, Shift+Tab back. Tab never sticks: a layer holds it until
  it closes ([`W-04`](#w-04-a-layer-opens-with-focus-inside-it-and-gives-it-back)), a live grid gives it to its program, elsewhere it moves on. Nothing is
  reached by hover alone: the keyboard's row shows what a hover shows ([`K-24`](#k-24-a-rows-actions-show-when-the-row-is-the-one-in-hand)).
- Unless: a drag whose result another control also gives (a menu's *Move to…*).
- Checked by: api for the rows (`named_row`, `lead_row` and `fold_row` take a focus handle and
  open on Enter); tests `enter_and_space_open_the_row_the_keyboard_holds`,
  `a_kept_handle_past_the_list_is_not_drawn`; review; `docs/known-gaps.md` lists where it does
  not hold yet.

### Words

#### W-07 Sentence case, and no period on a short line

- When: words are put on screen.
- Then: sentence case everywhere. Hints, empty lines and toasts end without a period; a
  dialog's description is whole sentences. A command reads as a plain sentence, article kept:
  *Restart the agent*, *Hide the Workbench*.
- Checked by: test `a_toast_is_one_sentence_without_its_period` for a toast; review.

#### W-08 A label ends on an ellipsis when its action asks first

- When: an action opens a dialog, a confirmation, a picker or a form before it acts.
- Then: its label ends on an ellipsis: *Retry…*, *Delete conversation…*.
- Checked by: review.

#### W-09 Each verb says what goes

- When: a control removes, leaves or dismisses.
- Then: *Delete* takes a thing off disk; *Remove* takes it out of a list and leaves it;
  *Uninstall* is for a plugin; *Discard* throws away unsaved changes. *Keep* dismisses a
  confirmation; *Cancel* leaves a form or a dialog; *Close* puts a panel away.
- Checked by: review.

#### W-10 On-screen words are the glossary's

- When: a thing is named on screen.
- Then: by its `CONTEXT.md` term, never an _Avoid_ word.
- Checked by: review.

#### W-12 A button says what it does

- When: a button acts or answers.
- Then: the verb of what it does, with its object where the verb alone is ambiguous: *Save*,
  *Run task*, *Retry*, *Add build host…*. An answer says what it agrees to; never *OK*, *Yes*,
  *No*, *Submit*, *Confirm* or *Done*. *Continue* lets what stopped and waits go on (a turn
  ended at its limit, a step held for approval).
- Unless: *Close* puts away what only shows something ([`W-09`](#w-09-each-verb-says-what-goes)).
- Checked by: guard `a_button_says_what_it_does` for the banned words; review for the rest.

#### W-13 Counts, units and separators read one way

- When: a number, a unit or several parts of one line are put on screen.
- Then: counts in numerals, agreeing with the noun (*1 worker*, *3 workers*). A size stands a
  space from its unit (*12 MB*); a duration or age is written close, as the clock draws it
  (*45s*, *3m*, *2h*). Parts of one line are parted by ` · `; a sentence joins clauses with a
  comma, a semicolon or a colon, never a dash.
- Checked by: guards `on_screen_words_take_no_dash` for the dash,
  `cap_words_are_made_in_one_place` with test `cut_words_agree_with_their_count` for a cap's
  count; api for a picked row's parts (`pick_row`); review for the rest.
