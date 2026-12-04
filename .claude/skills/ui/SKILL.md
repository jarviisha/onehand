---
name: ui
description: Build, change and review onehand's UI in the app and its feature crates. Use for any colour, spacing, type, corner, shadow or size; any control, field, row, badge, box, menu or dialog; any page, panel, list or form and how it splits or stacks; any waiting, empty, failing or refusing state, toast, removal, key, focus or on-screen word; before finishing a visible change; for UI audits; and when changing the UI contract or this skill.
---

# UI

The rules live in the documents, each with an id and what checks it (`DESIGN.md`, *How a rule
reads*); this skill is how to apply them. Read the rules the change touches, not the whole set:

| Changing | Read |
|---|---|
| What a region holds, its order, where it leads | [screens.md](../../../docs/screens.md), or the feature's own document (`docs/tasks.md`, `docs/workflows.md`, …) |
| A principle, the window's frame, the transcript | DESIGN.md *Principles*, *Layout*, *Transcript* |
| A colour, an ink, type, space, a corner, a line | DESIGN.md `T-01` to `T-27`; the tokens: `crates/ui/src/tokens.rs` (sizes), `crates/ui/src/ink.rs` and `crates/ui/src/palette/setup.rs` (inks, fills, the palette) |
| A control, its variant, its size, an icon | DESIGN.md `C-01` to `C-15`; [UI patterns](../../../docs/ui-patterns.md) `C-16` to `C-21`; the builder in [catalog.md](catalog.md) |
| A page, a panel, a list, a form, a dialog | UI patterns `K-01` to `K-08`, then its pattern's rules among `K-09` to `K-32`; the screen to build from in catalog.md *Patterns* |
| Anything that lays parts out in a row, a bar or a list | UI patterns `K-09` and `L-01` to `L-14` |
| Waiting, empty, failing, refusing, a toast, a removal | UI patterns `S-01` to `S-15` |
| A key, focus, a word | UI patterns `W-01` to `W-13`; catalog.md *Keys and focus* |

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
3. **Pick the pattern** by what the content is (`K-01`), in the least decorated container that
   says each relationship, and build from its screen. Never add a card, badge, icon or fill to
   look finished.
4. **Measure and bound it** (`L-*`, `K-26`). A view that holds a name of unknown length, a
   trailing slot, a row of actions or a scrolling list takes a strain test beside its peers':
   narrowest and a wide size; short, long and unbroken words; 100% and 150% where its region
   zooms; none, one and one past the cap where it lists; then read its parts' bounds
   (`crates/app/src/shell/rig/strain.rs`, parts marked with `debug_selector`). A feature crate's
   view, out of that rig's reach, reads bounds in gpui's test window, as
   `crates/ui/src/page/tests.rs` does.
5. **Draw every state** (*States*) in one geometry, and check the way between them (loading to
   content, empty to content), not only where it lands. A transition keeps the state its rule
   keeps (`K-17`, `K-18`, `K-27`). Fix a size a component gets wrong in its shared wrapper,
   never at the call site (`C-17`).
6. **Take each token by its role** (`T-10`, `T-17`, `T-21`): `PAGE_*` for a column page's width,
   `BAR_H` for a strip, `ROW_H` for a row. Add a token only for a missing role, and a new step in
   a scale only where the owner authorised a change to the system; when a shared default
   changes, review its other callers. A new size is a named constant; the size census fails
   until `crates/app/src/guards/sizes.txt` holds it (update it from the test's own lines) and
   the PR names it. A shared size or palette value changes only when the owner asked.
7. **Wire keys, words and saves**: each key a keymap command (catalog.md *Keys and focus*), each
   word as `W-07` to `W-13` say, a change the person can take back saved as `S-04` to `S-06` say
   (catalog.md, the saving row).

## States

| State | Drawn as |
|---|---|
| Rest | its tokens and inks (`K-03`, `C-13`) |
| Hover | the pointer cursor (`action` sets it) and the hover fill (`T-22`, `K-04`) |
| Selected or open | the selected step (`T-23`) |
| Focus | the ring, keyboard only (`T-24`); custom elements `.focus_visible(\|s\| s.border_color(cx.palette().ring))`, library controls draw theirs, a field none (its caret shows it); row actions appear without moving content (`K-24`) |
| Refusing | `.refuses(Some(why))` (`C-05`, `S-11`); a switch that cannot flip `.locked(…)` |
| Loading | `.loading(true)` on the button that started it, its label kept (`S-03`) |
| Waiting, empty, failed | `S-02`, `S-14`, `S-09`, `S-10` |

Check combined states (selected and hovered, selected and focused): feedback never erases the
selection. Walk a row's keyboard path as well as its hover. An icon-only action keeps its peers'
hit area (`C-19`) and is named with `.named(..)`. An optical correction peers share belongs in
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

**The code review.** An implementation change in this skill's reach ends with a review its
author does not write: a fresh agent with no part in the change (in Claude Code, the Agent tool
with `general-purpose`), or a second session where the host has no subagents. Where none can be
started, the report says *Not reviewed: no second agent*. It reads the code and never runs the
app. It gets the diff (`git diff BASE...HEAD -- crates .claude docs DESIGN.md AGENTS.md
CONTEXT.md`, BASE usually main), what the change is for, the rules it touches by id, and these
risks, each to be checked in the source rather than taken on trust:

- a layout under strain: how the library divides a shortfall, rounds a width or truncates text
  (in gpui's and taffy's source); any width where a part is cut early, overlaps or leaves its
  row; anything decided from an earlier frame;
- a control that can now be cut or wrapped: whether its tooltip says its words whole (`L-13`)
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
- **To open**: `make dev` or `make showcase` (with `ROOT=` where a project is needed), and the
  branch or worktree.
- **To look at**: the view and a few concrete cases tied to the change: both palettes, the
  narrowest and a wide container, a zoom other than 100%, the longest names, an empty list and
  one past its cap, a hover, the keyboard on a row, each state it touches, and each rule checked
  by *look* it touches.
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
   `cargo test -p onehand --locked --lib guards`, which reads the documents. Report the
   documents changed, the checks, and that no rendered UI was migrated.

**Implementation changes.**

1. **Run the checks**: `cargo test -p onehand --locked`, `cargo test -p <crate> --locked` for
   every other crate touched, `make clippy CLIPPY_EXTRA="-- -D warnings"` and `make fmt`. Quote
   any failure. A site that needs a banned call takes
   `#[expect(clippy::disallowed_methods, reason = "…")]` on the narrowest item.
2. **Have the code reviewed** as *Who checks what* says, or say why not.
3. **Carry the documents** in the same change: what a region holds, its order or where it
   leads to `docs/screens.md` (a feature's page to its own document), and a new region's one line
   to DESIGN.md *Layout*; a principle, the frame
   or the transcript to DESIGN.md; a rule to DESIGN.md or `docs/ui-patterns.md`, in the form
   above; a builder to its doc comment and catalog.md; a token's purpose to the comment beside
   it. A departure left standing goes to `docs/known-gaps.md` with its reason.
4. **Report**: rules touched by id, the peer compared, shared builders or tokens checked (and a
   changed default's callers), failures, fixes, gaps, checks, the reviewer's findings. End on
   the handover.
