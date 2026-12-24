use super::*;
use crate::acp::AcpEvent;
use crate::chat::SessionDrive;
use crate::Now;

fn now() -> Now {
    Now {
        secs: 1,
        at: std::time::Instant::now(),
    }
}

/// Nothing is owed before the agent names the conversation; the note once
/// when it does, about that conversation, with the session's hold naming
/// it, and nothing after.
#[test]
fn a_sessions_note_is_owed_once_its_conversation_is_named() {
    let mut drive = SessionDrive::new(Chat::default());
    let mut owed = TakenUp::new(PathBuf::from("/store/p.json"), 3, "a".into());
    assert!(owed.heard(&drive).is_none());
    let _ = drive.apply(AcpEvent::SessionId("s-1".into()), now());
    let (file, named, note) = owed.heard(&drive).expect("named");
    assert_eq!(file, PathBuf::from("/store/p.json"));
    assert_eq!(
        named,
        Change::NameStart {
            number: 3,
            start: "a".into(),
            conversation: "s-1".into(),
        }
    );
    assert_eq!(
        note,
        Change::TakenUp {
            number: 3,
            text: TAKEN_UP.into(),
            session: "s-1".into(),
        }
    );
    assert!(owed.heard(&drive).is_none());
    let _ = drive.apply(AcpEvent::SessionId("s-2".into()), now());
    assert!(owed.heard(&drive).is_none());
}

/// Written in the order heard, the note follows only a naming that went
/// through: the issue handed on to other work meanwhile, both are stale.
#[test]
fn a_sessions_note_follows_only_a_naming_that_went_through() {
    let mut issues = Issues::default();
    let a = Draft {
        title: "a".into(),
        ..Draft::default()
    };
    let n = issues.create(a, 1).unwrap();
    let mut drive = SessionDrive::new(Chat::default());
    let _ = drive.apply(AcpEvent::SessionId("s-1".into()), now());
    let mut owed = TakenUp::new(PathBuf::new(), n, "a".into());
    let start = owed.take();
    let (_, named, note) = owed.heard(&drive).unwrap();
    let mut handed = issues.clone();
    handed.take(n, start.clone(), 2).unwrap();
    handed.release(n, false, 3).unwrap();
    handed.take(n, take_for("t", "r"), 3).unwrap();
    assert_eq!(named.clone().apply(&mut handed, 4), Ok(Applied::Stale(n)));
    let before = handed.get(n).unwrap().notes.len();
    assert_eq!(note.clone().apply(&mut handed, 4), Ok(Applied::Stale(n)));
    assert_eq!(handed.get(n).unwrap().notes.len(), before);
    // Still held as taken: the naming lands, and the note after it.
    issues.take(n, start, 2).unwrap();
    assert_eq!(named.apply(&mut issues, 4), Ok(Applied::Named(n)));
    assert_eq!(note.apply(&mut issues, 4), Ok(Applied::Named(n)));
    let last = issues.get(n).unwrap().notes.last().unwrap().clone();
    assert_eq!(last.session.as_deref(), Some("s-1"));
}

/// A session gone always offers its start back: that frees the issue while
/// the start still holds it, a naming that failed to write among them, and
/// changes nothing once the hold is the conversation's.
#[test]
fn a_session_gone_offers_its_start_back_named_or_not() {
    let mut drive = SessionDrive::new(Chat::default());
    let mut issues = issues_held(&[]);
    let mut owed = TakenUp::new(PathBuf::from("/store/p.json"), 3, "a".into());
    issues.take(3, owed.take(), 2).unwrap();
    let (file, back) = owed.gone();
    assert_eq!(file, PathBuf::from("/store/p.json"));
    assert_eq!(
        back,
        Change::GiveBackStart {
            number: 3,
            start: "a".into()
        }
    );
    let _ = drive.apply(AcpEvent::SessionId("s-1".into()), now());
    let (_, named, _) = owed.heard(&drive).unwrap();
    assert_eq!(owed.gone().1, back, "owed still: the naming may not land");
    let mut unwritten = issues.clone();
    assert_eq!(back.clone().apply(&mut unwritten, 4), Ok(Applied::Named(3)));
    assert!(unwritten.get(3).unwrap().held().is_none());
    named.apply(&mut issues, 4).unwrap();
    assert_eq!(back.apply(&mut issues, 5), Ok(Applied::Stale(3)));
    assert!(issues.get(3).unwrap().held().is_some());
}

