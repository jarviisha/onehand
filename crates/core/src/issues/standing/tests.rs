use super::*;
use crate::chat::attention::SessionSignal;
use crate::chat::Link;
use crate::issues::drive::Change;
use crate::issues::{Draft, Issues, OpenAs, State};

fn live(standings: &[(&str, Standing)]) -> Live {
    let mut live = Live::default();
    for (conversation, standing) in standings {
        live.add(conversation.to_string(), *standing);
    }
    live
}

fn session(conversation: &str) -> Holder {
    Holder::Session {
        conversation: Some(conversation.into()),
    }
}

/// An issue taken up by `earlier`, handed on, then held by `now`.
fn worked_twice(earlier: &str, now: &str) -> Issues {
    let mut issues = Issues::default();
    let draft = Draft {
        title: "one".into(),
        ..Draft::default()
    };
    let changes = [
        Change::Create(draft),
        Change::SetState {
            number: 1,
            state: State::Open(OpenAs::Ready),
            seen: None,
            at_work: false,
        },
        Change::Take {
            number: 1,
            by: session(earlier),
        },
        Change::TakenUp {
            number: 1,
            text: "taken up".into(),
            session: earlier.into(),
        },
        Change::Release {
            number: 1,
            seen: Some(session(earlier)),
            at_work: false,
        },
        Change::Take {
            number: 1,
            by: session(now),
        },
    ];
    for change in changes {
        change.apply(&mut issues, 5).unwrap();
    }
    issues
}

#[test]
fn a_live_session_stands_where_its_signal_says() {
    use SessionSignal as S;
    let all = [
        None,
        Some(S::Lost),
        Some(S::Failed),
        Some(S::AwaitingUser),
        Some(S::Busy),
        Some(S::UnseenTurn),
        Some(S::HostWait),
        Some(S::HostLost),
    ];
    for signal in all {
        assert_eq!(
            Standing::of_live(Link::Connecting, signal, Doing::default()),
            Standing::Starting,
            "{signal:?}"
        );
    }
    for (signal, standing) in [
        (None, Standing::Stopped),
        (Some(S::Failed), Standing::Failed),
        (Some(S::AwaitingUser), Standing::Waiting),
        (Some(S::Busy), Standing::Working),
        (Some(S::UnseenTurn), Standing::Stopped),
    ] {
        assert_eq!(
            Standing::of_live(Link::Connected, signal, Doing::default()),
            standing
        );
    }
    // Its link is down either way: only one of them comes back by itself.
    assert_eq!(
        Standing::of_live(Link::Lost, Some(S::Lost), Doing::default()),
        Standing::Failed
    );
    for signal in [S::HostWait, S::HostLost] {
        assert_eq!(
            Standing::of_live(Link::Lost, Some(signal), Doing::default()),
            Standing::Starting
        );
    }
}

/// The turn broke, and work it started runs on or asks something: that is
/// where the session stands, and what refuses to call it finished.
#[test]
fn work_still_running_outranks_a_failed_turn() {
    let stands = |asks, runs| {
        let doing = Doing { asks, runs };
        Standing::of_live(Link::Connected, Some(SessionSignal::Failed), doing)
    };
    assert_eq!(stands(false, false), Standing::Failed);
    assert_eq!(stands(false, true), Standing::Working);
    assert_eq!(stands(true, true), Standing::Waiting);
    assert!(stands(false, true).unfinished().is_some());
}

#[test]
fn of_two_sessions_on_one_conversation_the_busier_speaks() {
    let up = [
        Standing::Failed,
        Standing::Stopped,
        Standing::Starting,
        Standing::Waiting,
        Standing::Working,
    ];
    for (at, one) in up.iter().enumerate() {
        for other in &up[at..] {
            assert_eq!(live(&[("c", *one), ("c", *other)]).of("c"), *other);
            assert_eq!(live(&[("c", *other), ("c", *one)]).of("c"), *other);
        }
    }
}

#[test]
fn a_conversation_live_nowhere_is_closed() {
    let live = live(&[("here", Standing::Working)]);
    assert_eq!(live.of("here"), Standing::Working);
    assert_eq!(live.of("gone"), Standing::Closed);
}

#[test]
fn a_live_session_wins_over_a_lost_one_on_the_same_conversation() {
    let (failed, stopped) = (("c", Standing::Failed), ("c", Standing::Stopped));
    assert_eq!(live(&[failed, stopped]).of("c"), Standing::Stopped);
    assert_eq!(live(&[stopped, failed]).of("c"), Standing::Stopped);
    for (mut one, other) in [
        (live(&[failed]), live(&[stopped])),
        (live(&[stopped]), live(&[failed])),
    ] {
        one.merge(&other);
        assert_eq!(one.of("c"), Standing::Stopped);
    }
}

#[test]
fn an_issue_stands_where_its_holder_does_not_its_history() {
    let issues = worked_twice("old", "new");
    let by = &issues.get(1).unwrap().held().unwrap().by;
    let live = live(&[("old", Standing::Working)]);
    assert_eq!(by.standing(&live), Some(Standing::Closed));
}

#[test]
fn an_unnamed_hold_and_a_tasks_have_no_standing() {
    let live = Live::default();
    let unnamed = Holder::Session { conversation: None };
    let task = Holder::Task {
        task: "t".into(),
        run: "r".into(),
    };
    let starting = Holder::Starting { start: "s".into() };
    assert_eq!(unnamed.standing(&live), None);
    assert_eq!(task.standing(&live), None);
    assert_eq!(starting.standing(&live), Some(Standing::Starting));
}

#[test]
fn held_by_conversation_finds_only_the_holder() {
    let issues = worked_twice("old", "new");
    let found = |conversation| {
        issues
            .held_by_conversation(conversation)
            .map(|issue| issue.number())
    };
    assert_eq!(found("new"), Some(1));
    assert_eq!(found("old"), None);
}
