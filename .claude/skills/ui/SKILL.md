---
name: ui
description: Build, change and review onehand's UI in the app and its feature crates. Use for any colour, spacing, type, corner, shadow or size; any control, field, row, badge, box, menu or dialog; any page, panel, list or form and how it splits or stacks; any waiting, empty, failing or refusing state, toast, removal, key, focus or on-screen word; before finishing a visible change; for UI audits; and when changing the UI contract or this skill.
---

# UI

The rules live in the documents, each with an id and what checks it (`DESIGN.md`, *How a rule
reads*); this skill is how to apply them. Read the rules the change touches, not the whole set.
Rules are found by id: `T-*` and `C-01` to `C-15` in DESIGN.md, the rest (`C-16` up, `K-*`,
`L-*`, `S-*`, `W-*`) in docs/ui-patterns.md, each a heading `#### X-NN Title`.

| Changing | Read |
|---|---|
| What a region holds, its order, where it leads | docs/screens.md, or the feature's own document, whose `Code:` line names its modules |
| A principle, the frame, the transcript | DESIGN.md *Principles*, *Layout*, *Transcript* |
| Text, colour, fill, a state's look | `T-01` to `T-08`, `T-17` to `T-24`, `T-27`; tokens in `crates/ui/src/ink.rs`, `crates/ui/src/palette/setup.rs` |
| Space, size, corner, line | `T-09` to `T-16`, `T-26`; sizes in `crates/ui/src/tokens.rs` |
| A button, a field, a control's size, an icon | `C-01` to `C-22`, `T-25` |
| A page or panel | `K-01` to `K-08`, then `K-10` to `K-16` |
| Hierarchy, gaps, density, boxes | `K-01` to `K-07`, `K-19`, `K-20`, `T-26` |
| A row, a list, a strip, a filter row | `K-08`, `K-09`, `K-14`, `K-17`, `K-18`, `K-21` to `K-26`; under strain `L-01` to `L-14` |
| A form, a dialog, a list beside its detail | `K-27` to `K-32`, `W-04`, `W-05`, `L-12`, `S-13` |
| Long names, narrow widths, zoom, scrolling | `L-01` to `L-14` |
| Waiting, saving, empty, failing, refusing, a toast, a removal, motion | `S-01` to `S-15`, `W-08`, `W-09` |
| A key, focus, a word on screen | `W-01` to `W-13`; catalog.md *Keys and focus* |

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
   a size knob. When a second place needs something drawn inline, lift it into a shared
   builder in that change (into `crates/ui` when a feature crate draws it too), give it a doc
   comment.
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
   changes, review its other callers. A new size is a named constant, and the PR names it. A shared size or palette value changes only when the owner asked.