// ── What the work owes its issue ─────────────────────────────────────────

use super::super::drive::Applied;
use super::super::{Draft, Holder, Issues, PullRef, RunEnd};
use crate::task::Task;
use crate::workflow::{builtin, Brief, Outcome, PrOpened, Setup, Stop};

fn report(ended: RunEnd, pull: Option<PullRef>) -> Change {
    Change::Report {
        number: 3,
        task: "t1".into(),
        run: "r1".into(),
        ended,
        pull: pull.map(Into::into),
    }
}

#[test]
fn a_take_is_for_the_task_and_its_run() {
    assert_eq!(
        take_for("t1", "r1"),
        Holder::Task {
            task: "t1".into(),
            run: "r1".into()
        }
    );
}

/// Done lets go; taken over passes to the run's conversation; every other
/// end keeps the issue, the work not over.
#[test]
fn a_runs_end_owes_its_issue_a_report_by_how_it_ended() {
    let owed = |outcome: Outcome| owed_by_end(3, "t1", "r1", &outcome, false, None, None);
    assert_eq!(
        owed(Outcome::Done),
        report(RunEnd::Done { finishes: false }, None)
    );
    for kept in [
        Outcome::Failed("no".into()),
        Outcome::Exhausted {
            step: "s".into(),
            unanswered: false,
        },
        Outcome::Stopped(Stop::ByPerson),
        Outcome::Stopped(Stop::TimedOut),
        Outcome::Stopped(Stop::LinkLost),
        Outcome::Stopped(Stop::Closed),
    ] {
        assert_eq!(owed(kept.clone()), report(RunEnd::Kept, None), "{kept:?}");
    }
    let over = Outcome::Stopped(Stop::TakenOver);
    assert_eq!(
        owed_by_end(3, "t1", "r1", &over, false, Some("c1".into()), None),
        report(
            RunEnd::TakenOver {
                conversation: Some("c1".into())
            },
            None
        )
    );
    let pull = PrOpened {
        number: 42,
        url: "https://forge/pull/42".into(),
        at: 0,
    };
    assert_eq!(
        owed_by_end(3, "t1", "r1", &Outcome::Done, false, None, Some(&pull)),
        report(
            RunEnd::Done { finishes: false },
            Some(PullRef {
                number: 42,
                url: "https://forge/pull/42".into()
            })
        )
    );
}

#[test]
fn giving_back_is_guarded_by_the_task() {
    assert_eq!(
        give_back(3, "t1"),
        Change::GiveBack {
            number: 3,
            task: "t1".into(),
            ran: false,
        }
    );
}

/// Issues 1 to 5, issue `n` held as `holds` says.
/// The boot instant the tests read at: after every hold they take.
const BOOTED: u64 = 10;

/// A hold naming a task not kept, taken at or after the boot began (a
/// start the boot raced, its task not kept yet), is left alone; one from
/// before it is given back.
#[test]
fn at_boot_a_hold_taken_since_the_boot_began_is_left_alone() {
    let issues = issues_held(&[(1, take_for("starting", "r1"))]);
    assert!(
        owed_at_boot(&issues, &[], 2).is_empty(),
        "taken as it began"
    );
    assert!(owed_at_boot(&issues, &[], 1).is_empty(), "taken after");
    assert_eq!(owed_at_boot(&issues, &[], 3), vec![let_go(1, "starting")]);
}

fn issues_held(holds: &[(u64, Holder)]) -> Issues {
    let mut issues = Issues::default();
    for n in 1..=5 {
        let draft = Draft {
            title: format!("issue {n}"),
            ..Draft::default()
        };
        issues.create(draft, 1).unwrap();
    }
    for (n, by) in holds {
        Change::Take {
            number: *n,
            by: by.clone(),
        }
        .apply(&mut issues, 2)
        .unwrap();
    }
    issues
}

/// Task `id` whose one run, `run`, ended as `outcome`.
fn kept_task(id: &str, run: &str, outcome: Option<Outcome>) -> Task {
    let mut task = Task::new(
        id.into(),
        builtin::all().remove(0),
        Brief {
            title: id.into(),
            body: String::new(),
            instructions: None,
            closes: None,
        },
        Setup {
            repo: PathBuf::from("/repo"),
            dir: PathBuf::from("/repo"),
            branch: None,
            agent: None,
            check: None,
            permissions: None,
            plan: None,
            mode: None,
            forge: None,
            into: None,
        },
    );
    task.runs[0].id = run.into();
    task.runs[0].outcome = outcome;
    task
}

