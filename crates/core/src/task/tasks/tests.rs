use super::*;
use crate::task::work::Act;
use crate::task::Launch;
use crate::task::{queue, Group, Origin};
use crate::workflow::{Brief, Failure, Outcome, Setup, Stop};
use std::path::Path;

/// A window, as a front end names it.
type Win = u8;

const WINDOW: Win = 1;

fn setup(dir: &str) -> Setup {
    Setup {
        repo: PathBuf::from(dir),
        dir: PathBuf::from(dir),
        branch: None,
        agent: None,
        check: None,
        permissions: None,
        plan: None,
        mode: None,
        forge: None,
        into: None,
    }
}

fn check(id: &str, dir: &str) -> Task {
    Task::check(id.into(), "true".into(), setup(dir))
}

fn titled(id: &str, title: &str, dir: &str) -> Task {
    let brief = Brief {
        title: title.into(),
        body: String::new(),
        instructions: None,
        closes: None,
    };
    Task::new(
        id.into(),
        crate::workflow::builtin::all().remove(0),
        brief,
        setup(dir),
    )
}

fn has<W>(fx: &[Effect<W>], wanted: impl Fn(&Effect<W>) -> bool) -> bool {
    fx.iter().any(wanted)
}

/// Every effect's variant by name, a signal's as `Signal::` and its own:
/// matched whole, so a new variant is named here before any test passes it.
fn name<W>(e: &Effect<W>) -> &'static str {
    match e {
        Effect::Save(_) => "Save",
        Effect::SaveDismissed(_) => "SaveDismissed",
        Effect::Remove(_) => "Remove",
        Effect::DropMarks { .. } => "DropMarks",
        Effect::FindPlace { .. } => "FindPlace",
        Effect::Drive { .. } => "Drive",
        Effect::WatchDrain { .. } => "WatchDrain",
        Effect::Pin { .. } => "Pin",
        Effect::Cut(_) => "Cut",
        Effect::Keep(_) => "Keep",
        Effect::Defer(_) => "Defer",
        Effect::Told { .. } => "Told",
        Effect::JudgeRemoval(_) => "JudgeRemoval",
        Effect::ConfirmRemoval { .. } => "ConfirmRemoval",
        Effect::RemoveWorktree { .. } => "RemoveWorktree",
        Effect::CloseSession { .. } => "CloseSession",
        Effect::GiveRoom { .. } => "GiveRoom",
        Effect::RoomFreed { .. } => "RoomFreed",
        Effect::Refresh => "Refresh",
        Effect::Signal(signal) => match signal {
            Signal::Queued { .. } => "Signal::Queued",
            Signal::NotResumed { .. } => "Signal::NotResumed",
            Signal::CheckEnded { .. } => "Signal::CheckEnded",
            Signal::ScheduleEnded { .. } => "Signal::ScheduleEnded",
            Signal::BoardEnded { .. } => "Signal::BoardEnded",
            Signal::IssueEnded { .. } => "Signal::IssueEnded",
            Signal::IssueBegan { .. } => "Signal::IssueBegan",
            Signal::IssueAskedAgain { .. } => "Signal::IssueAskedAgain",
            Signal::IssueLetGo { .. } => "Signal::IssueLetGo",
            Signal::DismissFailed { .. } => "Signal::DismissFailed",
            Signal::NotRemoved { .. } => "Signal::NotRemoved",
            Signal::Removed { .. } => "Signal::Removed",
            Signal::RemoveFailed { .. } => "Signal::RemoveFailed",
            Signal::SaveFailed(_) => "Signal::SaveFailed",
            Signal::PinFailed(_) => "Signal::PinFailed",
        },
    }
}

/// Whether `fx` asks for task `id`'s place.
fn asks<W>(fx: &[Effect<W>], id: &str) -> bool {
    has(fx, |e| name(e) == "FindPlace" && task_of(e) == Some(id))
}

fn named<W>(fx: &[Effect<W>], wanted: &str) -> bool {
    fx.iter().any(|e| name(e) == wanted)
}

/// The task an effect is about, when it names one.
fn task_of<W>(e: &Effect<W>) -> Option<&str> {
    match e {
        Effect::Save(task) | Effect::SaveDismissed(task) => Some(&task.id),
        Effect::Remove(id) | Effect::DropMarks { id, .. } => Some(id),
        Effect::FindPlace { task, .. }
        | Effect::Drive { task, .. }
        | Effect::WatchDrain { task, .. }
        | Effect::Pin { task, .. }
        | Effect::Told { task, .. }
        | Effect::ConfirmRemoval { task, .. }
        | Effect::RemoveWorktree { task, .. }
        | Effect::GiveRoom { task } => Some(task),
        Effect::Cut(start) | Effect::Keep(start) => Some(&start.task),
        Effect::JudgeRemoval(judging) => Some(&judging.task),
        Effect::Defer(_)
        | Effect::CloseSession { .. }
        | Effect::RoomFreed { .. }
        | Effect::Signal(_)
        | Effect::Refresh => None,
    }
}

/// The task an effect writes, whole.
fn written<W>(e: &Effect<W>) -> Option<&Task> {
    match e {
        Effect::Save(task) | Effect::SaveDismissed(task) => Some(task),
        Effect::Remove(_)
        | Effect::DropMarks { .. }
        | Effect::FindPlace { .. }
        | Effect::Drive { .. }
        | Effect::WatchDrain { .. }
        | Effect::Pin { .. }
        | Effect::Cut(_)
        | Effect::Keep(_)
        | Effect::Defer(_)
        | Effect::Told { .. }
        | Effect::JudgeRemoval(_)
        | Effect::ConfirmRemoval { .. }
        | Effect::RemoveWorktree { .. }
        | Effect::CloseSession { .. }
        | Effect::GiveRoom { .. }
        | Effect::RoomFreed { .. }
        | Effect::Signal(_)
        | Effect::Refresh => None,
    }
}

/// The start a cut or a keep carries.
fn start_of<W>(e: Effect<W>) -> Option<OffScreen<W>> {
    match e {
        Effect::Cut(start) | Effect::Keep(start) => Some(start),
        Effect::Save(_)
        | Effect::SaveDismissed(_)
        | Effect::Remove(_)
        | Effect::DropMarks { .. }
        | Effect::FindPlace { .. }
        | Effect::Drive { .. }
        | Effect::WatchDrain { .. }
        | Effect::Pin { .. }
        | Effect::Defer(_)
        | Effect::Told { .. }
        | Effect::JudgeRemoval(_)
        | Effect::ConfirmRemoval { .. }
        | Effect::RemoveWorktree { .. }
        | Effect::CloseSession { .. }
        | Effect::GiveRoom { .. }
        | Effect::RoomFreed { .. }
        | Effect::Signal(_)
        | Effect::Refresh => None,
    }
}

fn begun(begin: &Begin) -> &'static str {
    match begin {
        Begin::Check(_) => "Check",
        Begin::Session { .. } => "Session",
        Begin::Refused { .. } => "Refused",
    }
}

fn saves<W>(fx: &[Effect<W>]) -> usize {
    fx.iter().filter(|e| name(e) == "Save").count()
}

/// Ask for task `id`'s place, and find it at `place`, from an open window.
fn ask(tasks: &mut TasksDrive<Win>, id: &str, place: &str) -> Vec<Effect<Win>> {
    let fx = tasks.request(id, WINDOW);
    assert!(
        has(&fx, |e| name(e) == "FindPlace" && task_of(e) == Some(id)),
        "{fx:?}"
    );
    tasks.handle(Input::PlaceFound {
        task: id.into(),
        place: PathBuf::from(place),
        window: WINDOW,
        window_open: true,
    })
}

fn drives<W>(fx: &[Effect<W>], id: &str) -> bool {
    has(fx, |e| name(e) == "Drive" && task_of(e) == Some(id))
}

/// Task `id` ran and ended done, its session's turn over.
fn ended_done(tasks: &mut TasksDrive<Win>, id: &str) -> Vec<Effect<Win>> {
    let mut run = tasks.task(id).unwrap().runs[0].clone();
    run.outcome = Some(Outcome::Done);
    let fx = tasks.run_ended(id, run, usize::MAX, false, Vec::new(), WINDOW);
    assert!(
        has(&fx, |e| *e
            == Effect::Defer(Input::Free {
                task: id.into(),
                from: usize::MAX
            })),
        "{fx:?}"
    );
    tasks.handle(Input::Free {
        task: id.into(),
        from: usize::MAX,
    })
}

#[test]
fn a_free_place_starts_the_task_at_once() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/a"));
    let fx = ask(&mut tasks, "1", "/a");
    assert!(drives(&fx, "1"), "{fx:?}");
    assert_eq!(tasks.working("1"), Some(Working::Running));
}

