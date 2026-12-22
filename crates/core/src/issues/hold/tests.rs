use super::*;
use crate::issues::drive::{write_blocking, Applied, Change, Opened};
use crate::issues::standing::Standing;
use crate::issues::Draft;

const AT_WORK: &str = "It is at work: Stop it first";

/// How the issue a test starts from stands.
#[derive(Clone, Copy, PartialEq)]
enum At {
    New,
    Accepted,
    Closed,
}

fn one_issue(at: At) -> Issues {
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
    match at {
        At::New => {}
        At::Accepted => issues.find_mut(1).unwrap().accepted = true,
        At::Closed => issues.find_mut(1).unwrap().open = false,
    }
    issues
}

fn first(issues: &Issues) -> &LocalIssue {
    issues.get(1).unwrap()
}

fn task(task: &str, run: &str) -> Holder {
    Holder::Task {
        task: task.into(),
        run: run.into(),
    }
}

fn take(issues: &mut Issues, by: Holder, at: u64) -> Result<Applied, String> {
    Change::Take { number: 1, by }.apply(issues, at)
}

fn report(issues: &mut Issues, run: &str, ended: RunEnd) -> Result<Applied, String> {
    Change::Report {
        number: 1,
        task: "t1".into(),
        run: run.into(),
        ended,
        pull: None,
    }
    .apply(issues, 9)
}

fn release(issues: &mut Issues, task: Option<&str>, at_work: bool) -> Result<Applied, String> {
    match task {
        Some(task) => Change::GiveBack {
            number: 1,
            task: task.into(),
            ran: false,
        },
        None => Change::Release {
            number: 1,
            seen: holder(issues).cloned(),
            at_work,
        },
    }
    .apply(issues, 9)
}

fn holder(issues: &Issues) -> Option<&Holder> {
    issues.get(1).unwrap().held().map(|hold| &hold.by)
}

/// What `by` delivered with `pull`, its merge closing nothing.
fn result(by: Holder, pull: Option<PullRef>) -> Finished {
    Finished {
        by,
        pull,
        close_on_merge: false,
    }
}

fn pull(number: u64) -> PullRef {
    PullRef {
        number,
        url: format!("https://forge/pull/{number}"),
    }
}

fn report_with(issues: &mut Issues, by: (&str, &str), finishes: bool, pull: Option<PullRef>) {
    Change::Report {
        number: 1,
        task: by.0.into(),
        run: by.1.into(),
        ended: RunEnd::Done { finishes },
        pull: pull.map(Into::into),
    }
    .apply(issues, 9)
    .unwrap();
}

fn last_note(issues: &Issues) -> &str {
    issues.get(1).unwrap().notes.last().unwrap().text.as_str()
}

fn held_ready() -> Issues {
    let mut issues = one_issue(At::Accepted);
    take(&mut issues, task("t1", "r1"), 2).unwrap();
    issues
}

#[test]
fn a_take_on_a_free_accepted_issue_holds_it() {
    let mut issues = one_issue(At::Accepted);
    assert_eq!(
        take(&mut issues, task("t1", "r1"), 2),
        Ok(Applied::Named(1))
    );
    let issue = issues.get(1).unwrap();
    assert_eq!(
        issue.held(),
        Some(&Hold {
            by: task("t1", "r1"),
            since: 2
        })
    );
    assert!(issue.open());
    assert!(!issue.accepted(), "held");
    assert_eq!(last_note(&issues), "Taken by task t1 (run r1)");
    assert_eq!(
        take(&mut issues, task("t1", "r1"), 3),
        Ok(Applied::Already(1)),
        "held exactly so"
    );
}

#[test]
fn a_take_by_other_work_is_refused_and_changes_nothing() {
    let mut issues = held_ready();
    let before = issues.clone();
    assert_eq!(
        take(&mut issues, task("t2", "r9"), 3),
        Err("#1 is being worked by another task".to_string())
    );
    assert_eq!(
        take(&mut issues, Holder::Session { conversation: None }, 3),
        Err("#1 is being worked by another task".to_string())
    );
    assert_eq!(issues, before);
    let mut by_session = one_issue(At::New);
    take(&mut by_session, Holder::Session { conversation: None }, 2).unwrap();
    assert_eq!(last_note(&by_session), "Taken by a session");
    assert_eq!(
        take(&mut by_session, task("t2", "r9"), 3),
        Err("#1 is being worked by a session".to_string())
    );
}

/// A session holding by no name is a run taken over before its agent named
/// one: no other session is it.
#[test]
fn a_named_session_never_takes_over_an_unnamed_hold() {
    let mut issues = one_issue(At::New);
    let unnamed = Holder::Session { conversation: None };
    take(&mut issues, unnamed.clone(), 2).unwrap();
    let named = Holder::Session {
        conversation: Some("c1".into()),
    };
    assert_eq!(
        take(&mut issues, named, 3),
        Err("#1 is being worked by a session".to_string())
    );
    assert_eq!(holder(&issues), Some(&unnamed));
}

#[test]
fn a_session_take_on_a_hold_of_another_named_conversation_is_refused() {
    let mut issues = one_issue(At::New);
    let named = |c: &str| Holder::Session {
        conversation: Some(c.into()),
    };
    take(&mut issues, named("c1"), 2).unwrap();
    let before = issues.clone();
    let refused = Err("#1 is being worked by a session".to_string());
    assert_eq!(take(&mut issues, named("c2"), 3), refused);
    assert_eq!(
        take(&mut issues, Holder::Session { conversation: None }, 3),
        refused,
        "a session not named yet is another"
    );
    assert_eq!(issues, before);
    assert_eq!(take(&mut issues, named("c1"), 4), Ok(Applied::Already(1)));
}