/// What a cut-off write left owed is answered at boot: a report of a run
/// that ended while its issue still names it, a hold of a task no longer
/// kept given back. A free issue, a session's hold and a run that has not
/// ended owe nothing, and nothing is ever taken.
#[test]
fn at_boot_the_link_owes_what_a_cut_off_write_left() {
    let issues = issues_held(&[
        (1, take_for("done", "r1")),
        (2, take_for("gone", "r1")),
        (3, take_for("going", "r1")),
        (4, Holder::Session { conversation: None }),
    ]);
    let mut done = kept_task("done", "r1", Some(Outcome::Done));
    done.runs[0].pull_request = Some(PrOpened {
        number: 7,
        url: "u".into(),
        at: 0,
    });
    let going = kept_task("going", "r1", None);
    let mut dismissed = kept_task("dismissed", "r1", Some(Outcome::Done));
    dismissed.dismissed = true;
    let owed = owed_at_boot(&issues, &[&done, &going, &dismissed], BOOTED);
    assert_eq!(
        owed,
        vec![
            owed_by_end(
                1,
                "done",
                "r1",
                &Outcome::Done,
                false,
                None,
                done.runs[0].pull_request.as_ref()
            ),
            let_go(2, "gone"),
        ]
    );
    assert!(!owed.iter().any(|c| matches!(c, Change::Take { .. })));
}

/// A session's start the last exit cut off before its conversation was named
/// is given back: nothing is left to name it. One the boot raced and one
/// named are kept.
#[test]
fn at_boot_a_start_cut_off_before_it_is_given_back() {
    let start = Holder::Starting { start: "a".into() };
    let named = Holder::Session {
        conversation: Some("c1".into()),
    };
    let issues = issues_held(&[(1, start), (2, named)]);
    let back = Change::GiveBackStart {
        number: 1,
        start: "a".into(),
    };
    assert_eq!(owed_at_boot(&issues, &[], 3), vec![back], "the named kept");
    assert!(
        owed_at_boot(&issues, &[], 2).is_empty(),
        "taken as it began"
    );
}

/// A run taken over by a person is reported with the conversation it
/// passed to, and a hold of a dismissed task is given back.
#[test]
fn at_boot_a_taken_over_run_passes_its_conversation_and_a_dismissed_task_lets_go() {
    let issues = issues_held(&[
        (1, take_for("over", "r1")),
        (2, take_for("dismissed", "r1")),
    ]);
    let mut over = kept_task("over", "r1", Some(Outcome::Stopped(Stop::TakenOver)));
    over.runs[0].session = Some("c1".into());
    let mut dismissed = kept_task("dismissed", "r1", Some(Outcome::Done));
    dismissed.dismissed = true;
    assert_eq!(
        owed_at_boot(&issues, &[&over, &dismissed], BOOTED),
        vec![
            owed_by_end(
                1,
                "over",
                "r1",
                &Outcome::Stopped(Stop::TakenOver),
                false,
                Some("c1".into()),
                None
            ),
            let_go(2, "dismissed"),
        ]
    );
}

/// A hold naming a run the task no longer has as its own (an older run of
/// a task since retried) owes nothing: the report would be stale.
#[test]
fn at_boot_a_hold_of_a_run_the_task_does_not_have_owes_nothing() {
    let issues = issues_held(&[(1, take_for("t", "r0"))]);
    let t = kept_task("t", "r1", Some(Outcome::Done));
    assert!(owed_at_boot(&issues, &[&t], BOOTED).is_empty());
}

/// What boot owes, once written, is owed no more: a second boot writes
/// nothing, and a run that ended keeping its issue is never reported again.
#[test]
fn at_boot_what_was_written_is_not_owed_again() {
    let mut issues = issues_held(&[
        (1, take_for("done", "r1")),
        (2, take_for("over", "r1")),
        (3, take_for("failed", "r1")),
    ]);
    let done = kept_task("done", "r1", Some(Outcome::Done));
    let mut over = kept_task("over", "r1", Some(Outcome::Stopped(Stop::TakenOver)));
    over.runs[0].session = Some("c1".into());
    let failed = kept_task("failed", "r1", Some(Outcome::Failed("no".into())));
    let kept = [&done, &over, &failed];
    for change in owed_at_boot(&issues, &kept, BOOTED) {
        change.apply(&mut issues, 3).unwrap();
    }
    assert_eq!(issues.get(1).unwrap().held(), None);
    let notes = |issues: &Issues| -> Vec<usize> {
        (1..=3)
            .map(|n| issues.get(n).unwrap().notes().len())
            .collect()
    };
    let before = notes(&issues);
    assert_eq!(owed_at_boot(&issues, &kept, BOOTED), Vec::new());
    assert_eq!(notes(&issues), before);
}

