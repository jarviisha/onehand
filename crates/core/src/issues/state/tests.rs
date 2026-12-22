use super::*;
use crate::issues::drive::{Applied, Change};
use crate::issues::{Draft, Snapshot};

fn one_issue() -> Issues {
    let mut issues = Issues::default();
    issues
        .create(
            Draft {
                title: "one".into(),
                ..Draft::default()
            },
            1,
        )
        .unwrap();
    issues
}

fn last_note(issues: &Issues) -> &str {
    issues.get(1).unwrap().notes.last().unwrap().text.as_str()
}

fn said(issues: &Issues, title: &str, open: bool) -> Snapshot {
    Snapshot {
        title: title.into(),
        open,
        ..issues.get(1).unwrap().snapshot()
    }
}

#[test]
fn a_missing_state_reads_new_while_open_and_done_once_closed() {
    let open: LocalIssue = serde_json::from_str(r#"{"number":1,"title":"a","open":true}"#).unwrap();
    assert_eq!(open.state(), State::Open(OpenAs::New));
    let closed: LocalIssue =
        serde_json::from_str(r#"{"number":1,"title":"a","open":false}"#).unwrap();
    assert_eq!(closed.state(), State::Closed(ClosedAs::Done));
}

#[test]
fn marking_writes_the_note_of_what_changed() {
    let mut issues = one_issue();
    let steps = [
        (State::Open(OpenAs::Ready), "Marked Ready"),
        (State::Closed(ClosedAs::Dropped), "Closed as dropped"),
        (State::Closed(ClosedAs::Done), "Closed as done"),
        (State::Open(OpenAs::New), "Reopened"),
        (State::Closed(ClosedAs::Done), "Closed"),
        (State::Open(OpenAs::Ready), "Reopened as Ready"),
    ];
    for (at, (state, note)) in (2..).zip(steps) {
        assert_eq!(issues.set_state(1, state, false, at), Ok(true));
        let issue = issues.get(1).unwrap();
        assert_eq!(
            (issue.state(), issue.open(), issue.updated),
            (state, state.open(), at)
        );
        assert_eq!(last_note(&issues), note);
    }
    assert!(issues
        .set_state(99, State::Open(OpenAs::New), false, 9)
        .is_err());
}

#[test]
fn marking_the_state_it_has_changes_nothing() {
    let mut ready = one_issue();
    ready.issues[0].put(State::Open(OpenAs::Ready));
    let mut in_review = one_issue();
    in_review.issues[0].put(State::Open(OpenAs::InReview));
    for mut issues in [ready, in_review, taken()] {
        let before = issues.clone();
        let state = issues.get(1).unwrap().state();
        assert_eq!(issues.set_state(1, state, false, 3), Ok(false));
        assert_eq!(issues, before, "no note, no stamp, no hold let go");
    }
}

/// Issue 1, *New*, taken by task `t1`.
fn taken() -> Issues {
    let mut issues = one_issue();
    let take = Change::Take {
        number: 1,
        by: crate::issues::Holder::Task {
            task: "t1".into(),
            run: "r1".into(),
        },
    };
    take.apply(&mut issues, 2).unwrap();
    issues
}

/// *In progress* and *In review* are the work's to bring: marked on an issue
/// free, closed or held, each is refused and changes nothing.
#[test]
fn a_person_marks_no_state_the_work_brings() {
    let mut closed = one_issue();
    closed.issues[0].put(State::Closed(ClosedAs::Done));
    for (mut issues, state) in [
        (one_issue(), OpenAs::InProgress),
        (one_issue(), OpenAs::InReview),
        (closed.clone(), OpenAs::InProgress),
        (closed, OpenAs::InReview),
        (taken(), OpenAs::InReview),
    ] {
        let before = issues.clone();
        let why = issues.set_state(1, State::Open(state), false, 3);
        assert!(
            why.unwrap_err().starts_with("Only work on it moves it to"),
            "{state:?}"
        );
        assert_eq!(issues, before);
    }
}

/// A file kept from when *In progress* was written: free, nobody is known to
/// have accepted it, so it reads *New* and no board starts it.
#[test]
fn a_free_issue_kept_as_in_progress_reads_new() {
    let kept = r#"{"number":1,"title":"a","open":true,"open_as":"in_progress"}"#;
    let issue: LocalIssue = serde_json::from_str(kept).unwrap();
    assert_eq!(issue.state(), State::Open(OpenAs::New));
    assert!(!issue.accepted());
}

/// An issue as the build before states kept it.
#[derive(serde::Deserialize)]
struct OlderIssue {
    #[serde(default = "crate::issues::open_by_default")]
    open: bool,
}

#[derive(serde::Deserialize)]
struct OlderIssues {
    issues: Vec<OlderIssue>,
}

#[test]
fn the_older_reader_reads_every_issue_open_as_meant() {
    let mut issues = one_issue();
    for title in ["two", "three"] {
        issues
            .create(
                Draft {
                    title: title.into(),
                    ..Draft::default()
                },
                1,
            )
            .unwrap();
    }
    issues.issues[0].put(State::Open(OpenAs::InReview));
    issues
        .set_state(2, State::Closed(ClosedAs::Dropped), false, 2)
        .unwrap();
    let bytes = serde_json::to_string(&issues).unwrap();
    let older: OlderIssues = serde_json::from_str(&bytes).unwrap();
    let open: Vec<bool> = older.issues.iter().map(|i| i.open).collect();
    assert_eq!(open, [true, false, true]);

    let mut plain = one_issue();
    plain.issues.push(LocalIssue {
        number: 2,
        open: false,
        ..plain.issues[0].clone()
    });
    let text = serde_json::to_string(&plain).unwrap();
    assert!(
        !text.contains("open_as") && !text.contains("closed_as"),
        "{text}"
    );
}

/// In review is out of a forge's reach; *Ready* is not, as a changed text
/// takes acceptance back.
#[test]
fn a_sync_that_changes_no_bit_keeps_the_state() {
    let mut issues = one_issue();
    issues.issues[0].put(State::Open(OpenAs::InReview));
    let title_only = said(&issues, "renamed there", true);
    issues.issues[0].apply(&title_only, "Forge", 3);
    assert_eq!(
        issues.get(1).unwrap().state(),
        State::Open(OpenAs::InReview)
    );

    issues
        .set_state(1, State::Closed(ClosedAs::Dropped), false, 4)
        .unwrap();
    let echo = said(&issues, "renamed there", false);
    issues.issues[0].apply(&echo, "Forge", 5);
    assert_eq!(
        issues.get(1).unwrap().state(),
        State::Closed(ClosedAs::Dropped)
    );
}

#[test]
fn a_forge_close_reads_done_and_a_reopen_new() {
    let mut issues = one_issue();
    issues
        .set_state(1, State::Open(OpenAs::Ready), false, 2)
        .unwrap();
    let closed = said(&issues, "one", false);
    issues.issues[0].apply(&closed, "Forge", 3);
    assert_eq!(
        issues.get(1).unwrap().state(),
        State::Closed(ClosedAs::Done)
    );
    assert_eq!(last_note(&issues), "Closed on Forge");

    issues
        .set_state(1, State::Closed(ClosedAs::Dropped), false, 4)
        .unwrap();
    let reopened = said(&issues, "one", true);
    issues.issues[0].apply(&reopened, "Forge", 5);
    assert_eq!(issues.get(1).unwrap().state(), State::Open(OpenAs::New));
    assert_eq!(last_note(&issues), "Reopened on Forge");
}

#[test]
fn every_state_is_listed_once_in_order_with_its_words() {
    let words: Vec<&str> = State::ALL.iter().map(|s| s.words()).collect();
    assert_eq!(
        words,
        [
            "New",
            "Ready",
            "In progress",
            "In review",
            "Done",
            "Dropped"
        ]
    );
    let open: Vec<bool> = State::ALL.iter().map(|s| s.open()).collect();
    assert_eq!(open, [true, true, true, true, false, false]);
}

fn enter_done(issues: &mut Issues, forge: Option<&str>) -> Result<Applied, String> {
    Change::BoardDone {
        number: 1,
        forge: forge.map(str::to_string),
        task: None,
    }
    .apply(issues, 5)
}

#[test]
fn entering_done_closes_an_issue_of_the_projects_own_tracker() {
    let mut issues = one_issue();
    // Marked Ready on its way there: entering Done is later and stands over it.
    issues
        .set_state(1, State::Open(OpenAs::Ready), false, 2)
        .unwrap();
    assert_eq!(enter_done(&mut issues, None), Ok(Applied::Named(1)));
    let issue = issues.get(1).unwrap();
    assert_eq!(
        (issue.state(), issue.updated),
        (State::Closed(ClosedAs::Done), 5)
    );
    assert_eq!(last_note(&issues), "Closed on entering Done");
}

#[test]
fn entering_done_puts_an_issue_kept_in_step_at_in_review() {
    let mut issues = one_issue();
    issues.sync_with(Some("Forge".into()));
    issues.find_mut(1).unwrap().link = Some(crate::issues::Link {
        connector: "Forge".into(),
        key: "1".into(),
        reference: "#1".into(),
        base: Snapshot::default(),
        conflict: None,
    });
    assert_eq!(
        enter_done(&mut issues, Some("Forge")),
        Ok(Applied::Named(1))
    );
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.state(), State::Open(OpenAs::InReview));
    assert!(issue.open(), "left open for the forge to close");
    assert_eq!(last_note(&issues), "Marked In review on entering Done");
    let notes = issue.notes.len();
    assert_eq!(
        enter_done(&mut issues, Some("Forge")),
        Ok(Applied::Already(1))
    );
    assert_eq!(
        issues.get(1).unwrap().notes.len(),
        notes,
        "nothing said twice"
    );
    // The forge's own close, at the next sync, brings Done.
    let closed = said(&issues, "one", false);
    issues.issues[0].apply(&closed, "Forge", 6);
    assert_eq!(
        issues.get(1).unwrap().state(),
        State::Closed(ClosedAs::Done)
    );
}

#[test]
fn entering_done_leaves_a_closed_issue_alone() {
    let mut issues = one_issue();
    // Dropped by a person while its entry was on its way to Done.
    issues
        .set_state(1, State::Closed(ClosedAs::Dropped), false, 2)
        .unwrap();
    let notes = issues.get(1).unwrap().notes.len();
    assert_eq!(enter_done(&mut issues, None), Ok(Applied::Already(1)));
    let issue = issues.get(1).unwrap();
    assert_eq!(
        (issue.state(), issue.updated),
        (State::Closed(ClosedAs::Dropped), 2)
    );
    assert_eq!(issue.notes.len(), notes);
    let mut none = Issues::default();
    assert_eq!(
        enter_done(&mut none, None),
        Ok(Applied::Already(1)),
        "a gone issue"
    );
}

#[test]
fn entering_done_closes_an_unpublished_issue_of_a_synced_project() {
    let mut issues = one_issue();
    issues.sync_with(Some("Forge".into()));
    assert_eq!(
        enter_done(&mut issues, Some("Forge")),
        Ok(Applied::Named(1))
    );
    assert_eq!(
        issues.get(1).unwrap().state(),
        State::Closed(ClosedAs::Done)
    );
}

#[test]
fn entering_done_for_a_forge_no_longer_in_step_closes() {
    let mut issues = one_issue();
    issues.sync_with(Some("Other".into()));
    assert_eq!(
        enter_done(&mut issues, Some("Forge")),
        Ok(Applied::Named(1))
    );
    assert_eq!(
        issues.get(1).unwrap().state(),
        State::Closed(ClosedAs::Done)
    );
}

/// The open states are the open ones of every state, in the same order; an
/// issue is in the open state named, or in any when none is.
#[test]
fn an_issue_is_in_the_open_state_named() {
    let open: Vec<State> = State::ALL.into_iter().filter(|s| s.open()).collect();
    assert_eq!(open, OpenAs::ALL.map(State::Open));
    let mut issues = one_issue();
    issues
        .set_state(1, State::Open(OpenAs::Ready), false, 2)
        .unwrap();
    let issue = issues.get(1).unwrap();
    assert!(issue.in_open_state(None));
    assert!(issue.in_open_state(Some(OpenAs::Ready)));
    assert!(!issue.in_open_state(Some(OpenAs::New)));
    issues
        .set_state(1, State::Closed(ClosedAs::Done), false, 3)
        .unwrap();
    assert!(!issues.get(1).unwrap().in_open_state(Some(OpenAs::Ready)));
}

#[test]
fn a_mark_that_lets_the_hold_go_is_refused_while_its_task_is_at_work() {
    use crate::task::work::Held;
    let at_work = Held::Task { at_work: true };
    let refused: Vec<&str> = State::ALL
        .into_iter()
        .filter(|state| state.refused(at_work).is_some())
        .map(State::words)
        .collect();
    assert_eq!(refused, ["New", "Ready", "Done", "Dropped"]);
    assert_eq!(
        State::Open(OpenAs::New).refused(at_work),
        Some("It is at work: Stop it first")
    );
    for held in [
        Held::Free,
        Held::Session(None),
        Held::Task { at_work: false },
    ] {
        assert!(State::ALL.into_iter().all(|s| s.refused(held).is_none()));
    }
}
