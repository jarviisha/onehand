# An issue's state (PR 3 of 5) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An issue carries a state from a fixed set (*New*, *Ready*, *In progress*, *In review* while open; *Done*, *Dropped* once closed) that a person marks, and the board's entering Done becomes a change of the issues file that closes an issue as *Done*.

**Architecture:** `LocalIssue` keeps `open: bool` and gains `open_as` and `closed_as`, read through one `LocalIssue::state()`; `Change::SetState` replaces `Change::SetOpen`, and sync keeps its binary shape. The board's `Effect::CloseIssue` becomes `Effect::EnteredDone`, carried as a new `Change::BoardDone`, which decides in the issues file what entering Done does (closes as *Done*, or *In review* for an issue kept in step with a forge). The issue's state badge opens the six states; *Close issue* and the *Reopen issue* act give way to it; a picker narrows *Open* by state; `list_issues` says each state.

**Tech Stack:** Rust, GPUI + gpui-component, `onehand-core` (GUI-free), `onehand-issues`, the app crate.

**Spec:** `docs/superpowers/specs/2026-12-01-issues-upgrade-design.md`, sections 1 and 7, and section 6's bullet *Entering Done is a change of its own* without its hold part ("In pull request 3, before holds exist, it is the same change without the hold's part"). Read it whole: sections 2 and 6 are PRs 4 and 5 and this one must not make them harder.

## Global Constraints

- Branch `feat/issue-state` (cut from `main` at 60ebc0f6); PR title `feat(issues): an issue carries a state a person marks`; squash merge; house style for commits and the PR body.
- Rules and what happens next live in core; the app and `crates/issues` carry out and decide nothing (`docs/drives.md`). Nothing outside the model reads `open_as` or `closed_as`.
- Core stays GUI-free: `cargo tree -p onehand-core -i gpui-pre` must error.
- `make fmt`, never bare `cargo fmt`; CI is `make clippy CLIPPY_EXTRA="-- -D warnings"` and `cargo test --locked`. Use `/usr/bin/cargo` (the `cargo` on PATH goes to a build host).
- Our own enums are matched exhaustively, no wildcard arms.
- No comment or string names a document. Every `.md` is English. Words follow `CONTEXT.md`, which this PR gives the term *State*.
- No hard-coded colour, radius or size; a list is capped by a named constant and says when it cuts.
- A file stays under about 800 lines of code (tests not counted); tests go in `foo/tests.rs`. `crates/core/src/issues.rs` is already at 856 lines: the state goes in a new `crates/core/src/issues/state.rs`, and nothing else grows `issues.rs`. `crates/core/src/issues/sync.rs` (823) and `crates/issues/src/view.rs` (760) must not grow past the line either; split along a seam in the same commit if a change would.
- Every visible change follows the `ui` skill (`.claude/skills/ui/`): pictured with `/drive`, two reviews, contract lines in `docs/screens.md` changed in the same commit as the drawing.
- From the spec, verbatim in meaning: the forge speaks open and closed only, and `Snapshot`, `Link.base` and the three-way merge keep their binary `open`; the issues file has no version an older build checks (it reads a missing `open` as true and drops fields it does not know), and nothing written by this change may read wrongly there; whenever the open bit changes, the side it lands on is set (opening sets `open_as` to *New* unless the change names another, closing sets `closed_as` to *Done* unless it names *Dropped*); a change that leaves the bit alone leaves the other side's field alone; every change that takes effect leaves a note, one that changes nothing writes nothing; a sync that changes no bit changes neither field; a forge's close reads as *Done*.
- Out of this PR: holds, *Start task…*, any state moved by a task or a session, `Task.finishes`. The state is marked by hand only, apart from the board's Done.

## Review Focus

