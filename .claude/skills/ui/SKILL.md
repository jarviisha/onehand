---
name: ui
description: Build, change and review onehand's UI in the app and its feature crates. Use for any colour, spacing, type, corner, shadow or size; any control, field, row, badge, box, menu or dialog; any page, panel, list or form and how it splits or stacks; any waiting, empty, failing or refusing state, toast, removal, key, focus or on-screen word; before finishing a visible change; for UI audits; and when changing the UI contract or this skill.
---

# UI

The rules live in the documents, each with an id and what checks it (`DESIGN.md`, *How a rule
reads*); this skill is how to apply them. Read the rules the change touches, not the whole set:

| Changing | Read |
|---|---|
| What a region holds, or its order | [screens.md](../../../docs/screens.md), or the feature's own document (`docs/tasks.md`, `docs/workflows.md`) |
| A principle, the window's frame, the transcript | [DESIGN.md](../../../DESIGN.md) *Principles*, *Layout*, *Transcript* |
| A colour, an ink, type, space, a corner, a line | DESIGN.md `T-01` to `T-27`; the token in the code: `crates/ui/src/tokens.rs` (shared sizes), `crates/ui/src/ink.rs` and `crates/ui/src/palette/setup.rs` (inks, fills, the palette), each with what it is for beside it |
| A control, its variant, its size, an icon | DESIGN.md `C-01` to `C-15`; [UI patterns](../../../docs/ui-patterns.md) *Control sizes*, `C-16` to `C-21`; the builder in [catalog.md](catalog.md) |
| A page, a panel, a list, a form, a dialog | UI patterns `K-01` to `K-08`, then its pattern's rules among `K-09` to `K-32`; the screen to build from in catalog.md *Patterns* |
| Anything that lays parts out in a row, a bar or a list | UI patterns *Strips*, `K-09`, and *Under strain*, `L-01` to `L-14` |
| Waiting, empty, failing, refusing, a toast, a removal | UI patterns `S-01` to `S-15` |
| A key, focus, a word | UI patterns `W-01` to `W-13`; the wiring in catalog.md *Keys and focus* |

catalog.md describes the code as it stands: a lookup, not permission to copy a caller that
departs from the contract. Visual cleanup does not authorize removing actions or
changing navigation.

## Building

Before the first line, **name the rules**: the ids the change touches, from the table above.
They go to the reviewer and into the pull request, and a rule you cannot name is one you have
not read.

1. **Find the peer.** Search the screen's labels and catalog.md for the component and its
   same-role peers across app and feature crates. Compare height, text axis, ink, icon size, spacing,
   corner and states against the contract, not only against the code. Ask only when the intended
   behaviour stays materially ambiguous.
2. **Reuse, in this order**: an `onehand_ui` builder or type in catalog.md, gpui's own elements,
   a builder of your own. The component library is reachable from `crates/ui` alone; a part
   that lacks a role gets the method there, named for the role, never a library knob. When a
   second place needs something drawn inline, lift it into a shared builder in that change
   (into `crates/ui` when a feature crate draws it too) and list it in catalog.md; never list
   one that is only proposed.
3. **Pick the pattern** by what the content is, in the least decorated container that says each
   relationship, keeping the boxes a feature requires, and build from its screen. Never add a
   card, badge, icon or fill to look finished.
4. **Measure and bound it.** A split or a stack reads the container it is given, never the window.
   Every list has a named cap and says how many it left out. Text that can run long truncates or
   wraps as its neighbours do; content of several lines grows rather than shrinking its font.
   A view that holds a name of unknown length, a trailing slot, a row of actions or a list in a
   box that scrolls takes a strain test beside its peers': it draws the view at the narrowest
   and a wide size, with short, long and unbroken words, at 100% and 150% where its region
   zooms, and with none, one and one past the cap where it lists, and reads its parts' bounds
   (`crates/app/src/shell/rig/strain.rs`; the parts are marked with `debug_selector`). A view
   in a feature crate, out of that rig's reach, reads the bounds in gpui's test window itself,
   as `crates/ui/src/page/tests.rs` does.
5. **Draw every state** (*States*) at the size its role takes, in one geometry across states, and
   check the way between them (loading to content, empty to content), not only where it lands.
   A transition (a page left and shown again, a way back, a dock hiding) keeps the state its
   rule keeps (`K-17`, `K-18`, `K-27`).
   Fix a size a component gets wrong in its shared wrapper, never at the call site.
6. **Take each token by its role**: an ink by its role and the surface under it, a gap by the
   relationship, a column page's width from `PAGE_*`, a strip's height from `BAR_H`, a row's
   from `ROW_H`. Add a token only for a missing role (`T-10`, `T-17`), and a new step in a
   scale (a type size, a corner, a spacing step, an elevation) only where the owner authorised
   a change to the system; when a shared default changes, review its other callers too. A new
   size is a named constant, and the size census fails until its list holds it: bring
   `crates/app/src/guards/sizes.txt` up to date from the test's own lines and say the size in
   the pull request. A shared size or a palette value
   changes only when the owner asked.
