use super::super::*;
use crate::board::model::Column;
use crate::board::{Entry, MovesOn, Starts, Work};
use crate::project::{ProjectId, Toward};

fn now() -> Now {
    Now {
        secs: 100,
        at: std::time::Instant::now(),
    }
}

fn id() -> ProjectId {
    ProjectId::mint(1)
}

fn column(id: &str, work: Work) -> Column {
    Column {
        id: id.into(),
        name: id.into(),
        work,
        starts: Starts::OnEntry,
        moves_on: MovesOn::ByItself,
        limit: None,
        entries: Vec::new(),
    }
}

/// A drive whose board holds `board`.
fn drive(board: Board) -> BoardDrive {
    let mut boards = HashMap::new();
    boards.insert(id(), board);
    BoardDrive::new(boards, HashMap::new(), "/data/projects".into())
}

fn ok(_: &Work) -> Result<(), String> {
    Ok(())
}

fn idle(_: &str) -> bool {
    false
}

fn starts(fx: &[Effect]) -> usize {
    fx.iter()
        .filter(|e| match e {
            Effect::Start { .. } | Effect::NextRun { .. } => true,
            Effect::Write(_)
            | Effect::Arm { .. }
            | Effect::Changed(_)
            | Effect::Signal(_)
            | Effect::ReadIssues { .. }
            | Effect::GivePlace { .. }
            | Effect::Resume { .. }
            | Effect::KeepOpen { .. }
            | Effect::EnteredDone { .. }
            | Effect::Held { .. }
            | Effect::Accept { .. } => false,
        })
        .count()
}

/// Land every write among `fx`, and give back the rest and what landing
/// answered.
fn land(d: &mut BoardDrive, fx: Vec<Effect>) -> Vec<Effect> {
    let mut rest = Vec::new();
    for e in fx {
        match e {
            Effect::Write(w) => {
                let more = d.handle(
                    Input::Written {
                        id: w.id,
                        pending: w.pending,
                        seq: w.seq,
                        result: Ok(()),
                    },
                    now(),
                );
                rest.extend(land(d, more));
            }
            other @ (Effect::Arm { .. }
            | Effect::Changed(_)
            | Effect::Signal(_)
            | Effect::ReadIssues { .. }
            | Effect::GivePlace { .. }
            | Effect::Resume { .. }
            | Effect::Start { .. }
            | Effect::NextRun { .. }
            | Effect::KeepOpen { .. }
            | Effect::EnteredDone { .. }
            | Effect::Held { .. }
            | Effect::Accept { .. }) => rest.push(other),
        }
    }
    rest
}

#[test]
fn add_column_refuses_what_valid_refuses() {
    let mut d = drive(Board::made("a".into(), 2, &[], 1));
    let refuse = |_: &Work| Err("not on offer".to_string());
    assert!(d
        .add_column(&id(), column("x", Work::Person), 1, &refuse)
        .is_err_and(|why| why.contains("not on offer")));
    assert!(d
        .add_column(&id(), column("x", Work::Person), 1, &ok)
        .is_ok());
    assert!(
        d.add_column(&id(), column("x", Work::Person), 1, &ok)
            .is_err(),
        "an id used twice"
    );
    assert_eq!(d.board(&id()).unwrap().columns[1].id, "x");
}

#[test]
fn remove_column_refuses_one_with_entries() {
    let mut d = drive(Board::made("a".into(), 2, &[4], 1));
    assert!(d.remove_column(&id(), "todo").is_err());
    assert!(d.remove_column(&id(), "work").is_ok());
    assert!(d.board(&id()).unwrap().column("work").is_none());
}

#[test]
fn move_column_reorders() {
    let mut d = drive(Board::made("a".into(), 2, &[], 1));
    let _ = d.move_column(&id(), "work", Toward::Up);
    assert_eq!(d.board(&id()).unwrap().columns[0].id, "work");
}

#[test]
fn turning_a_column_to_a_person_one_refuses_while_it_works() {
    let mut board = Board::made("a".into(), 2, &[], 1);
    board.columns[1].entries.push(Entry {
        issue: 4,
        task: Some("t".into()),
        run: Some("t".into()),
        ..Entry::default()
    });
    let mut d = drive(board);
    let person = column("work", Work::Person);
    assert!(d
        .edit_column(&id(), "work", person.clone(), &|t| t == "t", &ok)
        .is_err());
    assert!(d.edit_column(&id(), "work", person, &idle, &ok).is_ok());
    let entry = &d.board(&id()).unwrap().columns[1].entries[0];
    assert!(
        entry.run.is_none() && entry.task.is_some(),
        "its run forgotten, its task kept"
    );
}