#[test]
fn a_taken_place_queues_the_task_and_says_behind_whom() {
    let mut tasks = TasksDrive::default();
    tasks.add(titled("1", "First", "/a"));
    tasks.add(titled("2", "Second", "/a"));
    ask(&mut tasks, "1", "/a");
    let fx = ask(&mut tasks, "2", "/a");
    assert!(!drives(&fx, "2"), "{fx:?}");
    assert_eq!(
        told(&fx),
        Some(&Placed::Queued(queue::queued_said(
            "Second",
            Some("First"),
            "a"
        )))
    );
    assert_eq!(tasks.working("2"), Some(Working::Queued));
    // The first ends: the second starts in the window it was asked from.
    let fx = ended_done(&mut tasks, "1");
    assert!(
        has(&fx, |e| *e
            == Effect::Drive {
                task: "2".into(),
                window: WINDOW
            }),
        "{fx:?}"
    );
    assert_eq!(tasks.working("1"), None);
    assert_eq!(tasks.working("2"), Some(Working::Running));
}

#[test]
fn a_task_already_at_work_is_refused_a_second_start() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/a"));
    ask(&mut tasks, "1", "/a");
    let fx = ask(&mut tasks, "1", "/a");
    assert!(!drives(&fx, "1"));
    match told(&fx) {
        Some(Placed::Refused(_)) => {}
        placed @ (Some(Placed::Started | Placed::Queued(_)) | None) => panic!("{placed:?}"),
    }
}

#[test]
fn a_place_found_after_its_window_closed_asks_for_nothing() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/a"));
    tasks.request("1", WINDOW);
    let fx = tasks.handle(Input::PlaceFound {
        task: "1".into(),
        place: PathBuf::from("/a"),
        window: WINDOW,
        window_open: false,
    });
    assert!(!drives(&fx, "1"));
    assert_eq!(tasks.working("1"), None);
}

/// A queued task whose window has gone is passed over, reads cut off, and
/// the place passes on to the next.
#[test]
fn a_queued_task_that_cannot_start_where_it_was_asked_is_passed_over() {
    let mut tasks = TasksDrive::default();
    for id in ["1", "2", "3"] {
        tasks.add(check(id, "/a"));
        ask(&mut tasks, id, "/a");
    }
    let fx = ended_done(&mut tasks, "1");
    assert!(drives(&fx, "2"), "{fx:?}");
    let fx = tasks.handle(Input::NotDriven("2".into()));
    assert!(drives(&fx, "3"), "{fx:?}");
    assert_eq!(tasks.working("2"), None);
    assert_eq!(tasks.task("2").unwrap().group(None), Group::Ended);
}

#[test]
fn stop_on_a_queued_task_that_never_ran_keeps_no_empty_run() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/a"));
    tasks.add(check("2", "/a"));
    ask(&mut tasks, "1", "/a");
    ask(&mut tasks, "2", "/a");
    let (queued, fx) = tasks.stop_queued("2");
    assert!(queued);
    assert_eq!(saves(&fx), 1);
    let task = tasks.task("2").unwrap();
    assert!(task.runs.is_empty());
    assert_eq!(task.outcome(), Some(Outcome::Stopped(Stop::ByPerson)));
    assert_eq!(tasks.working("1"), Some(Working::Running));
    // Not queued: nothing to call off.
    assert!(!tasks.stop_queued("1").0);
}

#[test]
fn a_retry_is_refused_while_the_task_is_at_work() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/a"));
    ask(&mut tasks, "1", "/a");
    let template = tasks.task("1").unwrap().runs[0].template.clone();
    assert!(!tasks.retry("1", "2".into(), template, None, None, WINDOW).0);
}

/// A retry with the issue's current text starts from the first step on that
/// text, and the task is named by it; one at work is refused and keeps its
/// brief.
#[test]
fn a_retry_with_current_text_starts_over_on_it() {
    let mut tasks = TasksDrive::default();
    tasks.add(titled("1", "Old", "/a"));
    let new = Brief {
        title: "New".into(),
        body: "Now this".into(),
        instructions: None,
        closes: None,
    };
    ask(&mut tasks, "1", "/a");
    assert!(
        !tasks
            .retry_with_brief("1", "2".into(), new.clone(), WINDOW)
            .0
    );
    assert_eq!(tasks.task("1").unwrap().brief().title, "Old");
    // It failed past its first step: the retry still starts at the first.
    let mut run = tasks.task("1").unwrap().runs[0].clone();
    assert!(run.template.steps.len() > 1);
    run.step = run.template.steps.len() - 1;
    run.outcome = Some(Outcome::Failed("no".into()));
    let _ = tasks.run_ended("1", run, usize::MAX, false, Vec::new(), WINDOW);
    let _ = tasks.handle(Input::Free {
        task: "1".into(),
        from: usize::MAX,
    });
    let (made, fx) = tasks.retry_with_brief("1", "2".into(), new.clone(), WINDOW);
    assert!(made && saves(&fx) == 1, "{fx:?}");
    let task = tasks.task("1").unwrap();
    assert_eq!(task.brief(), &new);
    let run = task.runs.last().unwrap();
    assert_eq!((run.id.as_str(), &run.brief, run.step), ("2", &new, 0));
}

/// A run that ends while its session's turn still goes holds its place until
/// the turn is over, at most for the drain limit, then pins its last marks
/// and lets the place go.
#[test]
fn an_ended_run_holds_its_place_until_its_turn_is_over() {
    let mut tasks = TasksDrive::default();
    tasks.add(titled("1", "One", "/a"));
    tasks.add(titled("2", "Two", "/a"));
    ask(&mut tasks, "1", "/a");
    ask(&mut tasks, "2", "/a");
    let mut run = tasks.task("1").unwrap().runs[0].clone();
    run.resume(0);
    run.stopped(Stop::ByPerson, 0);
    let fx = tasks.run_ended("1", run, 0, true, vec![7], WINDOW);
    assert!(
        has(&fx, |e| *e
            == Effect::WatchDrain {
                task: "1".into(),
                limit: DRAIN_LIMIT
            }),
        "{fx:?}"
    );
    assert_eq!(saves(&fx), 1);
    assert_eq!(tasks.working("1"), Some(Working::Running));
    let fx = tasks.handle(Input::Drained("1".into()));
    let pin = fx.iter().find_map(|e| match e {
        Effect::Pin { task, from, .. } => Some((task.clone(), *from)),
        Effect::Save(_)
        | Effect::SaveDismissed(_)
        | Effect::Remove(_)
        | Effect::DropMarks { .. }
        | Effect::FindPlace { .. }
        | Effect::Drive { .. }
        | Effect::WatchDrain { .. }
        | Effect::Cut(_)
        | Effect::Keep(_)
        | Effect::Defer(_)
        | Effect::Told { .. }
        | Effect::JudgeRemoval(_)
        | Effect::ConfirmRemoval { .. }
        | Effect::RemoveWorktree { .. }
        | Effect::CloseSession { .. }
        | Effect::GiveRoom { .. }
        | Effect::RoomFreed { .. }
        | Effect::Signal(_)
        | Effect::Refresh => None,
    });
    assert_eq!(pin, Some(("1".to_string(), 0)), "{fx:?}");
    assert!(!drives(&fx, "2"), "the place waits for the pin");
    // A second word of the turn's end finds nothing left to drain.
    assert!(tasks.handle(Input::Drained("1".into())).is_empty());
    let fx = tasks.handle(Input::Pinned {
        task: "1".into(),
        from: 0,
        pinned: Ok("c1".into()),
    });
    assert_eq!(saves(&fx), 1);
    assert!(drives(&fx, "2"), "{fx:?}");
}

#[test]
fn a_last_mark_not_pinned_is_told_and_the_place_still_goes() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/a"));
    ask(&mut tasks, "1", "/a");
    let fx = tasks.handle(Input::Pinned {
        task: "1".into(),
        from: 0,
        pinned: Err("no git".into()),
    });
    assert!(has(&fx, |e| *e
        == Effect::Signal(Signal::PinFailed("no git".into()))));
    assert_eq!(tasks.working("1"), None);
}

#[test]
fn a_check_says_how_it_came_out_and_a_stopped_one_says_nothing() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/work/app"));
    let mut run = tasks.task("1").unwrap().runs[0].clone();
    run.outcome = Some(Outcome::Done);
    let fx = tasks.run_ended("1", run.clone(), 0, false, Vec::new(), WINDOW);
    assert!(has(&fx, |e| *e
        == Effect::Signal(Signal::CheckEnded {
            window: WINDOW,
            project: "app".into(),
            passed: true
        })));
    run.outcome = Some(Outcome::Stopped(Stop::ByPerson));
    let fx = tasks.run_ended("1", run, 0, false, Vec::new(), WINDOW);
    assert!(!named(&fx, "Signal::CheckEnded"));
}

