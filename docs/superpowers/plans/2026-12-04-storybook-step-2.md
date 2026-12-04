# Storybook step 2: the storybook crate — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `crates/storybook`: a window, opened by `make storybook`, that draws
`onehand_ui`'s rows, heads and strips side by side, and one part at a time as a strain matrix.
It uses the app's fonts, palette and zoom.

**Architecture:** The library holds one entity, `Storybook`, with three views and nothing else
of state. Views are plain functions of sample values. The example's `main` calls
`onehand_storybook::run()`. The crate is held to the same guards as every UI crate.

**Tech Stack:** Rust 2024, gpui (`gpui-pre 0.3.9`), `gpui_platform`, `onehand-ui`,
`onehand-core` (value types only).

**Spec:** `docs/superpowers/specs/2026-12-04-storybook-design.md` (*Step 2*, and *What the
storybook may depend on*)

## Global Constraints

- Dependencies: `onehand-ui`, `gpui`, `gpui_platform`, `onehand-core` (value types only).
  Dev-dependency: `gpui` with `test-support`, and `onehand-ui` with `test-support`. Never
  `onehand`, a feature crate, `gpui-component`, `gpui-base` or `gpui-kit-assets`.
- No model, drive, session or I/O. Handlers do nothing. No state is faked: a builder gets only
  what its API takes, and a missing state shows *not applicable*.
- No builder's API is widened. The one addition to `crates/ui` is `Zoom::at`.
- The matrix offers exactly seven parts: `named_row`, `lead_row`, `fold_row`, `pick_row`,
  `tree_row`, `page_head`, `tab_chip`.
- The matrix columns are short name · words (`"word ".repeat(40)`) · unbroken (`"x".repeat(200)`)
  · refusing · at work. Its rows are wide/narrow × 100%/150%.
- A cell's width is fixed, outside the zoom. The cell is `flex_none` and clips overflow. The
  grid scrolls both ways in a plain box, not a flex column.
- Every size is a named rem constant listed in `crates/app/src/guards/sizes.txt`. No colour is
  written by hand.
- Code never cites a document. `#![warn(unreachable_pub)]`. Split any file before ~800 lines.
- The agent never runs the storybook window. Only its tests run.
- Checks: `cargo test --workspace --locked`, `make clippy CLIPPY_EXTRA="-- -D warnings"`,
  `make fmt`.

## Review Focus

- **Zoom given more room.** A 150% cell must not be wider than its 100% twin. Task 5 tests that
  the cell's bounds are the same width at both zooms.
- **A cell that shrinks to fit.** With five wide columns, flex may shrink the cells. Task 5
  tests that a narrow cell's bounds equal `NARROW` at 100%.
- **A view that panics in paint or prepaint but not in render**, for example a `Zoomed` whose
  rem override breaks. Task 2's test draws every view in both palettes through
  `VisualTestContext::draw`, which runs all three phases.
- **Icons drawing nothing** because the assets were not served. `run()` builds the
  application `.with_assets(onehand_ui::Assets)`. Held by review, since a test cannot see it.
- **The example drawing UI itself**, out of the guards' reach. It is one call. Held by review.

---

### Task 1: `Zoom::at`

**Files:** Modify `crates/ui/src/zoom.rs`.

**Interfaces:** Produces `pub fn at(factor: f32) -> Zoom` in `impl Zoom`. It snaps to the step
and clamps, exactly as `set` does.

- [ ] **Step 1:** Write a test `at_snaps_and_clamps`: `Zoom::at(1.5).factor() == 1.5`,
  `Zoom::at(1.04).factor() == 1.0`, `Zoom::at(9.).factor() == MAX`.
- [ ] **Step 2:** Run `cargo test -p onehand-ui zoom`. Expected: it fails to compile (no `at`).
- [ ] **Step 3:** Add `at`, built from `Zoom::default()` and `set`.
- [ ] **Step 4:** Run `cargo test -p onehand-ui zoom`. Expected: 4 passed.
- [ ] **Step 5:** Commit: `feat(ui): a zoom made at a factor`.

### Task 2: The crate, its boot, the frame and the draw test

**Files:**
- Create `crates/storybook/Cargo.toml`, a package `onehand-storybook` with lib `onehand_storybook`
  and the dependencies above.
- Create `crates/storybook/examples/storybook.rs`: `fn main() { onehand_storybook::run() }`.
- Create `crates/storybook/src/lib.rs`: the header, `#![warn(unreachable_pub)]`, the modules,
  and `pub fn run()`.
- Create `crates/storybook/src/frame.rs`: `Storybook`.
- Create `crates/storybook/src/sample.rs`: the samples and the named sizes.
- Create `crates/storybook/src/tests.rs`.
- Modify the root `Cargo.toml`'s `members`, the Makefile (`OURS` gets
  `-p onehand-storybook`; a `storybook` target that runs
  `cargo run -p onehand-storybook --example storybook`, with a `##` help line), and
  `ui_sources()` in `crates/app/src/guards.rs` (add `"crates/storybook/src"`).

