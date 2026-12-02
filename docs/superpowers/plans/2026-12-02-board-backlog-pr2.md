# The Backlog a person fills (PR 2 of 5) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A board's Backlog holds only the issues a person added to it, kept in `board.toml`, and starts empty after the upgrade.

**Architecture:** `Board` gains `backlog: Vec<Entry>`, an ordered list like a column's, and `board.toml` goes to version 4; a version 3 file reads up with an empty Backlog. `BoardDrive` gains `add` and `back`, and `remove` keeps its meaning of taking an issue off the board. Core decides which issues may be added (`board::addable`); the board page and the issue's views carry the two ways in (*Add issue…* at the Backlog's head, *Add to board* on an issue). `board::backlog` and `board::taken` go.

**Tech Stack:** Rust, GPUI + gpui-component, `onehand-core` (GUI-free), `onehand-issues`, the app crate.

**Spec:** `docs/superpowers/specs/2026-12-01-issues-upgrade-design.md`, section 5. Read it whole: the later sections are for PRs 3 to 5 and this one must not make them harder.

## Global Constraints

- Branch `feat/board-backlog` (cut from `main` at bd0e28f2); PR title `feat(board): a board's backlog holds what a person adds`; squash merge; house style for commits and the PR body.
- Rules and what happens next live in core; the app and `crates/issues` carry out and decide nothing (`docs/drives.md`).
- Core stays GUI-free: `cargo tree -p onehand-core -i gpui-pre` must error.
- `make fmt`, never bare `cargo fmt`; CI is `make clippy CLIPPY_EXTRA="-- -D warnings"` and `cargo test --locked`.
- Our own enums are matched exhaustively, no wildcard arms.
- No comment or string names a document. Every `.md` is English. Words follow `CONTEXT.md`, which this PR changes for *Backlog*.
- No hard-coded colour, radius or size; a list is capped by a named constant and says when it cuts.
- A file stays under about 800 lines of code (tests not counted); tests go in `foo/tests.rs`. `crates/app/src/board_page/entries.rs` is at 555 lines.
- Every visible change follows the `ui` skill (`.claude/skills/ui/`): pictured with `/drive`, two reviews, contract lines in `docs/screens.md` changed in the same commit as the drawing.
- Inside a onehand session `cargo` builds on the host; use `/usr/bin/cargo` for a local binary.
- From the spec, verbatim in meaning: an issue enters the Backlog only by `BoardDrive::add`; the Backlog never starts anything; an issue is on one entry at most, the Backlog counted; a closed issue no task works is dropped from it by the look, as from a column; being on the board is not a state and not a hold; a board removed and made again starts with an empty Backlog; a version 3 file reads up with an empty Backlog and everything else as it is.
- Out of this PR: issue states, holds, *Start task…*, closing on Done as a state. The Backlog works on today's open/closed.

## Review Focus

1. A `board.toml` written at version 3 by the build in use: its columns, entries, Done and team read exactly as they were, the Backlog empty, and the first write is version 4. Test in Task 1.
2. An issue in the Backlog closed on the forge, or gone from the file: dropped at the next look, and nothing else on the board moves. Test in Task 1.
3. *Add to board* pressed on an issue that another window has meanwhile put in a column: refused in words (*#N is already on the board*), no second entry. Test in Task 1 (the drive) and Task 3 (the carrier says it).
4. *Remove the board…* then a new board: the Backlog is empty; and the removal asks first while the Backlog holds issues. Test in Task 1.
5. A project with more open issues than *Add issue…* shows: the picker says how many it left out and where else to add one. Test in Task 2.

---

### Task 1: The kept Backlog, in core

**Files:**
- Modify (app, compile only): `crates/app/src/board_page/entries.rs`, `crates/app/src/task/listing.rs`
- Modify: `crates/core/src/board/model.rs` (the `Board` struct, `SCHEMA_VERSION`, `shape`, `read_up`, `removed`), `crates/core/src/board/model/edit.rs` (`any_shape`, `take`, `placed`, new `added`, `backed`, `in_backlog`), `crates/core/src/board/flow.rs` (the look drops closed Backlog entries), `crates/core/src/board.rs` (`addable` replaces `backlog`; `taken` goes), `crates/core/src/board/drive.rs` (`add`, `back`, `unbinding_asks`), `crates/core/src/board/offers.rs` (`Offer::Back`, new `Offer::Remove`, Backlog rows)
- Test: `crates/core/src/board/model/tests.rs`, `model/edit/tests.rs`, `flow/tests.rs`, `drive/tests.rs`, `offers/tests.rs`, `board/tests.rs`, `file/tests.rs`
- Docs: `docs/board.md` (*Columns and entries*, the Backlog; *Starting and moving on*, a person's acts; *What is kept*, version 4; *Not built*, the line on `create_issue`), `CONTEXT.md` (*Backlog*)

**Interfaces:**
- Produces:
  - `Board.backlog: Vec<Entry>`, `#[serde(default, skip_serializing_if = "Vec::is_empty")]`, between `columns` and `done` in the struct. `SCHEMA_VERSION` becomes 4; the version that was 3 is named `THIRD_VERSION` and read up like the second.
  - `pub fn in_backlog(&self, issue: u64) -> bool` and `pub fn backlog(&self) -> &[Entry]` on `Board`.
  - `pub(crate) fn added(&self, issue: u64, now: u64) -> Board`: the issue last in the Backlog, no task, entered at `now`; unchanged when it is on any entry.
  - `pub(crate) fn backed(&self, issue: u64, before: Option<u64>, now: u64) -> Board`: the issue taken from wherever it is (a column, Done, or the Backlog itself) and put in the Backlog before `before` when that stands there, else last; its task kept, `run` and `done` cleared, `since` = `now`.
  - `take`, `removed` and `placed` (from the Backlog into a column) count the Backlog; `any_shape` counts it in "an issue on one entry" and refuses a Backlog entry holding a `run` or `done` ("the Backlog holds an entry it cannot").
  - `pub fn addable<'a>(issues: &'a Issues, forge: Option<&'static dyn Connector>, board: &Board) -> Vec<&'a LocalIssue>` in `crates/core/src/board.rs`: open issues a brief can be made from (`Issues::workable`) on no entry, Backlog and Done counted, in the order a list of issues reads. `board::backlog` and `board::taken` are removed with their tests.
  - `pub fn add(&mut self, id: &ProjectId, issue: u64, can: Result<(), String>, now: Now) -> Result<Vec<Effect>, String>` on `BoardDrive`: refused with `can`'s reason, with *#N is already on the board* when it is on any entry, and with *There is no board here* when the project has none; else writes `added` and looks.
  - `pub fn back(&mut self, id: &ProjectId, issue: u64, before: Option<u64>, working: bool, now: Now) -> Result<Vec<Effect>, String>`: refused while its task works or its start is on its way, with the two sentences `place` uses; else writes `backed` and looks.
  - `pub fn addable_issue(issues: &Issues, forge: Option<&'static dyn Connector>, issue: u64) -> Result<(), String>` in `crates/core/src/board.rs`: `Err("Only an open issue can go on the board")` when closed or gone, `Err("An issue brought in from a forge no longer in step cannot be worked here")` when not workable; the reason `add` is handed.
  - `remove` keeps its signature and meaning (off the board, any entry, Backlog included); its doc says so.
  - `unbinding_asks` is true while the Backlog or the first column holds issues.
  - `Offer::Back` means into the Backlog; new `Offer::Remove` means off the board. Words: `Back` → *Back to Backlog*; `Remove` → *Remove from board*, in the danger ink as today. A column's row and a Done row offer `Back` then `Remove`; a Backlog row offers `ShowIssue`, *Move to <first column>*, `Up`, `Down`, `Remove`. `Offer::words(has_task)` loses its `has_task` use if nothing else needs it.

- [ ] **Step 1: Write the failing tests.**

`model/tests.rs`:

```rust
#[test]
fn a_version_three_board_reads_up_with_an_empty_backlog_and_all_else_as_it_was() {
    let v3 = /* a version 3 toml with two columns, entries with tasks, Done of two, team 3 */;
    let board: Board = toml::from_str(v3).unwrap();
    board.shape().unwrap();
    let board = board.read_up();
    assert_eq!(board.schema_version, SCHEMA_VERSION);
    assert_eq!(SCHEMA_VERSION, 4);
    assert!(board.backlog().is_empty());
    assert_eq!(board.columns, /* the columns as written */);
    assert_eq!(board.done(), /* Done as written */);
    assert_eq!(board.team, 3);
}

#[test]
fn an_issue_in_the_backlog_and_in_a_column_is_a_board_of_no_shape() {
    // backlog holds #4, the first column holds #4
    assert!(board.any_shape().unwrap_err().contains("issue 4 is on the board twice"));
}
```

`model/edit/tests.rs`: `added` puts #7 last with no task and leaves a board already holding #7 anywhere unchanged; `backed` from a column keeps the task and clears `run` and `done`, from Done the same, within the Backlog reorders before `before`; `placed` from the Backlog into a column takes it out of the Backlog; `removed` takes it out of the Backlog.

`flow/tests.rs`: a look over a Backlog holding a closed #2, a gone #3 and an open #4 keeps only #4; a closed Backlog entry with a task stays; nothing in the Backlog is ever started, whatever the first column's `starts`.

`board/tests.rs`: `addable` leaves out issues on the Backlog, a column and Done, closed ones, and ones not workable; `addable_issue` answers the two refusals above.

`drive/tests.rs`: `add` writes and looks; refuses the three ways with the exact words; `back` from a column with a working task refuses with *It is at work: Stop it first*; `unbinding_asks` is true with only a Backlog; `unbind` then `bind` makes a board whose Backlog is empty.

`offers/tests.rs`: the offers of a Backlog row, a column's row and a Done row are exactly the lists above, in that order; `Back` and `Remove` refuse while working or starting; `Up` refuses on the Backlog's first row and `Down` on its last.

`file/tests.rs`: a board read from version 3 bytes and written again is version 4 and keeps everything; a version 4 file with a Backlog round-trips.

- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-core board` — expected: does not compile (`backlog`, `added`, `Offer::Remove` unknown).
- [ ] **Step 3: Implement** the items under *Produces*. `read_up` takes version 2 and version 3 to 4. A board made by `bind` or `Board::made` starts with an empty Backlog. A version 1 board's migration (`board::file::migrate_blocking`, `Board::made(.., &old.todo, ..)`) is untouched: its To do stays in its first column.
- [ ] **Step 4: Keep the app compiling, and no more.** The board page's Backlog column lists `board.backlog()` (`#N` and the issue's title, the rows' offers from `board::offers`) in place of `board::backlog(..)`, and `BoardView.taken` goes from `crates/app/src/task/listing.rs`. Nothing new is drawn here: the picker, the empty line and the drop come in Task 2. Run `/usr/bin/cargo test -p onehand-core && /usr/bin/cargo test -p onehand` — expected: pass.
- [ ] **Step 5: Docs.** `docs/board.md`: the Backlog is kept, a person adds to it, it never starts anything, Back to Backlog and Remove from board, version 4 in *What is kept* with the version 3 read-up, the *Not built* line that an agent writes into the Backlog with `create_issue` becomes that an agent writes an issue and a person adds it. `CONTEXT.md`, *Backlog*: "The issues of a project's own tracker a person has put on its board and that no column holds, in their order. An issue enters it only when a person adds it; it never starts anything." Keep its _Avoid_ line.
- [ ] **Step 6: Commit** — `feat(board): a board keeps the backlog a person adds to`.

### Task 2: The board page draws the kept Backlog

Follow the `ui` skill for the whole task.

**Files:**
- Modify: `crates/app/src/board_page/entries.rs` (the Backlog column from `board.backlog()`, its rows' acts, the drop), `crates/app/src/board_page.rs` (the head control), `crates/app/src/board.rs` (carriers `add`, `back`; `remove` unchanged), `crates/app/src/task/listing.rs` (`BoardView.taken` goes)
- Create: `crates/app/src/board_page/add.rs` (the *Add issue…* picker), `crates/app/src/board_page/add/tests.rs`
- Test: `crates/app/src/board_page/tests.rs`, `crates/app/src/board/tests.rs`
- Docs: `docs/screens.md` (the Board page, about lines 600–630), `docs/board.md` (*The page*)

**Interfaces:**
- Consumes: `Board::backlog`, `board::addable`, `board::addable_issue`, `BoardDrive::{add, back, remove}`, `Offer::{Back, Remove}`.
- Produces:
  - `pub(crate) fn add(project: &ProjectId, issue: u64, window: &mut Window, cx: &mut App)` and `pub(crate) fn back(project: &ProjectId, issue: u64, before: Option<u64>, task: Option<&str>, window: &mut Window, cx: &mut App)` in `crates/app/src/board.rs`, each saying a refusal in a notification as `remove` does (*Adding #N to the board*, *Moving #N back to the Backlog*). `add` reads the project's issues through its `Held` file to hand `addable_issue`'s answer to the drive.
  - `const ADD_SHOWN: usize = 50;` in `board_page/add.rs`.

What is drawn (structure only; sizes, inks and spacing are the skill's and the tokens'):
- **The Backlog column** lists `board.backlog()` in its order, capped at `BOARD_SHOWN` and saying how many more as the other columns do; its rows are issue rows (or a task's row when its entry names a task) with the offers of Task 1, dragged like any row. A drop on the Backlog is `back` (before the row it lands on, else last); a drop from the Backlog onto a column is a move, as today.
- **Its head** gains *Add issue…*, a short control in the column head's control slot, opening a menu of `board::addable` for the project, at most `ADD_SHOWN` rows (`#N` and the title, the title cut with its words whole in a tooltip), the last row *N more: add them from the issue* when it cuts, and *No open issue to add* when there is none. Picking a row calls `add`.
- **Empty Backlog**: *Nothing here yet: add an issue with Add issue…, or from the issue itself*.

- [ ] **Step 1: Write the failing tests.**
  - `board_page/add/tests.rs`: with 3 addable issues the menu's rows are their `#N`s in order; with `ADD_SHOWN + 7` the last row says *7 more: add them from the issue*; with none it says *No open issue to add*; an issue already on the board is not offered.
  - `board_page/tests.rs`: a version 3 board shows an empty Backlog with the empty line; after `add` #4 the Backlog shows #4; a drop of a column's #2 on the Backlog puts it there with its task kept; *Remove from board* on a Backlog row takes it off.
  - `board/tests.rs`: `add` for an issue now on a column says *#N is already on the board* in a notification and writes nothing.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand board_page board` — expected: fail.
- [ ] **Step 3: Implement** the carriers, the Backlog column, the picker and the empty line; remove `BoardView.taken`.
- [ ] **Step 4: Run** `/usr/bin/cargo test -p onehand && make lint` — expected: pass, no new warning; a new local size goes into the census and the report.
- [ ] **Step 5: Docs** in `docs/screens.md` and `docs/board.md` *The page*, in the same commit as the drawing.
- [ ] **Step 6: Picture it** with `/drive`: a board after the upgrade (empty Backlog and its line), the picker open with a few issues and one cut, the Backlog with issues and a row's menu, a drag onto the Backlog; both palettes, a wide window and 720. Reviews as the `ui` skill says.
- [ ] **Step 7: Commit** — `feat(board): the board page draws the backlog and adds to it`.

### Task 3: *Add to board* from an issue

Follow the `ui` skill.

**Files:**
- Modify: `crates/issues/src/lib.rs` (`BoardOf`, `IssuesEvent::AddToBoard`, `Mode::new`, `Page::new`), `crates/issues/src/view/actions.rs` (the `⋯` row), `crates/app/src/features.rs`, `crates/app/src/shell/issues_page.rs` (`on_issues_event`)
- Test: `crates/issues/src/view/work/tests.rs` or a new `crates/issues/src/view/actions/tests.rs`, the shell's tests beside `issues_page.rs`
- Docs: `docs/screens.md` (the Issues tab's issue and its `⋯`)

**Interfaces:**
- Consumes: `board::addable_issue`, `crate::board::add`.
- Produces:
  - `pub type BoardOf = Rc<dyn Fn(&Path, &App) -> Option<OnBoard>>;` in `crates/issues/src/lib.rs`, the path being the issues file, with `pub struct OnBoard { pub issues: HashSet<u64> }`: `None` when the project has no board (or is on a host), else the issues on any of its entries. `Mode::new` and `Page::new` take it after `work_of`. Other crates' tests pass a closure answering `None`.
  - `IssuesEvent::AddToBoard { root: PathBuf, number: u64 }`; the shell answers it with `crate::board::add` on the root's project.

What is drawn: the issue's `⋯` gains *Add to board* while its project has a board, refused (muted, the reason in its tooltip, as a menu's refusing row is) when the issue is on it (*On the board*) or `addable_issue` refuses; not shown at all when the project has no board.

- [ ] **Step 1: Write the failing tests:** an issue of a project with no board offers no *Add to board*; with a board and the issue on it, the row refuses with *On the board*; a closed issue refuses with *Only an open issue can go on the board*; pressing it on an open one tells the shell `AddToBoard { root, number }`; the shell's answer puts it in the Backlog.
- [ ] **Step 2: Run** `/usr/bin/cargo test -p onehand-issues && /usr/bin/cargo test -p onehand shell` — expected: fail.
- [ ] **Step 3: Implement**; the refusal words come from core (`addable_issue`), *On the board* from the view's read of `OnBoard`.
- [ ] **Step 4: Run** the same, `make lint` — expected: pass.
- [ ] **Step 5: Docs and pictures:** `docs/screens.md`; the issue's `⋯` with *Add to board* offered and refused, both palettes. Reviews as the `ui` skill says.
- [ ] **Step 6: Commit** — `feat(issues): an issue can be added to its project's board`.

### Task 4: The whole change, checked

- [ ] **Step 1:** `make fmt && make clippy CLIPPY_EXTRA="-- -D warnings"` — no warning.
- [ ] **Step 2:** `/usr/bin/cargo test --locked --workspace`, twice — every member passes both times.
- [ ] **Step 3:** `cargo tree -p onehand-core -i gpui-pre`, and the same for `onehand-io` and `onehand-host` — each errors with "did not match any packages".
- [ ] **Step 4:** `CHANGELOG.md`, Unreleased: a board's Backlog holds only what a person adds (*Add issue…*, *Add to board*), empty after the upgrade; *Back to Backlog* keeps an issue on the board and *Remove from board* takes it off; `board.toml` is now version 4, which an older build will not read.
- [ ] **Step 5:** Drive it end to end in the headless session: open a board made before (version 3 file), see its Backlog empty and its columns as they were; add two issues (one each way); move one into the first column and watch the board start it; put it back to the Backlog; remove the other; close an issue in the Backlog and see it leave at the next look.
- [ ] **Step 6:** Commit; push and the PR only when the owner says so.