fn scheduled(id: &str) -> Task {
    Task {
        origin: Some(Origin::Schedule {
            id: "s".into(),
            name: "Nightly".into(),
        }),
        ..titled(id, "Review", "/a")
    }
}

/// A schedule's task that is done closes its session, and says on the
/// desktop how it ended once its place is let go.
#[test]
fn a_schedules_finished_task_closes_its_session_and_says_so() {
    let mut tasks = TasksDrive::default();
    tasks.add(scheduled("1"));
    ask(&mut tasks, "1", "/a");
    let mut run = tasks.task("1").unwrap().runs[0].clone();
    run.outcome = Some(Outcome::Done);
    let fx = tasks.run_ended("1", run, usize::MAX, false, vec![7], WINDOW);
    assert!(has(&fx, |e| *e
        == Effect::CloseSession {
            uids: vec![7],
            window: WINDOW
        }));
    let fx = tasks.handle(Input::Free {
        task: "1".into(),
        from: usize::MAX,
    });
    let said = tasks.task("1").unwrap().ended_said().unwrap();
    assert!(
        has(&fx, |e| *e
            == Effect::Signal(Signal::ScheduleEnded {
                name: "Nightly".into(),
                said: said.clone()
            })),
        "{fx:?}"
    );
}

/// A board's task that is done closes the session of every lane it worked.
#[test]
fn a_done_board_task_closes_every_lanes_session() {
    let mut tasks = TasksDrive::default();
    tasks.add(Task {
        origin: Some(Origin::Board {
            project: serde_json::from_str("\"p1\"").unwrap(),
            issue: 7,
        }),
        ..titled("1", "Issue", "/a")
    });
    ask(&mut tasks, "1", "/a");
    let mut run = tasks.task("1").unwrap().runs[0].clone();
    run.outcome = Some(Outcome::Done);
    let fx = tasks.run_ended("1", run, usize::MAX, false, vec![7, 8], WINDOW);
    assert!(
        has(&fx, |e| *e
            == Effect::CloseSession {
                uids: vec![7, 8],
                window: WINDOW
            }),
        "{fx:?}"
    );
}

/// A board's task that ends says which issue of which project, which task
/// and run, and how it ended: what that comes to is the board's.
#[test]
fn board_task_end_signals_board_ended() {
    for outcome in [
        Outcome::Done,
        Outcome::Failed("no".into()),
        Outcome::Stopped(Stop::ByPerson),
        Outcome::Stopped(Stop::TimedOut),
    ] {
        let project: crate::project::ProjectId = serde_json::from_str("\"p1\"").unwrap();
        let mut tasks = TasksDrive::default();
        tasks.add(Task {
            origin: Some(Origin::Board {
                project: project.clone(),
                issue: 7,
            }),
            ..titled("1", "Issue", "/a")
        });
        ask(&mut tasks, "1", "/a");
        let mut run = tasks.task("1").unwrap().runs[0].clone();
        let id = run.id.clone();
        run.outcome = Some(outcome.clone());
        tasks.run_ended("1", run, usize::MAX, false, vec![7], WINDOW);
        let fx = tasks.handle(Input::Free {
            task: "1".into(),
            from: usize::MAX,
        });
        assert!(
            has(&fx, |e| *e
                == Effect::Signal(Signal::BoardEnded {
                    project: project.clone(),
                    issue: 7,
                    task: "1".into(),
                    run: Some(id.clone()),
                    outcome: Some(outcome.clone()),
                })),
            "{fx:?}"
        );
    }
}

/// Task `id` titled so, started on issue `number` of project p1 by `origin`.
fn on_issue(id: &str, origin: Option<Origin>, number: Option<u64>) -> Task {
    Task {
        origin,
        issue: number.map(|number| crate::task::IssueRef {
            project: serde_json::from_str("\"p1\"").unwrap(),
            number,
        }),
        ..titled(id, "Issue", "/a")
    }
}

/// The signals among `fx` about task `id`'s issue.
fn issue_said(fx: &[Effect<Win>]) -> Vec<&Signal<Win>> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::Signal(s @ (Signal::IssueEnded { .. } | Signal::IssueLetGo { .. })) => Some(s),
            Effect::Signal(_)
            | Effect::Save(_)
            | Effect::SaveDismissed(_)
            | Effect::Remove(_)
            | Effect::DropMarks { .. }
            | Effect::FindPlace { .. }
            | Effect::Drive { .. }
            | Effect::WatchDrain { .. }
            | Effect::Pin { .. }
            | Effect::Cut(_)
            | Effect::Keep(_)
            | Effect::Defer(_)
            | Effect::Told { .. }
            | Effect::JudgeRemoval(_)
            | Effect::ConfirmRemoval { .. }
            | Effect::RemoveWorktree { .. }
            | Effect::CloseSession { .. }
            | Effect::GiveRoom { .. }
            | Effect::RoomFreed { .. }
            | Effect::Refresh => None,
        })
        .collect()
}

/// A task started on an issue by a tool, or by a person, tells its issue
/// how its run ended, its conversation and pull request with it; one on no
/// issue tells nothing.
#[test]
fn a_task_on_an_issue_says_its_end_whoever_started_it() {
    for (origin, number) in [(Some(Origin::Tool), Some(7)), (None, Some(7)), (None, None)] {
        let mut tasks = TasksDrive::default();
        tasks.add(on_issue("1", origin.clone(), number));
        ask(&mut tasks, "1", "/a");
        let mut run = tasks.task("1").unwrap().runs[0].clone();
        let id = run.id.clone();
        run.outcome = Some(Outcome::Stopped(Stop::TakenOver));
        run.session = Some("c1".into());
        run.pull_request = Some(crate::workflow::PrOpened {
            number: 4,
            url: "u".into(),
            at: 0,
        });
        tasks.run_ended("1", run, usize::MAX, false, Vec::new(), WINDOW);
        let fx = tasks.handle(Input::Free {
            task: "1".into(),
            from: usize::MAX,
        });
        let said = issue_said(&fx);
        match number {
            None => assert!(said.is_empty(), "{fx:?}"),
            Some(_) => assert_eq!(
                said,
                [&Signal::IssueEnded {
                    issue: tasks.task("1").unwrap().issue().unwrap(),
                    task: "1".into(),
                    run: id,
                    outcome: Outcome::Stopped(Stop::TakenOver),
                    finishes: false,
                    session: Some("c1".into()),
                    pull: Some(crate::workflow::PrOpened {
                        number: 4,
                        url: "u".into(),
                        at: 0,
                    }),
                }],
                "{origin:?}"
            ),
        }
    }
}

/// A board's task tells its issue first, then its board, so the run's
/// report is written before anything the board does on hearing it.
#[test]
fn a_board_task_tells_its_issue_before_its_board() {
    let project: crate::project::ProjectId = serde_json::from_str("\"p1\"").unwrap();
    let mut tasks = TasksDrive::default();
    tasks.add(on_issue(
        "1",
        Some(Origin::Board { project, issue: 7 }),
        Some(7),
    ));
    ask(&mut tasks, "1", "/a");
    let fx = ended_done(&mut tasks, "1");
    let order: Vec<&str> = fx
        .iter()
        .map(name)
        .filter(|n| n.contains("Ended"))
        .collect();
    assert_eq!(order, ["Signal::IssueEnded", "Signal::BoardEnded"]);
}

/// A task that finishes its issue says so with its end, whoever started it.
#[test]
fn a_task_that_finishes_its_issue_tells_it_so() {
    let mut tasks = TasksDrive::default();
    tasks.add(Task {
        finishes: true,
        ..on_issue("1", None, Some(7))
    });
    ask(&mut tasks, "1", "/a");
    let fx = ended_done(&mut tasks, "1");
    let said = issue_said(&fx);
    let [Signal::IssueEnded {
        outcome, finishes, ..
    }] = said.as_slice()
    else {
        panic!("{fx:?}");
    };
    assert_eq!((outcome, *finishes), (&Outcome::Done, true));
}