7. **Wire keys, words and saves**: each key a keymap command (catalog.md, *Keys and focus*),
   each word as UI patterns *Words* has it, and a change the person can take back saved as
   catalog.md's saving row shows.

## States

| State | When | Drawn as |
|---|---|---|
| Rest | always | its tokens; its text and icons in the inks their roles take (UI patterns, *Hierarchy*; `DESIGN.md`, *Icons*) |
| Hover | it can be pressed or picked | the pointer cursor (`action` sets it) and the hover step its surface takes (`DESIGN.md`, *Colour and state*); the library's own on its other controls |
| Selected or open | one of several is chosen, or its menu is open | the selected step (`DESIGN.md`, *Colour and state*) |
| Focus | the keyboard reaches it | the ring, for the keyboard only (`DESIGN.md`, *Colour and state*); row actions become available without moving content; custom elements use `.focus_visible(\|s\| s.border_color(cx.theme().ring))`, library controls draw theirs, and a field draws none (its caret shows it) |
| Refusing | it cannot act now | `.refuses(Some(why))`: no press, the arrow cursor, and `why` as its tooltip; a switch a person cannot flip is `.locked(…)` |
| Loading | it started work still running | `.loading(true)` on the button that started it, its label kept |
| Waiting, empty, failed | it shows content | UI patterns, *Waiting*, *Nothing to show*, *Failing and refusing* |

Check the combined states, selected and hovered, selected and focused: feedback never erases the
selection. Walk a row's keyboard path as well as its hover: its actions reachable, the label
still as they appear. An icon-only action keeps its peers' hit area and is named with `.named(..)`, its tooltip and
its accessible name at once; never
shrink the hit area to the SVG. An optical correction peers share belongs in their builder.

## Right and wrong

Each pair: what is wrong, the wrong line, then the right one.

```rust
// A div dressed as a button: no focus, no refusal, a cursor rule of its own
div().px_2().cursor_pointer().child("Retry").on_click(retry)
crate::controls::action("retry-task").quiet(cx).short().label("Retry…").on_click(retry)
// No variant and no size: the library's default, edged and lettered at the body size
action("run-check").label("Run check")
action("run-check").secondary().short().label("Run check")
// Refuses the press yet keeps the pointer, and never says why
action(("plugin-update", i)).short().secondary().disabled(busy)
action(("plugin-update", i)).short().secondary().refuses(busy.then_some("Another change is running"))
// A row's icon at the extra small size, under the height of a worded peer beside it
action(("session-more", i)).quiet_icon(false, cx).xsmall().icon(IconName::Ellipsis)
action(("session-more", i)).quiet_icon(false, cx).short_icon().icon(IconName::Ellipsis)
// A page form's field at the library's default size, lettered at the body size
text_input(&draft.name, cx)
text_input(&draft.name, cx).tall()
// A badge drawn by hand
div().px(CHIP_PAD_X).py(CHIP_PAD_Y).rounded(cx.palette().radius).bg(fill).text_color(ink)
badge(text, tint)
// An icon on a tinted tile, in a slot as wide as it happens to be
div().p_1().rounded(cx.palette().radius).bg(tint.fill).child(icon.text_color(tint.ink))
mark_slot(icon.small())
// The window decides, so a narrow dock in a wide window still splits
let side_by_side = window.viewport_size().width > px(900.);
let layout = list_detail(self.split.read(cx), &DOC_LIST, self.width.get(), rem);
// A page padded its own way, its width a bare number
div().px_4().py_6().child(div().max_w(rems(EDITOR_COLUMN)))
div().px_8().py_6().child(div().max_w(tokens::PAGE_PROSE))
// A subsection framed, filled and lifted to look like a group
div().p_3().border_1().border_color(theme.border).bg(theme.muted).shadow(lift(cx)).child(group)
div().v_flex().gap_2().child(heading).child(group)
```

## Who checks what

The author builds the change and proves what code and tests can prove; the owner looks at it in
the running app. The author never starts the GUI, a headless session, a screenshot or a
picture review to check a UI change: not for a feature, a fix, an audit or making a component.
The `drive` skill runs only when the owner asks for it in so many words; a request to build or
fix something is not that.

Tests in the harness are not looks. A strain test, a bounds test, a key, focus or state test
holds the part it is named for; a rule checked by *look* (`DESIGN.md`, *How a rule reads*) stays
unchecked until the owner has looked, whatever passed. So the author never calls a change
good-looking, visually consistent or visually verified from the code and tests alone.