**Interfaces:**
- `pub fn run()`. Builds `gpui_platform::application().with_assets(onehand_ui::Assets)`, then
  calls `setup(cx)` and opens one window with `onehand_ui::window_options()`, whose root is
  `onehand_ui::window_root(storybook.into(), window, cx)`.
- `pub(crate) fn setup(cx: &mut App)`. In this order: `onehand_ui::init`,
  `onehand_ui::hear_key_up(cx, |_, _, _| {})`, `onehand_ui::fonts::register`,
  `onehand_ui::install(fonts::UI_FAMILY, fonts::MONO_FAMILY, cx)`. The test calls it too.
- `pub(crate) enum View { Rows, Strips, Matrix }` with `pub(crate) const ALL: [View; 3]` and
  `fn label(self) -> &'static str` ("Rows", "Heads and strips", "Strain matrix").
- `pub(crate) enum Part { NamedRow, LeadRow, FoldRow, PickRow, TreeRow, PageHead, TabChip }`
  with `ALL: [Part; 7]` and `fn label(self) -> &'static str` (the builder's name).
- `pub(crate) struct Storybook { view: View, part: Part, mode: onehand_ui::Mode, focus: FocusHandle }`
  with `fn new(cx: &mut Context<Self>) -> Self` (Rows, NamedRow, Light) and
  `pub(crate) fn show(&mut self, view: View, part: Part, cx: &mut Context<Self>)`.
  It implements `Render`. Layout: the top strip (`onehand_ui::strip`) holds a
  `switch("mode", ["Light","Dark"], …)` that calls `onehand_ui::set_mode` and stores the mode.
  Below the strip: a list `VIEWS_W` wide of `pick_row` per `View`, beside the chosen view.
  When the view is Matrix, the list goes on with a `pick_row` per `Part`. Until Tasks 3–5
  land, each view draws `onehand_ui::hint(label, cx)`.
- `sample.rs`: `pub(crate) const SHORT: &str = "Notes";`, `pub(crate) fn words() -> String`,
  `pub(crate) fn unbroken() -> String`, and the sizes: `VIEWS_W: Rems = rems(12.5)`,
  `NARROW: Rems = rems(8.75)` (the narrowest list pane the app gives: the min of the Files
  tree and the Markdown list), `WIDE: Rems = rems(26.25)` (the widest those lists may be
  dragged to). Each has a doc comment saying where its value comes from, in words, not paths
  to documents.

- [ ] **Step 1:** Write `every_view_draws_in_both_palettes` in `src/tests.rs`. It calls
  `cx.update(setup)`, opens `onehand_ui::add_root_window(cx, |_, cx| cx.new(Storybook::new))`,
  and gets the entity back. Then, for each mode in `[Light, Dark]`, each `View::ALL` and each
  `Part::ALL`, it calls `show`, sets the mode, and runs
  `cx.draw(point(px(0.), px(0.)), size(px(1280.), px(800.)), |_, _| entity.clone().into_any_element())`.
  The test passes if nothing panics.
- [ ] **Step 2:** Run `cargo test -p onehand-storybook`. Expected: it fails to compile.
- [ ] **Step 3:** Write the crate, the Makefile lines, the member, and the `ui_sources` line.
  Add `NARROW`, `WIDE` and `VIEWS_W` to `sizes.txt` in the census's format.
- [ ] **Step 4:** Run `cargo test -p onehand-storybook` and `cargo test -p onehand guards`.
  Expected: both pass. A guard failure is fixed in the storybook's code, never by loosening a
  guard.
- [ ] **Step 5:** Commit: `feat(storybook): a window onto onehand_ui, its frame and boot`.

### Task 3: The Rows view

**Files:** Create `crates/storybook/src/rows.rs`, and wire it into `frame.rs`.

**Interfaces:** `pub(crate) fn rows(focus: &FocusHandle, cx: &App) -> AnyElement`, also
`pub(crate) fn row(part: Part, name: &str, case: Case, focus: &FocusHandle, cx: &App) -> AnyElement`,
which Task 5 reuses. `pub(crate) enum Case { Plain, Refusing, AtWork, Picked }`.

Content, one column of width `WIDE`:
- *Same name.* `named_row(…, SHORT).line("2 hours ago")`, `lead_row(…, SHORT)`,
  `fold_row(…, SHORT).detail("2 hours ago")`, `pick_row(…, false, SHORT)`, and
  `tree_row(…, 0, false, cx).child(cut_name(…, SHORT))`. Each takes a meta line only where its
  API takes one, as written here.
- *Their states.* Picked: `pick_row(…, true, …)` and `tree_row(…, true, …)`. With actions:
  `named_row`/`lead_row` `.acts("Notes", acts)`. Refusing: one `RowAct::new("Open", noop)
  .refuses(Some("Not while it runs")).answer(true)`. At work: one
  `RowAct::new("Open", noop).loading(true).answer(true)`. Any builder without the state gets a
  line `"<builder> — not applicable"` drawn with `onehand_ui::hint`.

- [ ] **Step 1:** Implement, and replace the Rows placeholder.
- [ ] **Step 2:** Run `cargo test -p onehand-storybook` and `cargo test -p onehand guards`.
  Expected: pass.
- [ ] **Step 3:** Commit: `feat(storybook): rows side by side`.

### Task 4: The Heads and strips view

**Files:** Create `crates/storybook/src/strips.rs`, and wire it into `frame.rs`.

**Interfaces:** `pub(crate) fn strips(cx: &App) -> AnyElement`.

Content, stacked at width `WIDE`, each labelled with its builder's name in a `hint` above it:
`page_head(SHORT, Some(meta line), vec![one action], cx)`; `page_top(None, [a search-like
hint])`; `strip(cx)`, `workbench_strip(cx)`, `mode_strip(cx)`, each with `SHORT` at the start
and one `strip_control` at the end; and `tab_bar(cx)` holding three `tab_chip`s, one chosen.

- [ ] **Step 1:** Implement, and replace the placeholder.
- [ ] **Step 2:** Run the two test commands from Task 3. Expected: pass.
- [ ] **Step 3:** Commit: `feat(storybook): heads and strips side by side`.

### Task 5: The Strain matrix

**Files:** Create `crates/storybook/src/matrix.rs` (and `matrix/tests.rs`), and wire it into
`frame.rs`.

**Interfaces:**
- `pub(crate) enum Column { Short, Words, Unbroken, Refusing, AtWork }`, with `ALL` and
  `label`.
- `pub(crate) fn applies(part: Part, column: Column) -> bool`. It is false for Refusing/AtWork
  except on `NamedRow`, `LeadRow` and `PageHead` (the parts that take actions).
- `pub(crate) fn matrix(part: Part, focus: &FocusHandle, cx: &App) -> AnyElement`.
- `fn cell(part, column, width: Rems, zoom: Zoom, focus, cx) -> AnyElement`. It returns
  `div().debug_selector(..).flex_none().w(width).overflow_hidden().child(zoom.scale(content))`.
  The content comes from `rows::row` for row parts, `page_head` for `PageHead`, and a
  `tab_bar` holding one `tab_chip` for `TabChip`. A column that does not apply gives
  `hint("not applicable")`. The debug selector is
  `"cell-{part}-{column}-{wide|narrow}-{100|150}"`.
- The grid: a header row of column labels, then four rows (wide 100, wide 150, narrow 100,
  narrow 150), each an `h_flex` of five cells. All of it sits inside
  `div().id("matrix").size_full().overflow_scroll()`: a plain box, with the grid inside it.

- [ ] **Step 1:** Write `matrix/tests.rs`. `applies_only_where_the_part_takes_actions` checks
  `applies` against the table above. `a_cell_keeps_its_width_under_zoom` draws the matrix for
  `NamedRow` in a window 1280 wide and asserts, with `cx.debug_bounds`:
  - the narrow cells' widths at 100% and 150% are equal, and equal to `NARROW` at the window's
    rem;
  - the wide cells' widths equal `WIDE`.

  Use a `SLACK` of `px(0.5)`, as the app's strain rig does.
- [ ] **Step 2:** Run `cargo test -p onehand-storybook matrix`. Expected: it fails (no
  `matrix`).
- [ ] **Step 3:** Implement, and replace the placeholder.
- [ ] **Step 4:** Run `cargo test -p onehand-storybook` and `cargo test -p onehand guards`.
  Expected: pass.
- [ ] **Step 5:** Commit: `feat(storybook): the strain matrix`.

### Task 6: Documents, checks, review, PR

**Files:**
- `AGENTS.md`: add `make storybook` to *Commands*; add a `crates/storybook` row to *Repo
  layout*; and in the rule "The agent does not run the app", say that this covers the
  storybook too.
- `.claude/skills/ui/SKILL.md`: the handover's *To open* gains `make storybook`. Add the
  instruction that a change to a `crates/ui` builder names the exact path to look at, with the
  spec's example (`make storybook` → Strain matrix → `named_row` → narrow, 150%, unbroken
  name: check the text axis, the clipping and the trailing action).
- Delete `docs/superpowers/specs/2026-12-04-storybook-design.md` and both plans. Before
  deleting, check that every behaviour they describe is said in AGENTS.md, the skill, or the
  crate's module header (`src/lib.rs`), whose header states the boundary and the anti-goals
  in its own words.

- [ ] **Step 1:** Write the documents and the header. Delete the spec and plans.
- [ ] **Step 2:** Run `make fmt`, `cargo test --workspace --locked`,
  `make clippy CLIPPY_EXTRA="-- -D warnings"` and `cargo tree -p onehand-core -i gpui-pre`.
  Expected: all pass, and the last errors with "did not match any packages".
- [ ] **Step 3:** A fresh opus reviewer reads `origin/main..HEAD` against the spec (from git
  history) and this plan's Review Focus. Fix what it confirms.
- [ ] **Step 4:** Push `feat/storybook` and open
  `feat(storybook): a window onto onehand_ui's parts, side by side and under strain`, with a
  house-style body and a handover listing what to open and look at. Wait for CI, report, and
  ask before merging.