/// A task on an issue lets its hold go once its dismissal is written, and
/// not when the write failed.
#[test]
fn a_dismissal_lets_the_issue_go_only_once_written() {
    let mut tasks = TasksDrive::default();
    tasks.add(on_issue("1", None, Some(7)));
    tasks.add(on_issue("2", None, None));
    tasks.dismiss("1", WINDOW);
    let fx = tasks.handle(Input::Dismissed {
        task: "1".into(),
        written: Err("disk full".into()),
    });
    assert!(issue_said(&fx).is_empty(), "{fx:?}");
    let fx = tasks.dismiss("1", WINDOW);
    assert!(issue_said(&fx).is_empty(), "not before it is written");
    let fx = tasks.handle(Input::Dismissed {
        task: "1".into(),
        written: Ok(()),
    });
    assert_eq!(
        issue_said(&fx),
        [&Signal::IssueLetGo {
            issue: tasks.task("1").unwrap().issue().unwrap(),
            task: "1".into(),
        }]
    );
    tasks.dismiss("2", WINDOW);
    let fx = tasks.handle(Input::Dismissed {
        task: "2".into(),
        written: Ok(()),
    });
    assert!(issue_said(&fx).is_empty(), "on no issue");
    // Retried before its dismissal was written, it keeps what it took again.
    tasks.add(on_issue("3", None, Some(8)));
    tasks.dismiss("3", WINDOW);
    ask(&mut tasks, "3", "/a");
    assert!(tasks.busy("3"));
    let fx = tasks.handle(Input::Dismissed {
        task: "3".into(),
        written: Ok(()),
    });
    assert!(issue_said(&fx).is_empty(), "at work again");
}

/// A board's task that could not start once it was made fails, and says so
/// to the board.
#[test]
fn a_board_task_that_cannot_start_says_it_failed() {
    let project: crate::project::ProjectId = serde_json::from_str("\"p1\"").unwrap();
    let mut tasks = TasksDrive::default();
    tasks.add(Task {
        origin: Some(Origin::Board {
            project: project.clone(),
            issue: 7,
        }),
        ..titled("1", "Issue", "/a")
    });
    ask(&mut tasks, "1", "/a");
    let fx = tasks.not_started("1", "no agent".into(), Failure::Other, crate::Now::read());
    assert!(
        has(&fx, |e| *e
            == Effect::Signal(Signal::BoardEnded {
                project: project.clone(),
                issue: 7,
                task: "1".into(),
                run: tasks
                    .task("1")
                    .and_then(|t| t.runs.last())
                    .map(|r| r.id.clone()),
                outcome: Some(Outcome::Failed("no agent".into())),
            })),
        "{fx:?}"
    );
}

/// A board's task whose start failed once it was kept tells its issue it
/// ended failed, which the link answers as an end that keeps the issue.
#[test]
fn a_board_task_that_cannot_start_tells_its_issue_it_failed() {
    let project: crate::project::ProjectId = serde_json::from_str("\"p1\"").unwrap();
    let mut tasks = TasksDrive::default();
    tasks.add(on_issue(
        "1",
        Some(Origin::Board { project, issue: 7 }),
        Some(7),
    ));
    ask(&mut tasks, "1", "/a");
    let fx = tasks.not_started("1", "no agent".into(), Failure::Other, crate::Now::read());
    let said = issue_said(&fx);
    let [Signal::IssueEnded {
        issue,
        task,
        run,
        outcome,
        finishes,
        session,
        pull,
    }] = said.as_slice()
    else {
        panic!("{fx:?}");
    };
    assert_eq!(*outcome, Outcome::Failed("no agent".into()));
    let owed = crate::issues::link::owed_by_end(
        issue.number,
        task,
        run,
        outcome,
        *finishes,
        session.clone(),
        pull.as_ref(),
    );
    assert_eq!(
        owed,
        crate::issues::drive::Change::Report {
            number: 7,
            task: "1".into(),
            run: run.clone(),
            ended: crate::issues::RunEnd::Kept,
            pull: None,
        }
    );
}

/// A run that cannot start ends failed when nobody is watching it, a
/// schedule's; a person's only gives its place on.
#[test]
fn a_task_that_cannot_start_fails_only_when_nobody_watches_it() {
    let mut tasks = TasksDrive::default();
    tasks.add(scheduled("1"));
    tasks.add(titled("2", "Mine", "/b"));
    ask(&mut tasks, "1", "/a");
    ask(&mut tasks, "2", "/b");
    let fx = tasks.not_started("1", "no agent".into(), Failure::Other, crate::Now::read());
    let saved = fx
        .iter()
        .any(|e| written(e).is_some_and(|task| task.id == "1"));
    assert!(saved, "{fx:?}");
    match tasks.task("1").unwrap().outcome() {
        Some(Outcome::Failed(_)) => {}
        outcome
        @ (Some(Outcome::Done | Outcome::Stopped(_) | Outcome::Exhausted { .. }) | None) => {
            panic!("{outcome:?}")
        }
    }
    tasks.not_started("2", "no agent".into(), Failure::Other, crate::Now::read());
    assert_eq!(tasks.task("2").unwrap().outcome(), None);
    assert_eq!(tasks.working("2"), None);
}

#[test]
fn a_dismiss_is_kept_once_written_and_put_back_when_not() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/a"));
    tasks.add(check("2", "/a"));
    let fx = tasks.dismiss("1", WINDOW);
    assert!(has(&fx, |e| name(e) == "SaveDismissed"
        && written(e).is_some_and(|task| task.dismissed)));
    tasks.handle(Input::Dismissed {
        task: "1".into(),
        written: Ok(()),
    });
    assert!(tasks.task("1").unwrap().dismissed);
    tasks.dismiss("2", WINDOW);
    let fx = tasks.handle(Input::Dismissed {
        task: "2".into(),
        written: Err("disk full".into()),
    });
    assert!(!tasks.task("2").unwrap().dismissed);
    assert!(has(&fx, |e| *e
        == Effect::Signal(Signal::DismissFailed {
            window: WINDOW,
            why: "disk full".into()
        })));
}

#[test]
fn a_task_at_work_is_not_dismissed() {
    let mut tasks = TasksDrive::default();
    tasks.add(check("1", "/a"));
    ask(&mut tasks, "1", "/a");
    assert!(tasks.dismiss("1", WINDOW).is_empty());
    assert!(!tasks.task("1").unwrap().dismissed);
}

#[test]
fn a_failed_write_is_said_once_until_one_lands() {
    let mut tasks = TasksDrive::<Win>::default();
    let failed = |fx: &[Effect<Win>]| named(fx, "Signal::SaveFailed");
    assert!(failed(&tasks.handle(Input::Saved(Err("full".into())))));
    assert!(!failed(&tasks.handle(Input::Saved(Err("full".into())))));
    tasks.handle(Input::Saved(Ok(())));
    assert!(failed(&tasks.handle(Input::Saved(Err("full".into())))));
}

/// The history keeps the newest finished tasks of each project; one past
/// them has its file removed and its marks dropped when a place is let go.
#[test]
fn a_finished_task_past_the_history_is_let_go() {
    let mut tasks = TasksDrive::<Win>::default();
    let mut read = Vec::new();
    for n in 0..=history::KEPT {
        let mut task = check(&format!("{}", 1000 + n), "/a");
        task.runs[0].outcome = Some(Outcome::Done);
        read.push(task);
    }
    let fx = tasks.loaded(read, Default::default());
    assert_eq!(fx.iter().filter(|e| name(e) == "Remove").count(), 1);
    assert!(has(&fx, |e| name(e) == "DropMarks"
        && task_of(e) == Some("1000")));
    assert_eq!(tasks.tasks().len(), history::KEPT);
    assert_eq!(tasks.removed(Path::new("/a")), 1);
}

#[test]
fn tasks_read_at_boot_come_before_those_added_meanwhile() {
    let mut tasks = TasksDrive::<Win>::default();
    tasks.add(check("2", "/a"));
    tasks.loaded(vec![check("1", "/a"), check("2", "/a")], Default::default());
    let ids: Vec<&str> = tasks.tasks().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["1", "2"]);
}

#[test]
fn only_a_first_drive_is_off_screen() {
    let mut tasks = TasksDrive::<Win>::default();
    tasks.drive_off_screen("1");
    assert!(tasks.take_off_screen("1"));
    assert!(!tasks.take_off_screen("1"));
}

#[test]
fn a_task_begins_as_its_kind_and_a_tools_first_drive_is_off_screen() {
    let mut tasks = TasksDrive::<Win>::default();
    tasks.add(check("1", "/a"));
    tasks.add(titled("2", "Mine", "/b"));
    tasks.add(titled("3", "A tool's", "/c"));
    tasks.drive_off_screen("3");
    assert_eq!(begun(&tasks.begin("1", true, crate::Now::read())), "Check");
    let off = |begun| match begun {
        Begin::Session { off_screen, .. } => off_screen,
        begun @ (Begin::Check(_) | Begin::Refused { .. }) => panic!("{begun:?}"),
    };
    assert!(!off(tasks.begin("2", true, crate::Now::read())));
    assert!(off(tasks.begin("3", true, crate::Now::read())));
    // Only its first drive: a Resume a person presses later shows.
    assert!(!off(tasks.begin("3", true, crate::Now::read())));
}