#[test]
fn place_refuses_a_full_column_and_a_task_at_work() {
    let mut board = Board::made("a".into(), 2, &[4, 5], 1);
    board.columns[1].limit = Some(1);
    board.columns[1].entries.push(Entry {
        issue: 9,
        ..Entry::default()
    });
    let mut d = drive(board);
    assert!(d
        .place(&id(), 4, Some("work"), None, false, now())
        .is_err_and(|why| why.contains("full")));
    assert!(d
        .place(&id(), 4, None, None, true, now())
        .is_err_and(|why| why.contains("Stop")));
    assert!(d
        .place(&id(), 5, Some("todo"), Some(4), false, now())
        .is_ok());
    assert_eq!(d.board(&id()).unwrap().todo(), [5, 4]);
}

#[test]
fn place_into_done_is_said_once_read() {
    let mut d = drive(Board::made("a".into(), 2, &[4], 1));
    let fx = d.place(&id(), 4, None, None, false, now()).unwrap();
    assert!(fx.iter().any(|e| match e {
        Effect::ReadIssues { .. } => true,
        Effect::Write(_)
        | Effect::Arm { .. }
        | Effect::Changed(_)
        | Effect::Signal(_)
        | Effect::GivePlace { .. }
        | Effect::Resume { .. }
        | Effect::Start { .. }
        | Effect::NextRun { .. }
        | Effect::KeepOpen { .. }
        | Effect::EnteredDone { .. }
        | Effect::Held { .. }
        | Effect::Accept { .. } => false,
    }));
    assert_eq!(d.board(&id()).unwrap().done[0].issue, 4);
    assert_eq!(d.entered[&id()].get(&4), Some(&None), "with no task");
    // Taken back out before that was said, by any way, it is not closed.
    let left = |fx: Vec<Effect>| {
        fx.iter()
            .any(|e| matches!(e, Effect::KeepOpen { issue: 4, .. }))
    };
    assert!(left(queue(&mut d, 4, Ok(()), None, now()).unwrap()));
    assert_eq!(d.entered[&id()].get(&4), None);
    for away in [true, false] {
        d.place(&id(), 4, None, None, false, now()).unwrap();
        assert!(left(match away {
            true => d.back(&id(), 4, None, false, now()).unwrap(),
            false => d.place(&id(), 4, Some("work"), None, false, now()).unwrap(),
        }));
        assert_eq!(d.entered[&id()].get(&4), None);
    }
}

/// An entry its task worked, placed into Done by a person, enters Done
/// naming that task, so the issue's hold of that task goes with it.
#[test]
fn place_into_done_names_the_task_that_worked_it() {
    let mut board = Board::made("a".into(), 2, &[], 1);
    board.columns[1].entries.push(Entry {
        issue: 4,
        task: Some("t".into()),
        ..Entry::default()
    });
    let mut d = drive(board);
    d.place(&id(), 4, None, None, false, now()).unwrap();
    assert_eq!(d.entered[&id()].get(&4), Some(&Some("t".to_string())));
}

#[test]
fn start_on_a_press_goes_ahead_past_a_full_team() {
    let mut board = Board::made("a".into(), 1, &[], 1);
    board.columns[1].starts = Starts::OnPress;
    board.columns[1].entries.push(Entry {
        issue: 4,
        ..Entry::default()
    });
    let mut d = drive(board);
    let flow = crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    let fx = d
        .start(&id(), 4, false, false, vec!["n".into()], Ok(flow))
        .1;
    assert_eq!(starts(&fx), 0, "held for its write");
    let rest = land(&mut d, fx);
    assert_eq!(starts(&rest), 1);
    assert_eq!(
        d.board(&id()).unwrap().columns[1].entries[0]
            .task
            .as_deref(),
        Some("n")
    );
}

/// A column whose issue's start is on its way is not turned into a
/// person's: the start would land there.
#[test]
fn turning_a_column_refuses_while_a_start_is_on_its_way() {
    let mut board = Board::made("a".into(), 1, &[], 1);
    board.columns[1].starts = Starts::OnPress;
    board.columns[1].entries.push(Entry {
        issue: 4,
        ..Entry::default()
    });
    let mut d = drive(board);
    let flow = crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    let _ = d
        .start(&id(), 4, false, false, vec!["n".into()], Ok(flow))
        .1;
    assert!(d
        .edit_column(&id(), "work", column("work", Work::Person), &idle, &ok)
        .is_err_and(|why| why.contains("starting")));
}

/// A column gone is said so in words, never by its id.
#[test]
fn a_column_gone_is_said_in_words() {
    let mut d = drive(Board::made("a".into(), 2, &[], 1));
    let why = d.edit_column(&id(), "col-123", column("x", Work::Person), &idle, &ok);
    assert!(why.is_err_and(|why| why == "That column is gone"));
    let why = d.remove_column(&id(), "col-123");
    assert!(why.is_err_and(|why| why == "That column is gone"));
}