1. The bytes this build writes, read by the reader at `40013464` (an older build): every issue's `open` as meant, the new fields ignored. Test in Task 1.
2. *In progress* marked here, then a sync that only edits the title on the forge: still *In progress*. *Dropped* closed here, then the sync echoing that close: still *Dropped*. A title conflict resolved with *In progress* kept. Tests in Task 1.
3. An issue a person marked *Dropped* while its entry was on its way to Done: entering Done changes nothing (it is closed). An issue marked *Ready* on its way there: closed as *Done*, the later act standing over the mark. Test in Task 2.
4. Entering Done for an issue kept in step with a forge: *In review*, left open, and the forge's later close brings *Done* at the next sync. Test in Task 2.
5. Marking the state an issue already has: no write, no note. Tests in Task 1 (the change) and Task 3 (the menu marks the current state and pressing it writes nothing).

---

### Task 1: The state, in core

**Files:**
- Create: `crates/core/src/issues/state.rs`, `crates/core/src/issues/state/tests.rs`
- Modify: `crates/core/src/issues.rs` (the two fields on `LocalIssue`, `mod state`; `set_open` goes), `crates/core/src/issues/drive.rs` (`Change::SetState` replaces `SetOpen`), `crates/core/src/issues/sync.rs` (only if `apply` needs the landing-side rule there)
- Modify (callers, compile only): `crates/issues/src/view.rs` (`set_open` → `set_state`), `crates/issues/src/view/actions.rs`, `crates/app/src/board.rs` (`close_issue` writes `SetState { .., State::Closed(ClosedAs::Done) }` until Task 2 replaces it)
- Test: `crates/core/src/issues/state/tests.rs`, `crates/core/src/issues/tests.rs`, `crates/core/src/issues/drive/tests.rs`, the inline tests of `sync.rs`, `crates/issues/src/view/store/tests.rs`
- Docs: `CONTEXT.md` (*State*), `docs/drives.md` (the issues file's changes, if it names `SetOpen`)

**Interfaces:**
- Produces, in `crates/core/src/issues/state.rs`, re-exported from `onehand_core::issues`:
  - `pub enum OpenAs { New, Ready, InProgress, InReview }` and `pub enum ClosedAs { Done, Dropped }`, serde `rename_all = "snake_case"`, `Default` = `New` / `Done`.
  - `pub enum State { Open(OpenAs), Closed(ClosedAs) }` with `pub const ALL: [State; 6]` in the order New, Ready, In progress, In review, Done, Dropped, `pub fn words(self) -> &'static str` (*New*, *Ready*, *In progress*, *In review*, *Done*, *Dropped*) and `pub fn open(self) -> bool`.
- `LocalIssue` gains `open_as: Option<OpenAs>` and `closed_as: Option<ClosedAs>`, both `#[serde(default, skip_serializing_if = "Option::is_none")]` (absent reads as the default). `pub fn state(&self) -> State`. `open()` stays and stays what every reader uses for the bit.
- `pub(crate) fn set_state(&mut self, number: u64, state: State, now: u64) -> Result<bool, String>` on `Issues` (true when it changed something), replacing `set_open`. Notes, exactly: opening from closed, *Reopened* when it lands on *New*, else *Reopened as <words>*; closing, *Closed* for *Done* and *Closed as dropped* for *Dropped*; open to another open state, *Marked <words>*; closed to the other closed state, *Closed as done* / *Closed as dropped*. The same state: nothing written.
- `LocalIssue::apply` (sync and `resolve`): when the bit changes it sets the side it lands on to its default (*New* / *Done*) and keeps the *Reopened on / Closed on <forge>* note; when the bit stays it touches neither field.
- `Change::SetState { number: u64, state: State }` replaces `Change::SetOpen`; `Applied::Nothing` when nothing changed (so `update_unless` writes nothing), else `Named(number)`. `shown_first` stays true for it.

- [ ] **Step 1: Write the failing tests.** In `state/tests.rs`:
  - `a_missing_state_reads_new_while_open_and_done_once_closed`: JSON with only `open: true` → `State::Open(OpenAs::New)`; `open: false` → `State::Closed(ClosedAs::Done)`.
  - `marking_writes_the_note_of_what_changed`: on an open *New* issue, `set_state(Open(Ready))` → note *Marked Ready*; `Closed(Dropped)` → *Closed as dropped*; `Closed(Done)` → *Closed as done*; `Open(New)` → *Reopened*; `Closed(Done)` then `Open(InReview)` → *Reopened as In review*.
  - `marking_the_state_it_has_changes_nothing`: returns `Ok(false)`, no note, `updated` untouched.
  - `the_older_reader_reads_every_issue_open_as_meant`: serialize an `Issues` holding an *In review* issue, a *Dropped* one and a *New* one; deserialize the bytes into a test-local struct shaped as `LocalIssue` was at `40013464` (no `open_as`/`closed_as`, `open` defaulting to true): `open` is true, false, true. Also assert a *New* / *Done* issue serializes with neither field.
  - `a_sync_that_changes_no_bit_keeps_the_state`: *In progress* issue, `apply` of a snapshot with a new title only → still *In progress*; a *Dropped* closed issue, `apply` of a closed snapshot → still *Dropped*.
  - `a_forge_close_reads_done_and_a_reopen_new`: *Ready* open issue, `apply` closed → *Done* with note *Closed on <forge>*; then `apply` open → *New*, *Reopened on <forge>*.
  - In the `sync.rs` tests: a title conflict resolved with `keep_mine` on an *In progress* issue keeps *In progress*.
  - In `drive/tests.rs`: `SetState` to the current state answers `Applied::Nothing` and `write_blocking` leaves the file's bytes as they were.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core issues` — expected: does not compile (`State`, `set_state`, `SetState` unknown).
- [ ] **Step 3: Implement** the items under *Interfaces*. Replace every `Change::SetOpen` with `SetState` (`State::Open(OpenAs::New)` for a reopen, `State::Closed(ClosedAs::Done)` for a close) in the issues crate and the app; the existing *Closed* / *Reopened* note tests keep passing.
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 5: Docs.** `CONTEXT.md` gains *State* as the spec words it ("where an issue stands, one of *New*, *Ready*, *In progress*, *In review* while open, and *Done* or *Dropped* once closed. Marked by a person, or moved by the work that holds the issue."), with an _Avoid_ line for *status*. `docs/drives.md` names `SetState` where it named `SetOpen`.
- [ ] **Step 6: Commit** — `feat(issues): an issue keeps a state beside its open bit`.

### Task 2: Entering Done, a change of the issues file

**Files:**
- Modify: `crates/core/src/issues/drive.rs` (`Change::BoardDone`), `crates/core/src/issues/state.rs` (its rule), `crates/core/src/board/drive.rs` (`Effect::CloseIssue` → `Effect::EnteredDone`), `crates/core/src/board/drive/look.rs` (emit for every issue entering Done), `crates/core/src/board.rs` (`after_end` goes), `crates/app/src/board.rs` (`close_issue` → `entered_done`)
- Test: `crates/core/src/issues/state/tests.rs`, `crates/core/src/issues/drive/tests.rs`, `crates/core/src/board/drive/look/tests.rs` and every board test arm matching `CloseIssue`, `crates/core/src/board/tests.rs` (the `after_end` tests go), `crates/app/src/board/tests.rs`
- Docs: `docs/board.md` (*Entering Done* lines, about 123–126), `docs/drives.md` (the BoardDrive line on closing)

**Interfaces:**
- `Change::BoardDone { number: u64, forge: Option<String> }`, `forge` being the name of the project's connector as the board knows it (a fact, not a rule). Applied while the issue is open: when `kept.in_step_with(forge)` it moves to `Open(InReview)` (note *Marked In review on entering Done*), else to `Closed(Done)` (note *Closed on entering Done*). Closed or gone: `Applied::Nothing`. Already *In review* and in step: `Applied::Nothing`.
- `Effect::EnteredDone { id: ProjectId, issue: u64 }` replaces `Effect::CloseIssue`, emitted once for every issue whose entry enters Done, by a run's end or a person's move, whatever the issue's state; the board no longer reads the issue's open bit or the forge to decide it. `board::after_end` is removed with its tests.
- App: `fn entered_done(root, file, number, cx)` in `crates/app/src/board.rs` writes `Change::BoardDone { number, forge }` through `onehand_issues::write`, `forge` from the project's connector (`crate::features::connectors()` as `close_issue` found it), saying a failure as today (*Entering #N into Done*).

- [ ] **Step 1: Write the failing tests.**
  - `state/tests.rs` or `drive/tests.rs`: `entering_done_closes_an_issue_of_the_projects_own_tracker` (*Ready* → *Done*, the note); `entering_done_puts_an_issue_kept_in_step_at_in_review` (`synced_with` = the forge's name → *In review*, still open); `entering_done_leaves_a_closed_issue_alone` (*Dropped* stays, `Applied::Nothing`); `entering_done_for_a_forge_no_longer_in_step_closes` (`synced_with` names another forge → *Done*).
  - `look/tests.rs`: an entry entering Done emits `EnteredDone` once, for an issue already closed and for one kept in step with a forge too.
  - `app board/tests.rs`: the carrier writes `BoardDone` and the issue reads *Done* afterwards.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core board issues` — expected: does not compile.
- [ ] **Step 3: Implement**; rename every `CloseIssue` arm, tests included.
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 5: Docs** in `docs/board.md` and `docs/drives.md`: entering Done closes the issue as *Done*, or puts one kept in step with a forge at *In review* for the forge's own close; a person's mark on the way there is stood over; a closed issue is left alone.
- [ ] **Step 6: Commit** — `feat(board): entering done closes an issue as done in its own file`.

### Task 3: The issue's state badge opens the six states

Follow the `ui` skill for the whole task.

**Files:**
- Modify: `crates/issues/src/view/detail.rs` (`state_badge` becomes the trigger), `crates/issues/src/view/actions.rs` (*Close issue* leaves the `⋯`), `crates/issues/src/view.rs` (`set_state`), `crates/core/src/task/work.rs` (`Act::ReopenIssue` goes from `next_action` and the enum), `crates/app/src/shell/issues_page.rs`, `crates/app/src/tasks_page/detail.rs` (their `ReopenIssue` arms go)
- Test: `crates/issues/src/view/detail/tests.rs` (create if absent), `crates/core/src/task/work/tests.rs`
- Docs: `docs/screens.md` (the Issues tab's issue: its tags and its `⋯`; the Issues page's issue panel)

**Interfaces:**
- Consumes: `State::{ALL, words, open}`, `LocalIssue::state()`, `Change::SetState`.
- `fn set_state(&mut self, number: u64, state: State, cx)` on the view replaces `set_open`, writing `Change::SetState` as `set_open` wrote `SetOpen` (shown first, then written).
- `Act::ReopenIssue` is removed from core: a closed issue's next action no longer offers *Reopen issue*; the badge is the one way to change the state. Every exhaustive match loses its arm.

What is drawn (structure only; the skill and the tokens decide the rest): the badge in the issue's tags row says the state's words (*New*, *Ready*, *In progress*, *In review*, *Done*, *Dropped*) and opens a menu of the six states, the four open ones, a separator, the two closed ones, the current one marked; picking one writes it, picking the current one writes nothing. *Close issue* is no longer in the `⋯`. A conflict's text keeps saying open and closed (the forge's words).

- [ ] **Step 1: Write the failing tests:** the badge's words for each of the six states; the menu offers `State::ALL` in order with the current one marked; picking *Ready* on a *New* issue writes `SetState { .., Open(Ready) }` (the issue reads *Ready* and the note is *Marked Ready*); picking the current state writes nothing; the `⋯` of an open issue holds no *Close issue*; `next_action` for a closed issue offers no reopen act.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand-core task::work` — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand && make lint` — expected: pass; a new local size goes into the census and the report.
- [ ] **Step 5: Docs** in `docs/screens.md`, in the same commit as the drawing.
- [ ] **Step 6: Picture it** with `/drive`: an issue in each of the six states (badge), the menu open on an open and on a closed issue, the `⋯` without *Close issue*; both palettes, the Issues tab at its narrowest and the Issues page wide, and 720. Reviews as the `ui` skill says.
- [ ] **Step 7: Commit** — `feat(issues): an issue's state badge marks its state`.

### Task 4: Lists by state, and `list_issues`

Follow the `ui` skill.

**Files:**
- Modify: `crates/core/src/task/work/list.rs` (`Filters.state`), `crates/issues/src/view/list.rs` and `crates/issues/src/view/page/head.rs` (the picker), `crates/issues/src/view/page/row.rs` (the row's mark says the state), `crates/app/src/control.rs` (`list_issues` lines)
- Test: `crates/core/src/task/work/list/tests.rs`, `crates/issues/src/view/list/tests.rs`, `crates/core/src/control/tests.rs` or `crates/app/src/control/tests.rs`
- Docs: `docs/screens.md` (the Issues tab's list and the Issues page's head and row), `docs/control.md` (the `list_issues` row)

**Interfaces:**
- `Filters` gains `state: Option<OpenAs>` (core): while *Open* is chosen, only issues in that open state; ignored while *Closed* is chosen. Counts on *Open* and *Closed* stay the whole counts.
- `list_issues` keeps listing the project's open issues, one per line as `#<n> — <title> — <state words>`; its empty answer is unchanged.

What is drawn: beside *Open* and *Closed*, while *Open* is chosen, a picker *Any state* / *New* / *Ready* / *In progress* / *In review* narrows the list, in the place the filters row gives a picker (the Issues page's head and the tab's filters); the "Showing N of M" line counts what it narrows. The Issues page row's state mark says the state in its tooltip and accessible name (*Ready*, *Dropped*), keeping today's glyph and inks for open and closed.

- [ ] **Step 1: Write the failing tests:** core `Filters { state: Some(OpenAs::Ready), .. }` keeps only *Ready* open issues and counts stay whole; with `closed: true` the state is ignored; the tab's list narrowed to *In review* shows only those and says *Showing 1 of 3 open issues*; `list_issues` answers `#3 — Fix the build — Ready` for a *Ready* issue.
- [ ] **Step 2: Run** the tests — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand && make lint` — expected: pass.
- [ ] **Step 5: Docs and pictures:** `docs/screens.md`, `docs/control.md`; the picker open and a narrowed list on the tab and the page, a row's mark tooltip; both palettes, 720 and wide. Reviews as the `ui` skill says.
- [ ] **Step 6: Commit** — `feat(issues): lists narrow open issues by state`.

### Task 5: The whole change, checked

- [ ] **Step 1:** `make fmt && make clippy CLIPPY_EXTRA="-- -D warnings"` — no warning.
- [ ] **Step 2:** `/usr/bin/cargo test --locked --workspace`, twice — every member passes both times.
- [ ] **Step 3:** `cargo tree -p onehand-core -i gpui-pre`, and the same for `onehand-io` and `onehand-host` — each errors with "did not match any packages".
- [ ] **Step 4:** `CHANGELOG.md`, Unreleased: an issue carries a state a person marks from its badge (*New*, *Ready*, *In progress*, *In review*, *Done*, *Dropped*); *Close issue* and *Reopen issue* give way to it; a picker narrows open issues by state; entering Done on the board closes an issue as *Done*, or marks one kept in step with a forge *In review* until the forge closes it; `list_issues` says each state; an older build reads every issue's open or closed rightly and, when it writes, forgets the states (*New* or *Done* again).
- [ ] **Step 5:** Drive it end to end in the headless session: mark an issue *Ready*, *In progress*, *Dropped*, reopen it as *In review*; narrow the list by state; move a board entry into Done and see its issue *Done*; read the issue's Activity notes.
- [ ] **Step 6:** Commit; push and the PR only when the owner says so.