#[test]
fn a_task_whose_folder_is_gone_or_with_nothing_to_run_is_refused() {
    let mut tasks = TasksDrive::<Win>::default();
    tasks.add(titled("1", "Mine", "/b"));
    match tasks.begin("1", false, crate::Now::read()) {
        Begin::Refused { why, .. } => {
            assert!(
                why.starts_with("The folder that task works in is gone"),
                "{why}"
            )
        }
        begun @ (Begin::Check(_) | Begin::Session { .. }) => panic!("{begun:?}"),
    }
    assert_eq!(
        begun(&tasks.begin("9", true, crate::Now::read())),
        "Refused"
    );
}

/// A session that did not start because its agent is no longer configured
/// is what the preflight would have blocked, found late.
#[test]
fn a_session_not_started_for_a_gone_agent_fails_as_found_late() {
    let mut tasks = TasksDrive::<Win>::default();
    tasks.add(scheduled("1"));
    ask(&mut tasks, "1", "/a");
    tasks.session_not_started("1", true, crate::Now::read());
    let run = tasks.task("1").unwrap().runs.last().unwrap().clone();
    assert_eq!(
        run.failure,
        Some(crate::preflight::found_late(crate::preflight::About::Agent))
    );
}

/// A check is retried at once and asks for its place; anything else is
/// asked about first.
#[test]
fn a_check_is_retried_at_once_from_its_one_step_and_others_are_not() {
    let mut tasks = TasksDrive::<Win>::default();
    tasks.add(check("1", "/a"));
    tasks.add(titled("2", "Mine", "/b"));
    let (retry, fx) = tasks.retry_asked("1", "1b".into(), WINDOW);
    assert_eq!(retry, Retry::AtOnce);
    assert_eq!(saves(&fx), 1);
    assert!(asks(&fx, "1"));
    assert_eq!(tasks.task("1").unwrap().runs.len(), 2);
    let (retry, fx) = tasks.retry_asked("2", "2b".into(), WINDOW);
    assert_eq!(retry, Retry::Confirm);
    assert!(fx.is_empty());
}

/// A Resume its preflight refuses is said where it was pressed; one it
/// lets through asks for its place.
#[test]
fn a_resume_refused_is_said_and_one_let_through_asks() {
    let mut tasks = TasksDrive::<Win>::default();
    let fx = tasks.resume("1", Some("no agent".into()), WINDOW);
    assert_eq!(
        fx,
        [Effect::Signal(Signal::NotResumed {
            window: WINDOW,
            why: "no agent".into()
        })]
    );
    tasks.add(check("1", "/a"));
    let fx = tasks.resume("1", None, WINDOW);
    assert!(asks(&fx, "1"), "{fx:?}");
}

fn starting(place: crate::workflow::Place) -> crate::task::Starting {
    let template = crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.place == place)
        .expect("a workflow working there");
    crate::task::Starting {
        project: PathBuf::from("/p"),
        template,
        brief: Brief {
            title: "Tidy".into(),
            body: String::new(),
            instructions: None,
            closes: None,
        },
        origin: Some(Origin::Tool),
        issue: None,
        grant: Default::default(),
        agent: None,
        permissions: None,
        plan: None,
        mode: None,
        column: None,
        finishes: false,
    }
}

fn launch(place: crate::workflow::Place) -> Launch {
    Launch::off_screen(&[], starting(place), None, Some("a".into())).unwrap()
}

fn told<W>(fx: &[Effect<W>]) -> Option<&Placed> {
    fx.iter().find_map(|e| match e {
        Effect::Told { placed, .. } => Some(placed),
        Effect::Save(_)
        | Effect::SaveDismissed(_)
        | Effect::Remove(_)
        | Effect::DropMarks { .. }
        | Effect::FindPlace { .. }
        | Effect::Drive { .. }
        | Effect::WatchDrain { .. }
        | Effect::Pin { .. }
        | Effect::Cut(_)
        | Effect::Keep(_)
        | Effect::Defer(_)
        | Effect::JudgeRemoval(_)
        | Effect::ConfirmRemoval { .. }
        | Effect::RemoveWorktree { .. }
        | Effect::CloseSession { .. }
        | Effect::GiveRoom { .. }
        | Effect::RoomFreed { .. }
        | Effect::Signal(_)
        | Effect::Refresh => None,
    })
}

/// A start refused by what blocks it is told so under its id, and keeps
/// nothing.
#[test]
fn a_start_off_screen_refused_is_told_and_keeps_nothing() {
    let mut tasks = TasksDrive::<Win>::default();
    let fx = tasks.start_off_screen("t".into(), Err("no agent".into()), WINDOW);
    assert_eq!(told(&fx), Some(&Placed::Refused("no agent".into())));
    assert!(tasks.tasks().is_empty());
}

/// On the checkout, its project is kept first; with the window still open
/// it is kept as a task with its origin, asks for its place, and its first
/// drive is off screen.
#[test]
fn a_start_off_screen_keeps_its_project_then_its_task_and_asks() {
    let mut tasks = TasksDrive::<Win>::default();
    let fx = tasks.start_off_screen(
        "t".into(),
        Ok(launch(crate::workflow::Place::Checkout)),
        WINDOW,
    );
    assert_eq!(fx.first().map(name), Some("Keep"), "the project kept first");
    let start = fx.into_iter().next().and_then(start_of).unwrap();
    assert_eq!(start.launch.dir(), Path::new("/p"));
    assert!(tasks.tasks().is_empty(), "nothing kept before its project");
    let mut workspace =
        crate::workspace::WorkspaceDrive::new(crate::workspace::Workspace::seeded("/other"));
    let project =
        crate::project::Project::new(crate::project::ProjectId::mint(1), None, "/p".into());
    let (fx, _) = link::keep(&mut tasks, Some(&mut workspace), Some(&project), start);
    assert!(
        workspace
            .roots
            .iter()
            .any(|root| root.path == Path::new("/p")),
        "its project kept in the window's workspace"
    );
    assert_eq!(workspace.active_root, 0, "and not put on screen");
    assert_eq!(saves(&fx), 1);
    assert!(asks(&fx, "t"));
    assert_eq!(tasks.task("t").unwrap().origin, Some(Origin::Tool));
    let fx = ask(&mut tasks, "t", "/p");
    assert!(drives(&fx, "t"));
    match tasks.begin("t", true, crate::Now::read()) {
        Begin::Session { off_screen, .. } => assert!(off_screen),
        Begin::Check(_) | Begin::Refused { .. } => panic!("a session's run"),
    }
}

/// A window gone before its project is kept refuses the start, keeping no
/// task.
#[test]
fn a_start_off_screen_whose_window_went_is_refused() {
    let mut tasks = TasksDrive::<Win>::default();
    let start = OffScreen {
        task: "t".into(),
        launch: Box::new(launch(crate::workflow::Place::Checkout)),
        window: WINDOW,
    };
    let (fx, _) = link::keep(&mut tasks, None, None, start);
    assert_eq!(
        told(&fx),
        Some(&Placed::Refused("the window closed".into()))
    );
    assert!(tasks.tasks().is_empty());
}

/// On a worktree, the cut goes first: a failed cut is told, one that lands
/// keeps the project on the worktree.
#[test]
fn a_start_off_screen_on_a_worktree_is_cut_first() {
    let mut tasks = TasksDrive::<Win>::default();
    let fx = tasks.start_off_screen(
        "t".into(),
        Ok(launch(crate::workflow::Place::Worktree)),
        WINDOW,
    );
    assert_eq!(fx.first().map(name), Some("Cut"), "cut first");
    let start = fx.into_iter().next().and_then(start_of).unwrap();
    let cut = |made: Result<crate::task::Worktree, String>| Input::Cut {
        start: start.clone(),
        made,
    };
    let fx = tasks.handle(cut(Err("not a repository".into())));
    assert_eq!(told(&fx), Some(&Placed::Refused("not a repository".into())));
    let fx = tasks.handle(cut(Ok(crate::task::Worktree {
        dir: "/w".into(),
        branch: "onehand/tidy".into(),
        forge: None,
        start: crate::base::Point {
            name: "origin/main".into(),
            commit: "abc".into(),
            into: Some("main".into()),
        },
    })));
    let names: Vec<_> = fx.iter().map(name).collect();
    assert_eq!(names, ["Keep"], "{fx:?}");
    let start = fx.into_iter().next().and_then(start_of).unwrap();
    assert_eq!(start.launch.dir(), Path::new("/w"));
}

/// A session's run begins with what its task was given.
#[test]
fn a_sessions_run_begins_with_its_grant() {
    let mut tasks = TasksDrive::<Win>::default();
    let mut mine = titled("1", "Mine", "/b");
    mine.grant.tools = vec!["start_task".into()];
    tasks.add(mine);
    match tasks.begin("1", true, crate::Now::read()) {
        Begin::Session { grant, .. } => assert_eq!(grant.tools, ["start_task"]),
        Begin::Check(_) | Begin::Refused { .. } => panic!("a session's run"),
    }
}