/// An issue whose start is on its way is not taken off the board: the start
/// would land on an issue no longer on it.
#[test]
fn remove_refuses_an_issue_starting() {
    let mut board = Board::made("a".into(), 1, &[], 1);
    board.columns[1].starts = Starts::OnPress;
    board.columns[1].entries.push(Entry {
        issue: 4,
        ..Entry::default()
    });
    let mut d = drive(board);
    let flow = crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    let _ = d
        .start(&id(), 4, false, false, vec!["n".into()], Ok(flow))
        .1;
    assert!(d
        .remove(&id(), 4, false)
        .is_err_and(|why| why.contains("starting")));
}

#[test]
fn start_refuses_while_its_task_works() {
    let mut board = Board::made("a".into(), 1, &[], 1);
    board.columns[1].starts = Starts::OnPress;
    board.columns[1].entries.push(Entry {
        issue: 4,
        task: Some("t".into()),
        ..Entry::default()
    });
    let mut d = drive(board);
    let flow = crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    let (got, _) = d.start(&id(), 4, false, true, vec!["n".into()], Ok(flow));
    assert_eq!(got.err().as_deref(), Some("It is at work: Stop it first"));
    assert_eq!(d.board(&id()).unwrap().columns[1].entries[0].run, None);
}

/// The effects of a queue that went, or why it did not.
fn queue(
    d: &mut BoardDrive,
    issue: u64,
    can: Result<(), String>,
    seen: Option<(String, String)>,
    now: Now,
) -> Result<Vec<Effect>, String> {
    let (answer, fx) = d.queue(&id(), issue, can, seen, now);
    answer.map(|()| fx)
}

/// The issues asked to be kept open, in order.
fn kept_open(fx: &[Effect]) -> Vec<u64> {
    (fx.iter())
        .filter_map(|e| match e {
            Effect::KeepOpen { issue, .. } => Some(*issue),
            _ => None,
        })
        .collect()
}

/// Asked to be worked again, an issue is kept open past an older merge, once,
/// whether the press goes through or not: To do full, the workflow gone.
#[test]
fn a_queue_or_a_start_keeps_the_issue_open_though_refused() {
    let mut board = Board::made("a".into(), 2, &[1], 1);
    board.columns[0].limit = Some(1);
    board = board.to_done(5, 1);
    board.columns[1].entries.push(Entry {
        issue: 6,
        ..Entry::default()
    });
    let mut d = drive(board);
    let (answer, fx) = d.queue(&id(), 5, Ok(()), None, now());
    assert_eq!(answer, Err("To do is full".into()));
    assert_eq!((kept_open(&fx), fx.len()), (vec![5], 1));
    let gone = Err("Its workflow is gone".to_string());
    let (answer, fx) = d.start(&id(), 6, false, false, vec!["n".into()], gone);
    assert!(answer.is_err());
    assert_eq!((kept_open(&fx), fx.len()), (vec![6], 1));
    // One that goes says it once, ahead of the accept.
    let fx = d.place(&id(), 1, None, None, false, now()).unwrap();
    assert!(kept_open(&fx).is_empty(), "entering Done asks for no work");
    let fx = queue(&mut d, 5, Ok(()), None, now()).unwrap();
    assert_eq!(kept_open(&fx), [5]);
    let at = |is: fn(&Effect) -> bool| fx.iter().position(is);
    assert!(
        at(|e| matches!(e, Effect::KeepOpen { .. })) < at(|e| matches!(e, Effect::Accept { .. }))
    );
}

fn accepted(fx: &[Effect]) -> Vec<(u64, Option<(String, String)>)> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::Accept { issue, seen, .. } => Some((*issue, seen.clone())),
            Effect::Write(_)
            | Effect::Arm { .. }
            | Effect::Changed(_)
            | Effect::Signal(_)
            | Effect::ReadIssues { .. }
            | Effect::GivePlace { .. }
            | Effect::Resume { .. }
            | Effect::Start { .. }
            | Effect::NextRun { .. }
            | Effect::KeepOpen { .. }
            | Effect::EnteredDone { .. }
            | Effect::Held { .. } => None,
        })
        .collect()
}