**The code review.** An implementation change in this skill's reach ends with a review its
author does not write: a fresh agent with no part in the change, started for this alone (in
Claude Code, the Agent tool with `general-purpose`), or a second session where the host has no
subagents. Where none can be started, the report says *Not reviewed: no second agent*. It
reads the code; it never runs the app. It is given the diff
(`git diff BASE...HEAD -- crates .claude docs DESIGN.md AGENTS.md CONTEXT.md`, BASE the
branch's base, main as a rule), told what the change is for and which rules it touches, by id,
and the risks of its kind, each to be checked in the source rather than taken on trust:

- a layout under strain: how the library divides a shortfall, rounds a width or truncates a
  text (read in gpui's and taffy's own source); any width where a part is cut early, overlaps
  or leaves its row; anything decided from an earlier frame;
- a control that can now be cut or wrapped: whether it says its words whole in a tooltip
  (`L-13`), and whether the tooltip stands over what the control opens;
- a custom element: its three phases, the rem size and zoom in each, a panic (an index, an
  unwrap, a newline handed to the text shaper);
- a test: whether it fails when the fault it is named for is put back;
- every view's answer to DESIGN.md's Principles 2 (a signal only where something needs the
  person), 5 (nothing said twice) and 6 (every list bounded, saying so), as far as the code
  shows it;
- the repository's rules: the lints, the guards (among them `only_the_ui_crate_reaches_the_component_library`,
  `the_ui_crate_exposes_no_library_item`, `rows_are_drawn_by_their_builders`,
  `cap_words_are_made_in_one_place` and `no_local_meta_line_helpers`), the size
  census, no document cited in code.

It is told nothing of the author's own judgment of the work, and answers with findings ranked
Critical, Important and Minor, each with its file and line, the case that breaks, and whether
it read that in the source or inferred it. Its findings are fixed in the change and checked
again by the same reviewer, or by a fresh one given the earlier findings; at most two rounds,
after which what is left is listed as open. Nothing is dropped silently.

## Handing over

Every implementation change a person can see ends with a short handover to the owner. The
author does not wait for the owner's answer to finish the work; when the owner reports a
problem, the author goes on and fixes it.

- **Changed**: what the change does, in a few lines, and the rules it touches, by id.
- **Checked**: the checks run, each with its result, and their limits: what no test here holds.
- **To open**: the build that shows it, `make dev` or `make showcase` (with `ROOT=` where a
  project is needed), and on which branch or worktree.
- **To look at**: the view to open and a few concrete cases tied to the change, among both
  palettes, the narrowest and a wide container, a zoom other than 100%, the longest names, an
  empty list and one past its cap, a hover, the keyboard on a row, and each state it touches;
  and each rule checked by *look* it touches.
- **Not yet looked at by the owner.** Said as such until the owner has answered; implemented
  and passing the automated checks is never reported as visually checked.

The pull request carries the same, without paths under `/tmp`.

## Finishing

Take the path the diff needs; neither path's evidence proves the other complete.

**Contract and skill changes only.**

1. Keep each rule with its owner: DESIGN.md the visual rules and the frame, screens.md what each
   region holds, UI patterns layouts and behaviour, catalog.md what is built; this
   skill applies them and is never a second system. No rule rests on another product; the palette
   is onehand's own, written once in `crates/ui/src/palette/setup.rs`.
2. A rule added or changed keeps the form (`DESIGN.md`, *How a rule reads*): a new id in its
   family, never a reused one; a *When* that names a situation, not a screen; one *Unless*; and
   a *Checked by* naming a checker that exists, a test only for the part it holds. What only
   one screen can meet goes to `docs/screens.md`.
3. Follow the changed rule through this skill, catalog.md and `AGENTS.md`, resolving
   contradictions and broken links; preserve feature behaviour unless the user asked otherwise,
   and keep target rules apart from claims about the code. Walk realistic cases through the text
   (a new settings section, a row with secondary text, a hovered selected item, a narrow dock, a
   shared token change): each reaches an existing rule or an explicit implementation gap, never
   a local style.
4. Check this file's frontmatter (`name` is `ui`, its directory's name; `description` is set) and
   run `git diff --check` and `cargo test -p onehand --locked --lib guards`, which reads the
   documents. Report the documents changed, the checks and that no rendered UI was migrated.

**Implementation changes.**

1. **Run the checks**: `cargo test -p onehand --locked`,
   `cargo test -p <crate> --locked` for every other crate touched,
   `make clippy CLIPPY_EXTRA="-- -D warnings"` and `make fmt`. Quote any failure. The lints and
   the guards hold where a colour, a size, a button and the pointer are written
   (`docs/rules-and-gotchas.md`, *Guard coverage*); a site that needs one of the banned calls
   takes `#[expect(clippy::disallowed_methods, reason = "…")]` on the narrowest item, its reason
   in its own words.
2. **Have the code reviewed** as *Who checks what* says, or say why it was not.
3. **Carry the documents** in the same change: what a screen holds or its order to
   `docs/screens.md` (or the feature's own document); a principle, the frame or the transcript
   to `DESIGN.md`, which gets at most one line per new region; a rule to `DESIGN.md` or
   `docs/ui-patterns.md`, in the form above; a builder to catalog.md, a token's purpose to the comment beside it. A
   departure the change leaves standing is recorded in `docs/known-gaps.md` with its reason.
4. **Compare peers and report**: the rules the change touches, by id; the same-role component
   compared; the shared builder or tokens checked; a changed shared default's callers inspected;
   failures, fixes, remaining gaps and checks run; the code reviewer's findings, fixed or open.
   Passing tests are not evidence of visual consistency. End on the handover (*Handing over*),
   keeping what the owner observed apart from what is pending.