/// Where a driven task landed is told to whoever asked: begun, refused
/// for its reason, or its window gone, which also lets its place go.
#[test]
fn a_drive_tells_where_its_task_landed() {
    let mut tasks = TasksDrive::<Win>::default();
    let driven = |tasks: &mut TasksDrive<Win>, started| {
        let fx = tasks.handle(Input::Driven {
            task: "1".into(),
            started,
        });
        told(&fx).cloned()
    };
    assert_eq!(driven(&mut tasks, Ok(())), Some(Placed::Started));
    assert_eq!(
        driven(&mut tasks, Err("no".into())),
        Some(Placed::Refused("no".into()))
    );
    tasks.add(titled("2", "Mine", "/b"));
    let fx = ask(&mut tasks, "2", "/b");
    assert!(drives(&fx, "2"));
    let fx = tasks.handle(Input::NotDriven("2".into()));
    assert_eq!(
        told(&fx),
        Some(&Placed::Refused("the window closed".into()))
    );
    assert!(!tasks.busy("2"), "its place let go");
}

fn facts(folder: &str) -> Box<crate::git::worktree::removal::Facts> {
    Box::new(crate::git::worktree::removal::Facts {
        folder: PathBuf::from(folder),
        branch: Some("b".into()),
        expected: Some("b".into()),
        uncommitted: Ok(Vec::new()),
        merged: Ok(None),
        past_merge: Ok(0),
        users: Vec::new(),
    })
}

/// *Remove worktree…* is judged and asked first; once confirmed it is
/// judged again, removed, and kept with the task, its button waiting
/// meanwhile; a refusal as things stand is said instead.
#[test]
fn a_worktree_is_judged_asked_judged_again_then_removed() {
    use crate::git::worktree::removal::{Judged, Removed};
    let mut tasks = TasksDrive::<Win>::default();
    tasks.add(titled("1", "Mine", "/w"));
    let judged = |tasks: &mut TasksDrive<Win>, confirmed, judged| {
        let asked = Judging {
            task: "1".into(),
            dir: PathBuf::from("/w"),
            repo: PathBuf::from("/r"),
            branch: Some("b".into()),
            forge: None,
            confirmed,
            window: WINDOW,
        };
        tasks.handle(Input::Judged { asked, judged })
    };
    let fx = tasks.remove_worktree("1", false, WINDOW);
    assert!(has(&fx, |e| *e
        == Effect::JudgeRemoval(Judging {
            task: "1".into(),
            dir: PathBuf::from("/w"),
            repo: PathBuf::from("/w"),
            branch: None,
            forge: None,
            confirmed: false,
            window: WINDOW,
        })));
    assert_eq!(tasks.acting("1"), Some(Act::RemoveWorktree));
    let remove = Judged::Remove {
        branch: Some("b".into()),
        why: "merged".into(),
    };
    let fx = judged(&mut tasks, false, Some((facts("/w"), remove.clone())));
    assert!(named(&fx, "ConfirmRemoval"));
    assert_eq!(tasks.acting("1"), None);
    // The window went before what uses the folder was read: nothing more.
    let _ = tasks.remove_worktree("1", true, WINDOW);
    let fx = judged(&mut tasks, true, None);
    assert!(!named(&fx, "RemoveWorktree"));
    assert_eq!(tasks.acting("1"), None);
    let fx = judged(
        &mut tasks,
        true,
        Some((facts("/w"), Judged::Refused(vec!["no".into()]))),
    );
    assert!(named(&fx, "Signal::NotRemoved"));
    let fx = judged(&mut tasks, true, Some((facts("/w"), remove)));
    assert!(has(&fx, |e| *e
        == Effect::RemoveWorktree {
            task: "1".into(),
            repo: PathBuf::from("/r"),
            folder: PathBuf::from("/w"),
            branch: Some("b".into()),
            window: WINDOW,
        }));
    assert_eq!(tasks.acting("1"), Some(Act::RemoveWorktree));
    let fx = tasks.handle(Input::WorktreeRemoved {
        task: "1".into(),
        window: WINDOW,
        folder: PathBuf::from("/w"),
        branch: Some("b".into()),
        removed: Ok(Removed { branch_kept: None }),
    });
    assert_eq!(saves(&fx), 1);
    assert!(tasks.task("1").unwrap().worktree_removed);
    assert!(named(&fx, "Signal::Removed"));
    assert_eq!(tasks.acting("1"), None);
}

#[test]
fn a_tasks_worktree_removed_is_forgotten_by_its_project() {
    use crate::project::{MadeBy, Project, ProjectId, Projects, ProjectsDrive, Worktree};
    let mut project = Project::new(ProjectId::mint(1), None, "/r".into());
    project.worktrees.push(Worktree {
        path: "/w/sub".into(),
        branch: "b".into(),
        issue: None,
        from: None,
        start: None,
        made_by: MadeBy::Run,
        offload: None,
        build_pin: None,
    });
    let mut projects = ProjectsDrive::new(Projects::from_iter([project.clone()]), "/data".into());
    let mut tasks = TasksDrive::<Win>::default();
    let removed = |result| Input::WorktreeRemoved {
        task: "1".into(),
        window: WINDOW,
        folder: PathBuf::from("/w"),
        branch: Some("b".into()),
        removed: result,
    };
    let (_, said) =
        super::link::worktree_removed(&mut tasks, &mut projects, removed(Err("locked".into())));
    assert!(said.is_empty(), "a removal that failed forgets nothing");
    let (_, said) = super::link::worktree_removed(
        &mut tasks,
        &mut projects,
        removed(Ok(crate::git::worktree::removal::Removed {
            branch_kept: None,
        })),
    );
    assert!(!said.is_empty(), "written");
    assert!(projects.get(&project.id).unwrap().worktrees.is_empty());
}

fn room(repo: &str, workflow: &str, step: &str) -> crate::task::rooms::RoomKey {
    crate::task::rooms::RoomKey {
        repo: PathBuf::from(repo),
        workflow: workflow.into(),
        step: step.into(),
    }
}

/// The tasks `fx` gives room to, in order.
fn given<W>(fx: &[Effect<W>]) -> Vec<&str> {
    fx.iter()
        .filter(|e| name(e) == "GiveRoom")
        .filter_map(task_of)
        .collect()
}

#[test]
fn a_full_step_queues_the_second_task_and_grants_it_when_the_first_leaves() {
    let mut tasks: TasksDrive<Win> = TasksDrive::default();
    let key = room("/a", "w", "build");
    assert_eq!(given(&tasks.ask_room("1", key.clone(), 1)), ["1"]);
    assert!(given(&tasks.ask_room("2", key.clone(), 1)).is_empty());
    assert!(given(&tasks.ask_room("3", key.clone(), 1)).is_empty());
    assert_eq!(tasks.waits_for_room("2"), Some("build"));
    assert_eq!(tasks.room_at(&key), (1, 2));
    // Asking again keeps its place.
    assert!(given(&tasks.ask_room("2", key.clone(), 1)).is_empty());
    assert_eq!(tasks.room_at(&key), (1, 2));

    // First in, first out.
    assert_eq!(given(&tasks.leave_room("1")), ["2"]);
    assert_eq!(tasks.waits_for_room("2"), None);
    assert_eq!(tasks.waits_for_room("3"), Some("build"));
    assert_eq!(given(&tasks.leave_room("2")), ["3"]);
    assert_eq!(tasks.room_at(&key), (1, 0));
    assert!(given(&tasks.leave_room("2")).is_empty(), "left once");
}

#[test]
fn an_ended_holder_frees_its_room() {
    let mut tasks = TasksDrive::default();
    tasks.add(titled("1", "First", "/a"));
    tasks.add(titled("2", "Second", "/b"));
    let key = room("/a", "w", "build");
    tasks.ask_room("1", key.clone(), 1);
    tasks.ask_room("2", key.clone(), 1);
    let mut run = tasks.task("1").unwrap().runs[0].clone();
    run.outcome = Some(Outcome::Done);
    let fx = tasks.run_ended("1", run, usize::MAX, false, Vec::new(), WINDOW);
    assert_eq!(given(&fx), ["2"], "{fx:?}");
    assert_eq!(tasks.room_at(&key), (1, 0));
}