#[test]
fn queueing_puts_an_issue_last_in_to_do_and_accepts_it_as_seen() {
    let mut board = Board::made("a".into(), 2, &[4], 1);
    board.backlog.push(Entry {
        issue: 5,
        since: 1,
        ..Entry::default()
    });
    board.columns[1].entries.push(Entry {
        issue: 6,
        task: Some("t".into()),
        since: 1,
        ..Entry::default()
    });
    let mut d = drive(board);
    let seen = Some(("seven".to_string(), "body".to_string()));
    let fx = queue(&mut d, 7, Ok(()), seen.clone(), now()).unwrap();
    assert_eq!(accepted(&fx), [(7, seen)]);
    let fx = queue(&mut d, 5, Ok(()), None, now()).unwrap();
    assert_eq!(accepted(&fx), [(5, None)]);
    assert_eq!(
        d.board(&id()).unwrap().todo(),
        [4, 7, 5],
        "from the Backlog too"
    );
    // Already in To do: accepted where it stands, nothing written.
    let fx = queue(&mut d, 4, Ok(()), None, now()).unwrap();
    assert!(!fx.iter().any(|e| matches!(e, Effect::Write(_))));
    assert_eq!(accepted(&fx), [(4, None)]);
    assert_eq!(
        queue(&mut d, 6, Ok(()), None, now()).err().as_deref(),
        Some("It is already past To do")
    );
    assert_eq!(
        (queue(&mut d, 8, Err("#8 is closed".into()), None, now()))
            .err()
            .as_deref(),
        Some("#8 is closed")
    );
}

#[test]
fn moving_into_to_do_or_a_workflow_column_accepts_and_into_done_does_not() {
    let mut board = Board::made("a".into(), 2, &[], 1);
    board.backlog.push(Entry {
        issue: 5,
        since: 1,
        ..Entry::default()
    });
    let mut d = drive(board);
    let fx = d.place(&id(), 5, Some("todo"), None, false, now()).unwrap();
    assert_eq!(accepted(&fx), [(5, None)]);
    let fx = d.place(&id(), 5, Some("work"), None, false, now()).unwrap();
    assert_eq!(accepted(&fx), [(5, None)]);
    let fx = d.place(&id(), 5, None, None, false, now()).unwrap();
    assert!(accepted(&fx).is_empty());
}

/// Whether every accept among `fx` is said when it is refused.
fn said(fx: &[Effect]) -> Vec<bool> {
    (fx.iter())
        .filter_map(|e| match e {
            Effect::Accept { said, .. } => Some(*said),
            _ => None,
        })
        .collect()
}

/// Only entering a column accepts, and a move's accept is said nowhere: a
/// reorder in To do accepts nothing, nor does a task's move, whose issue its
/// task holds or left in review.
#[test]
fn a_reorder_or_a_tasks_move_accepts_nothing() {
    let mut board = Board::made("a".into(), 2, &[4, 9], 1);
    board.columns[1].entries.push(Entry {
        issue: 6,
        task: Some("t".into()),
        done: true,
        since: 1,
        ..Entry::default()
    });
    let mut d = drive(board);
    let fx = d
        .place(&id(), 9, Some("todo"), Some(4), false, now())
        .unwrap();
    assert!(accepted(&fx).is_empty(), "a reorder");
    let fx = d.place(&id(), 6, Some("todo"), None, false, now()).unwrap();
    assert!(accepted(&fx).is_empty(), "a task's move");
    let fx = d.place(&id(), 4, Some("work"), None, false, now()).unwrap();
    assert_eq!(said(&fx), [false], "a move's accept is quiet");
    let fx = queue(&mut d, 7, Ok(()), None, now()).unwrap();
    assert_eq!(said(&fx), [true], "a queue's is said");
}

/// An issue waiting with no task in a workflow column is accepted where it
/// stands; one in Done, opened again, enters To do with no task, so its work
/// starts afresh and never on the merged branch.
#[test]
fn queueing_accepts_in_place_where_it_waits_and_takes_one_out_of_done() {
    let mut board = Board::made("a".into(), 2, &[], 1);
    board.columns[1].entries.push(Entry {
        issue: 5,
        since: 1,
        ..Entry::default()
    });
    board.done.push(Entry {
        issue: 8,
        since: 1,
        task: Some("t".into()),
        run: Some("r".into()),
        ..Entry::default()
    });
    let mut d = drive(board);
    let fx = queue(&mut d, 5, Ok(()), None, now()).unwrap();
    assert!(!fx.iter().any(|e| matches!(e, Effect::Write(_))));
    assert_eq!(accepted(&fx), [(5, None)]);
    let closed = Err("It is closed".to_string());
    assert!(queue(&mut d, 8, closed, None, now()).is_err());
    let fx = queue(&mut d, 8, Ok(()), None, now()).unwrap();
    assert_eq!(accepted(&fx), [(8, None)]);
    let board = d.board(&id()).unwrap();
    assert!(board.done().is_empty());
    let (at, entry) = board.at(8).unwrap();
    assert_eq!((at, &entry.task, &entry.run), (0, &None, &None));
}