#[test]
fn a_take_by_the_same_task_replaces_its_run() {
    let mut issues = held_ready();
    assert_eq!(
        take(&mut issues, task("t1", "r2"), 4),
        Ok(Applied::Named(1))
    );
    assert_eq!(holder(&issues), Some(&task("t1", "r2")));
    assert!(first(&issues).held().is_some());
}

#[test]
fn a_take_on_a_closed_issue_is_refused() {
    let mut issues = one_issue(At::Closed);
    assert_eq!(
        take(&mut issues, task("t1", "r1"), 2),
        Err("#1 is closed".to_string())
    );
    assert_eq!(holder(&issues), None);
}

#[test]
fn a_report_of_the_holding_run_done_lets_go_and_keeps_its_result() {
    let mut issues = held_ready();
    assert_eq!(
        report(&mut issues, "r1", RunEnd::Done { finishes: false }),
        Ok(Applied::Named(1))
    );
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.held(), None);
    assert!(issue.open());
    assert_eq!(issue.finished(), Some(&result(task("t1", "r1"), None)));
    assert_eq!(issue.current(), Some(&task("t1", "r1")));
    assert_eq!(last_note(&issues), "Task t1 (run r1) ended done");
}

#[test]
fn a_report_that_kept_the_hold_leaves_the_state() {
    let mut issues = held_ready();
    assert_eq!(
        report(&mut issues, "r1", RunEnd::Kept),
        Ok(Applied::Named(1))
    );
    assert_eq!(holder(&issues), Some(&task("t1", "r1")));
    assert!(first(&issues).held().is_some());
    assert_eq!(last_note(&issues), "Task t1 (run r1) ended unfinished");
}

