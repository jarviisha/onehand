# Following the work on an issue (PR 1 of 5) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A task keeps which issue it works, and the issue's views show that work, its pull request and its next action, with ways back from a task and a board row.

**Architecture:** `Task` gains `issue: Option<IssueRef>`, set by every start that is about an issue. A pure core module, `issues::work`, turns the tasks naming an issue into the work in hand and earlier work. The Issues views read it through a closure handed in at build (reads go to the model; a task's change already refreshes every window) and give core's `next_action` real work and a real pull request read. No start, hold or state changes behaviour in this pull request.

**Tech Stack:** Rust, GPUI + gpui-component, `onehand-core` (GUI-free), `onehand-issues`, the app crate.

**Spec:** `docs/superpowers/specs/2026-12-01-issues-upgrade-design.md`, sections 3 and 4. The other four pull requests get plans of their own.

## Global Constraints

- Branch `feat/issue-work`; PR title `feat(issues): an issue shows the work on it`; squash merge; house style for commits and the PR body.
- Rules and what happens next live in core; the app and `crates/issues` carry out and decide nothing (`docs/drives.md`).
- Core stays GUI-free: `cargo tree -p onehand-core -i gpui-pre` must error.
- `make fmt`, never bare `cargo fmt`; CI is `make clippy CLIPPY_EXTRA="-- -D warnings"` and `cargo test --locked`.
- Our own enums are matched exhaustively, no wildcard arms.
- No comment or string names a document. Every `.md` is English. Words follow `CONTEXT.md`.
- No hard-coded colour, radius or size; a list is capped by a named constant and says when it cuts.
- A file stays under about 800 lines of code; tests go in `foo/tests.rs`.
- Every visible change follows the `ui` skill (`.claude/skills/ui/`): pictured with `/drive`, two reviews, contract lines in `docs/screens.md` and `docs/ui-patterns.md` changed in the same commit as the drawing.
- Inside a onehand session `cargo` builds on the host; use `/usr/bin/cargo` for a local binary.
- The issue number in `IssueRef` is the project's own, never a forge's.
- Out of this PR, by the spec: holds, the six states, *Start task…*, the kept Backlog. A session's way back to its issue lands with the hold (PR 4), since nothing but the hold says which issue a session works; so do the notes a run leaves on its issue, and with them the lines for work no longer kept.

## Review Focus

1. A task whose issue is gone from the file (renumbered, or the file replaced): its detail still names `#N`; pressing it says *Issue #N is not kept here any more* in a toast rather than opening an empty view. Test in Task 5.
2. A task whose project is no longer in the window: the way back says *Its project is not in this window* rather than nothing. Test in Task 5.
3. The forge cannot be asked (`gh` missing, not signed in): the issue says *The pull request could not be read: <why>* with *Refresh*, never a blank line. Test in Task 3.
4. More tasks on one issue than `EARLIER_SHOWN` (many retries are one task, but handing on makes many): the list says how many it left out. Test in Task 2.
5. A closed issue whose task still works: the view says so (`Next::still_active`) and still offers *Stop*; today the view never reads that field. Test in Task 3.

---

### Task 1: A task keeps its issue

**Files:**
- Modify: `crates/core/src/task.rs` (the `Task` struct, `Origin`, accessors), `crates/core/src/task/launch.rs` (`Starting`, `Launch`)
- Modify: `crates/app/src/control.rs` (`Call::StartIssue`), `crates/app/src/control/start.rs`, `crates/app/src/board.rs` (the board's start, about line 403)
- Test: `crates/core/src/task/tests.rs`, `crates/core/src/task/launch.rs` (its inline tests), `crates/app/src/control/` tests beside `start.rs`
- Docs: `docs/tasks.md` (what a task keeps), `docs/control.md` (`start_issue` row)

**Interfaces:**
- Produces:
  - `pub struct IssueRef { pub project: ProjectId, pub number: u64 }` in `crates/core/src/task.rs`, `Serialize + Deserialize + Clone + PartialEq + Eq + Hash + Debug`.
  - `Task.issue: Option<IssueRef>`, `#[serde(default, skip_serializing_if = "Option::is_none")]`.
  - `pub fn issue(&self) -> Option<IssueRef>` on `Task`: the field, else `Origin::Board { project, issue }` as an `IssueRef`.
  - `Starting.issue: Option<IssueRef>`; `Launch` carries it into `Launch::task`.
  - `pub(crate) fn start(.., issue: Option<IssueRef>, ..)` in `crates/app/src/control/start.rs` gains the parameter.

- [ ] **Step 1: Write the failing tests** in `crates/core/src/task/tests.rs`, building tasks as the neighbouring tests do:

```rust
#[test]
fn a_task_names_the_issue_it_was_started_on() {
    let mut t = task(); // the file's own helper for a plain workflow task
    assert_eq!(t.issue(), None);
    t.issue = Some(IssueRef { project: ProjectId::from("p1"), number: 12 });
    let kept: serde_json::Value = serde_json::to_value(&t).unwrap();
    assert_eq!(kept["issue"]["number"], 12);
    let read: Task = serde_json::from_value(kept).unwrap();
    assert_eq!(read.issue().unwrap().number, 12);
}

#[test]
fn a_task_with_no_issue_writes_none_and_a_board_task_from_before_still_names_its_own() {
    let t = task();
    assert!(!serde_json::to_value(&t).unwrap().as_object().unwrap().contains_key("issue"));
    let mut board = task();
    board.origin = Some(Origin::Board { project: ProjectId::from("p1"), issue: 7 });
    assert_eq!(board.issue(), Some(IssueRef { project: ProjectId::from("p1"), number: 7 }));
}
```

and in `launch.rs`, beside `a_start_off_screen_keeps_its_origin_agent_and_mode`: a start whose `Starting.issue` is `Some(#3)` makes a task whose `issue()` is `Some(#3)`. Use the file's own way of naming a `ProjectId` and its task format (the tasks' files are whatever `crates/core/src/task/files.rs` writes; match it).

- [ ] **Step 2: Run them** — `/usr/bin/cargo test -p onehand-core a_task_names a_task_with_no_issue a_start_off_screen` — expected: they do not compile (`IssueRef` unknown).
- [ ] **Step 3: Add `IssueRef`, the field, `Task::issue`, `Starting.issue` and carry it through `Launch::off_screen` and `Launch::task`.** `Task::new` and `Launch::new` set `None`. Every `Starting { .. }` literal in the workspace gains `issue: None` except the two below.
- [ ] **Step 4: Set it at the two starts about an issue.** In `crates/app/src/board.rs` the board's `Starting` gets `issue: Some(IssueRef { project: project.clone(), number: issue })`. In `Call::StartIssue`, resolve the project with `crate::projects::of(&root, cx)` before the spawn and pass `Some(IssueRef { project: project.id, number: issue })` to `start`; a folder of no project passes `None` (the brief already refuses it).
- [ ] **Step 5: Test the tool's start** beside `start.rs`, as that module's tests start a task: after `start_issue` on issue 4 of a project, the kept task's `issue()` is that project and 4.
- [ ] **Step 6: Run** `/usr/bin/cargo test -p onehand-core task && /usr/bin/cargo test -p onehand control` — expected: pass.
- [ ] **Step 7: Docs.** `docs/tasks.md`: a task keeps the issue it was started on, apart from what started it. `docs/control.md`: `start_issue`'s task names its issue.
- [ ] **Step 8: Commit** — `feat(task): a task keeps the issue it was started on`.

### Task 2: The work on an issue, worked out in core

**Files:**
- Create: `crates/core/src/issues/work.rs`, `crates/core/src/issues/work/tests.rs`
- Modify: `crates/core/src/issues.rs` (`pub mod work;`), `crates/core/src/task.rs` (`pull_request_ask`), `crates/core/src/task/work.rs` (`pull_request_said`, `read_pull_request_blocking`)
- Test: `crates/core/src/issues/work/tests.rs`, `crates/core/src/task/work/tests.rs`

**Interfaces:**
- Consumes: `Task::issue()`, `task::Tracked`, `task::work::Work::of`, `project::file::issues_file(&ProjectId)`.
- Produces, in `issues::work`:
  - `pub const EARLIER_SHOWN: usize = 20;`
  - `pub struct Worked { pub task: String, pub run: String, pub title: String, pub workflow: String, pub work: task::work::Work, pub pull_request: Option<PrAsk> }` (`run` is the last run's id).
  - `pub struct OnIssue { pub in_hand: Option<Worked>, pub earlier: Vec<Worked>, pub earlier_left_out: usize }`
  - `pub type ByNumber = std::collections::BTreeMap<u64, OnIssue>;`
  - `pub fn of_file<'a>(file: &Path, tasks: impl Iterator<Item = (&'a Task, Option<Working>)>) -> ByNumber`: the tasks whose `issue()` names a project whose `issues_file` is `file`; per number, newest by `Task::recency` is `in_hand`, the rest `earlier`, newest first, cut at `EARLIER_SHOWN`.
- Produces, in `task`:
  - `pub struct PrAsk { pub task: String, pub run: String, pub repo: PathBuf, pub branch: String, pub forge: String }` (`Clone + PartialEq + Eq + Debug`).
  - `pub fn pull_request_ask(&self) -> Option<PrAsk>` on `Task`: `Some` only when `opened_pull_request()` and its setup has a branch and a forge.
- Produces, in `task::work`:
  - `pub fn read_pull_request_blocking(connectors: &'static [&'static dyn Connector], ask: &PrAsk) -> Result<Option<PullRequest>, String>`: `connector::named`, then `pull_request_for_blocking(&ask.repo, &ask.branch)`; a forge no longer configured is `Err("<forge> is not set up here")`.
  - `pub fn pull_request_said(pr: &PullRequest) -> String`, the one line both pages draw.

- [ ] **Step 1: Write the failing tests.**

`issues/work/tests.rs`:

```rust
#[test]
fn the_newest_task_on_an_issue_is_in_hand_and_the_rest_are_earlier() {
    // three tasks on #5 of project p1 with recency 10, 30, 20; one on #6; one on no issue
    let by = of_file(&issues_file(&p1()), tasks.iter().map(|t| (t, None)));
    assert_eq!(by[&5].in_hand.as_ref().unwrap().task, "t30");
    assert_eq!(by[&5].earlier.iter().map(|w| w.task.as_str()).collect::<Vec<_>>(), ["t20", "t10"]);
    assert_eq!(by[&6].earlier.len(), 0);
    assert_eq!(by.len(), 2);
}

#[test]
fn a_task_of_another_project_is_not_this_files() {
    assert!(of_file(&issues_file(&p1()), [(&task_on(p2(), 5), None)].into_iter()).is_empty());
}

#[test]
fn earlier_work_is_cut_at_the_cap_and_counted() {
    // EARLIER_SHOWN + 4 tasks on #1
    let on = &by[&1];
    assert_eq!(on.earlier.len(), EARLIER_SHOWN);
    assert_eq!(on.earlier_left_out, 3);
}

#[test]
fn a_board_task_from_before_is_found_by_its_origin() { /* Origin::Board, issue: None */ }
```

`task/work/tests.rs`, exact words:

```rust
#[test]
fn a_pull_request_reads_as_one_line() {
    assert_eq!(pull_request_said(&pr(PrState::Open, false, &[])), "#12 · open");
    assert_eq!(pull_request_said(&pr(PrState::Open, true, &[])), "#12 · draft");
    assert_eq!(pull_request_said(&pr(PrState::Merged, false, &[])), "#12 · merged");
    assert_eq!(pull_request_said(&pr(PrState::Closed, false, &[])), "#12 · closed, not merged");
    assert_eq!(pull_request_said(&pr(PrState::Open, false, &[Passed, Passed])), "#12 · open · checks passing");
    assert_eq!(pull_request_said(&pr(PrState::Open, false, &[Passed, Pending])), "#12 · open · checks running");
    assert_eq!(pull_request_said(&pr(PrState::Open, false, &[Failed, Pending, Failed])), "#12 · open · 2 checks failing");
    assert_eq!(pull_request_said(&conflicting(pr(PrState::Open, false, &[]))), "#12 · open · conflicts with its base");
}
```

A failing check wins over a running one; the conflict comes last. Checks are not said for a merged or closed pull request. Plus: `pull_request_ask` is `None` for a task that opened none and for one with no forge; `read_pull_request_blocking` with core's fake connector (`test-support`) answers what the fake holds and the `Err` above for an unknown forge name.

- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core issues::work task::work` — expected: do not compile.
- [ ] **Step 3: Implement** the items above. `Worked.work` is `Work::of(task, working, None)`; `workflow` is the last run's template name; `title` the brief's.
- [ ] **Step 4: Run** the same command — expected: pass. `cargo tree -p onehand-core -i gpui-pre` — expected: "did not match any packages".
- [ ] **Step 5: Commit** — `feat(issues): the work on an issue, read from the tasks that name it`.

### Task 3: The Issues views ask about the work and act on it

**Files:**
- Modify: `crates/issues/src/lib.rs` (`IssuesEvent`, `WorkOf`, `Mode::new`, `Page::new`), `crates/issues/src/view.rs` (`Doing`, the read of the pull request), `crates/issues/src/view/actions.rs`, `crates/issues/src/view/requests.rs`
- Create: `crates/issues/src/view/work.rs` (the read's state and key), `crates/issues/src/view/work/tests.rs`
- Modify: `crates/app/src/features.rs` (hands `WorkOf` in), `crates/app/src/task.rs` (`session_of`, a borrowed walk of tasks), `crates/app/src/shell/issues_page.rs` (`on_issues_event`)
- Test: `crates/issues/src/view/work/tests.rs`, `crates/app/src/shell/tests.rs` or the module's own tests beside `issues_page.rs`

**Interfaces:**
- Consumes: `issues::work::{of_file, ByNumber, Worked}`, `task::PrAsk`, `task::work::{read_pull_request_blocking, next_action, Around, PrSeen, Act}`.
- Produces:
  - `pub type WorkOf = Rc<dyn Fn(&Path, &App) -> onehand_core::issues::work::ByNumber>;` in `crates/issues/src/lib.rs`; `Mode::new` and `Page::new` take it after `tell`.
  - `IssuesEvent::Task { id: String, act: Act }` and `IssuesEvent::OpenUrl(String)`.
  - In the app: `pub(crate) fn work_of_file(file: &Path, cx: &App) -> ByNumber` (walks `Tasks` by reference with each task's `working`, no clone) and `pub(crate) fn session_of(id: &str, cx: &App) -> Option<(u64, AnyWindowHandle)>` in `crates/app/src/task.rs`.
  - In the view: `struct PrRead { key: (String, String), read: Option<Result<Option<PullRequest>, String>> }`, one per view, for the selected issue's work in hand.

- [ ] **Step 1: Write the failing tests** in `crates/issues/src/view/work/tests.rs`, with the crate's `testing` support and core's fake connector:

```rust
#[gpui::test]
fn an_issue_with_a_task_at_work_offers_what_the_task_needs(cx: &mut TestAppContext) {
    // WorkOf answers one running task on #1
    let next = next_of(&view, 1, cx);
    assert!(next.said.unwrap().starts_with("Working on"));
    assert_eq!(next.secondary, [Act::OpenSession, Act::Stop, Act::Edit]);
}

#[gpui::test]
fn a_done_task_reads_its_pull_request_once_when_the_issue_is_opened(cx: &mut TestAppContext) {
    // fake forge holds an open PR on the task's branch
    select(&view, 1, cx); cx.run_until_parked();
    assert_eq!(fake.pull_request_reads(), 1);
    assert_eq!(next_of(&view, 1, cx).primary, Some(Act::OpenPullRequest));
    select(&view, 1, cx); cx.run_until_parked();   // same task and run: not read again
    assert_eq!(fake.pull_request_reads(), 1);
}

#[gpui::test]
fn an_answer_for_another_selection_is_dropped(cx: &mut TestAppContext) {
    // select #1 (read in flight), select #2 before it lands
    assert!(pr_read(&view, cx).is_none_or(|r| r.key.0 != "task-of-1"));
}

#[gpui::test]
fn a_read_that_fails_says_why_and_offers_refresh(cx: &mut TestAppContext) {
    let next = next_of(&view, 1, cx);
    assert_eq!(next.said.unwrap(), "The pull request could not be read: gh: not signed in");
    assert_eq!(next.primary, Some(Act::Refresh));
}

#[gpui::test]
fn a_closed_issue_whose_task_still_works_says_so(cx: &mut TestAppContext) {
    assert!(next_of(&view, 1, cx).still_active);   // and the detail draws it, Task 4
}

#[gpui::test]
fn pressing_a_tasks_act_tells_the_shell_which_task(cx: &mut TestAppContext) {
    press(&view, Act::Stop, cx);
    assert!(matches!(told.borrow().last(), Some(IssuesEvent::Task { id, act: Act::Stop }) if id == "t1"));
}
```

If the fake connector does not count reads or cannot be told to fail, add that to it under `test-support`.

- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-issues work` — expected: do not compile.
- [ ] **Step 3: Thread `WorkOf` in.** `IssuesView::new` keeps it; `features.rs` passes `Rc::new(|file, cx| crate::task::work_of_file(file, cx))` to the mode and the page. Tests of other crates that build an Issues view pass a closure answering an empty map.
- [ ] **Step 4: Give `next_for` the work.** `next_for(issue, doing)` passes `doing.work.in_hand.as_ref().map(|w| &w.work)` and the `PrSeen` made from `PrRead` (`Unread` while none or while its key is another task's). `Doing` gains `work: OnIssue` (cloned for the selected issue only) and `pr: PrSeen`-source.
- [ ] **Step 5: Read the pull request.** When the selected issue's work in hand has a `PrAsk` whose `(task, run)` differs from `PrRead.key`: set the key, clear the read, spawn `read_pull_request_blocking` on the background executor, and on return keep the answer only if the key still matches. `Act::Refresh` clears the read and asks again. No timer.
- [ ] **Step 6: Carry the acts.** Replace the two "never offered here" arms in `actions.rs`: `OpenSession | AnswerInSession | Review | Extend | Stop | ShowTask | Resume | Retry | RetryCurrent | RemoveWorktree` tell `IssuesEvent::Task { id, act }`; `OpenPullRequest` tells `IssuesEvent::OpenUrl` with the read pull request's address, else the run's kept one; `Refresh` is the view's own. `OpenBranch` is left out of what is offered (no forge call gives a branch's address; *Show task* stands beside it), by filtering it where `rest` is built, with a comment saying why. `timeout_moved` stays false here: *Retry with current settings* is the Tasks page's.
- [ ] **Step 7: Answer in the shell.** `on_issues_event` gains `E::OpenUrl(url) => cx.open_url(&url)` and `E::Task { id, act }`, matched exhaustively on `Act`: `OpenSession | AnswerInSession` show `crate::task::session_of(&id, cx)` through `show_session_in`, else `show_task`; `Review | ShowTask` → `show_task`; the rest build the matching `TasksPageEvent` and go through `on_tasks_page`; the issue's own acts (`WorkHere`, `OpenWorkingSession`, `Edit`, `ReopenIssue`, `OpenPullRequest`, `OpenBranch`, `Refresh`) never arrive and are named in one arm that does nothing, with a comment.
- [ ] **Step 8: Test the shell's answer** beside the shell's tests: `IssuesEvent::Task { id, act: Act::Stop }` stops the task; `Act::ShowTask` shows the Tasks page on it.
- [ ] **Step 9: Run** `/usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand shell` — expected: pass.
- [ ] **Step 10: Commit** — `feat(issues): an issue's next action follows the task working it`.

### Task 4: Drawing the work on an issue

Follow the `ui` skill for the whole task: read the contract first, change its lines with the drawing, picture with `/drive`, two reviews.

**Files:**
- Create: `crates/issues/src/view/detail/work.rs` (the work in hand's line, the *Work* chip's list)
- Modify: `crates/issues/src/view/detail.rs` (the third chip, the slot under the facts), `crates/issues/src/view/list.rs` and `crates/issues/src/view/page/row.rs` (the row's mark), `crates/core/src/task/work/list.rs` if the page's row needs the mark carried
- Docs: `docs/screens.md` (the Issues tab's issue, about line 375; the Issues page's row, about line 632), `docs/ui-patterns.md` (K-32's order, if a third chip changes it), `docs/known-gaps.md` (remove *The Issues views say nothing of the work on an issue*)
- Test: the size census and the guards (`/usr/bin/cargo test -p onehand guards`), `crates/issues/src/view/list/tests.rs`

**Interfaces:**
- Consumes: `Doing.work: OnIssue`, the `PrRead`, `task::work::pull_request_said`, `Next { said, primary, secondary, muted, still_active }`.
- Produces: nothing later tasks call.

What is drawn, structure only (sizes, inks and spacing are the skill's and the tokens'):

- **Under the facts line**, where the contract puts *what it waits on*: `Next::said` when there is one; the task's workflow and step (*<workflow> · <step label> · step N of M*) when a task is in hand; the pull request's line (`pull_request_said`) once read. A closed issue whose work is still active says *Closed while its task still works*. Muted when `Next::muted`.
- **The trail's actions** stay as they are built today (the first act a button, the rest in `⋯`); they now come from the work.
- **A third chip, *Work N***, after *Activity N*, shown only when N > 0 (N is the tasks on the issue): the work in hand, then earlier work, a row each: the task's title, its workflow, how it stands (`Work`'s group in the words the Tasks page uses for its rows), pressed to `IssuesEvent::Task { act: Act::ShowTask }`; *and N more* when `earlier_left_out > 0`.
- **A list row's mark**, tab and page: one mark when the issue's work in hand is `Group::Running` or `Group::Queued`, another when it is `Group::Waiting` or `Group::Ended` (needs a person), none otherwise, with a tooltip saying which. The tab's existing `working` mark for a *Work here* session stays.

- [ ] **Step 1: Write the failing test** in `crates/issues/src/view/list/tests.rs`: of three issues, one with running work, one with work waiting on a person, one with none, the rows' marks are `Some(Mark::AtWork)`, `Some(Mark::NeedsPerson)`, `None`, by a pure `mark_of(&OnIssue) -> Option<Mark>` in `detail/work.rs`, matched exhaustively on `Group`.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-issues mark` — expected: does not compile.
- [ ] **Step 3: Implement `mark_of` and draw** the four pieces above, reusing `onehand_ui` controls and the row and chip builders the views already use.
- [ ] **Step 4: Change the contract lines** in `docs/screens.md` and `docs/ui-patterns.md` to say what is now drawn, and remove the known gap.
- [ ] **Step 5: Run** `make lint && /usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand guards` — expected: pass; a new local size is added to the census and named in the PR body.
- [ ] **Step 6: Picture it** with `/drive` on `make showcase` data: an issue with a task running, one waiting on an approval, one done with an open pull request, one with earlier work, at both palettes and at 150% zoom in the narrow window; the list with both marks. Have the pictures reviewed, then the code, as the `ui` skill says.
- [ ] **Step 7: Commit** — `feat(issues): the issue's detail and rows show its work`.

### Task 5: Ways back, and the Tasks detail reads the same pull request

**Files:**
- Modify: `crates/app/src/tasks_page.rs` (`TasksPageEvent::OpenIssue`), `crates/app/src/tasks_page/detail.rs` (`read_pr`, `way_out`, the facts line), `crates/app/src/shell/retry.rs` (`on_tasks_page`), `crates/app/src/shell/docks.rs` (a way to open an issue by `IssueRef`)
- Modify: `crates/core/src/board/offers.rs` (`Offer::ShowIssue`), `crates/app/src/board_page.rs` (`BoardPageEvent::OpenIssue`), `crates/app/src/board_page/entries.rs`
- Docs: `docs/screens.md` (the task detail's facts line, about line 622), `docs/board.md` (a row's offers)
- Test: `crates/core/src/board/offers` tests, `crates/app/src/board_page/tests.rs`, `crates/app/src/shell/retry/tests.rs`

**Interfaces:**
- Consumes: `Task::issue()`, `Task::pull_request_ask()`, `task::work::{read_pull_request_blocking, pull_request_said}`.
- Produces:
  - `TasksPageEvent::OpenIssue(IssueRef)`; `BoardPageEvent::OpenIssue(u64)`.
  - `Offer::ShowIssue` in `board::offers`, listed first for every row, never refused; its words *Show issue*.
  - `Shell::open_issue_ref(&mut self, issue: &IssueRef, window, cx)`: finds the project's folder in the window and calls the existing `open_issue`; says why in a toast when it cannot.

- [ ] **Step 1: Write the failing tests.**
  - `board::offers`: every kind of row (Backlog, column, Done, with and without a task) offers `Offer::ShowIssue` first.
  - Shell: `open_issue_ref` on a project not in the window toasts *Its project is not in this window*; on a number the file does not hold, *Issue #9 is not kept here any more*; otherwise the Workbench's Issues mode shows it.
  - Tasks detail: `way_out` for a done task with a read, open pull request says *Review it on GitHub* and offers nothing the head already has; with a failed read it says *The pull request could not be read: <why>*.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core offers && /usr/bin/cargo test -p onehand retry board_page` — expected: fail.
- [ ] **Step 3: The Tasks detail.** `read_pr` uses `Task::pull_request_ask` and `read_pull_request_blocking`, and keeps its answer only when the detail still shows that task **and** its last run is the one asked about. `way_out` passes `PrSeen` made from `detail.pr` in place of `Unread`. Under the task's facts line draw `pull_request_said` once read, pressed to open its address. The facts line names the issue (`#N`, the forge's reference when the task's brief closes one) for a task whose `issue()` is some, pressed to `TasksPageEvent::OpenIssue`.
- [ ] **Step 4: The board row.** `Offer::ShowIssue` in core, carried by the board page as `BoardPageEvent::OpenIssue(number)`, which the shell answers with the board's project.
- [ ] **Step 5: `open_issue_ref`** and its three answers; `on_tasks_page` gains the arm.
- [ ] **Step 6: Docs**, in the same commit as the drawing; picture the task detail and a board row's menu with `/drive`.
- [ ] **Step 7: Run** `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 8: Commit** — `feat(task): a task and a board row lead back to their issue`.

### Task 6: The whole change, checked

- [ ] **Step 1:** `make fmt && make clippy CLIPPY_EXTRA="-- -D warnings"` — expected: no warning.
- [ ] **Step 2:** `/usr/bin/cargo test --locked` — expected: every member passes.
- [ ] **Step 3:** `cargo tree -p onehand-core -i gpui-pre`, and the same for `onehand-io` and `onehand-host` — expected: each errors with "did not match any packages".
- [ ] **Step 4:** `CHANGELOG.md`, Unreleased: an issue shows the task working it, its pull request and what to do next; a task and a board row lead back to their issue; `start_issue` keeps the issue on its task.
- [ ] **Step 5:** Drive it end to end in the headless session with the Mock UI agent: `start_issue` on an issue from a session with *Agent controls onehand* on, watch the issue's view follow the task to its end, press its acts.
- [ ] **Step 6:** Commit, push, open the PR with the house-style body (what changed, the contract lines changed, any new size, what was pictured).
