# The hold (PR 4 of 5) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An issue names the one piece of work that holds it, every start takes that hold first, the work's end moves the state only while it still holds the issue, and a person can hand an issue on; plus *Start task…* on an issue, without its tick.

**Architecture:** `LocalIssue` gains `held: Option<Hold>`; three changes (`Take`, `Report`, `Release`) are decided under the issues file's lock, and `SetState` and `BoardDone` learn the hold. `issues::link` answers which change a task's start, its run's end, its dismissal and the boot owe its issue; a new app carrier writes what the link answers through `onehand_issues::write` and feeds a refused take back to the start that asked. The tasks drive says a run's end for every task that names an issue (not only the board's), keeping a taken-over run's conversation on the run. The issue's views say the holder as the work in hand, offer *Hand on* and *Start task…*.

**Tech Stack:** Rust, GPUI + gpui-component, `onehand-core` (GUI-free), `onehand-issues`, the app crate.

**Spec:** `docs/superpowers/specs/2026-12-01-issues-upgrade-design.md`, section 2 (the hold) whole, section 4's "the work in hand: the holder's task or session", section 6's *Start task…* bullet without *Mark done when the run succeeds*, and section 6's *Entering Done* bullet with its hold part. Read it whole: section 6's `Task.finishes` and *Mark done* are PR 5 and this one must leave room for them.

## Global Constraints

- Branch `feat/issue-hold` (cut from `main` at e8ed4eac); PR title `feat(issues): an issue is held by the work a person started`; squash merge; house style for commits and the PR body.
- Rules and what happens next live in core; the app and `crates/issues` carry out and decide nothing (`docs/drives.md`). No drive holds another; the issues file's drive learns nothing of tasks beyond the ids in a change. Facts the app knows (a task is at work) enter a change as inputs, as the board's `working` does.
- Core stays GUI-free; ids and the time enter a drive as inputs.
- `make fmt`, never bare `cargo fmt`; CI is `make clippy CLIPPY_EXTRA="-- -D warnings"` and `cargo test --locked`. Use `/usr/bin/cargo` (the `cargo` on PATH goes to a build host).
- Our own enums are matched exhaustively, no wildcard arms.
- No comment or string names a document. Every `.md` is English. Words follow `CONTEXT.md`, which this PR gives the term *Hold* as the spec words it.
- No hard-coded colour, radius or size.
- A file stays under about 800 lines of code (tests not counted). Already near or past it: `crates/core/src/issues.rs` (838), `crates/core/src/issues/drive.rs` (725), `crates/core/src/task/tasks.rs` (699), `crates/core/src/task/drive.rs` (809), `crates/core/src/task/work.rs` (702), `crates/app/src/tasks_page/detail.rs` (789), `crates/app/src/dialogs.rs` (789), `crates/issues/src/view.rs` (765). New code goes in new files (`crates/core/src/issues/hold.rs`, `crates/app/src/holds.rs`, `crates/app/src/dialogs/start_task.rs`); a change that would push one of these past the line splits it in the same commit.
- Every visible change follows the `ui` skill: pictured with `/drive`, two reviews, contract lines in `docs/screens.md` in the same commit as the drawing.
- From the spec, verbatim in meaning: a person starts every piece of work; nothing is taken at boot; a hold is only ever taken by a start; two pieces of work on one issue at once never happen unknown to each other; a late report of an old run never overwrites a person's newer mark; every start takes the hold first, with the task's id, before anything is made and before a worktree is cut; a start refused by the hold makes nothing and says why; a start that took the hold and then failed before its task was kept gives it back, guarded by the task's id; a task that names an issue and is dismissed lets its hold go the same way; releasing, and a mark that would release, are refused while the holder is at work (its task queued, running or waiting) with *It is at work: Stop it first*; a session that holds is never at work in this sense; an older build that rewrites the file drops the hold, and that is accepted.
- Out of this PR: `Task.finishes`, *Mark done when the run succeeds*, closing on a run's success, *Mark done* after a merge.

## Review Focus

1. Two starts on one issue at once (the board's and a tool's, or two presses): one takes it, the other is refused with *#N is being worked by …* and makes nothing (no worktree cut, no task kept). Tests in Task 1 (the change) and Task 3 (the carrier, a real file).
2. A person marks *Ready* or *Dropped* while a run's success is on its way: the mark lets the hold go, the late report answers stale and changes nothing. Tests in Task 1 and Task 2 (a flow with the real drives).
3. A restart between a task kept as done and its report: the report is made at boot, once; a hold naming a task no longer kept is let go; nothing is taken. Tests in Task 2 (the link) and Task 4 (the carrier).
4. A Retry or Resume after the issue was handed on to other work: refused by the hold, the task untouched; after it was handed on and nobody took it: the Retry takes it. Tests in Task 3.
5. *Hand on*, or marking *New*, while the holding task is at work: refused with *It is at work: Stop it first*; once it is at rest the same press goes through. Tests in Task 1 (the change, given the fact) and Task 5 (the view).

---

### Task 1: The hold, in the issues file

**Files:**
- Create: `crates/core/src/issues/hold.rs`, `crates/core/src/issues/hold/tests.rs`
- Modify: `crates/core/src/issues.rs` (`LocalIssue.held`, `mod hold`), `crates/core/src/issues/drive.rs` (`Change::{Take, Report, Release}`, `SetState` and `BoardDone` fields, `Applied::Stale`, `shown_first`), `crates/core/src/issues/state.rs` (the release-on-mark rule), `crates/core/src/board/drive.rs` and `drive/look.rs` (`Effect::EnteredDone` carries the entry's task), `crates/app/src/board.rs` (`entered_done` passes it), the issues crate's `set_state` caller (passes `at_work: false` until Task 5)
- Test: `crates/core/src/issues/hold/tests.rs`, `crates/core/src/issues/state/tests.rs`, `crates/core/src/issues/drive/tests.rs`, board look tests
- Docs: `CONTEXT.md` (*Hold*)

**Interfaces (produces):**
- In `hold.rs`, re-exported from `onehand_core::issues`: `pub struct Hold { pub by: Holder, pub since: u64 }` and `pub enum Holder { Task { task: String, run: String }, Session { conversation: Option<String> } }`, serde, `#[serde(tag = "kind", rename_all = "snake_case")]` on `Holder`. `LocalIssue.held: Option<Hold>` with `#[serde(default, skip_serializing_if = "Option::is_none")]`; `pub fn held(&self) -> Option<&Hold>`.
- `pub enum RunEnd { Done, Kept, TakenOver { conversation: Option<String> } }` (a run that ended done; one that failed, ran out of time, lost its agent or was stopped by a person; one a person took over) and `pub struct PullRef { pub number: u64, pub url: String }`.
- `Change::Take { number, by: Holder }`: refused (`Err`) while the issue is closed (*#N is closed*) or held by other work (*#N is being worked by another task* / *… by a session*); allowed when free, held by the same task (its run replaced) or by a session when `by` is a session (a conversation filled in when it was `None`). Takes `held`, moves *New*, *Ready* and *In review* to *In progress*, note *Taken by task <task> (run <run>)* or *Taken by a session*. Already held exactly so: `Applied::Already`.
- `Change::Report { number, task, run, ended: RunEnd, pull: Option<PullRef> }`: only while `held` names that task and run, else `Applied::Stale` (writes nothing). `Done`: hold let go, *In progress* to *In review*, any other state left; `Kept`: hold kept, state unchanged; `TakenOver`: the hold passes to `Holder::Session { conversation }`, state unchanged. Each leaves a note naming the task and run and, with `pull`, *pull request #N <url>*.
- `Change::Release { number, task: Option<String>, at_work: bool }`: `task: None` is a person's hand-on, refused with *It is at work: Stop it first* when `at_work` and the holder is a task, else `held` goes with note *Handed on from task <task>* / *… from a session*; `task: Some(id)` lets go only a hold naming that task (a failed start, a dismissal, the boot), silently, `Applied::Stale` otherwise. Free: `Applied::Already`.
- `Change::SetState { number, state, at_work: bool }`: marking *New* or *Ready*, or closing, also lets the hold go in the same change, refused with *It is at work: Stop it first* while `at_work` and the holder is a task; *In progress* / *In review* keep it.
- `Change::BoardDone { number, forge, task: Option<String> }`: takes effect while the issue is open and free or held by that task, whose hold it lets go; held by other work: `Applied::Already`, nothing changes.
- `Effect::EnteredDone { id, issue, forge, task: Option<String> }`, the task the entry names.
- `Applied::Stale` with `wrote() == false`. `shown_first` is false for `Take`, `Report` and `Release` (decided on disk alone).

- [ ] **Step 1: Write the failing tests** in `hold/tests.rs`: a take on a free *Ready* issue holds it and moves it to *In progress* with the note; a second take by another task is refused with the words and changes nothing; a take by the same task with a new run replaces the run; a take on a closed issue is refused; a report naming the holding run *Done* lets go and moves to *In review*; a report naming an older run answers `Stale` and the file's bytes are unchanged; a report `TakenOver` passes the hold to the session; a report with a pull request notes its number and address; a person's release while `at_work` is refused, at rest goes through with the note; a guarded release naming another task is `Stale`; marking *Ready* on a held issue lets the hold go so a later report is `Stale` (Review Focus 2); marking *In review* keeps it; `BoardDone` naming another task changes nothing; an older reader (a struct without `held`) reads the issue's `open` rightly.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core issues` — expected: does not compile.
- [ ] **Step 3: Implement**; the rules live in `hold.rs` as `Issues` methods called from `Change::apply`, keeping `issues.rs` and `drive.rs` from growing.
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 5: Docs.** `CONTEXT.md` gains *Hold* as the spec words it, with "Unrelated to a room or a team place."
- [ ] **Step 6: Commit** — `feat(issues): an issue keeps the work that holds it`.

### Task 2: What the work owes its issue, in core

**Files:**
- Modify: `crates/core/src/issues/link.rs` (the rules), `crates/core/src/task/tasks/ending.rs` (`let_go` says every issue's end), `crates/core/src/task/tasks.rs` (the signal enums; dismissal), `crates/core/src/workflow/run.rs` (`Run.session` for a taken-over run), `crates/core/src/task/tasks/link.rs` (`finished` passes the chat's conversation), `crates/core/src/issues/work.rs` (the work in hand is the holder's), `crates/core/src/task/flows/harness.rs` (plays the new signals)
- Create: `crates/core/src/task/flows/holds.rs`
- Test: `crates/core/src/issues/link/tests.rs`, `crates/core/src/issues/work/tests.rs`, `crates/core/src/task/tasks/tests.rs`, `crates/core/src/task/flows/holds.rs`

**Interfaces:**
- Consumes: Task 1's `Holder`, `RunEnd`, `PullRef`, `Change::{Take, Report, Release}`.
- `Run` gains `session: Option<String>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`), the conversation of a run a person took over, set when it ends `Stopped(TakenOver)` from the chat `finished` holds.
- `Signal::IssueEnded { issue: IssueRef, task: String, run: String, outcome: Outcome, session: Option<String>, pull: Option<PrOpened> }` from `let_go` for every task whose `issue()` is some, whatever its origin (the board's `BoardEnded` stays as it is). `Signal::IssueLetGo { issue: IssueRef, task: String }` from `dismissed` on its `Ok`, for a task naming an issue.
- In `issues::link`: `pub fn take_for(task: &str, run: &str) -> Holder`; `pub fn owed_by_end(number: u64, task: &str, run: &str, outcome: &Outcome, session: Option<String>, pull: Option<&PrOpened>) -> Change` (`Done` → `RunEnd::Done`; `Stopped(TakenOver)` → `TakenOver`; every other outcome → `Kept`); `pub fn give_back(number: u64, task: &str) -> Change` (the guarded release); `pub fn owed_at_boot(issues: &Issues, kept: &[&Task]) -> Vec<Change>` (a `Report` for each held issue whose holding task's named run has ended; a guarded `Release` for each hold naming a task not in `kept`; never a `Take`).
- `issues::work`: the work in hand is the holder's task (or its session) when the issue is held; with no hold, the newest task, as today.

- [ ] **Step 1: Write the failing tests:** the link's answers for each outcome (`Done`, `Failed`, `Exhausted`, `Stopped(ByPerson | TimedOut | LinkLost | Closed)`, `Stopped(TakenOver)` with its conversation); `owed_at_boot` reports a held issue whose run ended, releases one naming a task not kept, owes nothing for a free issue or a holder still running, and never takes; `let_go` says `IssueEnded` for a tool-started and a person-started task naming an issue, and nothing for a task naming none; a dismissal says `IssueLetGo` only once written; a taken-over run keeps its conversation; the work in hand is the holder's task over a newer one. In `flows/holds.rs`, with the real drives: a task started on an issue, its run done, the changes the link answers applied to an `Issues` in memory leave it free and *In review*; a person's *Ready* between the start and the end makes the end's report stale (Review Focus 2).
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core` — expected: fail.
- [ ] **Step 3: Implement**; every exhaustive match on the tasks drive's signals gains the two arms (the app's arms carry nothing until Task 4).
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 5: Commit** — `feat(issues): the work says what it owes its issue`.

### Task 3: Every start takes the hold first

**Files:**
- Create: `crates/app/src/holds.rs`, `crates/app/src/holds/tests.rs`
- Modify: `crates/app/src/control/start.rs` (`start_task_as`), `crates/app/src/board.rs` (`next_run`), `crates/app/src/task.rs` (`retry`, `retry_with`, `resume`), `crates/app/src/shell/retry.rs` (refusal said), `crates/app/src/shell/issue_work.rs` (*Work here* takes for a session, the conversation named once heard), `crates/core/src/issues/link.rs` (`TakenUp` names the session's conversation on the hold)
- Test: `crates/app/src/holds/tests.rs`, `crates/app/src/control/start/tests.rs`, `crates/app/src/board/tests.rs`, `crates/app/src/shell/retry/tests.rs`, `crates/app/src/shell/issue_work/tests.rs`

**Interfaces:**
- `crates/app/src/holds.rs`: `pub(crate) async fn take(issue: &IssueRef, by: Holder, cx: &mut AsyncApp) -> Result<(), String>` (resolves the project's issues file as `board::local` does, writes `Change::Take` through `onehand_issues::write`, waits for the answer); `pub(crate) fn write(issue: &IssueRef, change: Change, what: &str, cx: &mut App)` (fire and forget, a failure said in a toast as `entered_done` says one).
- `start_task_as`: when `starting.issue` is some, takes `Holder::Task { task: id, run: id }` before the preflight and before anything is made or cut; a refusal answers `Placed::Refused(why)`; any later failure before the task is kept (`Placed::Refused`, `Err`) gives the hold back with `link::give_back`. This covers `start_issue`, the board's start and *Start task…*.
- The board's `next_run` takes `Holder::Task { task, run: fresh }` first; refused, it reports `Input::Landed { kept: false, result: Err(why) }` so the row reads *Did not start* with the reason and offers *Start* again.
- `retry`, `retry_with`, `resume` of a task naming an issue take first (Resume with the run it continues); refused, nothing is renewed and the reason is said where the press was.
- *Work here* takes `Holder::Session { conversation: None }` before the session is started; refused, it says why and starts nothing; when the chat first names its conversation, `TakenUp` also fills the hold's conversation.

- [ ] **Step 1: Write the failing tests:** two `start_task_as` on one issue: the second is refused with the words and keeps no task (Review Focus 1); a start refused after the take (e.g. no window) gives the hold back; the board's next run refused by another task's hold reports *Did not start* with the reason; a Retry after the issue was taken by another task is refused and the task keeps its runs; a Retry on a free issue takes it with the new run (Review Focus 4); *Work here* on an issue a task holds is refused and starts no session.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand` — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 5: Docs:** `docs/tasks.md` (a start takes its issue first), `docs/board.md` (the board's start and *Did not start*), `docs/control.md` (`start_issue` refused while held).
- [ ] **Step 6: Commit** — `feat(issues): every start takes its issue first`.

### Task 4: The end, the dismissal and the boot carried

**Files:**
- Modify: `crates/app/src/task/place.rs` (`say` carries `IssueEnded` and `IssueLetGo` through `holds::write`), `crates/app/src/task.rs` (`boot`: the reconciliation after `loaded` and `board::tasks_read`), `crates/app/src/board.rs` (`entered_done` with the task), `crates/app/src/task/carrier.rs` (`finish` hands the chat's conversation on)
- Test: `crates/app/src/holds/tests.rs`, `crates/app/src/task/tests.rs`
- Docs: `docs/tasks.md`, `docs/drives.md` (the link and its carrier)

**Interfaces:**
- Consumes: Task 2's signals and `link::{owed_by_end, give_back, owed_at_boot}`; Task 3's `holds::write`.
- Boot: for each project on this machine with a kept task naming an issue or an issues file holding one, read its issues file off the UI thread, write each change `owed_at_boot` answers, in order; nothing when there is nothing owed.

- [ ] **Step 1: Write the failing tests:** a task naming an issue whose run ends done leaves its issue free and *In review* in the file; one taken over leaves it held by the session; a dismissed task's hold goes; at boot, a kept done task whose issue still names its run is reported once, a hold naming a task no longer kept goes, and a second boot writes nothing (Review Focus 3).
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand` — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 5: Commit** — `feat(issues): a run's end, a dismissal and the boot settle the hold`.

### Task 5: The issue says who holds it, *Hand on* and *Start task…*

Follow the `ui` skill for the whole task.

**Files:**
- Create: `crates/app/src/dialogs/start_task.rs`
- Modify: `crates/core/src/task/work.rs` (`Act::{StartTask, HandOn}`, `next_action` offers them), `crates/core/src/task/launch.rs` (`Starting.origin: Option<Origin>`), `crates/issues/src/view/actions.rs`, `crates/issues/src/view/detail/work.rs`, `crates/issues/src/lib.rs` (`IssuesEvent::StartTask { root, number }`), `crates/app/src/shell/issues_page.rs`, `crates/app/src/tasks_page/detail.rs` (exhaustive arms), the state picker's write (passes the holder's `at_work`)
- Test: `crates/core/src/task/work/tests.rs`, `crates/issues/src/view/actions/tests.rs`, `crates/app/src/shell/issues_page/tests.rs`, `crates/app/src/dialogs/tests.rs`
- Docs: `docs/screens.md` (the issue's work block and `⋯`, the *Start task…* dialog), `docs/ui-patterns.md` only if a pattern changes

**Interfaces:**
- `Act::StartTask` (*Start task…*) beside *Work here* while the issue is open and free; `Act::HandOn` (*Hand on*) while it is held, refusing with *It is at work: Stop it first* (and *Stop* one press away) while its task is at work.
- *Start task…* opens a dialog for `(root, number)`: the workflow to run from the library (`builtin:issue` first; the workflows a board refuses are not offered), its Run starting as `start_issue` does (the issue's brief, supervised) with `origin: None` and `issue: Some(..)` through `start_task_as`, so it takes the hold; a refusal shown on the dialog.
- The work block says the holder: a task's work as today, or *A session holds it* with *Open session*.

- [ ] **Step 1: Write the failing tests:** `next_action` offers *Start task…* on a free open issue and *Hand on* on a held one; *Hand on* while the holder is at work answers the refusal; the dialog's workflows put `builtin:issue` first; pressing Run starts a task naming the issue with no origin; marking *New* through the picker while the task is at work is refused (Review Focus 5).
- [ ] **Step 2: Run** the tests — expected: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand && make lint` — expected: pass.
- [ ] **Step 5: Docs** in `docs/screens.md`, in the same commit as the drawing.
- [ ] **Step 6: Picture it** with `/drive`: an issue held by a task (work block, `⋯` with *Hand on*), *Hand on* refusing while at work, the *Start task…* dialog, an issue held by a session; both palettes, the Issues tab narrowest and 720, the Issues page wide. Reviews as the `ui` skill says.
- [ ] **Step 7: Commit** — `feat(issues): an issue says who holds it and starts a task`.

### Task 6: The whole change, checked

- [ ] **Step 1:** `make fmt && make clippy CLIPPY_EXTRA="-- -D warnings"` — no warning.
- [ ] **Step 2:** `/usr/bin/cargo test --locked --workspace`, twice — every member passes both times.
- [ ] **Step 3:** `cargo tree -p onehand-core -i gpui-pre`, and the same for `onehand-io` and `onehand-host` — each errors with "did not match any packages".
- [ ] **Step 4:** `CHANGELOG.md`, Unreleased: an issue is held by the task or session a person started on it, and a second start is refused; a run's end moves the state only while it still holds the issue; *Hand on* lets an issue go; *Start task…* starts a task on an issue; an older build that rewrites the issues file forgets the holds.
- [ ] **Step 5:** Drive it end to end in the headless session: *Start task…* on an issue with the Mock UI agent, see it held and *In progress*; *Work here* on it refused; the run ends and the issue reads *In review*, free; *Hand on* on another held issue; restart the app between a run's end and its report if the rig allows, and see the report made once.
- [ ] **Step 6:** Commit; push and the PR only when the owner says so.
