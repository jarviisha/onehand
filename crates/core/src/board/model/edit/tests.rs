use super::super::*;
use crate::project::Toward;

fn column(id: &str, work: Work) -> Column {
    Column {
        id: id.into(),
        name: id.to_uppercase(),
        work,
        starts: Starts::OnEntry,
        moves_on: MovesOn::ByItself,
        limit: None,
        entries: Vec::new(),
    }
}

fn flow(id: &str) -> Work {
    Work::Workflow { id: id.into() }
}

/// To do, a workflow column, a person's review, a second workflow column.
fn four() -> Board {
    let mut board = Board::made("a".into(), 2, &[4, 9], 1);
    board.columns.push(column("review", Work::Person));
    board.columns.push(column("ship", flow("b")));
    board
}

fn entry(issue: u64, task: Option<&str>, run: Option<&str>, done: bool) -> Entry {
    Entry {
        issue,
        task: task.map(Into::into),
        run: run.map(Into::into),
        since: 0,
        done,
    }
}

#[test]
fn version_three_reads_any_columns() {
    let mut board = four();
    board.columns[1].entries.push(entry(5, None, None, false));
    board.columns[2]
        .entries
        .push(entry(6, Some("t"), None, false));
    assert!(board.shape().is_ok(), "{:?}", board.shape());
}

#[test]
fn an_issue_on_two_entries_is_refused() {
    let mut board = four();
    board.columns[2].entries.push(entry(4, None, None, false));
    assert!(board.shape().is_err());
}

#[test]
fn a_person_columns_entry_with_a_run_is_refused() {
    let mut board = four();
    board.columns[2]
        .entries
        .push(entry(6, Some("t"), Some("t"), false));
    assert!(board.shape().is_err());
    let mut done = four();
    done.columns[2]
        .entries
        .push(entry(6, Some("t"), None, true));
    assert!(done.shape().is_err());
}

#[test]
fn ids_and_names_must_be_there_and_limits_at_least_one() {
    let mut twice = four();
    twice.columns[3].id = "review".into();
    assert!(twice.shape().is_err());
    let mut nameless = four();
    nameless.columns[2].name = " ".into();
    assert!(nameless.shape().is_err());
    let mut none = four();
    none.columns[1].limit = Some(0);
    assert!(none.shape().is_err());
    let mut empty = four();
    empty.columns.clear();
    assert!(empty.shape().is_err());
}

#[test]
fn placed_moves_an_entry_and_clears_its_columns_state() {
    let mut board = four();
    board.columns[1]
        .entries
        .push(entry(5, Some("t"), Some("r"), true));
    let board = board.placed(5, 2, None, 50);
    assert!(board.columns[1].entries.is_empty());
    assert_eq!(
        board.columns[2].entries,
        [Entry {
            since: 50,
            ..entry(5, Some("t"), None, false)
        }]
    );
    let new = board.placed(7, 3, None, 60);
    assert_eq!(
        new.columns[3].entries,
        [Entry {
            since: 60,
            ..entry(7, None, None, false)
        }]
    );
}

#[test]
fn placed_before_lands_just_before() {
    let board = four().placed(9, 0, Some(4), 5);
    assert_eq!(board.todo(), [9, 4]);
    let board = four().placed(9, 0, Some(9), 5);
    assert_eq!(board.todo(), [4, 9], "before itself: where it was");
}

#[test]
fn to_done_caps() {
    let mut board = four();
    board.done = (100..100 + DONE_KEPT as u64)
        .map(|n| entry(n, Some("x"), None, false))
        .collect();
    let board = board.to_done(4, 70);
    assert_eq!(board.done.len(), DONE_KEPT);
    assert_eq!(board.done[0].issue, 4);
    assert_eq!(board.done[0].since, 70);
    assert_eq!(board.todo(), [9]);
}

#[test]
fn begun_and_ended_done() {
    let board = four().placed(4, 1, None, 3).begun(4, "t", "r");
    assert_eq!(
        board.columns[1].entries[0],
        Entry {
            since: 3,
            ..entry(4, Some("t"), Some("r"), false)
        }
    );
    let board = board.ended_done("t");
    assert!(board.columns[1].entries[0].done);
}

#[test]
fn column_edits_keep_entries() {
    let board = four()
        .with_column(1, column("plan", flow("p")))
        .column_moved("ship", Toward::Up);
    let ids: Vec<&str> = board.columns.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["todo", "plan", "work", "ship", "review"]);
    assert_eq!(board.todo(), [4, 9]);
    let board = board.without_column("plan");
    assert_eq!(board.columns.len(), 4);
}

#[test]
fn holds_names_any_column() {
    let mut board = four();
    board.columns[2]
        .entries
        .push(entry(6, Some("t"), None, false));
    assert!(board.holds("t"));
    assert_eq!(board.at(6).map(|(at, _)| at), Some(2));
}

