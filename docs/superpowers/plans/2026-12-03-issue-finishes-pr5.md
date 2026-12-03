# Going to done by itself (PR 5 of 5) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A task a person starts on an issue can close it as *Done* when its run succeeds, a choice kept on the task; an issue in review whose pull request is merged offers *Mark done*; and the issues upgrade's spec and plans leave `docs/superpowers/`.

**Architecture:** `Task` gains `finishes`, copied from `Starting` and kept across Retry, Resume and a next run. A run's end reports it in `RunEnd::Done { finishes }`; the issues file decides under its lock whether that closes the issue or puts it *In review*, by one rule shared with `BoardDone`: an issue linked to the forge its file is kept in step with is never closed by a run. `next_action` offers `Act::MarkDone` for an issue *In review* whose pull request was read merged. The *Start task…* dialog gains the tick and, for an issue a forge will close, the line that says so.

**Tech Stack:** Rust, GPUI + gpui-component, `onehand-core` (GUI-free), `onehand-issues`, the app crate.

**Spec:** `docs/superpowers/specs/2026-12-01-issues-upgrade-design.md`, section 6 whole (*Start task…* with its tick, `Task.finishes`, an issue kept in step with a forge never closed by a run, the board unchanged, *A person's close after a merge*), section 2's report table row *Done, the task marks done*, and *Pull requests* ("the last one removes this file").

## Global Constraints

- Branch `feat/issue-finishes` (cut from `main` at 77235817); PR title `feat(issues): a task can close its issue when its run succeeds`; squash merge; house style for commits and the PR body.
- Rules and what happens next live in core; the app and `crates/issues` carry out and decide nothing (`docs/drives.md`). The issues file's drive learns nothing of tasks beyond what a change carries.
- Core stays GUI-free; ids and the time enter a drive as inputs.
- `make fmt`, never bare `cargo fmt`; CI is `make clippy CLIPPY_EXTRA="-- -D warnings"` and `cargo test --locked`. Use `/usr/bin/cargo` (the `cargo` on PATH goes to a build host).
- Our own enums are matched exhaustively, no wildcard arms.
- No comment or string names a document. Every `.md` is English. Words follow `CONTEXT.md`.
- No hard-coded colour, radius or size.
- A file stays under about 800 lines of code (tests not counted). `crates/core/src/task/work.rs` is at 773: the act this PR adds goes with a split of `next_action` and its helpers into `crates/core/src/task/work/next.rs` in the same commit.
- UI changes follow the `ui` skill as it stands on `main`: checks and tests, one independent code review from the diff, and a handover to the owner (*Changed*, *Checked*, *To open*, *To look at*, "Not yet looked at by the owner"). No agent runs the app, a headless session or a screenshot unless the owner asks.
- From the spec, verbatim in meaning: *Mark done when the run succeeds* is off unless ticked; `Task.finishes` keeps that choice so a Retry, a Resume and a next run carry it; the run ending done then closes the issue as *Done* in the same guarded report; an issue kept in step with a forge is never closed by a run, ticked or not: it goes to *In review* and the forge's own close brings *Done* at the next sync; the dialog says so under the tick for such an issue; on the board nothing new is set up; when the pull request read for an issue in *In review* is merged, the issue's next action is *Mark done*; the last pull request removes the spec and the plans, their behaviour by then in the owning documents.
- A task started by the board, a schedule or a tool never finishes its issue (`finishes` false).

## Review Focus

1. A ticked task whose run fails, then a Retry that succeeds: the issue closes as *Done* on the Retry's success (the choice survived), and not on the failure. Tests in Task 1.
2. A ticked task on an issue linked to the forge its file is kept in step with: its success leaves the issue open and *In review*; the forge's close later reads *Done*. A ticked task on an issue of a synced project never published: closed as *Done*. Tests in Task 1.
3. A person marks *Ready* while a ticked run's success is on its way: the late report is stale and the issue stays *Ready*, open. Test in Task 1.
4. *Mark done* on an issue *In review* whose pull request was read merged writes *Done*; it is not offered while the pull request is open, unread, failed to read, or the issue is in any other state. Tests in Task 2.
5. Every owning document carries what the removed spec and plans said this work built; nothing in code or docs points at `docs/superpowers/` any more. Check in Task 4.

---

### Task 1: The choice kept, and the run that closes its issue

**Files:**
- Modify: `crates/core/src/task.rs` (`Task.finishes`), `crates/core/src/task/launch.rs` (`Starting.finishes`, `Launch` carries it to the task), `crates/core/src/issues/hold.rs` (`RunEnd::Done { finishes }`, the report's rule), `crates/core/src/issues/state.rs` (the one rule a run and the board share), `crates/core/src/issues/link.rs` (`owed_by_end` and `owed_at_boot` pass `finishes`), `crates/core/src/task/tasks/ending.rs` and the `IssueEnded` signal (carry it), the app's `holds` carrier if it builds the report, every `Starting { .. }` literal (`finishes: false`)
- Test: `crates/core/src/issues/hold/tests.rs`, `crates/core/src/issues/state/tests.rs`, `crates/core/src/issues/link/tests.rs`, `crates/core/src/task/tasks/tests.rs`, `crates/core/src/task/flows/holds.rs`

**Interfaces (produces):**
- `Task.finishes: bool`, `#[serde(default, skip_serializing_if = "<false>")]`, with `pub fn finishes(&self) -> bool`; `Starting.finishes: bool`; Retry, Resume and a next run keep the task's value (they add runs to the same task).
- `RunEnd::Done { finishes: bool }`. A report of a done run with `finishes` true closes the issue as *Done* (note *Closed: task <task> (run <run>) succeeded*), unless the issue is one a forge closes, which goes to *In review* as without the tick.
- One rule, `Issues::forge_closes(&self, number: u64, forge: Option<&str>) -> bool` (the file kept in step with `forge` and the issue linked to it), used by `board_done` with the forge the board read and by the report with the forge the file says it is kept in step with (`synced_with()`), so the report needs no probe.
- `pub fn closes_itself(issues: &Issues, number: u64) -> bool` in `issues` (the dialog's line: true for an issue a forge closes).

- [ ] **Step 1: Write the failing tests:** a done report with `finishes` closes the issue as *Done* and lets the hold go; without it, *In review* as today; with it on an issue linked to the forge its file is in step with, *In review*; on an unpublished issue of a synced project, *Done* (Review Focus 2); a ticked task's failed run keeps the hold and the state, and its Retry's success closes (Review Focus 1, a flow with the real drives); a *Ready* mark before the late report leaves it *Ready* and open (Review Focus 3); `owed_at_boot` passes the kept task's `finishes`; a task read from a file without `finishes` reads false.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core` — expected: does not compile.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 5: Docs:** `docs/tasks.md` (a task that finishes its issue), `docs/board.md` (the shared rule, if it names `board_done`'s alone).
- [ ] **Step 6: Commit** — `feat(issues): a task can close its issue when its run succeeds`.

### Task 2: *Mark done* after a merge

**Files:**
- Create: `crates/core/src/task/work/next.rs` (`next_action` and its helpers move here)
- Modify: `crates/core/src/task/work.rs` (`Act::MarkDone`, `Around` says the issue is *In review*), `crates/issues/src/view/actions.rs` (`Pressed::run` marks *Done*), `crates/app/src/shell/issues_page.rs` and `crates/app/src/tasks_page/detail.rs` (exhaustive arms)
- Test: `crates/core/src/task/work/tests.rs`, `crates/issues/src/view/work/tests.rs`
- Docs: `docs/screens.md` (the issue's next action)

**Interfaces:**
- `Around.in_review: bool` beside `open`; `Act::MarkDone` (*Mark done*) is the primary act when `in_review` and `pr` is `PrSeen::Read(Some(pr))` with the pull request merged; pressing it writes `SetState { Closed(Done) }` with the holder's at-work fact, as the state picker does.

- [ ] **Step 1: Write the failing tests:** *Mark done* offered for an issue *In review* with a merged pull request; not offered when the pull request is open, closed unmerged, unread or failed, nor for an issue *In progress* or *Ready* with a merged one (Review Focus 4); pressing it leaves the issue *Done* with its note.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core task::work && /usr/bin/cargo test -p onehand-issues` — expected: fail.
- [ ] **Step 3: Implement**, moving `next_action` out of `work.rs` first (a move only, then the act).
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand && make lint` — expected: pass.
- [ ] **Step 5: Code review and handover** as the `ui` skill says.
- [ ] **Step 6: Commit** — `feat(issues): an issue in review offers Mark done once its pull request merged`.

### Task 3: The tick in *Start task…*

**Files:**
- Modify: `crates/app/src/dialogs/start_task.rs`, `crates/app/src/shell/start_task.rs` (the draft keeps the tick; the start passes it), `crates/app/src/control/start.rs` (`start_issue` passes `finishes` through; the tool passes false)
- Test: `crates/app/src/dialogs/tests.rs` or the start-task tests beside it
- Docs: `docs/screens.md` (the dialog), `docs/control.md` (the tool's task does not finish its issue)

**Interfaces:**
- The dialog gains *Mark done when the run succeeds*, a check through the catalog's shared control, off when it opens; under it, for an issue `closes_itself` answers true, the line *A forge closes this issue when its pull request merges; the run leaves it in review.* Start passes the tick as `Starting.finishes`.

- [ ] **Step 1: Write the failing tests:** the tick starts off; a start with it ticked keeps a task whose `finishes` is true, unticked false; the line shows for an issue a forge closes and not otherwise; the `start_issue` tool's task does not finish.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand` — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand && make lint` — expected: pass.
- [ ] **Step 5: Code review and handover** as the `ui` skill says.
- [ ] **Step 6: Commit** — `feat(issues): start task can mark its issue done when the run succeeds`.

### Task 4: The work closed

- [ ] **Step 1:** Read the spec and the four earlier plans against the owning documents (`CONTEXT.md`, `docs/tasks.md`, `docs/board.md`, `docs/control.md`, `docs/drives.md`, `docs/screens.md`, `docs/known-gaps.md`, including the spec's *Known gaps kept*). Move into them anything this work built that none says (Review Focus 5); `grep -rn "superpowers" crates docs AGENTS.md CONTEXT.md DESIGN.md` finds nothing but the AGENTS.md lines that describe the directory.
- [ ] **Step 2:** `git rm` the spec `docs/superpowers/specs/2026-12-01-issues-upgrade-design.md` and the plans of this work (`2026-12-01-issue-work-pr1.md`, `2026-12-02-board-backlog-pr2.md`, `2026-12-02-issue-state-pr3.md`, `2026-12-02-issue-hold-pr4.md`, and this one).
- [ ] **Step 3:** `CHANGELOG.md`, Unreleased: *Start task…* can mark the issue done when its run succeeds, a choice a Retry and a next run keep; an issue a forge closes goes to *In review* instead; an issue in review whose pull request merged offers *Mark done*.
- [ ] **Step 4:** `make fmt && make clippy CLIPPY_EXTRA="-- -D warnings"`; `/usr/bin/cargo test --locked --workspace` twice; `cargo tree -p onehand-core -i gpui-pre` and the same for `onehand-io` and `onehand-host` each error with "did not match any packages".
- [ ] **Step 5:** Commit — `docs(issues): the upgrade's spec and plans leave, their behaviour in the owning documents`; push and the PR only when the owner says so.