#[test]
fn a_stopped_waiter_leaves_the_queue() {
    let mut tasks = TasksDrive::default();
    tasks.add(titled("1", "First", "/a"));
    tasks.add(titled("2", "Second", "/b"));
    tasks.add(titled("3", "Third", "/c"));
    let key = room("/a", "w", "build");
    tasks.ask_room("1", key.clone(), 1);
    tasks.ask_room("2", key.clone(), 1);
    tasks.ask_room("3", key.clone(), 1);
    let mut run = tasks.task("2").unwrap().runs[0].clone();
    run.outcome = Some(Outcome::Stopped(Stop::ByPerson));
    let fx = tasks.run_ended("2", run, usize::MAX, false, Vec::new(), WINDOW);
    assert!(given(&fx).is_empty(), "{fx:?}");
    assert_eq!(tasks.waits_for_room("2"), None);
    assert_eq!(tasks.room_at(&key), (1, 1));
    assert_eq!(given(&tasks.leave_room("1")), ["3"], "the next in line");
}

#[test]
fn room_is_counted_per_repo_workflow_and_step() {
    let mut tasks: TasksDrive<Win> = TasksDrive::default();
    let key = room("/a", "w", "build");
    tasks.ask_room("1", key.clone(), 1);
    for (id, other) in [
        ("2", room("/b", "w", "build")),
        ("3", room("/a", "v", "build")),
        ("4", room("/a", "w", "test")),
    ] {
        assert_eq!(given(&tasks.ask_room(id, other.clone(), 1)), [id]);
        assert_eq!(tasks.room_at(&other), (1, 0));
    }
    assert_eq!(tasks.room_at(&key), (1, 0));
    // A limit of two holds two; the asking run's limit is the one used.
    assert_eq!(given(&tasks.ask_room("5", key.clone(), 2)), ["5"]);
    assert!(given(&tasks.ask_room("6", key.clone(), 2)).is_empty());
    assert_eq!(tasks.room_at(&key), (2, 1));
    // Moving on to another step gives the room up at the first.
    assert_eq!(
        given(&tasks.ask_room("1", room("/a", "w", "test"), 2)),
        ["6", "1"]
    );
}

/// Where room freed, whoever held it: a task leaving the step, or ending
/// while it held room there. A waiter leaving frees none.
fn freed<W>(fx: &[Effect<W>]) -> Vec<&Path> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::RoomFreed { repo } => Some(repo.as_path()),
            _ => None,
        })
        .collect()
}

#[test]
fn room_freeing_is_said_whoever_held_it() {
    let mut tasks = TasksDrive::default();
    tasks.add(titled("1", "First", "/a"));
    tasks.add(titled("2", "Second", "/a"));
    let key = room("/a", "w", "build");
    assert!(freed(&tasks.ask_room("1", key.clone(), 2)).is_empty());
    assert!(freed(&tasks.ask_room("2", key.clone(), 2)).is_empty());
    assert_eq!(freed(&tasks.leave_room("1")), [Path::new("/a")]);
    assert!(freed(&tasks.leave_room("1")).is_empty(), "freed once");
    let mut run = tasks.task("2").unwrap().runs[0].clone();
    run.outcome = Some(Outcome::Stopped(crate::workflow::Stop::ByPerson));
    let fx = tasks.run_ended("2", run, usize::MAX, false, Vec::new(), WINDOW);
    assert_eq!(freed(&fx), [Path::new("/a")], "{fx:?}");
}

#[test]
fn room_reads_a_limited_steps_room_by_its_template() {
    let mut template = crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    template.steps[0].limit = Some(2);
    let repo = PathBuf::from("/a");
    let key = crate::task::rooms::RoomKey::at(&repo, &template, 0).unwrap();
    assert_eq!(key, room("/a", "builtin:branch", &template.steps[0].id));
    assert_eq!(crate::task::rooms::RoomKey::at(&repo, &template, 99), None);
    let mut tasks: TasksDrive<Win> = TasksDrive::default();
    for task in ["1", "2", "3"] {
        let _ = tasks.ask_room(task, key.clone(), 2);
    }
    let room = tasks.room(&repo, &template, 0).unwrap();
    assert_eq!((room.limit, room.holding, room.waiting), (2, 2, 1));
    assert_eq!(tasks.room(&repo, &template, 1), None, "not limited");
}

/// A task a board holds is not let go of by a person: it is the board's.
#[test]
fn dismiss_refuses_a_held_task() {
    let mut tasks = TasksDrive::default();
    tasks.add(titled("1", "Issue", "/a"));
    tasks.set_held(std::collections::HashSet::from(["1".to_string()]));
    let fx = tasks.dismiss("1", WINDOW);
    assert!(
        has(&fx, |e| *e
            == Effect::Signal(Signal::DismissFailed {
                window: WINDOW,
                why: "It is on its board; remove it from the board first".into(),
            })),
        "{fx:?}"
    );
    assert!(!tasks.task("1").unwrap().dismissed);
}

/// The cap applied as the tasks are read passes over what the boards hold,
/// told before the read lands.
#[test]
fn loaded_caps_nothing_it_was_told_is_held() {
    let n = crate::task::history::KEPT + 1;
    let read: Vec<Task> = (0..n)
        .map(|i| {
            let mut t = titled(&i.to_string(), "Issue", "/a");
            t.runs[0].resume(0);
            t.runs[0].stopped(Stop::ByPerson, 0);
            for move_ in &mut t.runs[0].history {
                move_.at = i as u64;
            }
            t
        })
        .collect();
    let mut tasks = TasksDrive::<Win>::default();
    let _ = tasks.loaded(read, std::collections::HashSet::from(["0".to_string()]));
    assert!(tasks.task("0").is_some(), "held, so kept though oldest");
}

/// A task done in one column of its board, on its branch.
fn worked(id: &str) -> Task {
    let mut task = titled(id, "Issue", "/wt");
    task.setup.repo = PathBuf::from("/repo");
    task.runs[0].setup.repo = PathBuf::from("/repo");
    task.runs[0].setup.branch = Some("workflow/issue".into());
    task.runs[0].setup.forge = Some("GitHub".into());
    task.runs[0].setup.agent = Some("old".into());
    task.runs[0].outcome = Some(Outcome::Done);
    task
}

fn current() -> crate::workflow::Current {
    crate::workflow::Current {
        agent: Some("new".into()),
        mode: None,
        check: Some("make check".into()),
        timeout: None,
        permissions: None,
    }
}

fn next_template() -> crate::workflow::Template {
    crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap()
}

#[test]
fn next_run_starts_at_the_first_step_carrying_nothing() {
    let mut tasks = TasksDrive::default();
    tasks.add(worked("1"));
    let fx = tasks
        .next_run(
            "1",
            "r2".into(),
            next_template(),
            current(),
            "Ship".into(),
            WINDOW,
        )
        .unwrap();
    assert!(named(&fx, "Save"), "{fx:?}");
    let task = tasks.task("1").unwrap();
    let run = task.runs().last().unwrap();
    assert_eq!((run.id.as_str(), run.step), ("r2", 0));
    assert_eq!(run.column.as_deref(), Some("Ship"));
    assert!(run.outcome.is_none());
    assert_eq!(task.runs().len(), 2);
}

#[test]
fn next_run_keeps_the_place_and_takes_current_settings() {
    let mut tasks = TasksDrive::default();
    tasks.add(worked("1"));
    let _ = tasks.next_run(
        "1",
        "r2".into(),
        next_template(),
        current(),
        "Ship".into(),
        WINDOW,
    );
    let setup = &tasks.task("1").unwrap().runs().last().unwrap().setup;
    assert_eq!(setup.dir, PathBuf::from("/wt"));
    assert_eq!(setup.repo, PathBuf::from("/repo"));
    assert_eq!(setup.branch.as_deref(), Some("workflow/issue"));
    assert_eq!(setup.forge.as_deref(), Some("GitHub"));
    assert_eq!(setup.agent.as_deref(), Some("new"));
    assert_eq!(setup.check.as_deref(), Some("make check"));
}

#[test]
fn next_run_is_refused_on_a_removed_worktree_and_at_work() {
    let mut tasks = TasksDrive::default();
    let mut gone = worked("1");
    gone.worktree_removed = true;
    tasks.add(gone);
    assert!(tasks
        .next_run(
            "1",
            "r2".into(),
            next_template(),
            current(),
            "Ship".into(),
            WINDOW
        )
        .is_err_and(|why| why.contains("worktree")));
    tasks.add(worked("2"));
    ask(&mut tasks, "2", "/wt2");
    assert!(tasks
        .next_run(
            "2",
            "r2".into(),
            next_template(),
            current(),
            "Ship".into(),
            WINDOW
        )
        .is_err());
}

#[test]
fn next_run_is_driven_off_screen() {
    let mut tasks = TasksDrive::default();
    tasks.add(worked("1"));
    let _ = tasks.next_run(
        "1",
        "r2".into(),
        next_template(),
        current(),
        "Ship".into(),
        WINDOW,
    );
    assert!(tasks.take_off_screen("1"));
}

