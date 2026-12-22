use super::*;
use crate::board::model::Column;
use crate::board::{Board, Entry, MovesOn, Starts, Work};

/// [`line`] of `issue` on `b`, from what the front end knows, accepted.
fn line_of(
    b: &Board,
    issue: u64,
    run_here: bool,
    working: bool,
    starting: bool,
    start: Option<&str>,
) -> (Line, Option<EntryAct>) {
    let facts = Facts {
        run_here,
        working,
        starting,
        start: start.map(str::to_string),
        not_accepted: None,
    };
    line(b, issue, &facts)
}

fn column(id: &str, work: Work, starts: Starts, moves_on: MovesOn) -> Column {
    Column {
        id: id.into(),
        name: id.to_uppercase(),
        work,
        starts,
        moves_on,
        limit: None,
        entries: Vec::new(),
    }
}

fn flow() -> Work {
    Work::Workflow { id: "w".into() }
}

/// A board of one column, `here`, holding `entry`, then `next` when given.
fn board(here: Column, entry: Entry, next: Option<Column>) -> Board {
    let mut board = Board::made("w".into(), 2, &[], 0);
    board.columns.clear();
    let mut here = here;
    here.entries.push(entry);
    board.columns.push(here);
    board.columns.extend(next);
    board
}

fn entry(run: Option<&str>, done: bool) -> Entry {
    Entry {
        issue: 4,
        task: run.map(Into::into),
        run: run.map(Into::into),
        since: 77,
        done,
    }
}

#[test]
fn a_person_column_says_since_when() {
    let b = board(
        column("todo", Work::Person, Starts::OnEntry, MovesOn::ByPerson),
        entry(None, false),
        None,
    );
    assert_eq!(
        line_of(&b, 4, false, false, false, None),
        (Line::Since(77), None)
    );
}

#[test]
fn a_column_starting_on_a_press_waits_for_start() {
    let b = board(
        column("plan", flow(), Starts::OnPress, MovesOn::ByItself),
        entry(None, false),
        None,
    );
    assert_eq!(
        line_of(&b, 4, false, false, false, None),
        (Line::WaitingForStart, Some(EntryAct::Start))
    );
}

#[test]
fn a_column_starting_on_entry_waits_for_the_team() {
    let b = board(
        column("plan", flow(), Starts::OnEntry, MovesOn::ByItself),
        entry(None, false),
        None,
    );
    assert_eq!(
        line_of(&b, 4, false, false, false, None),
        (Line::WaitingForTeam, None)
    );
    assert_eq!(
        line_of(&b, 4, false, false, true, None),
        (Line::Starting, None)
    );
}

#[test]
fn a_task_at_its_column_says_its_own_line() {
    let b = board(
        column("plan", flow(), Starts::OnEntry, MovesOn::ByItself),
        entry(Some("t"), false),
        None,
    );
    assert_eq!(line_of(&b, 4, true, true, false, None), (Line::Task, None));
}

#[test]
fn a_start_that_never_landed_offers_start() {
    let b = board(
        column("plan", flow(), Starts::OnEntry, MovesOn::ByItself),
        entry(Some("t"), false),
        None,
    );
    assert_eq!(
        line_of(&b, 4, false, false, false, None),
        (Line::DidNotStart, Some(EntryAct::Start))
    );
}

#[test]
fn done_here_moves_on_by_a_person_or_waits_for_room() {
    let next = column("ship", Work::Person, Starts::OnEntry, MovesOn::ByItself);
    let b = board(
        column("plan", flow(), Starts::OnEntry, MovesOn::ByPerson),
        entry(Some("t"), true),
        Some(next.clone()),
    );
    assert_eq!(
        line_of(&b, 4, true, false, false, None),
        (Line::DoneHere, Some(EntryAct::MoveTo(Some("ship".into()))))
    );
    let mut full = next;
    full.limit = Some(1);
    full.entries.push(Entry {
        issue: 9,
        ..Entry::default()
    });
    let b = board(
        column("plan", flow(), Starts::OnEntry, MovesOn::ByItself),
        entry(Some("t"), true),
        Some(full),
    );
    assert_eq!(
        line_of(&b, 4, true, false, false, None),
        (Line::WaitingForRoom("SHIP".into()), None)
    );
}

#[test]
fn words_say_each_line() {
    assert_eq!(Line::WaitingForStart.words(), "Waiting for Start");
    assert_eq!(Line::WaitingForTeam.words(), "Waiting for a team place");
    assert_eq!(Line::DoneHere.words(), "Done here");
    assert_eq!(
        Line::WaitingForRoom("Ship".into()).words(),
        "Waiting for room in Ship"
    );
    assert_eq!(Line::DidNotStart.words(), "Did not start");
}

/// A run asked for that its task never made (a next run refused) reads as a
/// start that did not land, though the task is kept.
#[test]
fn a_run_the_task_never_made_did_not_start() {
    let b = board(
        column("plan", flow(), Starts::OnEntry, MovesOn::ByItself),
        entry(Some("t"), false),
        None,
    );
    assert_eq!(
        line_of(&b, 4, false, false, false, None),
        (Line::DidNotStart, Some(EntryAct::Start)),
        "the run is not one of its task's"
    );
}

#[test]
fn a_column_that_cannot_start_says_why_instead_of_waiting() {
    for starts in [Starts::OnEntry, Starts::OnPress] {
        let b = board(
            column("ship", flow(), starts, MovesOn::ByItself),
            entry(None, false),
            None,
        );
        assert_eq!(
            line_of(&b, 4, false, false, false, Some("Its workflow, w, is gone")),
            (Line::CannotStart("Its workflow, w, is gone".into()), None)
        );
    }
}

