# UI builders Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every UI role that still repeats by hand (meta lines, cap words, the page list box, four row shapes, dialogs, page form problems, danger acts) is drawn by one builder in `crates/ui`, every caller moved, guards tightened, and the prose rules those builders now hold shortened.

**Architecture:** One PR on branch `refactor/ui-builders`, one commit (or a short run of commits) per role, in the spec's order. Words that are GUI-free (the cap words) live in `onehand-core` and are re-exported by `crates/ui`; everything drawn lives in `crates/ui`, named by role, with no layout setter and no library type in its public API.

**Tech Stack:** Rust, GPUI (`gpui-pre`), gpui-component behind `crates/ui`, cargo tests and the source-scan guards in `crates/app/src/guards/`.

**Spec:** `docs/superpowers/specs/2026-12-03-ui-builders-design.md`

## Global Constraints

- Work in the fixed worktree `~/development/rust-projects/onehand-gpui-w1`: `git fetch origin && git switch -C refactor/ui-builders origin/main`. Never `git worktree add`.
- Every commit leaves green: `cargo test --workspace --locked`, `make clippy CLIPPY_EXTRA="-- -D warnings"`, `make lint`. Format with `make fmt`, never bare `cargo fmt`.
- Builders take content, never layout: no width, padding, gap, ink or alignment setter; a size is a role (`DialogSize::Form`), never a number.
- No library type in `onehand_ui`'s public API (`the_ui_crate_exposes_no_library_item`).
- No hard-coded colour or size; a moved or new size constant updates `crates/app/src/guards/sizes.txt` from the census test's own output and is named in the PR.
- Code never cites a document (no `K-26`, no `ui-patterns.md` in comments or strings).
- Files stay under ~800 lines of code; split along a seam in the same commit if a move pushes one past.
- New `crates/ui` modules are listed in `crates/ui/src/lib.rs` and each new public builder in `.claude/skills/ui/catalog.md` in the commit that adds it.
- Cap wording, fixed by the spec: `{n} more not shown`, `{n} more {noun} not shown`, `{n} earlier not shown`, `{n} earlier {noun} not shown`, the noun agreeing with `n`; an optional hint follows as `; {hint}`. Filter wording: `Showing {shown} of {total}`.
- The agent never runs the app; the owner looks. The PR ends with the `ui` skill's handover, grouped by screen.
- Commit messages: `type(scope): summary`, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

- A list whose count is exactly the cap, or one past it: the cap line shows only when something was left out, with `1 more step not shown` in the singular. → `cut_words_agree_with_their_count` (Task 3) and the `list_box` tests (Task 4).
- A row given keyboard focus where it had none, then the list shrinks under it (a run finishes, a filter narrows): focus must not stay on a row no longer drawn. → `a_kept_handle_past_the_list_is_not_drawn` (Task 5).
- A dialog in a window shorter or narrower than its role's size: still held inside the window, its body scrolling. → `a_dialog_role_never_runs_past_the_window` (Task 8).
- Enter in a dialog row (`lead_row` inside the host-project dialog) opens the row and does not also press the dialog's primary. → `enter_on_a_lead_row_in_a_dialog_opens_the_row` (Task 1).
- A long unbroken name in a `lead_row` carrying badges and facts at the narrowest width: the facts stay whole, the name gives way, badges give way before the name. → `lead_row_badges_give_way_before_the_name` (Task 5).

---

### Task 1: The open minors of PR #500

**Files:**
- Modify: `crates/app/src/chat/pane/project_page/host.rs:~466`, `crates/app/src/dialogs/host_project.rs:~464` (and their state that keeps the handles)
- Modify: `crates/app/src/guards/seam.rs` (`library_items_exposed_by_ui`)
- Modify: `DESIGN.md` (C-14; the stale path near line 416), `docs/rules-and-gotchas.md` (stale paths near lines 112 and 116)
- Test: `crates/ui/src/lead_row/tests.rs`, `crates/ui/src/field/tests.rs`

**Interfaces:**
- Produces: no new API. `lead_row(name, &FocusHandle, title)` keeps its signature.