/// A run of a task that finishes its issue reports so, by its end or at
/// boot; only a done end carries it.
#[test]
fn a_task_that_finishes_its_issue_reports_so() {
    assert_eq!(
        owed_by_end(3, "t1", "r1", &Outcome::Done, true, None, None),
        report(RunEnd::Done { finishes: true }, None)
    );
    assert_eq!(
        owed_by_end(
            3,
            "t1",
            "r1",
            &Outcome::Failed("no".into()),
            true,
            None,
            None
        ),
        report(RunEnd::Kept, None)
    );
    let issues = issues_held(&[(1, take_for("done", "r1"))]);
    let mut done = kept_task("done", "r1", Some(Outcome::Done));
    done.finishes = true;
    let owed = |finishes| owed_by_end(1, "done", "r1", &Outcome::Done, finishes, None, None);
    assert_eq!(owed_at_boot(&issues, &[&done], BOOTED), vec![owed(true)]);
    // It opened a pull request nobody read back: the boot closes no more than
    // the run's own end would have.
    open_unread_pull_request(&mut done);
    assert_eq!(owed_at_boot(&issues, &[&done], BOOTED), vec![owed(false)]);
}

/// Its last run ended a pull request step with the forge having opened one
/// nobody read back.
fn open_unread_pull_request(task: &mut Task) {
    use crate::workflow::{StepKind, StepSpec, Visit, FORGE_DONE};
    let run = task.runs.last_mut().unwrap();
    run.template.steps = vec![StepSpec {
        id: "pr".into(),
        label: "PR".into(),
        limit: None,
        kind: StepKind::PullRequest,
    }];
    run.pull_request = None;
    run.visits = vec![Visit {
        id: 1,
        step: "pr".into(),
        started_at: 1,
        ended_at: Some(2),
        start: None,
        end: None,
        output: None,
        why: Some(FORGE_DONE.into()),
        command: None,
        ran_with: None,
    }];
}

/// What a board entering Done lets go is the task's last run, whose pull
/// request goes along, and nothing for an entry whose task is not at rest.
#[test]
fn entering_done_names_the_last_run_of_a_task_at_rest_and_its_pull_request() {
    let mut task = kept_task("t1", "r2", Some(Outcome::Done));
    let done = |by, opened| Change::BoardDone {
        number: 3,
        forge: Some("Forge".into()),
        by,
        opened,
    };
    let entered =
        |task: Option<&Task>| entered_done(3, Some("Forge".into()), task.map(|task| (task, false)));
    let last = Some(take_for("t1", "r2"));
    assert_eq!(entered(Some(&task)), done(last.clone(), Opened::None));
    assert_eq!(entered(None), done(None, Opened::None));
    let at_work = entered_done(3, Some("Forge".into()), Some((&task, true)));
    assert_eq!(at_work, done(None, Opened::None), "its hold is not to go");
    task.runs.last_mut().unwrap().pull_request = Some(PrOpened {
        number: 7,
        url: "https://forge/pr/7".into(),
        at: 0,
    });
    let pull = PullRef {
        number: 7,
        url: "https://forge/pr/7".into(),
    };
    assert_eq!(entered(Some(&task)), done(last, Opened::Named(pull.into())));
    // An earlier run's is never named: after a reopen it is the one merged.
    let earlier = task.runs.last().unwrap().pull_request.clone().unwrap();
    let mut later = task.runs[0].clone();
    (later.id, later.pull_request) = ("r3".into(), None);
    task.runs.push(later);
    let last = Some(take_for("t1", "r3"));
    assert_eq!(
        entered(Some(&task)),
        done(last, Opened::Earlier(vec![earlier]))
    );
}