/// A visit of step `step`, ended, keeping `output`.
fn kept(id: u32, step: &str, output: Option<&str>) -> crate::workflow::Visit {
    crate::workflow::Visit {
        id,
        step: step.into(),
        started_at: 1,
        ended_at: Some(2),
        start: None,
        end: None,
        output: output.map(Into::into),
        why: None,
        command: None,
        ran_with: None,
    }
}

#[test]
fn next_run_is_handed_the_last_kept_answer() {
    let mut tasks = TasksDrive::default();
    let mut task = worked("1");
    task.runs[0].template = next_template();
    task.runs[0].visits = vec![
        kept(1, "plan", Some("first plan")),
        kept(2, "implement", Some("not kept")),
        kept(3, "plan", Some("second plan")),
        kept(4, "verify", Some("make check failed")),
    ];
    tasks.add(task);
    let _ = tasks.next_run(
        "1",
        "r2".into(),
        next_template(),
        current(),
        "Ship".into(),
        WINDOW,
    );
    let run = tasks.task("1").unwrap().runs().last().unwrap().clone();
    assert_eq!(run.handover.as_deref(), Some("second plan"));
}

#[test]
fn next_run_after_no_kept_answer_is_handed_nothing() {
    let mut tasks = TasksDrive::default();
    tasks.add(worked("1"));
    let _ = tasks.next_run(
        "1",
        "r2".into(),
        next_template(),
        current(),
        "Ship".into(),
        WINDOW,
    );
    let run = tasks.task("1").unwrap().runs().last().unwrap().clone();
    assert_eq!(run.handover, None);
}

#[test]
fn a_retried_run_hands_on_what_it_carried_or_was_handed() {
    let mut tasks = TasksDrive::default();
    let mut task = worked("1");
    task.runs[0].template = next_template();
    // A retry from verify: plan's answer carried, no visit of its own.
    task.runs[0]
        .outputs
        .insert("plan".into(), "carried plan".into());
    tasks.add(task);
    let _ = tasks.next_run(
        "1",
        "r2".into(),
        next_template(),
        current(),
        "Ship".into(),
        WINDOW,
    );
    let run = tasks.task("1").unwrap().runs().last().unwrap().clone();
    assert_eq!(run.handover.as_deref(), Some("carried plan"));

    let mut tasks = TasksDrive::default();
    let mut task = worked("2");
    // A run that never made a visit, handed something itself.
    task.runs[0].handover = Some("from before".into());
    tasks.add(task);
    let _ = tasks.next_run(
        "2",
        "r2".into(),
        next_template(),
        current(),
        "Ship".into(),
        WINDOW,
    );
    let run = tasks.task("2").unwrap().runs().last().unwrap().clone();
    assert_eq!(run.handover.as_deref(), Some("from before"));
}

/// Asked for a next run it cannot have, a task still tells its issue that
/// new work was asked for; one that can have it says nothing, since taking
/// the issue does.
#[test]
fn a_next_run_asked_for_and_refused_still_tells_its_issue() {
    let mut tasks: TasksDrive<Win> = TasksDrive::default();
    let mut gone = on_issue("1", None, Some(7));
    gone.worktree_removed = true;
    let issue = gone.issue().unwrap();
    tasks.add(gone);
    tasks.add(on_issue("2", None, Some(8)));
    let (why, fx) = tasks.ask_next_run("1");
    assert_eq!(why.as_deref(), Some("Its worktree was removed"));
    assert_eq!(fx.len(), 1);
    assert!(has(&fx, |e| matches!(
        e,
        Effect::Signal(Signal::IssueAskedAgain { issue: told }) if *told == issue
    )));
    let (why, fx) = tasks.ask_next_run("2");
    assert_eq!((why, fx.len()), (None, 0));
}

// A change of onehand's own to a checkout.

const RENAMED: &str = "the branch is being renamed";

fn seat(name: &str, folder: &str, works: bool) -> Seat {
    Seat {
        name: name.into(),
        folders: vec![folder.into()],
        works,
    }
}

/// `/a` and its sub-folder are one checkout, `/b` another.
fn places() -> HashMap<PathBuf, PathBuf> {
    [("/a", "/a"), ("/a/sub", "/a"), ("/b", "/b")]
        .map(|(folder, at)| (PathBuf::from(folder), PathBuf::from(at)))
        .into()
}

fn begin(tasks: &mut TasksDrive<Win>, seats: &[Seat]) -> Begun {
    tasks.begin_change(Path::new("/a"), RENAMED, seats, &places())
}

/// The reason a change was refused.
fn refusal(begun: Begun) -> String {
    match begun {
        Begun::Refused(why) => why,
        Begun::Marked | Begun::LookUp(_) => panic!("{begun:?}"),
    }
}

#[test]
fn a_change_is_refused_while_a_session_works_in_the_checkout() {
    let mut tasks = TasksDrive::default();
    let mut seats = vec![seat("One", "/a/sub", true), seat("Far", "/b", true)];
    assert_eq!(
        refusal(begin(&mut tasks, &seats)),
        "Session “One” is still working here. Try again once it has finished"
    );
    seats.push(seat("Two", "/a", true));
    assert_eq!(
        refusal(begin(&mut tasks, &seats)),
        "Session “One” and 1 more are still working here. Try again once they have finished"
    );
    assert_eq!(tasks.changing(Path::new("/a")), None, "nothing was marked");
    // One given the checkout beside its own folder works in it too.
    let mut given = seat("Given", "/b", true);
    given.folders.push("/a".into());
    assert!(refusal(begin(&mut tasks, &[given])).contains("Given"));
    let idle = [seat("One", "/a/sub", false), seat("Far", "/b", true)];
    assert_eq!(begin(&mut tasks, &idle), Begun::Marked);
}

/// A folder nobody looked up is never taken for free: it is asked for.
#[test]
fn a_change_waits_for_every_folder_to_be_looked_up() {
    let mut tasks = TasksDrive::<Win>::default();
    let seats = [seat("New", "/link", true)];
    assert_eq!(
        begin(&mut tasks, &seats),
        Begun::LookUp(vec!["/link".into()])
    );
    let mut places = places();
    places.insert("/link".into(), "/a".into());
    let begun = tasks.begin_change(Path::new("/a"), RENAMED, &seats, &places);
    assert!(refusal(begun).contains("New"));
}

#[test]
fn a_change_is_refused_where_a_task_holds_the_place() {
    let mut tasks = TasksDrive::default();
    tasks.add(titled("1", "First", "/a"));
    ask(&mut tasks, "1", "/a");
    // Its own session is working too: the task is what is named.
    assert_eq!(
        refusal(begin(&mut tasks, &[seat("Lane", "/a", true)])),
        "Task “First” is still working here. Try again once it has finished"
    );
    ended_done(&mut tasks, "1");
    assert_eq!(begin(&mut tasks, &[]), Begun::Marked);
}

/// **The other order**: what comes while the checkout is being changed waits,
/// and starts once that is over, first in first out.
#[test]
fn a_task_asking_during_a_change_waits_for_its_end() {
    let mut tasks = TasksDrive::default();
    for (id, title) in [("1", "First"), ("2", "Second"), ("3", "Far")] {
        tasks.add(titled(id, title, "/a"));
    }
    assert_eq!(
        begin(&mut tasks, &[seat("Far", "/b", false)]),
        Begun::Marked
    );
    let fx = ask(&mut tasks, "1", "/a");
    assert!(!drives(&fx, "1"), "{fx:?}");
    let said = "First is queued for a: the branch is being renamed".to_string();
    assert_eq!(told(&fx), Some(&Placed::Queued(said)));
    ask(&mut tasks, "2", "/a");
    assert!(drives(&ask(&mut tasks, "3", "/b"), "3"), "another checkout");
    // A session elsewhere goes on; one nobody has looked up is held up.
    assert_eq!(tasks.changing(Path::new("/b")), None);
    assert_eq!(tasks.changing(Path::new("/new")), Some(RENAMED));
    // Nor is a run's session, looked up or not: its task holds a place, which
    // no change is let into, and its step's prompt never waits.
    tasks.add(titled("4", "Linked", "/link"));
    ask(&mut tasks, "4", "/c");
    assert_eq!(tasks.changing(Path::new("/link")), None);
    assert_eq!(
        refusal(begin(&mut tasks, &[])),
        "Wait a moment: the branch is being renamed"
    );
    let fx = tasks.end_change(Path::new("/a"));
    assert!(drives(&fx, "1") && !drives(&fx, "2"), "{fx:?}");
    assert_eq!(tasks.changing(Path::new("/a")), None);
    assert!(drives(&ended_done(&mut tasks, "1"), "2"));
}
