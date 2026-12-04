---
name: ui
description: Build, change and review onehand's UI in the app and its feature crates. Use for any colour, spacing, type, corner, shadow or size; any control, field, row, badge, box, menu or dialog; any page, panel, list or form and how it splits or stacks; any waiting, empty, failing or refusing state, toast, removal, key, focus or on-screen word; before finishing a visible change; for UI audits; and when changing the UI contract or this skill.
---

# UI

The rules live in the documents, each with an id and what checks it (`DESIGN.md`, *How a rule
reads*); this skill is how to apply them. Read the rules the change touches, not the whole set:

| Changing | Read |
|---|---|
| What a region holds, its order, where it leads | [screens.md](../../../docs/screens.md), or the feature's own document (`docs/tasks.md`, `docs/workflows.md`, …); the index by area in AGENTS.md names the section and its code |
| A principle, the window's frame, the transcript | DESIGN.md *Principles*, *Layout*, *Transcript* |
| Text: its size, weight, ink | [`T-01`](../../../DESIGN.md#t-01-text-takes-the-size-its-role-takes) (size by role), [`T-02`](../../../DESIGN.md#t-02-weight-says-what-kind-of-thing-the-words-are) (weight by kind), [`T-03`](../../../DESIGN.md#t-03-a-rows-weight-is-its-kinds-never-its-being-chosen) (chosen keeps its weight), [`T-04`](../../../DESIGN.md#t-04-neutral-text-takes-one-of-three-inks-by-role) to [`T-07`](../../../DESIGN.md#t-07-a-quieter-ink-is-a-mixed-step-never-an-alpha) (inks), [`T-08`](../../../DESIGN.md#t-08-the-interface-and-mono-faces-ship-with-the-app) (the faces ship with the app) |
| A colour, a fill, a state's look | [`T-17`](../../../DESIGN.md#t-17-a-colour-is-a-theme-token-read-at-the-call-site) (a theme token), [`T-18`](../../../DESIGN.md#t-18-the-palette-is-written-once) (the palette written once), [`T-19`](../../../DESIGN.md#t-19-surfaces-are-neutral-greys-a-visible-step-apart) to [`T-24`](../../../DESIGN.md#t-24-keyboard-focus-is-the-ring-drawn-only-when-the-keyboard-moved-it) (surfaces, hue, a role's token, hover, chosen, focus ring), [`T-27`](../../../DESIGN.md#t-27-one-control-carries-a-lift) (one control lifts); the tokens: `crates/ui/src/ink.rs`, `crates/ui/src/palette/setup.rs` |
| Space, a size, a corner, a line | [`T-09`](../../../DESIGN.md#t-09-space-takes-one-of-gpuis-steps) (gpui's steps), [`T-10`](../../../DESIGN.md#t-10-a-size-is-in-rems-has-a-name-and-is-written-once) (rems, named once), [`T-11`](../../../DESIGN.md#t-11-what-a-person-presses-takes-radius) to [`T-13`](../../../DESIGN.md#t-13-only-a-dot-or-a-status-mark-is-rounded_full) (corners), [`T-15`](../../../DESIGN.md#t-15-regions-part-by-the-gap)/[`T-16`](../../../DESIGN.md#t-16-lines-part-content-inside-a-region) (gap or line), [`T-14`](../../../DESIGN.md#t-14-a-badge-is-the-shared-builders) (a badge is the builder's), [`T-26`](../../../DESIGN.md#t-26-a-group-is-shown-by-one-device-not-three) (one device per group); the sizes: `crates/ui/src/tokens.rs` |
| A button or a field | [`C-01`](../../../DESIGN.md#c-01-draw-with-onehand_ui-before-building) (`onehand_ui` first), [`C-02`](../../../DESIGN.md#c-02-a-button-is-made-by-action-a-field-by-the-field-builders) (`action`, field builders), [`C-03`](../../../DESIGN.md#c-03-a-field-is-the-librarys-unchanged-by-focus) (a field unchanged by focus), [`C-04`](../../../DESIGN.md#c-04-a-button-names-its-variant-by-its-role) (variant by role), [`C-05`](../../../DESIGN.md#c-05-a-control-that-cannot-act-refuses-and-says-why) (refuses, says why), [`C-06`](../../../DESIGN.md#c-06-a-ghost-never-starts-a-line-alone)/[`C-07`](../../../DESIGN.md#c-07-a-ghost-is-known-by-where-it-stands) (ghosts), [`C-08`](../../../DESIGN.md#c-08-an-action-with-a-menu-of-alternatives-is-one-control) (a menu of alternatives is one control), [`C-09`](../../../DESIGN.md#c-09-danger-is-a-word-and-a-fill-only-to-end-or-confirm) (danger), [`C-10`](../../../DESIGN.md#c-10-the-librarys-own-parts-are-the-librarys) (the library's parts), [`T-25`](../../../DESIGN.md#t-25-at-most-one-primary-in-a-view) (one primary); the builder in [catalog.md](catalog.md) |
| A control's size or hit area | [`C-11`](../../../DESIGN.md#c-11-a-controls-size-names-its-role-and-the-role-follows-the-room) (size names its role), [`C-16`](../../../docs/ui-patterns.md#c-16-each-role-takes-its-component-and-its-size) to [`C-21`](../../../docs/ui-patterns.md#c-21-under-zoom-parts-line-up-by-centring-never-by-matching-a-number) (component and size, one row one height, hit area, zoom) |
| An icon | [`C-12`](../../../DESIGN.md#c-12-every-icon-is-an-svg-from-the-librarys-set) to [`C-15`](../../../DESIGN.md#c-15-an-icon-is-added-only-when-it-helps) |
| A page or a panel | first what every container takes: `K-01` to `K-08`; then [`K-10`](../../../docs/ui-patterns.md#k-10-every-page-names-itself-in-its-head) (names itself), [`K-11`](../../../docs/ui-patterns.md#k-11-a-page-is-a-column-page-or-a-list-page-by-what-it-holds) (column or list page), [`K-12`](../../../docs/ui-patterns.md#k-12-a-pages-top-stays-while-the-rest-scrolls-under-it) to [`K-14`](../../../docs/ui-patterns.md#k-14-the-row-under-a-pages-head-is-its-search-then-its-filters) (its top), [`K-15`](../../../docs/ui-patterns.md#k-15-a-column-page-takes-one-of-three-widths) or [`K-16`](../../../docs/ui-patterns.md#k-16-a-list-page-takes-the-panes-whole-width) (its width); the screen to build from in catalog.md *Patterns* |
| Hierarchy, gaps, density | [`K-03`](../../../docs/ui-patterns.md#k-03-each-part-of-a-row-a-box-or-a-strip-takes-its-ink) (each part its ink), [`K-04`](../../../docs/ui-patterns.md#k-04-hover-changes-a-fill-never-an-ink-or-a-layout) (hover a fill), [`K-05`](../../../docs/ui-patterns.md#k-05-a-gap-follows-the-relationship) to [`K-07`](../../../docs/ui-patterns.md#k-07-density-follows-the-task) (gap by relationship, equal gaps, density by task) |
| A box, a group, a container | [`K-01`](../../../docs/ui-patterns.md#k-01-the-container-follows-the-contents-role) (container by role), [`K-02`](../../../docs/ui-patterns.md#k-02-on-a-page-each-group-stands-in-a-box-and-nothing-inside-it-is-boxed-again) (one box, nothing boxed again), [`K-19`](../../../docs/ui-patterns.md#k-19-a-box-groups-one-thing-on-a-page)/[`K-20`](../../../docs/ui-patterns.md#k-20-a-box-that-opens-what-it-shows-is-pressed-on-its-body) (boxes), [`T-26`](../../../DESIGN.md#t-26-a-group-is-shown-by-one-device-not-three) |
| A row or a list | [`K-08`](../../../docs/ui-patterns.md#k-08-a-row-is-row_h-and-grows-for-a-second-line) (`ROW_H`), [`K-21`](../../../docs/ui-patterns.md#k-21-a-row-is-drawn-by-its-builder-and-its-fills-stand-off-the-edges) to [`K-26`](../../../docs/ui-patterns.md#k-26-every-list-has-a-named-cap-and-says-why-it-is-short) (builder, fills never touch, actions in hand, hairlines, named cap), [`K-17`](../../../docs/ui-patterns.md#k-17-a-list-pages-keys-move-the-selection-itself) (keys move the selection); under strain, `L-01` to `L-14` |
| A strip, a bar, a filter row | [`K-09`](../../../docs/ui-patterns.md#k-09-a-strip-names-at-its-start-and-acts-at-its-end) (names at start, acts at end), [`K-14`](../../../docs/ui-patterns.md#k-14-the-row-under-a-pages-head-is-its-search-then-its-filters) and [`K-18`](../../../docs/ui-patterns.md#k-18-filters-stand-in-one-order) (search, filters' order); under strain, `L-01` to `L-14` |
| A form or a dialog | [`K-28`](../../../docs/ui-patterns.md#k-28-a-forms-input-is-a-field)/[`K-29`](../../../docs/ui-patterns.md#k-29-a-form-says-what-blocks-it-beside-its-submit) (fields, what blocks), [`K-30`](../../../docs/ui-patterns.md#k-30-a-dialog-is-sized-by-its-role-titled-and-footed-by-its-own-builders)/[`K-31`](../../../docs/ui-patterns.md#k-31-a-dialog-that-starts-a-run-says-what-the-run-is-before-its-fields) (dialog size, a run's dialog), [`W-04`](../../../docs/ui-patterns.md#w-04-a-layer-opens-with-focus-inside-it-and-gives-it-back)/[`W-05`](../../../docs/ui-patterns.md#w-05-enter-in-a-dialogs-one-line-field-presses-its-primary-action) (focus, Enter), [`S-13`](../../../docs/ui-patterns.md#s-13-a-removal-that-cannot-be-undone-asks-first) (a removal asks) |
| A list beside its detail, a detail | [`K-27`](../../../docs/ui-patterns.md#k-27-a-list-stands-beside-its-detail-only-while-the-container-holds-both), [`K-32`](../../../docs/ui-patterns.md#k-32-a-detail-shows-one-thing-in-full), [`L-12`](../../../docs/ui-patterns.md#l-12-a-split-or-a-stack-reads-its-container-never-the-window) (reads its container) |
| Anything under strain: long names, narrow widths, zoom, scrolling | [`L-01`](../../../docs/ui-patterns.md#l-01-the-window-is-never-smaller-than-720-by-480) to [`L-14`](../../../docs/ui-patterns.md#l-14-a-dialog-never-runs-past-the-window); [`L-03`](../../../docs/ui-patterns.md#l-03-a-controls-words-stay-on-one-line) (words on one line), [`L-04`](../../../docs/ui-patterns.md#l-04-a-long-name-never-moves-its-neighbours)/[`L-06`](../../../docs/ui-patterns.md#l-06-a-rows-trailing-slot-keeps-its-width) (names never move neighbours, trailing slot keeps width), [`L-13`](../../../docs/ui-patterns.md#l-13-a-name-that-is-cut-is-said-whole-in-its-tooltip) (cut name whole in its tooltip) |
| A waiting state | [`S-01`](../../../docs/ui-patterns.md#s-01-a-state-change-keeps-the-layout-around-it) (layout kept), [`S-02`](../../../docs/ui-patterns.md#s-02-content-on-its-way-is-one-meta-line) (one meta line), [`S-03`](../../../docs/ui-patterns.md#s-03-an-action-in-flight-shows-on-the-button-that-started-it) (on the button), [`S-14`](../../../docs/ui-patterns.md#s-14-waiting-that-ends-at-once-never-shows) (ending at once never shows) |
| Saving a change a person can take back | [`S-04`](../../../docs/ui-patterns.md#s-04-a-change-a-person-can-take-back-shows-in-the-frame-it-is-made) to [`S-06`](../../../docs/ui-patterns.md#s-06-a-save-that-fails-puts-back-the-one-change-and-says-so-once) (shown at once, in order, put back once), [`S-07`](../../../docs/ui-patterns.md#s-07-work-that-leaves-the-machine-is-never-drawn-as-done-before-it-is) (never drawn done early) |
| Empty, failing, refusing, a toast | [`S-09`](../../../docs/ui-patterns.md#s-09-an-empty-view-says-so-in-one-meta-line) (empty), [`S-10`](../../../docs/ui-patterns.md#s-10-a-failure-of-something-a-person-started-reaches-the-screen-once) (failure reaches the screen), [`S-11`](../../../docs/ui-patterns.md#s-11-a-press-that-cannot-act-yet-refuses-and-says-nothing-else) (refuses), [`S-12`](../../../docs/ui-patterns.md#s-12-a-toasts-kind-is-what-it-means) (toast kind); and for every state, `S-01` (the layout around it kept) |
| A removal | [`S-13`](../../../docs/ui-patterns.md#s-13-a-removal-that-cannot-be-undone-asks-first) (asks first), [`W-08`](../../../docs/ui-patterns.md#w-08-a-label-ends-on-an-ellipsis-when-its-action-asks-first) (ellipsis), [`W-09`](../../../docs/ui-patterns.md#w-09-each-verb-says-what-goes) (verb says what goes) |
| Motion | [`S-08`](../../../docs/ui-patterns.md#s-08-nothing-moves-for-show), [`S-15`](../../../docs/ui-patterns.md#s-15-what-moves-on-its-own-stands-still-when-the-person-asks) |
| A key or focus | [`W-01`](../../../docs/ui-patterns.md#w-01-every-key-that-does-something-is-a-command) to [`W-06`](../../../docs/ui-patterns.md#w-06-a-plain-key-never-fires-while-a-field-holds-the-caret), [`W-11`](../../../docs/ui-patterns.md#w-11-what-the-pointer-reaches-the-keys-reach); catalog.md *Keys and focus* |
| A word on screen | [`W-07`](../../../docs/ui-patterns.md#w-07-sentence-case-and-no-period-on-a-short-line) to [`W-10`](../../../docs/ui-patterns.md#w-10-on-screen-words-are-the-glossarys), [`W-12`](../../../docs/ui-patterns.md#w-12-a-button-says-what-it-does), [`W-13`](../../../docs/ui-patterns.md#w-13-counts-units-and-separators-read-one-way) |

Each id leads to its rule through the id index at the top of `docs/ui-patterns.md` (`T` and [`C-01`](../../../DESIGN.md#c-01-draw-with-onehand_ui-before-building)
to [`C-15`](../../../DESIGN.md#c-15-an-icon-is-added-only-when-it-helps) stand in DESIGN.md in number order). Cite a rule as its id and a few words of its title.

catalog.md is a lookup of what is built, not permission to copy a caller that departs from the
contract. Visual cleanup does not authorize removing actions or changing navigation.

## Building

Before the first line, **name the rules**: the ids the change touches. They go to the reviewer
and into the pull request; a rule you cannot name is one you have not read.

1. **Find the peer**: the component's same-role peers across app and feature crates (search
   the screen's labels and catalog.md). Compare height, text axis, ink, icon size, spacing,
   corner and states against the contract, not only the code.
2. **Reuse, in this order**: an `onehand_ui` builder or type, gpui's own elements, a builder of
   your own. A part that lacks a role gets the method in `crates/ui`, named for the role, never
   a library knob. When a second place needs something drawn inline, lift it into a shared
   builder in that change (into `crates/ui` when a feature crate draws it too), give it a doc
   comment and list it in catalog.md.
3. **Pick the pattern** by what the content is ([`K-01`](../../../docs/ui-patterns.md#k-01-the-container-follows-the-contents-role)), in the least decorated container that
   says each relationship, and build from its screen. Never add a card, badge, icon or fill to
   look finished.
4. **Measure and bound it** (`L-*`, [`K-26`](../../../docs/ui-patterns.md#k-26-every-list-has-a-named-cap-and-says-why-it-is-short)). A view that holds a name of unknown length, a
   trailing slot, a row of actions or a scrolling list takes a strain test beside its peers':
   narrowest and a wide size; short, long and unbroken words; 100% and 150% where its region
   zooms; none, one and one past the cap where it lists; then read its parts' bounds
   (`crates/app/src/shell/rig/strain.rs`, parts marked with `debug_selector`). A feature crate's
   view, out of that rig's reach, reads bounds in gpui's test window, as
   `crates/ui/src/page/tests.rs` does.
5. **Draw every state** (*States*) in one geometry, and check the way between them (loading to
   content, empty to content), not only where it lands. A transition keeps the state its rule
   keeps ([`K-17`](../../../docs/ui-patterns.md#k-17-a-list-pages-keys-move-the-selection-itself), [`K-18`](../../../docs/ui-patterns.md#k-18-filters-stand-in-one-order), [`K-27`](../../../docs/ui-patterns.md#k-27-a-list-stands-beside-its-detail-only-while-the-container-holds-both)). Fix a size a component gets wrong in its shared wrapper,
   never at the call site ([`C-17`](../../../docs/ui-patterns.md#c-17-one-size-one-measure-corrected-in-its-wrapper)).
6. **Take each token by its role** ([`T-10`](../../../DESIGN.md#t-10-a-size-is-in-rems-has-a-name-and-is-written-once), [`T-17`](../../../DESIGN.md#t-17-a-colour-is-a-theme-token-read-at-the-call-site), [`T-21`](../../../DESIGN.md#t-21-a-role-takes-its-token)): `PAGE_*` for a column page's width,
   `BAR_H` for a strip, `ROW_H` for a row. Add a token only for a missing role, and a new step in
   a scale only where the owner authorised a change to the system; when a shared default
   changes, review its other callers. A new size is a named constant; the size census fails
   until `crates/app/src/guards/sizes.txt` holds it (update it from the test's own lines) and
   the PR names it. A shared size or palette value changes only when the owner asked.
7. **Wire keys, words and saves**: each key a keymap command (catalog.md *Keys and focus*), each
   word as [`W-07`](../../../docs/ui-patterns.md#w-07-sentence-case-and-no-period-on-a-short-line) to [`W-13`](../../../docs/ui-patterns.md#w-13-counts-units-and-separators-read-one-way) say, a change the person can take back saved as [`S-04`](../../../docs/ui-patterns.md#s-04-a-change-a-person-can-take-back-shows-in-the-frame-it-is-made) to [`S-06`](../../../docs/ui-patterns.md#s-06-a-save-that-fails-puts-back-the-one-change-and-says-so-once) say
   (catalog.md, the saving row).

## States

| State | Drawn as |
|---|---|
| Rest | its tokens and inks ([`K-03`](../../../docs/ui-patterns.md#k-03-each-part-of-a-row-a-box-or-a-strip-takes-its-ink), [`C-13`](../../../DESIGN.md#c-13-an-icon-takes-its-ink-from-what-it-says)) |
| Hover | the pointer cursor (`action` sets it) and the hover fill ([`T-22`](../../../DESIGN.md#t-22-hover-is-a-fill-a-neutral-step-from-the-surface-under-it), [`K-04`](../../../docs/ui-patterns.md#k-04-hover-changes-a-fill-never-an-ink-or-a-layout)) |
| Selected or open | the selected step ([`T-23`](../../../DESIGN.md#t-23-the-chosen-item-stands-on-the-selected-grey)) |
| Focus | the ring, keyboard only ([`T-24`](../../../DESIGN.md#t-24-keyboard-focus-is-the-ring-drawn-only-when-the-keyboard-moved-it)); custom elements `.focus_visible(\|s\| s.border_color(cx.palette().ring))`, library controls draw theirs, a field none (its caret shows it); row actions appear without moving content ([`K-24`](../../../docs/ui-patterns.md#k-24-a-rows-actions-show-when-the-row-is-the-one-in-hand)) |
| Refusing | `.refuses(Some(why))` ([`C-05`](../../../DESIGN.md#c-05-a-control-that-cannot-act-refuses-and-says-why), [`S-11`](../../../docs/ui-patterns.md#s-11-a-press-that-cannot-act-yet-refuses-and-says-nothing-else)); a switch that cannot flip `.locked(…)` |
| Loading | `.loading(true)` on the button that started it, its label kept ([`S-03`](../../../docs/ui-patterns.md#s-03-an-action-in-flight-shows-on-the-button-that-started-it)) |
| Waiting, empty, failed | [`S-02`](../../../docs/ui-patterns.md#s-02-content-on-its-way-is-one-meta-line), [`S-14`](../../../docs/ui-patterns.md#s-14-waiting-that-ends-at-once-never-shows), [`S-09`](../../../docs/ui-patterns.md#s-09-an-empty-view-says-so-in-one-meta-line), [`S-10`](../../../docs/ui-patterns.md#s-10-a-failure-of-something-a-person-started-reaches-the-screen-once) |

Check combined states (selected and hovered, selected and focused): feedback never erases the
selection. Walk a row's keyboard path as well as its hover. An icon-only action keeps its peers'
hit area ([`C-19`](../../../docs/ui-patterns.md#c-19-the-hit-area-is-not-the-icon)) and is named with `.named(..)`. An optical correction peers share belongs in
their builder.

## Right and wrong

Each pair: the wrong line, then the right one.

```rust
// No variant and no size: the library's default
action("run-check").label("Run check")
action("run-check").secondary().short().label("Run check")
// Refuses the press yet keeps the pointer, and never says why
action(("plugin-update", i)).short().secondary().disabled(busy)
action(("plugin-update", i)).short().secondary().refuses(busy.then_some("Another change is running"))
// A badge drawn by hand
div().px(CHIP_PAD_X).py(CHIP_PAD_Y).rounded(cx.palette().radius).bg(fill).text_color(ink)
badge(text, tint)
// The window decides, so a narrow dock in a wide window still splits
let side_by_side = window.viewport_size().width > px(900.);
let layout = list_detail(self.split.read(cx), &DOC_LIST, self.width.get(), rem);
```

## Who checks what

The author proves what code and tests can prove; the owner looks in the running app. The
author never starts the GUI, a headless session or a screenshot to check a UI change; `drive`
runs only when the owner asks for it in so many words. A rule checked by *look* stays unchecked
until the owner has looked, whatever passed: never call a change visually verified.

**A small change takes no review.** It changes only words a control or a line already has (a
label, a tooltip, a message), adds a `.refuses(..)` to a control that lacks one, or swaps an icon
for another of the same role, and touches no layout, token, size or builder, and no state but
that refusal. Its author still names the rules it touches, runs the checks and hands over a
short look. A change that could cut or wrap words it did not before
([`L-03`](../../../docs/ui-patterns.md#l-03-a-controls-words-stay-on-one-line), [`L-13`](../../../docs/ui-patterns.md#l-13-a-name-that-is-cut-is-said-whole-in-its-tooltip)) is not small. In doubt, it is not small.

**The code review.** Every other implementation change in this skill's reach ends with a review its
author does not write: a fresh agent with no part in the change, started by whatever means the host
has for one, or a second session where the host has none. Where none can be
started, the report says *Not reviewed: no second agent*. It reads the code and never runs the
app. It gets the diff (`git diff BASE...HEAD -- crates .claude docs DESIGN.md AGENTS.md
CONTEXT.md`, BASE usually main), what the change is for, the rules it touches by id, and these
risks, each to be checked in the source rather than taken on trust:

- a layout under strain: how the library divides a shortfall, rounds a width or truncates text
  (in gpui's and taffy's source); any width where a part is cut early, overlaps or leaves its
  row; anything decided from an earlier frame;
- a control that can now be cut or wrapped: whether its tooltip says its words whole ([`L-13`](../../../docs/ui-patterns.md#l-13-a-name-that-is-cut-is-said-whole-in-its-tooltip))
  without standing over what the control opens;
- a custom element: its three phases, the rem size and zoom in each, a panic (an index, an
  unwrap, a newline handed to the text shaper);
- a test: whether it fails when its fault is put back;
- DESIGN.md Principles 2, 5 and 6, as far as the code shows;
- the lints, the guards (among them `only_the_ui_crate_reaches_the_component_library`,
  `the_ui_crate_exposes_no_library_item`, `rows_are_drawn_by_their_builders`,
  `cap_words_are_made_in_one_place`, `no_local_meta_line_helpers`), the size census, no
  document cited in code.

It is told nothing of the author's own judgment, and ranks findings Critical, Important and
Minor, each with file and line, the case that breaks, and whether it read or inferred it.
Findings are fixed and checked again by the same reviewer or a fresh one given them; at most two
rounds, then what is left is listed as open, never dropped silently.

## Handing over

Every visible implementation change ends with a short handover to the owner. The author does
not wait for the answer to finish; when the owner reports a problem, the author fixes it.

- **Changed**: what the change does, in a few lines, and the rules it touches, by id.
- **Checked**: the checks run with their results, and what no test here holds.
- **To open**: `make dev` or `make showcase` (with `ROOT=` where a project is needed), or
  `make storybook` for a part of `crates/ui`, and the branch or worktree.
- **To look at**: the view and a few concrete cases tied to the change: both palettes, the
  narrowest and a wide container, a zoom other than 100%, the longest names, an empty list and
  one past its cap, a hover, the keyboard on a row, each state it touches, and each rule checked
  by *look* it touches. A change to a `crates/ui` builder names the exact path in the
  storybook, down to the cell and what to see in it, e.g. *`make storybook` → Strain matrix →
  `named_row` → narrow, 150%, unbroken name: the text axis, the clipping and the trailing act*.
- **Not yet looked at by the owner.** Said as such until the owner answers.

The pull request carries the same, without paths under `/tmp`.

## Finishing

Take the path the diff needs; neither path's evidence proves the other complete.

**Contract and skill changes only.**

1. Keep each rule with its owner: DESIGN.md the visual rules and the frame, screens.md what each region
   holds (a feature's own document its pages), UI patterns layouts and behaviour, the builders' doc comments
   and catalog.md what is built. This skill applies them and is never a second system. No rule
   rests on another product.
2. A rule added or changed keeps the form of *How a rule reads*: a new id in its family, never a
   reused one; a *When* naming a situation, not a screen; one *Unless*; a *Checked by* naming a
   checker that exists. What only one screen can meet goes to screens.md or the feature's own document.
3. Follow the change through this skill, catalog.md and `AGENTS.md`, fixing contradictions and
   broken links; keep target rules apart from claims about the code. Walk realistic cases (a
   new settings section, a hovered selected item, a narrow dock, a shared token change): each
   reaches an existing rule or an explicit gap, never a local style.
4. Check this file's frontmatter (`name: ui`, `description` set), run `git diff --check` and
   `cargo test -p onehand --locked --lib guards`, which holds the documents to English and
   their routes to what exists: every path, link and anchor, every test named as a checker, and
   every rule id defined once. Report the
   documents changed, the checks, and that no rendered UI was migrated.

**Implementation changes.**

1. **Run the checks**: `cargo test -p onehand --locked`, `cargo test -p <crate> --locked` for
   every other crate touched, `make clippy CLIPPY_EXTRA="-- -D warnings"` and `make fmt`. Quote
   any failure. A site that needs a banned call takes
   `#[expect(clippy::disallowed_methods, reason = "…")]` on the narrowest item.
2. **Have the code reviewed** as *Who checks what* says (a small change takes none), or say why
   not.
3. **Carry the documents** in the same change: what a region holds, its order or where it
   leads to `docs/screens.md` (a feature's page to its own document), and a new region's one line
   to DESIGN.md *Layout*; a principle, the frame
   or the transcript to DESIGN.md; a rule to DESIGN.md or `docs/ui-patterns.md`, in the form
   above; a builder to its doc comment and catalog.md; a token's purpose to the comment beside
   it. A departure left standing goes to `docs/known-gaps.md` with its reason.
4. **Report**: rules touched by id, the peer compared, shared builders or tokens checked (and a
   changed default's callers), failures, fixes, gaps, checks, the reviewer's findings. End on
   the handover.
