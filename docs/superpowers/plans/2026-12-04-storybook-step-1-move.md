# Storybook step 1: fonts and zoom move into `crates/ui` — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move the bundled fonts and the per-panel zoom element from `crates/app` into
`crates/ui`, so that a crate other than the app can draw in the app's fonts and zoom.

**Architecture:** `crates/ui` gains two public modules, `onehand_ui::fonts` and
`onehand_ui::zoom`, holding the moved code verbatim. The app's `zoom.rs` keeps the terminal's
half and re-exports the moved items under their old names, so its twenty call sites are not
touched. The app's `fonts.rs` is deleted, and its two callers name `onehand_ui::fonts`.

**Tech Stack:** Rust 2024, gpui (`gpui-pre 0.3.9`), the workspace Makefile.

**Spec:** `docs/superpowers/specs/2026-12-04-storybook-design.md` (*Step 1*)

## Global Constraints

- A pure move. No API is added, renamed or widened beyond the visibility the move needs.
  No size or value changes, no behaviour changes, no rule changes. In particular, `Zoom::at`
  is **not** added here; it belongs to step 2.
- Moved bodies, doc comments and tests are copied verbatim. The only edits allowed are paths:
  `include_bytes!`, `use` lines, and `pub(crate)` → `pub` where the item now crosses a crate.
- The terminal's half (`TERM_FONT`, `term_font_size`) stays in `crates/app/src/zoom.rs`.
- Font files stay in `assets/fonts/`.
- Code never cites a document. Documents that name the old paths are updated.
- Checks before the PR: `cargo test --workspace --locked`,
  `make clippy CLIPPY_EXTRA="-- -D warnings"`, `make fmt` (never bare `cargo fmt`), and
  `cargo tree -p onehand-core -i gpui-pre` still erroring.

## Review Focus

- The app draws in a different font after the move, because `register` did not run, or ran
  after `install`. The order in `crates/app/src/shell/boot.rs:632-635` must stay
  `register` then `install`. Held by review of the diff; there is no test that sees a font.
- The `include_bytes!` paths resolve to the same files. `crates/ui/src/` sits at the same depth
  as `crates/app/src/`, so `"../../../assets/fonts/…"` is unchanged; a build proves it.
- The seam guards still pass: neither moved module names a library item
  (`the_ui_crate_exposes_no_library_item`). Both use only `gpui` and `std`.
- `unreachable_pub` in `crates/ui` is satisfied: the items are `pub` inside `pub mod`s that
  `lib.rs` declares, so they are reachable.
- Strain tests that zoom (`crates/app/src/chat/transcript/strain_tests.rs:136`,
  `crates/app/src/shell/rig/strain.rs:47`) still compile and pass through the re-exports.

---

### Task 1: The zoom element moves to `onehand_ui::zoom`

**Files:**
- Create: `crates/ui/src/zoom.rs`. This is the content of `crates/app/src/zoom.rs` from its
  header through `impl Element for Zoomed`, plus the three tests `steps_land_back_on_one`,
  `clamps_both_ends` and `reset_returns_to_unzoomed`. The header's last paragraph, about the
  terminal, stays with the app (see below).