#[test]
fn a_task_carried_in_at_work_is_its_task_not_waiting() {
    let mut carried = entry(None, false);
    carried.task = Some("t".into());
    let b = board(
        column("plan", flow(), Starts::OnPress, MovesOn::ByItself),
        carried,
        None,
    );
    assert_eq!(line_of(&b, 4, false, true, false, None), (Line::Task, None));
}

#[test]
fn waiting_counts_what_waits_on_a_person() {
    let mut b = board(
        column("plan", flow(), Starts::OnPress, MovesOn::ByPerson),
        entry(None, false),
        Some(column(
            "review",
            Work::Person,
            Starts::OnEntry,
            MovesOn::ByPerson,
        )),
    );
    let more = [
        (5, Some("r5"), true),  // done here, a person moves it on
        (6, Some("r6"), false), // a run asked for that never landed
        (7, Some("r7"), false), // at work
    ];
    for (issue, run, done) in more {
        b.columns[0].entries.push(Entry {
            issue,
            task: run.map(Into::into),
            run: run.map(Into::into),
            since: 1,
            done,
        });
    }
    b.columns[1].entries.push(Entry {
        issue: 8,
        ..Entry::default()
    });
    let facts = |_: &Column, e: &Entry| Facts {
        run_here: e.issue == 7,
        working: e.issue == 7,
        starting: false,
        start: None,
        not_accepted: None,
    };
    // 5 is done here, 6 did not start; 4 waits for Start but To do counts
    // it, 7 works, 8 is a person's column at rest.
    assert_eq!(waiting(&b, facts), 2);
    let gone = |c: &Column, e: &Entry| Facts {
        start: Some("Its workflow, w, is gone".into()),
        ..facts(c, e)
    };
    // Nothing starts there: only 5, done, waits on a person, and 6 still
    // says it did not start.
    assert_eq!(waiting(&b, gone), 2);
}

#[test]
fn waiting_leaves_out_what_to_do_counts() {
    // A first column that runs a workflow on a press: its issue waiting for
    // Start is in To do already.
    let b = board(
        column("plan", flow(), Starts::OnPress, MovesOn::ByPerson),
        entry(None, false),
        None,
    );
    assert_eq!(b.todo(), vec![4]);
    assert_eq!(waiting(&b, |_, _| Facts::default()), 0);
}

#[test]
fn an_issue_nobody_accepted_says_so_and_offers_queue_where_it_waits() {
    let not_accepted = Facts {
        not_accepted: Some("Queue to run".into()),
        ..Facts::default()
    };
    let todo = column("todo", Work::Person, Starts::OnEntry, MovesOn::ByItself);
    let b = board(todo, entry(None, false), None);
    assert_eq!(
        line(&b, 4, &not_accepted),
        (
            Line::NotAccepted("Queue to run".into()),
            Some(EntryAct::Queue)
        )
    );
    assert_eq!(
        Line::NotAccepted("Queue to run".into()).words(),
        "Not accepted: Queue to run"
    );
    // Its start on its way, it says that instead.
    let starting = Facts {
        starting: true,
        ..not_accepted.clone()
    };
    let work = column("work", flow(), Starts::OnEntry, MovesOn::ByItself);
    let b = board(work.clone(), entry(None, false), None);
    assert_eq!(line(&b, 4, &starting).0, Line::Starting);
    // Waiting where the board would start it: Queue accepts it there.
    let b = board(work.clone(), entry(None, false), None);
    assert_eq!(line(&b, 4, &not_accepted).1, Some(EntryAct::Queue));
    // A task works it already: acceptance is behind it.
    let b = board(work, entry(Some("t"), false), None);
    assert_ne!(
        line(&b, 4, &not_accepted).0,
        Line::NotAccepted("Queue to run".into())
    );
    // A press's Start needs no acceptance: it still waits for one.
    let press = column("press", flow(), Starts::OnPress, MovesOn::ByItself);
    let mut b = board(press, entry(None, false), None);
    let todo = column("todo", Work::Person, Starts::OnEntry, MovesOn::ByItself);
    b.columns.insert(0, todo);
    assert_eq!(
        line(&b, 4, &not_accepted),
        (Line::WaitingForStart, Some(EntryAct::Start))
    );
}

/// An accepted issue in To do waits for what its next column waits for: a
/// team place, or room there; one a person moves on only stands there.
#[test]
fn an_accepted_issue_in_to_do_says_what_it_waits_for() {
    let todo = |moves_on| column("todo", Work::Person, Starts::OnEntry, moves_on);
    let next = |starts| Some(column("work", flow(), starts, MovesOn::ByItself));
    let said = |b: &Board| line(b, 4, &Facts::default());
    let b = board(
        todo(MovesOn::ByItself),
        entry(None, false),
        next(Starts::OnEntry),
    );
    assert_eq!(said(&b), (Line::WaitingForTeam, None));
    let mut full = b.clone();
    full.columns[1].limit = Some(1);
    full.columns[1].entries.push(Entry {
        issue: 9,
        ..Entry::default()
    });
    let name = full.columns[1].name.clone();
    assert_eq!(said(&full), (Line::WaitingForRoom(name), None));
    for b in [
        board(
            todo(MovesOn::ByPerson),
            entry(None, false),
            next(Starts::OnEntry),
        ),
        board(
            todo(MovesOn::ByItself),
            entry(None, false),
            next(Starts::OnPress),
        ),
    ] {
        assert_eq!(said(&b), (Line::Since(77), None));
    }
}