/// An issue closed by its merge, reopened, and worked again by a run of the
/// same task that opened nothing: put in Done, it stands on no merged pull
/// request, and is not closed over one either.
#[test]
fn done_after_a_reopen_never_stands_on_the_merged_pull_request() {
    let mut task = kept_task("t1", "r1", Some(Outcome::Done));
    task.runs[0].pull_request = Some(PrOpened {
        number: 7,
        url: "https://forge/pr/7".into(),
        at: 0,
    });
    let mut later = task.runs[0].clone();
    (later.id, later.pull_request) = ("r2".into(), None);
    later.outcome = Some(Outcome::Failed("no".into()));
    task.runs.push(later);
    let mut issues = issues_held(&[(3, take_for("t1", "r2"))]);
    let done = entered_done(3, None, Some((&task, false)));
    done.apply(&mut issues, 5).unwrap();
    let issue = issues.get(3).unwrap();
    assert!(issue.open());
    assert_eq!(issue.held(), None);
    let finished = issue.finished().unwrap();
    assert_eq!((&finished.pull, finished.close_on_merge), (&None, false));
    // That run ended done instead: its result says there is none to wait for.
    let mut issues = issues_held(&[(3, take_for("t1", "r2"))]);
    let ended = owed_by_end(3, "t1", "r2", &Outcome::Done, false, None, None);
    ended.apply(&mut issues, 5).unwrap();
    let done = entered_done(3, None, Some((&task, false)));
    done.apply(&mut issues, 6).unwrap();
    assert!(!issues.get(3).unwrap().open());
}

/// An issue an older build left in review, its last note the done end of a
/// task's last run, gets that result back at boot, once, its pull request as
/// the run recorded it and its merge closing nothing.
#[test]
fn at_boot_an_issue_left_in_review_gets_its_result_back() {
    let pull = PrOpened {
        number: 81,
        url: "https://forge/pr/81".into(),
        at: 0,
    };
    let mut task = kept_task("t1", "r1", Some(Outcome::Done));
    task.finishes = true;
    task.runs[0].pull_request = Some(pull.clone());
    let end = "Task t1 (run r1) ended done, pull request #81 https://forge/pr/81";
    let kept = |more: &str, notes: &[&str]| -> Issues {
        let notes: Vec<_> = (notes.iter())
            .map(|text| serde_json::json!({"at": 1, "text": text}))
            .collect();
        let notes = serde_json::to_string(&notes).unwrap();
        serde_json::from_str(&format!(
            r#"{{"next":2,"issues":[{{"number":1,"title":"a","notes":{notes}{more}}}]}}"#
        ))
        .unwrap()
    };
    const REVIEW: &str = r#","open_as":"in_review""#;
    let mut issues = kept(REVIEW, &["Taken by task t1 (run r1)", end]);
    let owed = owed_at_boot(&issues, &[&task], BOOTED);
    assert_eq!(owed.len(), 1);
    let recall = owed.into_iter().next().unwrap();
    assert_eq!(recall.clone().apply(&mut issues, 9), Ok(Applied::Named(1)));
    let issue = issues.get(1).unwrap();
    let finished = issue.finished().unwrap();
    assert_eq!(finished.by, take_for("t1", "r1"));
    assert_eq!(finished.pull, Some(pull.named()));
    assert!(!finished.close_on_merge, "though its task was ticked");
    assert_eq!((issue.open(), issue.notes().len()), (true, 2));
    assert!(owed_at_boot(&issues, &[&task], BOOTED).is_empty(), "once");

    // Left as it is: anything said since, closed, held, the task gone, its
    // last run another or not done, a pull request the run does not record.
    let left = |issues: &Issues, tasks: &[&Task]| {
        let owed = owed_at_boot(issues, tasks, 0);
        assert!(!owed.iter().any(|c| matches!(c, Change::Recall { .. })));
    };
    let review = kept(REVIEW, &[end]);
    left(&kept(REVIEW, &[end, "Marked In review"]), &[&task]);
    left(&kept(r#","open":false"#, &[end]), &[&task]);
    left(&review, &[]);
    left(&kept(REVIEW, &["Task t1 (run r1) ended done"]), &[&task]);
    let mut failed = task.clone();
    failed.runs[0].outcome = Some(Outcome::Failed("no".into()));
    left(&review, &[&failed]);
    let mut later = task.clone();
    later.runs[0].id = "r2".into();
    left(&review, &[&later]);
    // Taken between the read and the write, the newer work stands.
    let mut taken = kept(REVIEW, &[end]);
    let by = take_for("t2", "r1");
    Change::Take { number: 1, by }.apply(&mut taken, 9).unwrap();
    left(&taken, &[&task]);
    assert_eq!(recall.apply(&mut taken, 9), Ok(Applied::Stale(1)));
    assert_eq!(taken.get(1).unwrap().finished(), None);
}