#[test]
fn a_name_used_twice_is_refused() {
    let mut board = four();
    board.columns[3].name = " Review ".into();
    assert!(board
        .shape()
        .is_err_and(|why| why.contains("Two columns are called")));
}

/// A copy bound to a board takes the place of the workflow its first
/// workflow column runs, never a person's column's.
#[test]
fn rebound_changes_the_first_workflow_column_only() {
    let mut board = four();
    board.columns.swap(1, 2);
    let board = board.rebound("copy".into());
    assert_eq!(
        board.columns[1].work,
        Work::Person,
        "a person's column stays one"
    );
    assert_eq!(board.columns[2].work, flow("copy"));
    assert_eq!(board.columns[3].work, flow("b"));
}

/// A copy of one workflow, bound from a column running it, takes the place
/// of that workflow wherever the board runs it, and nowhere else.
#[test]
fn a_copy_takes_the_place_of_the_workflow_it_copies() {
    let board = four().rebound_from("b", "copy".into());
    assert_eq!(
        board.columns[1].work,
        flow("a"),
        "another workflow's column stays"
    );
    assert_eq!(board.columns[3].work, flow("copy"));
    assert!(!four().runs("z"));
    assert!(four().runs("b"));
}

/// An issue placed where it stands changes nothing, not even when it came.
#[test]
fn placed_where_it_stands_changes_nothing() {
    let board = four();
    assert_eq!(board.placed(9, 0, None, 50), board, "last, placed last");
    assert_eq!(
        board.placed(4, 0, Some(9), 50),
        board,
        "just before the one after it"
    );
    assert_ne!(board.placed(4, 0, None, 50), board, "4 moves after 9");
}

/// An issue moved within its own column keeps what it did there: its run,
/// whether that run is done, and when it came.
#[test]
fn placed_within_its_column_keeps_its_state() {
    let mut board = four();
    board.columns[1]
        .entries
        .push(entry(5, Some("t"), Some("r"), true));
    board.columns[1].entries.push(entry(6, None, None, false));
    board.columns[1].entries[0].since = 7;
    let moved = board.placed(5, 1, None, 50);
    let issues: Vec<u64> = moved.columns[1].entries.iter().map(|e| e.issue).collect();
    assert_eq!(issues, [6, 5]);
    let kept = &moved.columns[1].entries[1];
    assert_eq!(
        (kept.run.as_deref(), kept.done, kept.since),
        (Some("r"), true, 7)
    );
}

fn backlog_of(board: &Board) -> Vec<u64> {
    board.backlog().iter().map(|e| e.issue).collect()
}

/// An issue is added last, with no task; one on any entry already is not.
#[test]
fn added_puts_an_issue_last_once() {
    let board = four().added(7, 20).added(8, 21);
    assert_eq!(backlog_of(&board), [7, 8]);
    assert_eq!(
        board.backlog()[0],
        entry(7, None, None, false).with_since(20)
    );
    assert_eq!(board.added(7, 30), board, "in the Backlog already");
    assert_eq!(board.added(4, 30), board, "in a column already");
    let mut done = four();
    done.done.push(entry(5, Some("d"), None, false));
    assert_eq!(done.added(5, 30), done, "in Done already");
}

#[test]
fn backed_from_a_column_or_done_keeps_the_task_and_forgets_the_run() {
    let mut board = four();
    board.columns[1]
        .entries
        .push(entry(5, Some("t"), Some("r"), true));
    board.done.push(entry(6, Some("d"), None, false));
    let board = board.backed(5, None, 40).backed(6, None, 41);
    assert!(board.columns[1].entries.is_empty() && board.done.is_empty());
    assert_eq!(
        board.backlog(),
        [
            entry(5, Some("t"), None, false).with_since(40),
            entry(6, Some("d"), None, false).with_since(41)
        ]
    );
    assert!(board.shape().is_ok(), "{:?}", board.shape());
}

#[test]
fn backed_within_the_backlog_reorders_before() {
    let board = four().added(7, 1).added(8, 1).added(10, 1);
    assert_eq!(backlog_of(&board.backed(10, Some(7), 5)), [10, 7, 8]);
    assert_eq!(backlog_of(&board.backed(7, None, 5)), [8, 10, 7]);
    assert_eq!(board.backed(7, Some(8), 5), board, "where it stands");
    assert_eq!(board.backed(99, None, 5), board, "an issue off the board");
}

#[test]
fn placed_from_the_backlog_takes_it_out() {
    let board = four().added(7, 1).placed(7, 1, None, 9);
    assert!(board.backlog().is_empty());
    assert_eq!(
        board.columns[1].entries,
        [entry(7, None, None, false).with_since(9)]
    );
}

#[test]
fn removed_takes_it_out_of_the_backlog_too() {
    let board = four().added(7, 1).removed(7);
    assert!(board.backlog().is_empty());
}

impl Entry {
    fn with_since(self, since: u64) -> Entry {
        Entry { since, ..self }
    }
}