- [ ] **Step 1: Write the failing tests**
  - `enter_on_a_lead_row_in_a_dialog_opens_the_row` in `crates/ui/src/lead_row/tests.rs`: open a `Dialog` whose content holds a `lead_row` with `.opens(press)` and whose `on_ok` counts; focus the row, dispatch Enter; assert the row's press ran once and `on_ok` did not.
  - `input_context_is_on_every_field_kind` in `crates/ui/src/field/tests.rs`: the existing `INPUT_CONTEXT` check, run for `TextArea` and `CodeBuffer` as well as `TextBox`.
  - In `seam.rs`, a unit test `exposure_scan_sees_fields_and_impls` feeding `library_items_exposed_by_ui`'s line scan (factor the per-file scan into `fn exposed_in(text: &str) -> Vec<String>`) a source holding `pub struct A { pub x: gpui_component::Foo }`, `impl gpui_component::Bar for A {}` and `impl From<Glyph> for gpui_component::Icon {}`, and asserting all three are reported.
- [ ] **Step 2: Run them and see them fail**
  Run: `cargo test -p onehand-ui enter_on_a_lead_row_in_a_dialog input_context_is_on_every_field_kind && cargo test -p onehand exposure_scan_sees`
  Expected: the seam test FAILS (fields and impls not seen). The others may already pass; if so, check that each test fails when its fault is put back (remove the row's `on_dialog_confirm`, or the context on `TextArea`) and keep it.
- [ ] **Step 3: Implement**
  - `exposed_in` also reports a `pub` field line naming a library path or an imported library name, and an `impl … for …` line naming one, outside private modules. Run the real guard; fix or privatise anything it now reports in `crates/ui`.
  - The two `lead_row` callers keep one handle per row up to their list's cap (`HOST_SESSIONS_CAP`, `BROWSE_CAP`) in the entity that draws them, grown on demand in the entity's update (not in render), and drop `unwrap_or_else(|| cx.focus_handle())`.
  - DESIGN C-14: *Checked by* says what the API holds without claiming no other size is reachable (`Glyph` is `Styled`): `api` for the role sizes `beside_meta`/`beside_chrome`, review for a size set through `Styled`.
  - Fix each path at the cited lines that no longer resolves after #500 (check each named file or item exists; leave correct ones).
- [ ] **Step 4: Run tests**
  Run: `cargo test -p onehand-ui && cargo test -p onehand guards`
  Expected: PASS.
- [ ] **Step 5: Commit** `fix(ui): close the open minors of the UI seam`

### Task 2: Meta lines

**Files:**
- Create: `crates/ui/src/lines.rs`, `crates/ui/src/lines/tests.rs`
- Modify: `crates/ui/src/lib.rs`; every helper and site below
- Remove local helpers: `muted_line` closures in `app/tasks_page.rs:186`, `app/workspace_page.rs:293`, `app/board_page/column.rs:96`, `app/chat/pane/project_page.rs:463`; `fn muted_line` in `app/tasks_page/detail.rs:776` (and its imports in `detail/visits.rs`); `fn warning_line` in `detail/visits.rs:297` where it is a blocker; `said` closures in `app/settings/projects.rs:236`, `app/settings/projects/routes.rs:90`, `project_page/worktrees_box.rs:147`; `meta` in `app/dialogs/host_project.rs:458`; `line` in `project_page/host.rs:328`; `nothing_yet` body in `app/schedules_page.rs:562`; `note` in `app/rail.rs:372` (body only; its `ROW_H` slot and mark stay the rail's) and `claude-plugins/view/details.rs:193`; `more_text` in `app/chat/composer/popup.rs:561` (its line only); the `line` closure in `issues/view/page.rs:523`.
- Move to `problem_line`: the dialog blocker lines at `dialogs.rs:459`, `host_project.rs:341`, `build_host.rs:98`, `route.rs:100`, `column.rs:191`, `branch.rs:81,193`, `offload.rs:114`, `start_task.rs:144`, and `offload_box.rs:125,179`, `host_project.rs:521`.
- Move to `waiting_line`: `workspace_page.rs:503,509,542`, `detail/visits.rs:288`, `settings/hosts.rs:274`.
- Size drift fixed: `settings/agents.rs:314`, `settings/hosts.rs:364`, `settings/telegram.rs:283` move from the chrome size to `meta_line`.

**Interfaces:**
- Produces (in `onehand_ui`):
  - `pub fn meta_line(words: impl Into<SharedString>, cx: &App) -> AnyElement` — the meta size, muted ink, one line that wraps, no inset.
  - `pub fn waiting_line(words: impl Into<SharedString>, cx: &App) -> AnyElement` — as `meta_line`; its own role so a later delay lives in one place.
  - `pub fn problem_line(words: impl Into<SharedString>, cx: &App) -> AnyElement` — the meta size, the danger status ink.

Scope rule (spec): only lines standing in a content's place move. A `text_xs` muted part inside a row, or a caption under a title, stays. Where a container needs the line on its rows' text axis, the container wraps it (`div().px_2().child(meta_line(..))`); the line has no inset of its own.

- [ ] **Step 1: Write the failing test** `meta_lines_take_the_meta_size_and_their_inks` in `crates/ui/src/lines/tests.rs`: draw each in a test window (`test-support`), read the text style through `debug_selector` bounds or the element's refined style; assert `meta_line` and `waiting_line` take `muted_foreground` and `problem_line` the danger status ink, all at the meta text size.
- [ ] **Step 2: Run it**: `cargo test -p onehand-ui meta_lines_take` — FAIL (not defined).
- [ ] **Step 3: Implement** the three in `lines.rs`; export from `lib.rs`.
- [ ] **Step 4: Move every site listed above**, deleting each local helper as its last use goes. Add a guard `no_local_meta_line_helpers` in `crates/app/src/guards/words.rs`: no UI source outside `crates/ui` defines a fn or closure named `muted_line`, `said`, `warning_line` or `more_text` (a cheap regex over `let NAME =` / `fn NAME(`).
- [ ] **Step 5: Run** `cargo test --workspace --locked && make clippy CLIPPY_EXTRA="-- -D warnings"` — PASS.
- [ ] **Step 6: Commit** `refactor(ui): one builder for a meta line, a waiting line and a problem`

### Task 3: Cut words and the cap line

**Files:**
- Create: `crates/core/src/cut.rs` (+ `pub mod cut;` in `crates/core/src/lib.rs`), tests inline under `#[cfg(test)]`
- Modify: `crates/ui/src/lines.rs` (`cut_line`), `crates/ui/src/menu.rs` (`Menu::cut`), `crates/ui/src/lib.rs` (re-export)
- Modify: every site in the census' section 1 (inline lines, menus, *Showing N of M*), listed in the spec's evidence; `crates/core/src/host/build.rs:444`; `crates/markdown/src/document.rs:212` (gets its count)
- Remove: `more_not_shown` in `crates/app/src/settings.rs:369` and `crates/app/src/projects.rs:278` (the `WORKTREES_SHOWN` cap stays in `projects.rs`)
- Keep as they are: `settings/telegram.rs:366` (*older not kept*), `rail.rs:405` (the *N more* button), `chat/store.rs:481` (a statement, no count)
- Guard: `crates/app/src/guards/words.rs`

**Interfaces:**
- Produces (in `onehand_core::cut`, re-exported as `onehand_ui::{Cut, Noun, shown_of}`):
  ```rust
  pub struct Noun { /* one, many */ }
  impl Noun { pub const fn new(one: &'static str, many: &'static str) -> Self }
  pub struct Cut { /* left_out, earlier: bool, noun: Option<Noun>, hint: Option<String> */ }
  impl Cut {
      pub fn more(left_out: usize) -> Self;      // stands under its list
      pub fn earlier(left_out: usize) -> Self;   // a history read newest last; stands above it
      pub fn of(self, noun: Noun) -> Self;
      pub fn hint(self, words: impl Into<String>) -> Self;
      pub fn left_out(&self) -> usize;
      pub fn stands_above(&self) -> bool;
      pub fn words(&self) -> Option<String>;     // None when nothing was left out
  }
  pub fn shown_of(shown: usize, total: usize) -> Option<String>; // None when shown >= total
  ```
- Produces (in `onehand_ui`): `pub fn cut_line(cut: &Cut, cx: &App) -> Option<AnyElement>` (a `meta_line` of `cut.words()`), and `Menu::cut(self, cut: &Cut) -> Self` (a still heading, nothing when `words()` is `None`). The caller places `cut_line` above its rows when `stands_above()`; `list_box` (Task 4) does it itself.

- [ ] **Step 1: Write the failing test** `cut_words_agree_with_their_count` in `cut.rs`:
  ```rust
  assert_eq!(Cut::more(0).words(), None);
  assert_eq!(Cut::more(3).words().unwrap(), "3 more not shown");
  assert_eq!(Cut::more(1).of(Noun::new("step", "steps")).words().unwrap(), "1 more step not shown");
  assert_eq!(Cut::earlier(4).of(Noun::new("visit", "visits")).words().unwrap(), "4 earlier visits not shown");
  assert_eq!(Cut::more(2).hint("narrow the search").words().unwrap(), "2 more not shown; narrow the search");
  assert!(Cut::earlier(1).stands_above() && !Cut::more(1).stands_above());
  assert_eq!(shown_of(50, 50), None);
  assert_eq!(shown_of(50, 120).unwrap(), "Showing 50 of 120");
  ```
- [ ] **Step 2: Run**: `cargo test -p onehand-core cut_words_agree` — FAIL.
- [ ] **Step 3: Implement** `cut.rs`, `cut_line`, `Menu::cut`, the re-exports.
- [ ] **Step 4: Move every site.** "older" becomes `Cut::earlier`; "+N more", "and N more", "… N more", "N more" all become `Cut::more` with a noun where the old words named one (`attachment`, `label`, `workflow`, `step`, `host`, `folder`, `option`, `visit`, `run`, `line`, `file`, `diff line`, `row`). The hint suffixes (`narrow the search`, `keep typing to narrow`, `remove visible items to reveal them`, `set them by id below`, the workflows grid's path) become `.hint(..)`. The two lines that stood above their list (`detail/visits.rs:48`, `tasks_page/detail.rs:770`) use `Cut::earlier`.
- [ ] **Step 5: Guard** `cap_words_are_made_in_one_place` in `guards/words.rs`: no string literal in UI sources or `crates/core/src` outside `crates/core/src/cut.rs` contains `not shown` or `Showing `, except `chat/store.rs`'s statement (named in the guard with its reason). Put one site back to check it fails.
- [ ] **Step 6: Run** `cargo test --workspace --locked` — PASS (update any existing test asserting old wording, e.g. `past_the_cap_the_page_says_how_many_more`).
- [ ] **Step 7: Commit** `refactor(ui): cap words made in one place, agreeing with their count`

### Task 4: The page box and its list

**Files:**
- Create: `crates/ui/src/boxes.rs`, `crates/ui/src/boxes/tests.rs`
- Modify: `crates/app/src/page_parts.rs` (drop `page_card`, `card_title`, `ruled`, `PAGE_TITLE_H`; re-export from `onehand_ui` or move callers to it; `pair` takes `impl IntoElement` and wraps each side in its own grow/basis div)
- Modify: the six list-box sites: `tasks_page.rs:284`, `workspace_page.rs:340` (the `list` closure and its callers at `:349,:355,:576`), `schedules_page.rs:384`, `chat/pane/project_page.rs:585`, `project_page/worktrees_box.rs:229`, `project_page/host.rs:343`
- Modify: `claude-plugins/src/view.rs:480-490` (the hand-rolled hairline box becomes `list_box`; its cap `note` rows become the box's cut)
- Modify: `crates/app/src/guards/sizes.txt` (`PAGE_TITLE_H` moves crate)

**Interfaces:**
- Produces (in `onehand_ui`):
  - `pub fn page_card(title: impl Into<SharedString>, count: Option<usize>, control: Option<AnyElement>, cx: &App) -> Div` and `pub fn card_title(..) -> Div`, `pub fn ruled(rows: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div` — moved as they are (title now a `SharedString`).
  - `pub fn list_box(title: impl Into<SharedString>) -> ListBox`; `#[derive(IntoElement)] pub struct ListBox` with `count(self, usize)`, `control(self, impl IntoElement)`, `rows(self, impl IntoIterator<Item = AnyElement>)`, `empty(self, impl Into<SharedString>)`, `cut(self, Cut)`. It draws: title row; the empty line when no rows, else the rows `ruled`; the cut line (above the rows when `stands_above`). Empty and cut lines stand on the rows' text axis (the row's `px_2`).
  - Marks for tests: `debug_selector` `{title}-empty`, `{title}-cut`.
- Consumes: `meta_line`, `cut_line`, `Cut` (Tasks 2–3).

- [ ] **Step 1: Write the failing tests** in `boxes/tests.rs`: `a_list_box_with_no_rows_says_its_empty_words` (empty mark drawn, cut mark not); `a_list_box_draws_rows_then_its_cut` (three rows and `Cut::more(2)`: the cut's top is below the last row's bottom); `an_earlier_cut_stands_above_the_rows`; `a_list_box_at_its_cap_draws_no_cut` (`Cut::more(0)`).
- [ ] **Step 2: Run**: `cargo test -p onehand-ui list_box` — FAIL.
- [ ] **Step 3: Implement** `boxes.rs` (move first, then `ListBox`).
- [ ] **Step 4: Move the sites.** A box that is not a list (`workspace_page.rs:458` tiles, `offload_box`, `tasks_page/detail.rs` boxes holding facts, `workflows_page/grid.rs:253`, `issues/view/detail.rs:554`) keeps `page_card`/`card_box`.
- [ ] **Step 5: Run** `cargo test --workspace --locked`, then the size census; update `sizes.txt` from its output — PASS.
- [ ] **Step 6: Commit** `refactor(ui): a page box that lists, drawn by list_box`

### Task 5: Rows pressed whole (`lead_row`)

**Files:**
- Modify: `crates/ui/src/lead_row.rs`, `crates/ui/src/lead_row/tests.rs`, `crates/ui/src/tokens.rs` (`ROW_LEAD_W` moves here from `app/page_parts.rs:21`), `sizes.txt`
- Modify: `chat/pane/project_page.rs:645-700` (past conversations; drop `beside_continued`), `app/dialogs/rows.rs` (delete `row_shell`, `lead_slot`, `issue_row`, `page_row`, `mark_row`; move their callers in `workspace_page.rs:313,479,557` to `lead_row`), `chat/pane/resume_picker.rs:127` (`conversation_card`), `issues/view/detail.rs:640` (a referenced file)
- Each caller's entity keeps focus handles up to its list's cap (as Task 1).

**Interfaces:**
- Produces: `LeadRow::badges(self, badges: impl IntoIterator<Item = Badge>) -> Self` (drawn between the name and the facts, giving way, last first, before the name does); `LeadRow::lead_time(self, words: impl Into<SharedString>) -> Self` (a fixed `ROW_LEAD_W` column in the meta size and ink, one line). `.lead(..)` stays for a mark.
- The project home's *Continued from X* tail becomes part of the facts or the tip (builder's call), never a hidden second line.

- [ ] **Step 1: Write the failing tests**: `lead_row_badges_give_way_before_the_name` (strain test at the narrowest width with an unbroken 80-char name, two badges and facts: facts' width equals its natural width, badges dropped before the title's width falls under its least); `a_lead_time_holds_its_column` (two rows with leads `2m` and `3d 4h`: titles start on one x); `a_kept_handle_past_the_list_is_not_drawn` (in `project_page/host.rs`' tests or the nearest app test: focus the last row, shrink the list, assert focus has moved off the dropped row's handle, to the list or nothing drawn).
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** in `lead_row.rs`.
- [ ] **Step 4: Move the callers**; delete `dialogs/rows.rs` and the guard entries for `project_page.rs`, `resume_picker.rs`, `dialogs/rows.rs`, `issues/view/detail.rs`.
- [ ] **Step 5: Run** `cargo test --workspace --locked` — PASS.
- [ ] **Step 6: Commit** `refactor(ui): rows pressed whole are lead_rows, with badges and a time lead`

### Task 6: Fold rows (`fold_row`)

**Files:**
- Create: `crates/ui/src/fold_row.rs`, `crates/ui/src/fold_row/tests.rs`
- Modify: `app/tasks_page/detail.rs:305,428` (delete `fold_row` there), `app/tasks_page/detail/visits.rs:97,231,236`; the task detail entity keeps handles up to `EARLIER_SHOWN`, `VISITS_SHOWN`, `FILES_SHOWN`
- Guard: drop `tasks_page/detail.rs` and `detail/visits.rs` from `ROW_BUILDERS`

**Interfaces:**
- Produces: `pub fn fold_row(name: impl Into<SharedString>, focus: &FocusHandle, title: impl Into<SharedString>) -> FoldRow`, `#[derive(IntoElement)]`, with `detail(self, words)` (muted, beside the title, cut first), `facts(self, words)` (a time or counts, kept whole at the end), `code_title(self)` (the title is a path, in the code face), `toggles(self, open: bool, press: Press)` (chevron drawn open or shut; press, Enter or Space toggle). Without `toggles`, the chevron's slot stays empty (a binary file) and the row takes no press. Marks: `name`, `{name}-title`, `{name}-facts`.

- [ ] **Step 1: Write the failing tests**: `a_fold_row_toggles_on_press_enter_and_space` (counts three toggles); `a_fold_row_without_toggles_keeps_the_chevrons_column` (titles of a toggling and a still row start on one x); `fold_row_facts_stay_whole_at_the_narrowest`.
- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Move the callers.**
- [ ] **Step 5: Run** `cargo test --workspace --locked` — PASS.
- [ ] **Step 6: Commit** `refactor(ui): a fold row the keyboard reaches, drawn by fold_row`

### Task 7: Picked rows and the shells' close

**Files:**
- Create: `crates/ui/src/pick_row.rs`, `crates/ui/src/pick_row/tests.rs`
- Modify: `issues/view/list/row.rs` (moves to `pick_row`), `issues/view/page/row.rs` (stays an exception; takes the shared quieter-ink helper only), `app/terminal/shells.rs:209-290` (close via the tree row's close)
- Modify: `crates/ui/src/row.rs` (`tree_row`'s close), and the row parts move: `row` → `onehand_ui::row_parts::surface`, `hover_slot` → `onehand_ui::row_parts::hover_slot`, updating the remaining exception files
- Guard: `rows_are_drawn_by_their_builders` matches `row_parts::`; `ROW_BUILDERS` ends as `rail/row.rs`, `issues/view/page/row.rs`, `claude-plugins/src/view/rows.rs`, `workspace_page.rs` (the tile), each with a one-line reason; a check that every listed file still uses the parts (no stale entry)

**Interfaces:**
- Produces:
  - `pub fn pick_row(name: impl Into<SharedString>, picked: bool, title: impl Into<SharedString>) -> PickRow`, `#[derive(IntoElement)]`: no tab stop (the list holds focus and its keys move the pick); title up to two lines then cut; `done(self, bool)` (finished: title muted and struck); `part(self, words, PartInk)` (meta parts joined by ` · ` by the builder); `mark(self, impl IntoElement)` (at the meta line's end); `picks(self, Press)`.
  - `pub enum PartInk { Facts, Detail, Warning, Own(Hsla) }` — `Own` is a label's own colour, which is data; every ink is quietened once under the pick's fill by the builder (the logic now at `issues/view/list/row.rs:33`).
  - `pub fn picked_ink(ink: Hsla, picked: bool, cx: &App) -> Hsla` — that quietening, for the issues table row.
  - The tree row's close: a function or method in `row.rs` drawing a named close in the row's trailing hover slot, shown on hover, in hand or chosen (exact shape is the builder's call; one caller).

- [ ] **Step 1: Write the failing tests**: `a_pick_row_takes_no_focus`; `pick_row_parts_are_joined_by_a_middot` (three parts render `a · b · c`); `a_picked_row_quietens_its_parts_once`; the guard test `rows_are_drawn_by_their_builders` with a fixture text `use onehand_ui::row_parts::surface as s;` reported.
- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Move the callers and rename the parts.**
- [ ] **Step 5: Run** `cargo test --workspace --locked && make clippy CLIPPY_EXTRA="-- -D warnings"` — PASS.
- [ ] **Step 6: Commit** `refactor(ui): picked rows and the row parts behind one path the guard sees`

### Task 8: Dialogs

**Files:**
- Create: `crates/ui/src/overlay/dialog.rs` (move `Dialog`, `DialogBody`, `Alert` there if `overlay.rs` would pass 800 lines), tests in `crates/ui/src/overlay/tests.rs`
- Modify: `crates/ui/src/overlay.rs`; `crates/app/src/dialogs.rs` (delete `title_row`, `footer_row`, `form`, `form_width`, `width_in` once unused); every dialog: `dialogs.rs` (`rename_session`, `rename_project`, `run_workflow`), `dialogs/{branch,agent,route,offload,column,build_host,host_project,start_task}.rs`, `chat/transcript/{table_view,image_view,code_view}.rs`, `workflows_page/prompt_dialog.rs`, `task/approval.rs:70,141`, `shell/retry.rs:178,341`, `onehand_ui::Confirm` (`crates/ui/src/confirm.rs`)
- `dialogs/agent.rs` gains its `problem_line` blocker above the footer

**Interfaces:**
- Produces:
  - `pub enum DialogSize { Question, Form, Viewer, Table }` — `Question` the library's own width with `.short()` controls; `Form` `DIALOG_FORM`; `Viewer` 60rem; `Table` 96rem (constants in `tokens.rs`, `sizes.txt` updated). Each held inside the window by the builder.
  - `Dialog::size(self, size: DialogSize, window: &Window) -> Self`; `Dialog::w`, `width`, `max_w` removed.
  - `DialogBody::titled(self, name: impl Into<SharedString>, cx: &App) -> Self` (today's `title_row`: title at the page title's size and weight, a muted close named *Close*).
  - `DialogBody::form(self, id: &'static str, name: impl Into<SharedString>, body: impl IntoElement, window: &mut Window, cx: &mut App) -> Self` (today's `dialogs::form`).
  - `pub fn dialog_actions(dismiss: Action, primary: Action) -> DialogActions` with `third(self, Action) -> Self`; `Dialog::actions(self, DialogActions) -> Self` replacing `Dialog::footer`. Order drawn: third at the start, then dismiss, then primary at the end.
  - `Alert::title(self, words: impl Into<SharedString>) -> Self` (the library's alert title, no close) and `Alert::actions(self, DialogActions) -> Self` replacing `Alert::footer`; `dialog_footer` and `dialog_title` become private.
- Approvals use the alert's builders, gain no close, and *Send it back* keeps `overlay_closable(false)`.

- [ ] **Step 1: Write the failing tests**: `a_dialog_role_never_runs_past_the_window` (each `DialogSize` in a 720×480 test window: dialog bounds inside the window); `dialog_actions_stand_in_order` (third's x < dismiss's x < primary's x, primary ends at the footer's end); `an_alert_has_no_close_mark`.
- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Move every dialog**, then delete the app's helpers.
- [ ] **Step 5: Run** `cargo test --workspace --locked && make clippy CLIPPY_EXTRA="-- -D warnings"` — PASS.
- [ ] **Step 6: Commit** `refactor(ui): a dialog sized by its role, titled and footed by its own builders`

### Task 9: Page form problems and danger acts

**Files:**
- Modify: `crates/app/src/page_parts.rs` (`notice_box` and `tinted_lines` move to `crates/ui/src/boxes.rs`; `foot_bar` stays in the app or moves alongside, builder's call)
- Modify: `issues/view/form.rs:249`, `keymap/editor.rs:331`, `settings/projects/board.rs:42,74,88,305`, `settings/hosts.rs:277`
- Modify: `crates/ui/src/menu.rs`, `crates/ui/src/button.rs`; the 10 danger menu items (`schedules_page/form.rs:94`, `rail/project/menu.rs:179`, `rail/session.rs:250`, `chat/pane/header.rs:509,537,634`, `tasks_page/detail.rs:407`, `workflows_page/step.rs:116`, `workflows_page/form/head.rs:89`, `claude-plugins/view/rows.rs:340`) and the 8 *Remove…* buttons (`settings/pages.rs:311`, `settings/projects.rs:218`, `settings/telegram.rs:174,260`, `settings/agents.rs:233`, `settings/hosts.rs:238`, `settings/projects/routes.rs:72`, `settings/projects/board.rs:57`)

**Interfaces:**
- Produces:
  - `pub fn problems(lines: impl IntoIterator<Item = impl Into<SharedString>>, cx: &App) -> Option<AnyElement>` — the danger tint's box led by the warning mark, one sentence a line; `None` when empty.
  - `Menu::removal(self, label: impl Into<SharedString>, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self` — danger ink; the builder keeps removals after every other item, whatever order they were added in.
  - `Action::removes(self) -> Self` — the secondary fill with the danger ink on its words.

- [ ] **Step 1: Write the failing tests**: `problems_draw_nothing_when_there_are_none`; `a_removal_stays_last_in_its_menu` (add a removal, then an item: the removal is drawn after it); `a_removing_action_words_take_the_danger_ink`.
- [ ] **Step 2: Run** — FAIL. **Step 3: Implement.** **Step 4: Move the sites.**
- [ ] **Step 5: Run** `cargo test --workspace --locked` — PASS.
- [ ] **Step 6: Commit** `refactor(ui): page form problems and removals drawn by their builders`

### Task 10: Documents, review, PR

**Files:**
- Modify: `docs/ui-patterns.md`, `.claude/skills/ui/catalog.md`, `.claude/skills/ui/SKILL.md` (the guard list under *The code review* if a guard was added), `docs/rules-and-gotchas.md` (guard coverage table: the new guards), `CHANGELOG.md`
- Delete: `docs/superpowers/specs/2026-12-03-ui-builders-design.md`, this plan

- [ ] **Step 1: Rules.** For K-19, K-25, K-26, K-28, K-29, K-30, S-02, S-09, W-13 (cap words), K-21, K-24, W-11: name the builder in *Then*, cut what the builder guarantees, and set *Checked by* to the guard or test now holding it (`api` where the type allows nothing else), keeping *look* or *review* only for what remains. Keep each rule's id.
- [ ] **Step 2: Catalog**: every builder added (`meta_line`, `waiting_line`, `problem_line`, `cut_line`, `Cut`, `Noun`, `shown_of`, `Menu::cut`, `list_box`, `page_card`, `ruled`, `fold_row`, `pick_row`, `PartInk`, `picked_ink`, `DialogSize`, `dialog_actions`, `problems`, `Menu::removal`, `Action::removes`, `LeadRow::badges`, `LeadRow::lead_time`); every removed helper gone.
- [ ] **Step 3: Checks**: `make fmt && cargo test --workspace --locked && make clippy CLIPPY_EXTRA="-- -D warnings" && make lint`; `cargo tree -p onehand-core -i gpui-pre` errors with "did not match any packages".
- [ ] **Step 4: Review**: a fresh Opus `general-purpose` agent gets `git diff origin/main...HEAD -- crates .claude docs DESIGN.md AGENTS.md CONTEXT.md`, the spec's goal, the rule ids above and the `ui` skill's risk list; fix confirmed findings, at most two rounds, list what is left.
- [ ] **Step 5: PR** `refactor(ui): builders for every role that still repeats`, body per house style (plain paragraphs and `-` bullets): what changed by role, rules by id, checks, what was left open, and the handover grouped by screen (Tasks, Schedules, Workspace, project home and host, Settings sections, Issues dock and detail, Plugins, task detail and visits, every dialog and alert, menus with removals, the terminal's shells), each with its cases: both palettes, narrowest and wide, 150%, an empty list and one past its cap, the keyboard on each newly focusable row. *Not yet looked at by the owner.* Wait for CI; ask the owner before merging.