- Modify: `crates/ui/src/lib.rs`. Add `pub mod zoom;` beside `pub mod wait;`.
- Modify: `crates/app/src/zoom.rs`. Keep only:
  - a short header saying the panel zoom is the UI crate's and this module adds the
    terminal's, plus the terminal paragraph moved from the old header;
  - `pub(crate) use onehand_ui::zoom::{MAX, MIN, STEP, Zoom};`, re-exporting only what the
    app names (the compiler's unused-import lint says which; drop any it flags);
  - `TERM_FONT` and `term_font_size`, unchanged.

**Interfaces:**
- Produces: `onehand_ui::zoom::{Zoom, Zoomed, MIN, MAX, STEP}`. Same names, fields and
  methods as today: `Zoom::{factor, zoom_in, zoom_out, reset, scale, unscale}`, and
  `Zoom: Clone + Copy + Debug + PartialEq + Default`. `set` stays private.
- Consumers: `crate::zoom::Zoom` and its neighbours in the app resolve through the re-export,
  unchanged.

- [ ] **Step 1:** Create `crates/ui/src/zoom.rs` as described, and add `pub mod zoom;` to
  `lib.rs`.
- [ ] **Step 2:** Cut the moved part out of `crates/app/src/zoom.rs` and add the re-export.
- [ ] **Step 3:** Run `cargo test -p onehand-ui zoom`. Expected: the three zoom tests pass
  in `onehand-ui`.
- [ ] **Step 4:** Run `cargo check --workspace --all-targets --locked`. Expected: no errors,
  and no warning naming `zoom`.
- [ ] **Step 5:** Commit: `refactor(ui): the panel zoom is the ui crate's`.

### Task 2: The bundled fonts move to `onehand_ui::fonts`

**Files:**
- Create: `crates/ui/src/fonts.rs`, the whole of `crates/app/src/fonts.rs` verbatim, with
  `UI_FAMILY`, `MONO_FAMILY` and `register` made `pub`, and `FACES` left private.
- Delete: `crates/app/src/fonts.rs`, and `mod fonts;` in `crates/app/src/lib.rs:27`.
- Modify: `crates/ui/src/lib.rs`. Add `pub mod fonts;`.
- Modify: `crates/app/src/theme.rs:16`, to
  `onehand_ui::install(onehand_ui::fonts::UI_FAMILY, onehand_ui::fonts::MONO_FAMILY, cx);`.
- Modify: `crates/app/src/shell/boot.rs:632`, to `onehand_ui::fonts::register(cx);`.
- Modify: any other `crate::fonts::` the compiler finds (a grep found only these two).
- Docs: `AGENTS.md:252` and `DESIGN.md:307` say `onehand_ui::fonts` instead of
  `crate::fonts`. `docs/rules-and-gotchas.md:86` says `zoom.rs`, which still names a real file
  (now `crates/ui/src/zoom.rs`); make it `crates/ui/src/zoom.rs`.

**Interfaces:**
- Produces: `onehand_ui::fonts::{UI_FAMILY, MONO_FAMILY, register}`, with
  `register(cx: &mut gpui::App)`. Step 2's storybook boot calls these.

- [ ] **Step 1:** Create `crates/ui/src/fonts.rs`, add `pub mod fonts;`, and delete the app's
  module.
- [ ] **Step 2:** Repoint the two callers and the three doc lines.
- [ ] **Step 3:** Run `cargo check --workspace --all-targets --locked`. Expected: no errors.
- [ ] **Step 4:** Run `cargo test -p onehand guards`. Expected: every guard passes, the seam
  and size census included.
- [ ] **Step 5:** Commit: `refactor(ui): the bundled fonts are the ui crate's`.

### Task 3: Checks, review, PR

- [ ] **Step 1:** Run `make fmt`, then `cargo test --workspace --locked`. Expected: all pass.
- [ ] **Step 2:** Run `make clippy CLIPPY_EXTRA="-- -D warnings"`. Expected: no warnings.
- [ ] **Step 3:** Run `cargo tree -p onehand-core -i gpui-pre`. Expected: the error
  "did not match any packages".
- [ ] **Step 4:** `git diff origin/main --stat -- crates/` shows only the files above.
  `git diff origin/main -M -- crates/` shows the moved bodies as moves, changed only in paths
  and visibility.
- [ ] **Step 5:** A fresh reviewer agent reads `origin/main..HEAD` against this plan's
  Global Constraints. Fix what it confirms.
- [ ] **Step 6:** Push `refactor/ui-fonts-zoom` and open the PR
  `refactor(ui): fonts and the panel zoom move into the ui crate`. Use a plain-text body in
  house style, saying that nothing visible changes. The spec and this plan land with this PR,
  as work under way. Step 2's PR deletes them. Wait for CI, report, and ask before merging.

The `ui` skill's handover is not needed here: nothing visible changes. The PR body says so,
and names the one thing worth a glance in `make dev`: the text is still in Be Vietnam Pro and
JetBrains Mono.