#[test]
fn a_report_of_an_older_run_is_stale_and_writes_nothing() {
    let path = std::env::temp_dir().join(format!(
        "onehand-issues-hold-stale-{}.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    crate::issues::save_blocking(&path, &held_ready()).unwrap();
    let before = std::fs::read(&path).unwrap();
    let older = Change::Report {
        number: 1,
        task: "t1".into(),
        run: "r0".into(),
        ended: RunEnd::Done { finishes: false },
        pull: None,
    };
    let (_, applied) = write_blocking(&path, older, 9).unwrap();
    assert_eq!(applied, Applied::Stale(1));
    assert!(!applied.wrote());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_report_taken_over_passes_the_hold_to_the_session() {
    let mut issues = held_ready();
    let ended = RunEnd::TakenOver {
        conversation: Some("c1".into()),
    };
    assert_eq!(report(&mut issues, "r1", ended), Ok(Applied::Named(1)));
    assert_eq!(
        holder(&issues),
        Some(&Holder::Session {
            conversation: Some("c1".into())
        })
    );
    assert!(first(&issues).held().is_some());
    assert_eq!(
        last_note(&issues),
        "Task t1 (run r1) taken over by a session"
    );
}

#[test]
fn a_report_with_a_pull_request_notes_its_number_and_address() {
    let mut issues = held_ready();
    report_with(&mut issues, ("t1", "r1"), false, Some(pull(42)));
    assert_eq!(
        last_note(&issues),
        "Task t1 (run r1) ended done, pull request #42 https://forge/pull/42"
    );
}

#[test]
fn a_persons_release_is_refused_while_at_work_and_goes_through_at_rest() {
    let mut issues = held_ready();
    let before = issues.clone();
    assert_eq!(release(&mut issues, None, true), Err(AT_WORK.to_string()));
    assert_eq!(issues, before);
    assert_eq!(release(&mut issues, None, false), Ok(Applied::Named(1)));
    assert_eq!(holder(&issues), None);
    assert_eq!(last_note(&issues), "Handed on from task t1");
    assert_eq!(
        release(&mut issues, None, false),
        Ok(Applied::Already(1)),
        "free"
    );
    // A session at work refuses too, in its own words.
    take(&mut issues, Holder::Session { conversation: None }, 10).unwrap();
    assert_eq!(
        release(&mut issues, None, true),
        Err("Its session is still working".to_string())
    );
    assert_eq!(release(&mut issues, None, false), Ok(Applied::Named(1)));
    assert_eq!(last_note(&issues), "Handed on from a session");
}

#[test]
fn a_guarded_release_lets_go_only_its_own_task() {
    let mut issues = held_ready();
    assert_eq!(
        release(&mut issues, Some("t2"), false),
        Ok(Applied::Stale(1))
    );
    assert_eq!(holder(&issues), Some(&task("t1", "r1")));
    let notes = issues.get(1).unwrap().notes.len();
    assert_eq!(
        release(&mut issues, Some("t1"), true),
        Ok(Applied::Named(1))
    );
    assert_eq!(holder(&issues), None);
    assert_eq!(issues.get(1).unwrap().notes.len(), notes, "silently");
}

#[test]
fn a_guarded_release_of_a_free_issue_is_already_and_of_a_missing_one_stale() {
    let mut issues = one_issue(At::Accepted);
    assert_eq!(
        release(&mut issues, Some("t1"), false),
        Ok(Applied::Already(1))
    );
    let missing = Change::GiveBack {
        number: 9,
        task: "t1".into(),
        ran: true,
    };
    assert_eq!(missing.apply(&mut issues, 9), Ok(Applied::Stale(9)));
}

/// Handed on, then queued again by a person: the run's late report, which
/// may have been to close it, is stale and changes nothing.
#[test]
fn a_late_report_of_a_run_handed_on_is_stale_whatever_it_would_do() {
    for ended in [RunEnd::Done { finishes: false }, FINISHES, RunEnd::Kept] {
        let mut issues = held_ready();
        release(&mut issues, None, false).unwrap();
        accept(&mut issues, "one", "").unwrap();
        let before = issues.clone();
        assert_eq!(report(&mut issues, "r1", ended), Ok(Applied::Stale(1)));
        assert_eq!(issues, before);
        assert!(first(&issues).accepted());
    }
}

#[test]
fn closing_lets_the_hold_go_once_its_task_rests() {
    let mut issues = held_ready();
    let close = |at_work| Change::SetOpen {
        number: 1,
        open: false,
        seen: Some(task("t1", "r1")),
        at_work,
    };
    assert_eq!(close(true).apply(&mut issues, 4), Err(AT_WORK.to_string()));
    assert_eq!(holder(&issues), Some(&task("t1", "r1")));
    close(false).apply(&mut issues, 4).unwrap();
    assert_eq!(holder(&issues), None);
    assert_eq!(last_note(&issues), "Closed by you, handed on from task t1");
    assert_eq!(report(&mut issues, "r1", FINISHES), Ok(Applied::Stale(1)));
}

#[test]
fn entering_done_lets_its_own_task_go_and_leaves_other_work_alone() {
    let done = |id: &str, run: &str| Change::BoardDone {
        number: 1,
        forge: None,
        by: Some(task(id, run)),
        opened: Opened::None,
    };
    let mut issues = held_ready();
    let before = issues.clone();
    // Another task's, and a later run of the same one.
    for (id, run) in [("t2", "r1"), ("t1", "r0")] {
        assert_eq!(done(id, run).apply(&mut issues, 5), Ok(Applied::Already(1)));
        assert_eq!(issues, before);
    }
    assert_eq!(
        done("t1", "r1").apply(&mut issues, 5),
        Ok(Applied::Named(1))
    );
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.held(), None);
    assert!(!issue.open());
}

#[test]
fn an_older_reader_reads_a_held_issue_rightly() {
    #[derive(serde::Deserialize)]
    struct Older {
        number: u64,
        open: bool,
    }
    let issues = held_ready();
    let written = serde_json::to_string(issues.get(1).unwrap()).unwrap();
    assert!(written.contains(r#""held":{"by":{"kind":"task","task":"t1","run":"r1"}"#));
    let older: Older = serde_json::from_str(&written).unwrap();
    assert_eq!((older.number, older.open), (1, true));
    let free = serde_json::to_string(one_issue(At::New).get(1).unwrap()).unwrap();
    assert!(!free.contains("held"), "a free issue is written as before");
}

const FINISHES: RunEnd = RunEnd::Done { finishes: true };

/// Issue #1 linked to the forge named `forge`.
fn linked(issues: &mut Issues, forge: &str) {
    issues.find_mut(1).unwrap().link = Some(crate::issues::Link {
        connector: forge.into(),
        key: "1".into(),
        reference: "#1".into(),
        base: Default::default(),
        conflict: None,
    });
}

#[test]
fn a_done_report_of_a_task_that_finishes_closes_the_issue() {
    let mut issues = held_ready();
    assert_eq!(report(&mut issues, "r1", FINISHES), Ok(Applied::Named(1)));
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.held(), None);
    assert!(!issue.open());
    assert_eq!(last_note(&issues), "Closed: task t1 (run r1) succeeded");
}

/// One the forge it is kept in step with closes is left open for it, ticked
/// or not, its result kept until the forge's close takes it.
#[test]
fn a_task_that_finishes_leaves_an_issue_the_forge_closes_open() {
    let mut issues = one_issue(At::Accepted);
    issues.sync_with(Some("Forge".into()));
    linked(&mut issues, "Forge");
    take(&mut issues, task("t1", "r1"), 2).unwrap();
    assert_eq!(report(&mut issues, "r1", FINISHES), Ok(Applied::Named(1)));
    let issue = first(&issues);
    assert_eq!(issue.held(), None);
    assert!(issue.open());
    assert!(issue.finished().is_some());
    assert_eq!(last_note(&issues), "Task t1 (run r1) ended done");
    let closed = crate::issues::Snapshot {
        open: false,
        ..first(&issues).snapshot()
    };
    issues.issues[0].apply(&closed, "Forge", 10);
    assert!(!first(&issues).open());
    assert_eq!(first(&issues).finished(), None);
}

/// With a pull request, the tick waits for its merge: the issue stays open
/// and the result keeps the asking.
#[test]
fn a_task_that_finishes_with_a_pull_request_leaves_the_issue_open_for_its_merge() {
    for finishes in [true, false] {
        let mut issues = held_ready();
        report_with(&mut issues, ("t1", "r1"), finishes, Some(pull(4)));
        let issue = first(&issues);
        assert!(issue.open());
        assert_eq!(
            issue.finished(),
            Some(&Finished {
                close_on_merge: finishes,
                ..result(task("t1", "r1"), Some(pull(4)))
            })
        );
    }
}

/// A task's next column, or its Retry, is the same work: a run of it that
/// opened no pull request still stands by the one before, whose merge closes
/// the issue only if that run asks again.
#[test]
fn a_result_outlives_its_own_tasks_next_run() {
    for asks in [true, false] {
        let mut same = delivered();
        take(&mut same, task("t1", "r2"), 10).unwrap();
        let began = Change::Began {
            number: 1,
            by: task("t1", "r2"),
        };
        assert_eq!(began.apply(&mut same, 10), Ok(Applied::Already(1)));
        assert!(!first(&same).finished().unwrap().close_on_merge);
        report_with(&mut same, ("t1", "r2"), asks, None);
        assert_eq!(
            first(&same).finished(),
            Some(&Finished {
                close_on_merge: asks,
                ..result(task("t1", "r2"), Some(pull(4)))
            })
        );
        // A later pull request takes its place.
        take(&mut same, task("t1", "r3"), 11).unwrap();
        report_with(&mut same, ("t1", "r3"), false, Some(pull(5)));
        assert_eq!(first(&same).finished().unwrap().pull, Some(pull(5)));
    }
}

/// Issue 1 free, standing on pull request 4, whose merge is to close it.
fn delivered() -> Issues {
    let mut issues = held_ready();
    report_with(&mut issues, ("t1", "r1"), true, Some(pull(4)));
    assert!(first(&issues).finished().unwrap().close_on_merge);
    issues
}

/// Nothing short of work that began takes what was delivered before it, and
/// everything on the way there takes its right to close the issue.
#[test]
fn a_start_on_its_way_keeps_the_result_and_not_its_closing() {
    let kept = Some(result(task("t1", "r1"), Some(pull(4))));
    let mut queued = delivered();
    accept(&mut queued, "one", "").unwrap();
    assert_eq!(first(&queued).finished(), kept.as_ref());
    for other in [task("t2", "r1"), starting("a")] {
        let mut issues = queued.clone();
        take(&mut issues, other.clone(), 10).unwrap();
        assert_eq!(first(&issues).current(), Some(&other));
        assert_eq!(first(&issues).finished(), kept.as_ref(), "{other:?}");
        // Another's beginning is no word of this one's.
        let late = Change::Began {
            number: 1,
            by: task("t3", "r1"),
        };
        assert_eq!(late.apply(&mut issues, 10), Ok(Applied::Stale(1)));
        // Given back, or its failed start handed on.
        let mut handed_on = issues.clone();
        release(&mut handed_on, None, false).unwrap();
        assert_eq!(first(&handed_on).finished(), kept.as_ref());
        release(&mut issues, Some("t2"), false).unwrap();
        give_back_start(&mut issues, "a").unwrap();
        assert_eq!(first(&issues).held(), None);
        assert_eq!(first(&issues).finished(), kept.as_ref());
    }
}

/// Work that began, whoever does it, makes what was delivered history, and a
/// run of no pull request never takes another task's for its own.
#[test]
fn work_that_began_makes_the_result_history() {
    let mut task_began = delivered();
    take(&mut task_began, task("t2", "r1"), 10).unwrap();
    let mut told_late = task_began.clone();
    let began = Change::Began {
        number: 1,
        by: task("t2", "r1"),
    };
    assert_eq!(began.apply(&mut task_began, 10), Ok(Applied::Named(1)));
    assert_eq!(first(&task_began).finished(), None);
    // Its beginning never written, its end says it all the same.
    report_with(&mut told_late, ("t2", "r1"), false, None);
    assert_eq!(
        first(&told_late).finished(),
        Some(&result(task("t2", "r1"), None))
    );
    let mut session = delivered();
    take(&mut session, starting("a"), 10).unwrap();
    let named = Change::NameStart {
        number: 1,
        start: "a".into(),
        conversation: "c1".into(),
    };
    assert_eq!(named.apply(&mut session, 10), Ok(Applied::Named(1)));
    assert_eq!(first(&session).finished(), None);
    let mut taken_over = delivered();
    take(&mut taken_over, task("t1", "r2"), 10).unwrap();
    let conversation = Some("c1".to_string());
    report(&mut taken_over, "r2", RunEnd::TakenOver { conversation }).unwrap();
    assert_eq!(first(&taken_over).finished(), None);
}

/// Put in Done while held by a run that never began, the issue waits on the
/// pull request delivered before it, and is not closed as having none.
#[test]
fn done_after_a_failed_start_stands_on_the_earlier_result() {
    let mut issues = delivered();
    take(&mut issues, task("t2", "r1"), 10).unwrap();
    let done = Change::BoardDone {
        number: 1,
        forge: None,
        by: Some(task("t2", "r1")),
        opened: Opened::None,
    };
    assert_eq!(done.apply(&mut issues, 11), Ok(Applied::Named(1)));
    let issue = first(&issues);
    assert!(issue.open());
    assert_eq!(issue.held(), None);
    assert_eq!(issue.finished().unwrap().pull, Some(pull(4)));
}

/// The forge closed the issue while its run worked: the run's end frees it
/// and keeps no result, so reopened, nothing of that run closes it.
#[test]
fn a_run_done_on_an_issue_closed_meanwhile_keeps_no_result() {
    let mut issues = held_ready();
    let turned = |issues: &mut Issues, open| {
        let said = crate::issues::Snapshot {
            open,
            ..first(issues).snapshot()
        };
        issues.issues[0].apply(&said, "Forge", 5);
    };
    turned(&mut issues, false);
    report_with(&mut issues, ("t1", "r1"), true, Some(pull(4)));
    assert_eq!(first(&issues).held(), None);
    assert_eq!(first(&issues).finished(), None);
    turned(&mut issues, true);
    assert!(first(&issues).open());
    assert_eq!(first(&issues).finished(), None);
}

#[test]
fn a_result_reads_back_as_written_and_is_left_out_while_there_is_none() {
    let mut issues = held_ready();
    assert!(!serde_json::to_string(&issues).unwrap().contains("finished"));
    report_with(&mut issues, ("t1", "r1"), false, None);
    let written = serde_json::to_string(&issues).unwrap();
    assert!(
        written.contains(r#""finished":{"by":{"kind":"task","task":"t1","run":"r1"}}"#),
        "{written}"
    );
    take(&mut issues, task("t1", "r2"), 10).unwrap();
    report_with(&mut issues, ("t1", "r2"), true, Some(pull(4)));
    let written = serde_json::to_string(&issues).unwrap();
    assert_eq!(serde_json::from_str::<Issues>(&written).unwrap(), issues);
}

/// A synced project's issue never published, or one linked to a forge the
/// file is no longer in step with, has no forge's close to wait for.
#[test]
fn a_task_that_finishes_closes_an_issue_no_forge_closes() {
    let mut unpublished = one_issue(At::Accepted);
    unpublished.sync_with(Some("Forge".into()));
    let mut elsewhere = one_issue(At::Accepted);
    elsewhere.sync_with(Some("Other".into()));
    linked(&mut elsewhere, "Forge");
    for mut issues in [unpublished, elsewhere] {
        take(&mut issues, task("t1", "r1"), 2).unwrap();
        assert_eq!(report(&mut issues, "r1", FINISHES), Ok(Applied::Named(1)));
        assert!(!first(&issues).open());
    }
}

/// The issue says it closes itself only when a forge will close it.
#[test]
fn an_issue_closes_itself_when_the_forge_its_file_is_in_step_with_links_it() {
    let mut issues = one_issue(At::Accepted);
    assert!(!crate::issues::closes_itself(&issues, 1));
    issues.sync_with(Some("Forge".into()));
    assert!(!crate::issues::closes_itself(&issues, 1), "unpublished");
    linked(&mut issues, "Forge");
    assert!(crate::issues::closes_itself(&issues, 1));
    assert!(!crate::issues::closes_itself(&issues, 9), "gone");
}

#[test]
fn a_kept_report_of_a_task_that_finishes_leaves_the_hold_and_the_state() {
    let mut issues = held_ready();
    assert_eq!(
        report(&mut issues, "r1", RunEnd::Kept),
        Ok(Applied::Named(1))
    );
    assert_eq!(holder(&issues), Some(&task("t1", "r1")));
    assert!(first(&issues).held().is_some());
}

fn accept(issues: &mut Issues, title: &str, body: &str) -> Result<Applied, String> {
    Change::Accept {
        number: 1,
        seen: Some((title.into(), body.into())),
    }
    .apply(issues, 5)
}

fn admit(issues: &mut Issues, by: Holder, if_accepted: bool) -> Result<Applied, String> {
    Change::Admit {
        number: 1,
        by,
        if_accepted,
    }
    .apply(issues, 6)
}

/// What a forge says of issue 1 changed to `title` and `body`, labels `labels`.
fn synced(issues: &mut Issues, title: &str, body: &str, labels: &[&str]) {
    let issue = issues.find_mut(1).unwrap();
    let mut said = issue.snapshot();
    said.title = title.into();
    said.body = body.into();
    said.labels = labels.iter().map(|l| l.to_string()).collect();
    issue.apply(&said, "github", 8);
}

#[test]
fn accepting_takes_an_issue_as_it_was_seen() {
    let mut issues = one_issue(At::New);
    assert_eq!(
        accept(&mut issues, "two", ""),
        Err("changed since you queued it".into())
    );
    assert!(!first(&issues).accepted());
    // Surrounding space and line endings are no change.
    assert_eq!(accept(&mut issues, " one\r\n", ""), Ok(Applied::Named(1)));
    assert!(first(&issues).accepted());
    let notes = issues.get(1).unwrap().notes.len();
    assert_eq!(accept(&mut issues, "one", ""), Ok(Applied::Already(1)));
    assert_eq!(issues.get(1).unwrap().notes.len(), notes, "no second note");
}

#[test]
fn accepting_an_issue_a_session_holds_is_refused_and_keeps_the_hold() {
    let mut issues = one_issue(At::New);
    let session = Holder::Session {
        conversation: Some("c1".into()),
    };
    take(&mut issues, session.clone(), 2).unwrap();
    assert_eq!(accept(&mut issues, "one", ""), Err("being worked".into()));
    assert_eq!(holder(&issues), Some(&session));
    // A task's hold took it to run, as a board's start landing before its
    // queue's accept does: nothing left to accept.
    let mut issues = one_issue(At::Accepted);
    take(&mut issues, task("t1", "r1"), 2).unwrap();
    assert_eq!(accept(&mut issues, "one", ""), Ok(Applied::Already(1)));
    assert_eq!(holder(&issues), Some(&task("t1", "r1")));
}

#[test]
fn admission_needs_acceptance_but_a_persons_start_does_not() {
    let mut issues = one_issue(At::New);
    assert!(admit(&mut issues, task("t1", "t1"), true).is_err());
    assert_eq!(holder(&issues), None, "refused, nothing taken");
    assert_eq!(
        admit(&mut issues, task("t1", "t1"), false),
        Ok(Applied::Named(1))
    );
    assert!(first(&issues).held().is_some());
    // The same start again: one hold, no second note.
    let notes = issues.get(1).unwrap().notes.len();
    assert_eq!(
        admit(&mut issues, task("t1", "t1"), true),
        Ok(Applied::Already(1))
    );
    assert_eq!(issues.get(1).unwrap().notes.len(), notes);
    let mut ready = one_issue(At::Accepted);
    assert_eq!(
        admit(&mut ready, task("t2", "t2"), true),
        Ok(Applied::Named(1))
    );
}

/// Approved as A, admitted, its start fails and gives it back; the forge
/// then says B. B is not admitted until a person accepts it.
#[test]
fn a_requirement_changed_after_a_failed_start_waits_for_a_person() {
    let mut issues = one_issue(At::Accepted);
    admit(&mut issues, task("t1", "t1"), true).unwrap();
    release(&mut issues, Some("t1"), false).unwrap();
    assert_eq!(holder(&issues), None);
    assert!(
        admit(&mut issues, task("t2", "t2"), true).is_ok(),
        "unchanged, a later look admits it again"
    );
    release(&mut issues, Some("t2"), false).unwrap();
    synced(&mut issues, "one", "now B", &[]);
    assert!(!first(&issues).accepted());
    assert_eq!(
        last_note(&issues),
        "Changed on github after it was accepted"
    );
    assert!(admit(&mut issues, task("t3", "t3"), true).is_err());
    assert_eq!(holder(&issues), None);
}

/// A session handed on or a start that came to nothing leaves the acceptance
/// as it was; a task that ran takes it along.
#[test]
fn work_let_go_unfinished_leaves_the_acceptance_unless_a_task_ran() {
    for stood in [At::New, At::Accepted] {
        let start = || {
            let mut issues = one_issue(stood);
            take(&mut issues, starting("a"), 2).unwrap();
            assert!(!first(&issues).accepted(), "held");
            issues
        };
        let mut handed_on = start();
        release(&mut handed_on, None, false).unwrap();
        let mut given_back = start();
        give_back_start(&mut given_back, "a").unwrap();
        for issues in [handed_on, given_back] {
            assert_eq!(first(&issues).accepted(), stood == At::Accepted);
        }
        let mut ran = one_issue(stood);
        take(&mut ran, task("t1", "r1"), 2).unwrap();
        report(&mut ran, "r1", RunEnd::Kept).unwrap();
        release(&mut ran, Some("t1"), false).unwrap();
        assert!(!first(&ran).accepted());
    }
}

#[test]
fn only_a_forges_change_of_text_takes_acceptance_back() {
    let mut issues = one_issue(At::Accepted);
    synced(&mut issues, "one", "", &["bug"]);
    assert!(first(&issues).accepted(), "labels never do");
    let edit = Change::Edit {
        number: 1,
        draft: Draft {
            title: "one, reworded".into(),
            ..Draft::default()
        },
    };
    edit.apply(&mut issues, 7).unwrap();
    assert!(first(&issues).accepted(), "a person's edit keeps it");
    // Held, the work goes on; the change is the work's to meet.
    take(&mut issues, task("t1", "t1"), 7).unwrap();
    synced(&mut issues, "two", "", &[]);
    assert!(first(&issues).held().is_some());
    // Let go, nobody accepted what it says now, and its row says why.
    release(&mut issues, None, false).unwrap();
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.not_accepted(), Some("changed since you queued it"));
    // Queued, closed and reopened by a person since, it is only not queued.
    accept(&mut issues, "two", "").unwrap();
    issues.set_open(1, false, false, 9).unwrap();
    issues.set_open(1, true, false, 9).unwrap();
    assert_eq!(issues.get(1).unwrap().not_accepted(), Some("Queue to run"));
}

#[test]
fn a_row_says_why_its_issue_is_not_accepted() {
    let mut issues = one_issue(At::New);
    assert_eq!(issues.get(1).unwrap().not_accepted(), Some("Queue to run"));
    accept(&mut issues, "one", "").unwrap();
    assert_eq!(issues.get(1).unwrap().not_accepted(), None);
    synced(&mut issues, "one", "changed", &[]);
    assert_eq!(
        issues.get(1).unwrap().not_accepted(),
        Some("changed since you queued it")
    );
    // Taken by work, its *Queue* refused for it too.
    let mut held = one_issue(At::New);
    take(&mut held, starting("a"), 9).unwrap();
    assert!(
        accept(&mut held, "one", "").is_err(),
        "a start is other work"
    );
    assert_eq!(held.get(1).unwrap().not_accepted(), Some("being worked"));
    assert_eq!(
        held.get(1).unwrap().queue_refused(),
        Some("It is being worked")
    );
}

// ── A session's start, until its conversation is named ──────────────────

fn starting(start: &str) -> Holder {
    Holder::Starting {
        start: start.into(),
    }
}

fn name(issues: &mut Issues, start: &str, conversation: &str) -> Result<Applied, String> {
    Change::NameStart {
        number: 1,
        start: start.into(),
        conversation: conversation.into(),
    }
    .apply(issues, 9)
}

fn give_back_start(issues: &mut Issues, start: &str) -> Result<Applied, String> {
    Change::GiveBackStart {
        number: 1,
        start: start.into(),
    }
    .apply(issues, 9)
}

#[test]
fn a_second_start_is_refused_and_the_first_keeps_the_issue() {
    let mut issues = one_issue(At::New);
    assert_eq!(take(&mut issues, starting("a"), 2), Ok(Applied::Named(1)));
    assert_eq!(last_note(&issues), "Taken by a session");
    assert_eq!(take(&mut issues, starting("a"), 3), Ok(Applied::Already(1)));
    let refused = Err("#1 is being worked by a session".to_string());
    assert_eq!(take(&mut issues, starting("b"), 3), refused);
    assert_eq!(take(&mut issues, task("t1", "r1"), 3), refused);
    assert_eq!(holder(&issues), Some(&starting("a")));
}

#[test]
fn naming_a_start_makes_that_hold_its_conversations() {
    let mut issues = one_issue(At::New);
    take(&mut issues, starting("a"), 2).unwrap();
    let notes = issues.get(1).unwrap().notes.len();
    assert_eq!(name(&mut issues, "b", "c2"), Ok(Applied::Stale(1)));
    assert_eq!(name(&mut issues, "a", "c1"), Ok(Applied::Named(1)));
    let held = issues.get(1).unwrap().held().unwrap();
    assert_eq!(
        held.by,
        Holder::Session {
            conversation: Some("c1".into())
        }
    );
    assert_eq!(held.since, 2, "the same work, held as long");
    assert_eq!(issues.get(1).unwrap().notes.len(), notes, "said nowhere");
}

#[test]
fn an_issue_handed_on_while_it_starts_stays_handed_on() {
    let mut issues = one_issue(At::New);
    take(&mut issues, starting("a"), 2).unwrap();
    release(&mut issues, None, false).unwrap();
    assert_eq!(name(&mut issues, "a", "c1"), Ok(Applied::Stale(1)));
    assert_eq!(holder(&issues), None);
}

#[test]
fn giving_a_start_back_frees_that_start_alone() {
    let mut issues = one_issue(At::New);
    assert_eq!(
        give_back_start(&mut issues, "a"),
        Ok(Applied::Stale(1)),
        "free"
    );
    take(&mut issues, starting("b"), 2).unwrap();
    assert_eq!(give_back_start(&mut issues, "a"), Ok(Applied::Stale(1)));
    assert_eq!(holder(&issues), Some(&starting("b")));
    let notes = issues.get(1).unwrap().notes.len();
    assert_eq!(give_back_start(&mut issues, "b"), Ok(Applied::Named(1)));
    assert_eq!(holder(&issues), None);
    assert_eq!(issues.get(1).unwrap().notes.len(), notes, "said nowhere");
    take(&mut issues, starting("c"), 3).unwrap();
    name(&mut issues, "c", "c1").unwrap();
    assert_eq!(
        give_back_start(&mut issues, "c"),
        Ok(Applied::Stale(1)),
        "named"
    );
}

#[test]
fn a_starting_hold_reads_back_as_written() {
    let mut issues = one_issue(At::New);
    take(&mut issues, starting("a"), 2).unwrap();
    let written = serde_json::to_string(&issues).unwrap();
    assert!(written.contains(r#""kind":"starting","start":"a""#));
    assert_eq!(serde_json::from_str::<Issues>(&written).unwrap(), issues);
}

#[test]
fn a_start_on_an_issue_gone_is_stale() {
    let mut none = Issues::default();
    assert_eq!(name(&mut none, "a", "c1"), Ok(Applied::Stale(1)));
    assert_eq!(give_back_start(&mut none, "a"), Ok(Applied::Stale(1)));
}

fn finish(issues: &mut Issues, standing: Standing) -> Result<Applied, String> {
    Change::FinishBySession {
        number: 1,
        conversation: "c1".into(),
        standing,
    }
    .apply(issues, 9)
}

fn held_by(by: Holder) -> Issues {
    let mut issues = one_issue(At::Accepted);
    take(&mut issues, by, 2).unwrap();
    issues
}

fn conversation(id: &str) -> Holder {
    Holder::Session {
        conversation: Some(id.into()),
    }
}

#[test]
fn finishing_a_sessions_work_keeps_its_result_and_frees_the_issue() {
    for standing in [Standing::Stopped, Standing::Failed, Standing::Closed] {
        let mut issues = held_by(conversation("c1"));
        let notes = issues.get(1).unwrap().notes.len();
        assert_eq!(finish(&mut issues, standing), Ok(Applied::Named(1)));
        let issue = issues.get(1).unwrap();
        assert!(issue.open());
        assert_eq!(issue.held(), None);
        assert!(!issue.accepted());
        assert_eq!(issue.finished(), Some(&result(conversation("c1"), None)));
        assert_eq!(issue.notes.len(), notes + 1);
        let note = issue.notes.last().unwrap();
        assert_eq!(note.text, "Work finished by its session");
        assert_eq!(note.session.as_deref(), Some("c1"));
    }
}

#[test]
fn finishing_refuses_while_the_session_works() {
    for standing in [Standing::Starting, Standing::Waiting, Standing::Working] {
        let mut issues = held_by(conversation("c1"));
        let before = issues.clone();
        assert_eq!(
            finish(&mut issues, standing),
            Err("Its session is still working".into())
        );
        assert_eq!(issues, before);
    }
}

#[test]
fn finishing_after_the_issue_moved_on_is_stale() {
    let mut free = held_by(conversation("c1"));
    release(&mut free, None, false).unwrap();
    let mut closed = held_by(conversation("c1"));
    closed.set_open(1, false, false, 3).unwrap();
    for moved in [
        free,
        closed,
        held_by(conversation("c2")),
        held_by(task("t1", "r1")),
    ] {
        for standing in [Standing::Stopped, Standing::Working] {
            let mut issues = moved.clone();
            assert_eq!(finish(&mut issues, standing), Ok(Applied::Stale(1)));
            assert_eq!(issues, moved);
        }
    }
}

/// A person's act waits its turn to be written: other work, a later run of
/// the same task included, that took the issue meanwhile keeps it.
#[test]
fn an_act_on_a_hold_since_replaced_changes_nothing() {
    let seens = [
        None,
        Some(task("t1", "r0")),
        Some(Holder::Session {
            conversation: Some("c1".into()),
        }),
    ];
    for seen in seens {
        let mut issues = held_ready();
        let before = issues.clone();
        let hand_on = Change::Release {
            number: 1,
            seen: seen.clone(),
            at_work: false,
        };
        let close = Change::SetOpen {
            number: 1,
            open: false,
            seen,
            at_work: false,
        };
        for act in [hand_on, close] {
            assert_eq!(
                act.apply(&mut issues, 9),
                Err("#1 was taken by other work meanwhile".to_string())
            );
            assert_eq!(issues, before);
        }
    }
}

/// The holder a person saw let go meanwhile: there is nothing to hand on, and
/// closing goes through.
#[test]
fn an_act_on_a_hold_since_let_go_goes_through() {
    let mut issues = held_ready();
    let seen = holder(&issues).cloned();
    report(&mut issues, "r1", RunEnd::Done { finishes: false }).unwrap();
    let hand_on = Change::Release {
        number: 1,
        seen: seen.clone(),
        at_work: false,
    };
    assert_eq!(hand_on.apply(&mut issues, 9), Ok(Applied::Already(1)));
    let close = Change::SetOpen {
        number: 1,
        open: false,
        seen,
        at_work: false,
    };
    assert_eq!(close.apply(&mut issues, 9), Ok(Applied::Named(1)));
}

/// A task that goes without finishing takes the acceptance with it, however
/// it goes, so no board starts another after a Stop.
#[test]
fn a_task_let_go_unfinished_leaves_the_issue_not_accepted() {
    let dismissed = || Change::GiveBack {
        number: 1,
        task: "t1".into(),
        ran: true,
    };
    let handed_on = || Change::Release {
        number: 1,
        seen: Some(task("t1", "r1")),
        at_work: false,
    };
    for ended in [true, false] {
        for go in [dismissed(), handed_on()] {
            let mut issues = held_ready();
            // One cut off has no end to report.
            if ended {
                report(&mut issues, "r1", RunEnd::Kept).unwrap();
                assert!(holder(&issues).is_some(), "still held");
            }
            go.apply(&mut issues, 9).unwrap();
            let issue = issues.get(1).unwrap();
            assert_eq!(issue.held(), None);
            assert!(!issue.accepted());
            assert_eq!(issue.not_accepted(), Some("Queue to run"));
        }
    }
}

/// A session only stepped in, and a start that came to nothing never ran:
/// either leaves the acceptance.
#[test]
fn a_session_handed_on_and_a_failed_start_leave_the_issue_accepted() {
    let mut issues = one_issue(At::Accepted);
    let session = Holder::Session {
        conversation: Some("c1".into()),
    };
    take(&mut issues, session, 2).unwrap();
    release(&mut issues, None, false).unwrap();
    assert!(issues.get(1).unwrap().accepted());
    take(&mut issues, task("t1", "r1"), 3).unwrap();
    release(&mut issues, Some("t1"), false).unwrap();
    assert!(issues.get(1).unwrap().accepted());
    // Taken over, the run passes the issue on as it was.
    take(&mut issues, task("t1", "r1"), 4).unwrap();
    let conversation = Some("c1".to_string());
    report(&mut issues, "r1", RunEnd::TakenOver { conversation }).unwrap();
    release(&mut issues, None, false).unwrap();
    assert!(issues.get(1).unwrap().accepted());
}

/// An issue changed on its forge, queued again, then stopped: the change is
/// not why it is not accepted now.
#[test]
fn a_stop_after_a_later_queue_does_not_blame_an_older_change() {
    let mut issues = one_issue(At::Accepted);
    let changed = crate::issues::Snapshot {
        title: "two".into(),
        ..issues.get(1).unwrap().snapshot()
    };
    issues.issues[0].apply(&changed, "Forge", 2);
    assert_eq!(
        issues.get(1).unwrap().not_accepted(),
        Some("changed since you queued it")
    );
    accept(&mut issues, "two", "").unwrap();
    take(&mut issues, task("t1", "r1"), 3).unwrap();
    report(&mut issues, "r1", RunEnd::Kept).unwrap();
    release(&mut issues, None, false).unwrap();
    assert_eq!(issues.get(1).unwrap().not_accepted(), Some("Queue to run"));
}
