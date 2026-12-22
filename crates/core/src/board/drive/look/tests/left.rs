//! What each end of work leaves the board to do with an issue still in To do,
//! accepted before a person started something on it by hand: how often it
//! starts it by itself over two looks, a restart, and a look after that.

use super::*;
use crate::issues::drive::Change;
use crate::issues::link::{give_back, let_go, take_for};
use crate::issues::{Draft, Holder, RunEnd};

const ISSUE: u64 = 4;

/// The starts of a board whose To do holds the issue as `issues` keeps it.
fn starts(issues: &Issues) -> usize {
    let mut d = drive(2, &[ISSUE]);
    let mut started = 0;
    for look in 0..3 {
        if look == 2 {
            let board = d.board(&id()).unwrap().clone();
            d = BoardDrive::new(HashMap::new(), HashMap::new(), "/data/projects".into());
            let fx = d.set_board(&id(), Some(board));
            land(&mut d, fx);
        }
        let fx = read(&mut d, issues.clone(), facts(0));
        let fx = said(&land(&mut d, fx));
        started += fx.iter().filter(|s| s.starts_with("start 4 ")).count();
    }
    started
}

fn take(by: Holder) -> Change {
    Change::Take { number: ISSUE, by }
}

fn task() -> Holder {
    take_for("t", "r")
}

fn session() -> Holder {
    Holder::Session {
        conversation: Some("c".into()),
    }
}

fn ended(ended: RunEnd) -> Change {
    Change::Report {
        number: ISSUE,
        task: "t".into(),
        run: "r".into(),
        ended,
        pull: None,
    }
}

fn hand_on(seen: Holder) -> Change {
    Change::Release {
        number: ISSUE,
        seen: Some(seen),
        at_work: false,
    }
}

fn turned(open: bool) -> Change {
    Change::SetOpen {
        number: ISSUE,
        open,
        seen: None,
        at_work: false,
    }
}

/// What an end leaves: the issue held, or free and accepted or not. Only one
/// left accepted is started, once.
#[derive(Debug, PartialEq)]
enum Left {
    Held,
    NotAccepted,
    Accepted,
}

#[test]
fn only_what_a_person_accepted_and_no_task_ran_is_started_again() {
    let start = Holder::Starting { start: "s".into() };
    let freed = Change::GiveBackStart {
        number: ISSUE,
        start: "s".into(),
    };
    let redrafted = Change::Edit {
        number: ISSUE,
        draft: Draft {
            title: "other words".into(),
            ..Draft::default()
        },
    };
    let taken_over = ended(RunEnd::TakenOver {
        conversation: Some("c".into()),
    });
    let done = ended(RunEnd::Done { finishes: false });
    let failed = || ended(RunEnd::Kept);
    let gone = || let_go(ISSUE, "t");
    let took = || take(task());
    let cases: Vec<(&str, Vec<Change>, Left)> = vec![
        ("nothing", vec![], Left::Accepted),
        ("stopped or failed", vec![took(), failed()], Left::Held),
        (
            "stopped, dismissed",
            vec![took(), failed(), gone()],
            Left::NotAccepted,
        ),
        (
            "stopped, handed on",
            vec![took(), failed(), hand_on(task())],
            Left::NotAccepted,
        ),
        ("cut off", vec![took()], Left::Held),
        (
            "cut off, dismissed",
            vec![took(), gone()],
            Left::NotAccepted,
        ),
        (
            "cut off, handed on",
            vec![took(), hand_on(task())],
            Left::NotAccepted,
        ),
        (
            "refused before a task was made",
            vec![took(), give_back(ISSUE, "t")],
            Left::Accepted,
        ),
        (
            "a session closed before it answered",
            vec![take(start), freed],
            Left::Accepted,
        ),
        ("taken over", vec![took(), taken_over], Left::Held),
        ("held by a session", vec![take(session())], Left::Held),
        (
            "a session handed on",
            vec![take(session()), hand_on(session())],
            Left::Accepted,
        ),
        ("done", vec![took(), done], Left::NotAccepted),
        ("edited here", vec![redrafted], Left::Accepted),
        (
            "closed and reopened",
            vec![turned(false), turned(true)],
            Left::NotAccepted,
        ),
    ];
    for (what, changes, left) in cases {
        let mut kept = issues(&[ISSUE], &[]);
        for change in changes {
            change.apply(&mut kept, 5).unwrap();
        }
        let issue = kept.get(ISSUE).unwrap();
        let now = match (issue.held().is_some(), issue.accepted()) {
            (true, _) => Left::Held,
            (false, true) => Left::Accepted,
            (false, false) => Left::NotAccepted,
        };
        assert_eq!(now, left, "{what}");
        let once = usize::from(left == Left::Accepted);
        assert_eq!(starts(&kept), once, "{what}: its starts");
    }
}

/// The board's own start, refused before a task was made, gives the issue
/// back accepted, and the board does not try it again by itself.
#[test]
fn a_start_of_the_boards_own_refused_is_not_tried_again() {
    let mut d = drive(2, &[ISSUE]);
    let kept = issues(&[ISSUE], &[]);
    let fx = read(&mut d, kept.clone(), facts(0));
    let _ = land(&mut d, fx);
    let _ = landed(&mut d, ISSUE, false, Err("no brief".into()));
    for _ in 0..2 {
        let fx = read(&mut d, kept.clone(), facts(0));
        let said = said(&land(&mut d, fx));
        assert!(!said.iter().any(|s| s.starts_with("start")), "{said:?}");
    }
}
