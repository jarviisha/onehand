use super::*;

fn made() -> Board {
    Board::made("builtin:board".into(), 3, &[4, 9], 100)
}

#[test]
fn made_is_to_do_then_one_work_column() {
    let board = made();
    let ids: Vec<&str> = board.columns.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["todo", "work"]);
    let todo = &board.columns[0];
    assert_eq!(todo.work, Work::Person);
    assert_eq!(todo.moves_on, MovesOn::ByItself);
    let since: Vec<(u64, u64)> = todo.entries.iter().map(|e| (e.issue, e.since)).collect();
    assert_eq!(since, [(4, 100), (9, 100)]);
    let work = &board.columns[1];
    assert_eq!(
        work.work,
        Work::Workflow {
            id: "builtin:board".into()
        }
    );
    assert_eq!(work.starts, Starts::OnEntry);
    assert_eq!(work.moves_on, MovesOn::ByItself);
    assert!(work.entries.is_empty());
    assert!(board.done.is_empty());
    assert_eq!(board.team, 3);
    assert_eq!(board.schema_version, SCHEMA_VERSION);
    assert_eq!(board.workflow(), "builtin:board");
    assert_eq!(board.todo(), [4, 9]);
}

#[test]
fn with_todo_keeps_since_of_an_issue_that_stays() {
    let board = Board::made("w".into(), 2, &[4], 100).with_todo(&[9, 4], 200);
    let since: Vec<(u64, u64)> = (board.columns[0].entries.iter())
        .map(|e| (e.issue, e.since))
        .collect();
    assert_eq!(since, [(9, 200), (4, 100)]);
}

#[test]
fn with_team_clamps() {
    assert_eq!(made().with_team(0).team, 1);
    assert_eq!(made().with_team(12).team, MOST_TEAM);
    assert_eq!(made().with_team(5).team, 5);
}

#[test]
fn rebound_keeps_team_and_to_do() {
    let board = made().rebound("other".into());
    assert_eq!(board.workflow(), "other");
    assert_eq!(board.todo(), [4, 9]);
    assert_eq!(board.team, 3);
}

/// A board of any other version is refused, older or newer.
#[test]
fn shape_refuses_another_version() {
    assert!(made().shape().is_ok());
    for version in [1, 2, 3, SCHEMA_VERSION + 1] {
        let mut board = made();
        board.schema_version = version;
        let why = board.shape().unwrap_err();
        assert!(why.contains(&format!("version {version}")), "{why}");
    }
}

fn work(issue: u64, task: &str) -> Entry {
    Entry {
        issue,
        task: Some(task.into()),
        run: Some(task.into()),
        since: 5,
        done: false,
    }
}

fn done(issue: u64, task: &str) -> Entry {
    Entry {
        run: None,
        ..work(issue, task)
    }
}

#[test]
fn a_board_with_work_and_done_is_read() {
    let board = made().holding(vec![work(4, "a")], vec![done(7, "b")]);
    assert_eq!(board.schema_version, SCHEMA_VERSION);
    assert!(board.shape().is_ok(), "{:?}", board.shape());
    assert_eq!(board.work().len(), 1);
    assert_eq!(board.done().len(), 1);
}

#[test]
fn holding_moves_to_do_issues_that_tasks_hold_and_caps_done() {
    let many: Vec<Entry> = (100..160).map(|n| done(n, &n.to_string())).collect();
    let board = made().holding(vec![work(4, "a")], many);
    assert_eq!(board.todo(), [9]);
    assert_eq!(board.done().len(), DONE_KEPT);
    assert_eq!(board.done()[0].issue, 100, "newest first, as handed");
}

#[test]
fn removed_leaves_no_trace() {
    let board = made()
        .holding(vec![work(5, "a")], vec![done(7, "c")])
        .removed(5)
        .removed(7)
        .removed(9);
    assert!(board.work().is_empty() && board.done().is_empty());
    assert_eq!(board.todo(), [4]);
}

#[test]
fn names_tells_work_from_done() {
    let board = made().holding(vec![work(5, "a")], vec![done(7, "c")]);
    assert_eq!(board.names("a"), Some(Place::Work));
    assert_eq!(board.names("c"), Some(Place::Done));
    assert_eq!(board.names("z"), None);
}

#[test]
fn an_issue_in_the_backlog_and_in_a_column_is_a_board_of_no_shape() {
    let mut board = made();
    board.backlog.push(Entry {
        issue: 4,
        ..Entry::default()
    });
    assert!(board
        .any_shape()
        .unwrap_err()
        .contains("issue 4 is on the board twice"));
}

#[test]
fn a_backlog_entry_with_a_run_or_done_is_refused() {
    let mut run = made();
    run.backlog.push(Entry {
        issue: 3,
        task: Some("t".into()),
        run: Some("t".into()),
        ..Entry::default()
    });
    assert_eq!(
        run.any_shape().unwrap_err(),
        "the Backlog holds an entry it cannot"
    );
    let mut done = made();
    done.backlog.push(Entry {
        issue: 3,
        task: Some("t".into()),
        done: true,
        ..Entry::default()
    });
    assert!(done.any_shape().is_err());
    let mut kept = made();
    kept.backlog.push(Entry {
        issue: 3,
        task: Some("t".into()),
        ..Entry::default()
    });
    assert!(kept.any_shape().is_ok());
    assert!(kept.in_backlog(3) && !kept.in_backlog(4));
}

#[test]
fn removed_takes_it_out_of_the_backlog() {
    let mut board = made();
    board.backlog.push(Entry {
        issue: 3,
        ..Entry::default()
    });
    assert!(board.removed(3).backlog().is_empty());
}

#[test]
fn on_board_is_every_entry_the_backlog_and_done_counted() {
    let mut board = made();
    board.backlog.push(Entry {
        issue: 2,
        ..Entry::default()
    });
    board.done.push(done(7, "t7"));
    let on: Vec<u64> = {
        let mut on: Vec<u64> = board.on_board().into_iter().collect();
        on.sort();
        on
    };
    assert_eq!(on, [2, 4, 7, 9]);
}

/// Only what waits for the board itself: no task yet, in To do or a column
/// that starts what enters it.
#[test]
fn a_board_may_start_what_waits_on_it_with_no_task() {
    let entry = |issue, task: Option<&str>| Entry {
        issue,
        task: task.map(Into::into),
        ..Entry::default()
    };
    let mut board = Board::made("w".into(), 1, &[1], 0);
    board.backlog.push(entry(2, None));
    board.done.push(entry(3, None));
    board.columns[0].entries.push(entry(4, Some("t")));
    board.columns[1].entries.push(entry(5, None));
    board.columns[1].entries.push(entry(6, Some("t")));
    let may = |board: &Board| (1..=7).filter(|&n| board.may_start(n)).collect::<Vec<_>>();
    assert_eq!(may(&board), [1, 5]);
    let work = board.columns[1].clone();
    board.columns[1].starts = Starts::OnPress;
    assert_eq!(may(&board), [0; 0], "a press starts those");
    board.columns[1].work = Work::Person;
    board.columns[1].moves_on = MovesOn::ByItself;
    board.columns.push(Column {
        entries: Vec::new(),
        ..work
    });
    assert_eq!(may(&board), [1, 5], "moved on into work");
    board.columns[1].moves_on = MovesOn::ByPerson;
    assert_eq!(may(&board), [0; 0]);
}
