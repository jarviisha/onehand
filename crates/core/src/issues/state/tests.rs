use super::*;
use crate::issues::drive::{Applied, Change, Opened};
use crate::issues::{Draft, RunEnd, Snapshot};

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

fn accepted() -> Issues {
    let mut issues = one_issue();
    issues.accept(1, None, 2).unwrap();
    issues
}

fn first(issues: &Issues) -> &LocalIssue {
    issues.get(1).unwrap()
}

fn last_note(issues: &Issues) -> &str {
    first(issues).notes.last().unwrap().text.as_str()
}

fn said(issues: &Issues, title: &str, open: bool) -> Snapshot {
    Snapshot {
        title: title.into(),
        open,
        ..first(issues).snapshot()
    }
}

fn run() -> Holder {
    Holder::Task {
        task: "t1".into(),
        run: "r1".into(),
    }
}

fn pull(number: u64) -> PullRef {
    PullRef {
        number,
        url: format!("https://forge/pull/{number}"),
    }
}

/// Issue 1, its task's run ended done with `pull`.
fn delivered(mut issues: Issues, pull: Option<PullRef>) -> Issues {
    (Change::Take {
        number: 1,
        by: run(),
    })
    .apply(&mut issues, 3)
    .unwrap();
    Change::Report {
        number: 1,
        task: "t1".into(),
        run: "r1".into(),
        ended: RunEnd::Done { finishes: false },
        pull: pull.map(Into::into),
    }
    .apply(&mut issues, 4)
    .unwrap();
    issues
}

/// A file in step with *Forge*, issue 1 linked to it.
fn on_the_forge() -> Issues {
    let mut issues = one_issue();
    issues.sync_with(Some("Forge".into()));
    issues.find_mut(1).unwrap().link = Some(crate::issues::Link {
        connector: "Forge".into(),
        key: "1".into(),
        reference: "#1".into(),
        base: Snapshot::default(),
        conflict: None,
    });
    issues
}