7. **Wire keys, words and saves**: each key a keymap command (catalog.md *Keys and focus*), each
   word as [`W-07`](../../../docs/ui-patterns.md#w-07-sentence-case-and-no-period-on-a-short-line) to [`W-13`](../../../docs/ui-patterns.md#w-13-counts-units-and-separators-read-one-way) say, a change the person can take back saved as [`S-04`](../../../docs/ui-patterns.md#s-04-a-change-a-person-can-take-back-shows-in-the-frame-it-is-made) to [`S-06`](../../../docs/ui-patterns.md#s-06-a-save-that-fails-puts-back-the-one-change-and-says-so-once) say
   (catalog.md, the saving row).

## States

Rest, hover, selected or open, keyboard focus, refusing, loading, waiting, empty and failed, each
by its rule (`K-03`, `K-04`, `K-24`, `T-22` to `T-24`, `C-05`, `S-02`, `S-03`, `S-09` to `S-11`,
`S-14`); the builders that draw them say how in their doc comments.

Check combined states (selected and hovered, selected and focused): feedback never erases the
selection. Walk a row's keyboard path as well as its hover. An icon-only action keeps its peers'
hit area ([`C-19`](../../../docs/ui-patterns.md#c-19-the-hit-area-is-not-the-icon)) and is named with `.named(..)`. An optical correction peers share belongs in
their builder.

## Right and wrong

Each pair: the wrong line, then the right one.

```rust
// No variant and no size: the builder's default
action("run-check").label("Run check")
action("run-check").secondary().short().label("Run check")
// Refuses the press yet keeps the pointer, and never says why
action(("plugin-update", i)).short().secondary().disabled(busy)
action(("plugin-update", i)).short().secondary().refuses(busy.then_some("Another change is running"))
// A badge drawn by hand
div().px_1p5().py_0().rounded(cx.palette().radius).bg(fill).text_color(ink)
badge(text, BadgeTone::Warning)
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

**A storybook-only change takes no review** either: one whose diff stays inside `crates/storybook`
(and `sizes.txt` for its own sizes) reaches no screen of the app. The owner's look is its review.

**The code review.** Every other implementation change in this skill's reach ends with a review its
author does not write: a fresh agent with no part in the change, started by whatever means the host
has for one, or a second session where the host has none. Where none can be
started, the report says *Not reviewed: no second agent*. It reads the code and never runs the
app. It gets the diff (`git diff BASE...HEAD -- crates .claude docs DESIGN.md AGENTS.md
GLOSSARY.md`, BASE usually main), what the change is for, the rules it touches by id, and these
risks, each to be checked in the source rather than taken on trust:

- a layout under strain: how a builder divides a shortfall, rounds a width or truncates text
  (in gpui's and taffy's source); any width where a part is cut early, overlaps or leaves its
  row; anything decided from an earlier frame;
- a control that can now be cut or wrapped: whether its tooltip says its words whole ([`L-13`](../../../docs/ui-patterns.md#l-13-a-name-that-is-cut-is-said-whole-in-its-tooltip))
  without standing over what the control opens;
- a custom element: its three phases, the rem size and zoom in each, a panic (an index, an
  unwrap, a newline handed to the text shaper);
- a test: whether it fails when its fault is put back;
- DESIGN.md Principles 2, 5 and 6, as far as the code shows;
- what the lints and `cargo test -p onehand --lib guards` cannot see.

It is told nothing of the author's own judgment, and ranks findings Critical, Important and
Minor, each with file and line, the case that breaks, and whether it read or inferred it.
One round: the author fixes the findings and proves each fix with the checks (a test put back
fails). A second round, by the same reviewer, only where the first found something Critical; then
what is left is listed as open, never dropped silently.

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
  storybook, down to the cell and what to see in it, as the command that opens it there, e.g.
  *`make storybook VIEW=matrix PART=named_row WIDTH=narrow ZOOM=150 CASE=nospaces`: the text
  axis, the clipping and the trailing act*.
- **Not yet looked at by the owner.** Said as such until the owner answers.

The pull request carries the same, without paths under `/tmp`.

## Finishing

Take the path the diff needs; neither path's evidence proves the other complete. When the owner
asked to try it first, the `ui-try` skill runs the rounds and this waits for `ui-ship`.

**Contract and skill changes only.**

1. Keep each rule with its owner: DESIGN.md the visual rules and the frame, screens.md what each
   region holds (a feature's own document its pages), UI patterns layouts and behaviour, the
   builders' doc comments what is built. This skill applies them and is never a second system.
   No rule rests on another product.
2. A rule added or changed keeps the form of *How a rule reads*; what only one screen can meet
   goes to screens.md or the feature's own document.
3. Walk realistic cases (a new settings section, a hovered selected item, a narrow dock, a shared
   token change): each reaches an existing rule or an explicit gap, never a local style.
4. Run `git diff --check` and `cargo test -p onehand --locked --lib guards`. Report the documents
   changed, the checks, and that no rendered UI was migrated.

**Implementation changes.**

1. **Run the checks**: `cargo test -p onehand --locked`, `cargo test -p <crate> --locked` for
   every other crate touched, `make clippy CLIPPY_EXTRA="-- -D warnings"` and `make fmt`. Quote
   any failure.
2. **Have the code reviewed** as *Who checks what* says (a small or storybook-only change takes
   none), or say why not.
3. **Carry the documents** in the same change: what a region holds to `docs/screens.md` (a
   feature's page to its own document), a new region's one line to DESIGN.md *Layout*, a rule to
   DESIGN.md or `docs/ui-patterns.md`, a builder to its doc comment, a token's purpose to the
   comment beside it. A departure left standing goes to `docs/known-gaps.md` with its reason.
4. **Report**: rules touched by id, the peer compared, shared builders or tokens checked (and a
   changed default's callers), failures, fixes, gaps, checks, the reviewer's findings. End on
   the handover.
