use super::*;
use crate::board::line::EntryAct;
use crate::board::model::Column;
use crate::board::{Board, Entry, MovesOn, Starts, Work};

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

/// Todo, Plan (a workflow), Review (a person's), issue 4 in Plan and 9 in
/// Todo.
fn board() -> Board {
    let mut board = Board::made("w".into(), 2, &[9], 0);
    board.columns[1].id = "plan".into();
    board.columns[1].name = "PLAN".into();
    board.columns[1].entries.push(Entry {
        issue: 4,
        task: Some("t".into()),
        run: Some("t".into()),
        ..Entry::default()
    });
    board.columns.push(column("review", Work::Person));
    board
}

fn standing(working: bool) -> Standing {
    Standing {
        working,
        starting: false,
        start: None,
        queue: None,
    }
}

fn words(offers: &[(Offer, Option<String>)]) -> Vec<String> {
    offers.iter().map(|(o, _)| o.words()).collect()
}

#[test]
fn a_person_column_offers_its_moves() {
    let got = offers(&board(), 9, None, &standing(false));
    assert_eq!(
        words(&got),
        [
            "Show issue",
            "Move to PLAN",
            "Move to Done",
            "Move to REVIEW",
            "Move up",
            "Move down",
            "Back to Backlog",
            "Remove from board"
        ]
    );
}

#[test]
fn a_done_entry_offers_move_on_first() {
    let act = EntryAct::MoveTo(Some("review".into()));
    let got = offers(&board(), 4, Some(&act), &standing(false));
    assert_eq!(
        words(&got)[1..4],
        ["Move to REVIEW", "Move back to To do", "Move to Done"]
    );
}

#[test]
fn start_comes_first_where_it_waits_for_start() {
    let got = offers(&board(), 4, Some(&EntryAct::Start), &standing(false));
    assert_eq!(got[1].0, Offer::Start);
}

#[test]
fn every_move_refuses_while_it_works() {
    let got = offers(&board(), 4, None, &standing(true));
    assert!(got.iter().all(|(o, why)| match o {
        Offer::ShowIssue => why.is_none(),
        Offer::Start | Offer::Queue => true,
        Offer::MoveTo { .. } | Offer::Up | Offer::Down | Offer::Back | Offer::Remove => {
            why.as_deref() == Some("It is at work: Stop it first")
        }
    }));
}

#[test]
fn a_full_column_refuses_the_move_there() {
    let mut b = board();
    b.columns[2].limit = Some(1);
    b.columns[2].entries.push(Entry {
        issue: 7,
        ..Entry::default()
    });
    let got = offers(&b, 9, None, &standing(false));
    let review = got
        .iter()
        .find(|(o, _)| o.words() == "Move to REVIEW")
        .unwrap();
    assert_eq!(review.1.as_deref(), Some("REVIEW is full"));
}

#[test]
fn up_and_down_refuse_at_the_ends() {
    let got = offers(&board(), 9, None, &standing(false));
    let why = |w: &str| got.iter().find(|(o, _)| o.words() == w).unwrap().1.clone();
    assert!(why("Move up").is_some());
    assert!(why("Move down").is_some());
}

#[test]
fn back_and_remove_say_where_they_take_it() {
    assert_eq!(Offer::Back.words(), "Back to Backlog");
    assert_eq!(Offer::Remove.words(), "Remove from board");
}

#[test]
fn start_refuses_where_its_workflow_is_gone() {
    let gone = Standing {
        start: Some("Its workflow is gone".into()),
        ..standing(false)
    };
    let got = offers(&board(), 4, Some(&EntryAct::Start), &gone);
    assert_eq!(got[1], (Offer::Start, Some("Its workflow is gone".into())));
}

#[test]
fn queue_refuses_for_its_issues_reason() {
    let held = Standing {
        queue: Some("It is being worked".into()),
        ..standing(false)
    };
    let got = offers(&board(), 4, Some(&EntryAct::Queue), &held);
    assert_eq!(got[1], (Offer::Queue, Some("It is being worked".into())));
}

#[test]
fn every_move_refuses_while_it_starts() {
    let starting = Standing {
        starting: true,
        ..standing(false)
    };
    let got = offers(&board(), 4, None, &starting);
    assert!(got.iter().all(|(o, why)| match o {
        Offer::ShowIssue => why.is_none(),
        Offer::Start
        | Offer::Queue
        | Offer::MoveTo { .. }
        | Offer::Up
        | Offer::Down
        | Offer::Back
        | Offer::Remove => {
            why.as_deref() == Some("It is starting: wait for it to start")
        }
    }));
}

#[test]
fn start_refuses_while_its_task_works() {
    let got = offers(&board(), 4, Some(&EntryAct::Start), &standing(true));
    assert_eq!(got[1].0, Offer::Start);
    assert_eq!(got[1].1.as_deref(), Some("It is at work: Stop it first"));
}

/// Every row leads back to its issue first, whatever else it offers and
/// whatever stands in its way: a Backlog row, a column's with and without a
/// task, and Done's with and without one.
#[test]
fn every_row_offers_its_issue_first() {
    let mut b = board();
    b.done.push(Entry {
        issue: 5,
        task: Some("d".into()),
        ..Entry::default()
    });
    b.done.push(Entry {
        issue: 6,
        ..Entry::default()
    });
    for issue in [3, 9, 4, 5, 6] {
        for standing in [standing(false), standing(true)] {
            let got = offers(&b, issue, None, &standing);
            assert_eq!(got[0], (Offer::ShowIssue, None), "issue {issue}");
        }
    }
    assert_eq!(Offer::ShowIssue.words(), "Show issue");
}

/// A Backlog row offers its way onto the board, refusing while the first
/// column is full, its moves within the Backlog and its way off; a Done
/// row its way back and its way off.
#[test]
fn the_backlog_and_done_offer_their_moves() {
    let mut b = board().added(3, 0).added(8, 0);
    b.done.push(Entry {
        issue: 5,
        ..Entry::default()
    });
    let backlog = offers(&b, 3, None, &standing(false));
    assert_eq!(
        words(&backlog),
        [
            "Show issue",
            "Move to To do",
            "Move up",
            "Move down",
            "Remove from board"
        ]
    );
    assert_eq!(backlog[1].1, None);
    assert_eq!(backlog[2].1.as_deref(), Some("It is at the top already"));
    assert_eq!(backlog[3].1, None);
    let last = offers(&b, 8, None, &standing(false));
    assert_eq!(last[2].1, None);
    assert_eq!(last[3].1.as_deref(), Some("It is at the bottom already"));
    b.columns[0].limit = Some(1);
    let full = offers(&b, 3, None, &standing(false));
    assert_eq!(full[1].1.as_deref(), Some("To do is full"));
    let done = offers(&b, 5, None, &standing(false));
    assert_eq!(
        words(&done),
        ["Show issue", "Back to Backlog", "Remove from board"]
    );
    let off = offers(&b, 99, None, &standing(false));
    assert_eq!(words(&off), ["Show issue"], "off the board");
}

/// Back and Remove refuse while its task works or its start is on its way.
#[test]
fn back_and_remove_refuse_while_working_or_starting() {
    let starting = Standing {
        starting: true,
        ..standing(false)
    };
    for (standing, why) in [
        (standing(true), "It is at work: Stop it first"),
        (starting, "It is starting: wait for it to start"),
    ] {
        let got = offers(&board(), 4, None, &standing);
        for offer in [Offer::Back, Offer::Remove] {
            let (_, said) = got.iter().find(|(o, _)| *o == offer).unwrap();
            assert_eq!(said.as_deref(), Some(why), "{offer:?}");
        }
    }
}