/// Every word an older build kept, one it never kept among them: open or
/// closed as its bit says, accepted only as *Ready*; and written back, the
/// same again, with no word but that one.
#[test]
fn a_file_of_more_states_keeps_open_or_closed_and_acceptance() {
    for (kept, open, accepted) in [
        (r#""open":true"#, true, false),
        (r#""open":true,"open_as":"new""#, true, false),
        (r#""open":true,"open_as":"ready""#, true, true),
        (r#""open":true,"open_as":"in_progress""#, true, false),
        (r#""open":true,"open_as":"in_review""#, true, false),
        (r#""open":true,"open_as":"else""#, true, false),
        (r#""open":true,"open_as":null"#, true, false),
        (r#""open":false"#, false, false),
        (r#""open":false,"closed_as":"done""#, false, false),
        (r#""open":false,"closed_as":"dropped""#, false, false),
    ] {
        let read: LocalIssue =
            serde_json::from_str(&format!(r#"{{"number":1,"title":"a",{kept}}}"#)).unwrap();
        assert_eq!((read.open(), read.accepted()), (open, accepted), "{kept}");
        assert_eq!(read.finished(), None);
        let written = serde_json::to_string(&read).unwrap();
        assert_eq!(
            written.contains(r#""open_as":"ready""#),
            accepted,
            "{written}"
        );
        assert_eq!(written.contains("open_as"), accepted, "{written}");
        assert!(!written.contains("closed_as"), "{written}");
        let again: LocalIssue = serde_json::from_str(&written).unwrap();
        assert_eq!((again.open(), again.accepted()), (open, accepted));
    }
}

#[test]
fn closing_and_reopening_say_who_and_take_every_earlier_word_back() {
    let mut issues = delivered(one_issue(), Some(pull(4)));
    assert!(first(&issues).finished().is_some());
    assert_eq!(issues.set_open(1, false, false, 5), Ok(true));
    assert_eq!(last_note(&issues), "Closed by you");
    assert_eq!((first(&issues).open(), first(&issues).updated), (false, 5));
    assert_eq!(first(&issues).finished(), None);
    assert_eq!(issues.set_open(1, true, false, 6), Ok(true));
    assert_eq!(last_note(&issues), "Reopened");

    let mut issues = accepted();
    issues.set_open(1, false, false, 5).unwrap();
    issues.set_open(1, true, false, 6).unwrap();
    assert!(!first(&issues).accepted());
    assert_eq!(first(&issues).not_accepted(), Some("Queue to run"));
    assert!(issues.set_open(99, true, false, 9).is_err());
}

#[test]
fn turning_it_to_the_side_it_is_on_changes_nothing() {
    let mut held = accepted();
    held.take(1, run(), 3).unwrap();
    for mut issues in [accepted(), held, delivered(one_issue(), None)] {
        let before = issues.clone();
        assert_eq!(issues.set_open(1, true, false, 8), Ok(false));
        assert_eq!(issues, before, "no note, no stamp, no hold let go");
    }
}

/// The forge's close and reopen say so, and neither leaves an acceptance or
/// a result behind; its hold stays, since its work may still run.
#[test]
fn a_forges_close_and_reopen_take_the_result_and_the_acceptance() {
    let mut issues = delivered(on_the_forge(), Some(pull(4)));
    let closed = said(&issues, "one", false);
    issues.issues[0].apply(&closed, "Forge", 5);
    assert_eq!(last_note(&issues), "Closed on Forge");
    assert_eq!(first(&issues).finished(), None);
    let reopened = said(&issues, "one", true);
    issues.issues[0].apply(&reopened, "Forge", 6);
    assert_eq!(last_note(&issues), "Reopened on Forge");
    assert_eq!(first(&issues).finished(), None);

    let mut held = accepted();
    held.take(1, run(), 3).unwrap();
    let closed = said(&held, "one", false);
    held.issues[0].apply(&closed, "Forge", 4);
    assert!(first(&held).held().is_some());
    assert!(!first(&held).accepted_once_free());
}

#[test]
fn a_sync_that_leaves_the_bit_leaves_the_result() {
    let mut issues = delivered(on_the_forge(), Some(pull(4)));
    let before = first(&issues).finished().cloned();
    let renamed = said(&issues, "renamed there", true);
    issues.issues[0].apply(&renamed, "Forge", 5);
    assert_eq!(first(&issues).finished(), before.as_ref());
}

fn enter_done(
    issues: &mut Issues,
    forge: Option<&str>,
    pull: Option<PullRef>,
) -> Result<Applied, String> {
    Change::BoardDone {
        number: 1,
        forge: forge.map(str::to_string),
        by: Some(run()),
        opened: pull.map_or(Opened::None, |pull| Opened::Named(pull.into())),
    }
    .apply(issues, 5)
}

/// With no pull request to wait for, entering Done closes: one of the
/// project's own tracker, one never published and one linked to a forge the
/// file is no longer in step with.
#[test]
fn entering_done_closes_an_issue_no_forge_closes() {
    let mut unpublished = one_issue();
    unpublished.sync_with(Some("Forge".into()));
    let mut elsewhere = on_the_forge();
    elsewhere.sync_with(Some("Other".into()));
    for mut issues in [
        accepted(),
        unpublished,
        elsewhere,
        delivered(one_issue(), None),
    ] {
        assert_eq!(
            enter_done(&mut issues, Some("Forge"), None),
            Ok(Applied::Named(1))
        );
        assert!(!first(&issues).open());
        assert_eq!(first(&issues).updated, 5);
        assert_eq!(first(&issues).finished(), None);
        assert_eq!(last_note(&issues), "Closed by the board, on entering Done");
    }
}

/// With a pull request, entering Done asks for the close and the merge is to
/// make it: whether its run's end was told already or this brings it.
#[test]
fn entering_done_with_a_pull_request_waits_for_the_merge() {
    let mut held = one_issue();
    held.take(1, run(), 3).unwrap();
    for (mut issues, brought) in [
        (delivered(one_issue(), Some(pull(4))), None),
        (held, Some(pull(4))),
    ] {
        assert_eq!(
            enter_done(&mut issues, None, brought),
            Ok(Applied::Named(1))
        );
        let issue = first(&issues);
        assert!(issue.open());
        assert_eq!(issue.held(), None);
        assert_eq!(
            issue.finished(),
            Some(&Finished {
                by: run(),
                pull: Some(pull(4)),
                close_on_merge: true,
            })
        );
        assert_eq!(last_note(&issues), "Entered Done on the board");
        let before = issues.clone();
        assert_eq!(enter_done(&mut issues, None, None), Ok(Applied::Already(1)));
        assert_eq!(issues, before, "nothing said twice");
    }
}

/// A pull request nobody read back is waited for as one read is.
#[test]
fn entering_done_waits_for_a_pull_request_not_read_back() {
    let mut issues = one_issue();
    issues.take(1, run(), 3).unwrap();
    let done = Change::BoardDone {
        number: 1,
        forge: None,
        by: Some(run()),
        opened: Opened::Unread,
    };
    assert_eq!(done.apply(&mut issues, 5), Ok(Applied::Named(1)));
    let issue = first(&issues);
    assert!(issue.open());
    let finished = issue.finished().unwrap();
    assert_eq!((&finished.pull, finished.close_on_merge), (&None, true));
}

/// Free with no result, as an older build left it or as newer work handed on
/// does, an issue whose entry's run opened a pull request is neither closed
/// nor given that pull request back.
#[test]
fn entering_done_takes_up_no_pull_request_the_issue_does_not_stand_on() {
    let mut superseded = delivered(one_issue(), Some(pull(4)));
    let by = Holder::Starting { start: "a".into() };
    superseded.take(1, by, 5).unwrap();
    let named = Change::NameStart {
        number: 1,
        start: "a".into(),
        conversation: "c1".into(),
    };
    named.apply(&mut superseded, 5).unwrap();
    superseded.release(1, false, 5).unwrap();
    for mut issues in [superseded, one_issue()] {
        enter_done(&mut issues, None, Some(pull(4))).unwrap();
        assert!(first(&issues).open());
        assert_eq!(first(&issues).finished(), None);
    }
}

/// Asked to be worked again, an issue keeps its result and no merge closes
/// it, even where the asking itself is then refused.
#[test]
fn an_issue_asked_to_be_worked_again_is_kept_open() {
    let mut issues = delivered(one_issue(), Some(pull(4)));
    enter_done(&mut issues, None, None).unwrap();
    assert!(first(&issues).finished().unwrap().close_on_merge);
    let asked = Change::KeepOpen { number: 1 };
    assert_eq!(asked.clone().apply(&mut issues, 6), Ok(Applied::Named(1)));
    let finished = first(&issues).finished().unwrap();
    assert_eq!(
        (&finished.pull, finished.close_on_merge),
        (&Some(pull(4)), false)
    );
    assert_eq!(asked.apply(&mut issues, 7), Ok(Applied::Already(1)));
}

/// One the forge closes is left open for it, whatever its board and its pull
/// request say.
#[test]
fn entering_done_leaves_an_issue_the_forge_closes_open() {
    for with in [None, Some(pull(4))] {
        let mut issues = delivered(on_the_forge(), with.clone());
        let before = issues.clone();
        assert_eq!(
            enter_done(&mut issues, Some("Forge"), None),
            Ok(Applied::Already(1))
        );
        assert_eq!(issues, before);
        assert!(first(&issues).open());
        assert!(!first(&issues).finished().unwrap().close_on_merge);
    }
}

#[test]
fn entering_done_leaves_a_closed_issue_alone() {
    let mut issues = one_issue();
    // Closed by a person while its entry was on its way to Done.
    issues.set_open(1, false, false, 2).unwrap();
    let before = issues.clone();
    assert_eq!(enter_done(&mut issues, None, None), Ok(Applied::Already(1)));
    assert_eq!(issues, before);
    let mut none = Issues::default();
    assert_eq!(
        enter_done(&mut none, None, None),
        Ok(Applied::Already(1)),
        "a gone issue"
    );
}

/// Each way an issue closes is told apart in its history.
#[test]
fn each_way_to_close_leaves_its_own_words() {
    let mut by_you = one_issue();
    by_you.set_open(1, false, false, 5).unwrap();
    let mut by_board = one_issue();
    enter_done(&mut by_board, None, None).unwrap();
    let mut by_forge = on_the_forge();
    let closed = said(&by_forge, "one", false);
    by_forge.issues[0].apply(&closed, "Forge", 5);
    let mut by_task = one_issue();
    by_task.take(1, run(), 3).unwrap();
    by_task.report(1, ("t1", "r1"), RunEnd::Done { finishes: true }, None, 5);
    let words = [&by_you, &by_board, &by_forge, &by_task].map(|issues| {
        assert!(!first(issues).open());
        last_note(issues)
    });
    assert_eq!(
        words,
        [
            "Closed by you",
            "Closed by the board, on entering Done",
            "Closed on Forge",
            "Closed: task t1 (run r1) succeeded",
        ]
    );
}
