use super::*;
use crate::issues::drive::Change;
use crate::issues::{Holder, Issues, RunEnd};
use crate::project::ProjectId;
use crate::task::work::{Act, WorkFilter};
use crate::task::{Group, IssueRef};
use crate::workflow::{builtin, Brief, Setup};
use std::path::PathBuf;

fn p1() -> ProjectId {
    ProjectId::mint(1)
}

fn p2() -> ProjectId {
    ProjectId::mint(2)
}

/// A task with id `id`, started on issue `number` of `project`, last moved
/// at `at` seconds.
fn task_on(project: ProjectId, number: u64, id: &str, at: u64) -> Task {
    let mut task = Task::new(
        id.into(),
        builtin::all().remove(0),
        Brief {
            title: format!("Work {id}"),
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
    task.issue = Some(IssueRef { project, number });
    task.runs[0].history.push(crate::workflow::Transition {
        at,
        from: String::new(),
        to: String::new(),
        why: String::new(),
    });
    task
}

/// The work on the issues with `current`, a task by its id, the one each
/// speaks of.
fn of_current(tasks: &[Task], current: &str) -> ByNumber {
    of_file(
        &issues_file(&p1()),
        tasks.iter(),
        |_| None,
        |_| {
            Some(Holder::Task {
                task: current.into(),
                run: "r".into(),
            })
        },
    )
}

fn of(tasks: &[Task]) -> ByNumber {
    of_file(&issues_file(&p1()), tasks.iter(), |_| None, |_| None)
}

#[test]
fn only_a_task_on_an_issue_of_the_file_is_asked_what_it_is_doing() {
    let mut none = task_on(p1(), 5, "t-none", 40);
    none.issue = None;
    let tasks = [
        task_on(p1(), 5, "t-here", 10),
        task_on(p2(), 5, "t-elsewhere", 20),
        none,
    ];
    let asked = std::cell::RefCell::new(Vec::new());
    let by = of_file(
        &issues_file(&p1()),
        tasks.iter(),
        |task| {
            asked.borrow_mut().push(task.id.clone());
            Some(Working::Running)
        },
        |_| {
            Some(Holder::Task {
                task: "t-here".into(),
                run: "r".into(),
            })
        },
    );
    assert_eq!(asked.into_inner(), ["t-here"]);
    let worked = by[&5].in_hand.as_ref().unwrap();
    assert_eq!(worked.work.group, Group::Running);
}

/// No work holds the issue and none delivered: every task on it is history,
/// however late it moved, the newest first.
#[test]
fn a_task_that_is_not_the_issues_current_work_is_history() {
    let mut none = task_on(p1(), 5, "t40", 40);
    none.issue = None;
    let tasks = [
        task_on(p1(), 5, "t10", 10),
        task_on(p1(), 5, "t30", 30),
        task_on(p1(), 5, "t20", 20),
        task_on(p1(), 6, "t50", 50),
        none,
    ];
    let by = of(&tasks);
    assert!(by[&5].in_hand.is_none());
    assert_eq!(
        by[&5]
            .earlier
            .iter()
            .map(|w| w.task.as_str())
            .collect::<Vec<_>>(),
        ["t30", "t20", "t10"]
    );
    assert_eq!(by[&6].earlier.len(), 1);
    assert_eq!(by.len(), 2);
}

/// The task holding an issue is in hand over a newer one; a session's hold
/// puts none in hand, every task earlier; so does the hold of a task not
/// among them.
#[test]
fn the_holders_task_is_in_hand_over_a_newer_one() {
    let tasks = [task_on(p1(), 5, "t10", 10), task_on(p1(), 5, "t30", 30)];
    let held = |holder: Option<Holder>| {
        of_file(
            &issues_file(&p1()),
            tasks.iter(),
            |_| None,
            move |n| holder.clone().filter(|_| n == 5),
        )
    };
    let task = |id: &str| Holder::Task {
        task: id.into(),
        run: "r".into(),
    };
    let by = held(Some(task("t10")));
    assert_eq!(by[&5].in_hand.as_ref().unwrap().task, "t10");
    let earlier: Vec<&str> = by[&5].earlier.iter().map(|w| w.task.as_str()).collect();
    assert_eq!(earlier, ["t30"]);
    let starting = Holder::Starting { start: "a".into() };
    let session = Holder::Session { conversation: None };
    for other in [session, starting, task("gone")] {
        let by = held(Some(other));
        assert!(by[&5].in_hand.is_none());
        assert_eq!(by[&5].earlier.len(), 2);
    }
}

#[test]
fn a_task_of_another_project_is_not_this_files() {
    assert!(of(&[task_on(p2(), 5, "t1", 1)]).is_empty());
}

#[test]
fn earlier_work_is_cut_at_the_cap_and_counted() {
    let tasks: Vec<Task> = (0..EARLIER_SHOWN + 4)
        .map(|n| task_on(p1(), 1, &format!("t{n}"), n as u64 + 1))
        .collect();
    let on = &of(&tasks)[&1];
    assert_eq!(on.earlier.len(), EARLIER_SHOWN);
    assert_eq!(on.earlier_left_out, 4);
}

#[test]
fn the_pull_request_a_run_kept_is_carried() {
    let mut task = task_on(p1(), 3, "t1", 1);
    task.runs[0].pull_request = Some(crate::workflow::PrOpened {
        number: 7,
        url: "https://forge/pr/7".into(),
        at: 0,
    });
    let by = of_current(&[task], "t1");
    assert_eq!(
        by[&3].in_hand.as_ref().unwrap().kept.as_ref().unwrap().url,
        "https://forge/pr/7"
    );
    let by = of_current(&[task_on(p1(), 4, "t2", 1)], "t2");
    assert!(by[&4].in_hand.as_ref().unwrap().kept.is_none());
}

/// Each task on an issue says when it last moved, so two of one workflow
/// are told apart.
#[test]
fn each_task_carries_when_it_last_moved() {
    let by = of_current(
        &[task_on(p1(), 5, "t10", 10), task_on(p1(), 5, "t30", 30)],
        "t30",
    );
    assert_eq!(by[&5].in_hand.as_ref().unwrap().moved, 30);
    assert_eq!(by[&5].earlier[0].moved, 10);
}

/// Issue 5 after `changes`, and what it reads as beside `tasks`.
fn read_after(tasks: &[Task], changes: Vec<Change>) -> Next {
    let mut issues: Issues =
        serde_json::from_str(r#"{"next":6,"issues":[{"number":5,"title":"a"}]}"#).unwrap();
    for change in changes {
        change.apply(&mut issues, 50).unwrap();
    }
    let on = of_file(
        &issues_file(&p1()),
        tasks.iter(),
        |_| None,
        |n| issues.get(n).and_then(|issue| issue.current().cloned()),
    );
    let live = Live::default();
    (issues.get(5).unwrap()).next(on.get(&5), &live, 60)
}

fn take(by: Holder) -> Change {
    Change::Take { number: 5, by }
}

fn session() -> Holder {
    Holder::Session {
        conversation: Some("c1".into()),
    }
}

fn finish_work() -> Change {
    Change::FinishBySession {
        number: 5,
        conversation: "c1".into(),
        standing: crate::issues::standing::Standing::Stopped,
    }
}

/// An older task failed, then a session finished the work: the issue speaks
/// of the session's result, and the failure is history.
#[test]
fn an_older_failure_never_speaks_over_a_sessions_result() {
    let mut failed = task_on(p1(), 5, "t1", 40);
    failed.runs[0].outcome = Some(crate::workflow::Outcome::Failed("boom".into()));
    let next = read_after(
        std::slice::from_ref(&failed),
        vec![take(session()), finish_work()],
    );
    assert_eq!(next.said.as_deref(), Some("Finished, no pull request"));
    assert!(!next.passes(WorkFilter::NeedsYou));
    assert!(next.passes(WorkFilter::Delivered));
    // While that task holds it, its failure is what is said.
    let by = Holder::Task {
        task: "t1".into(),
        run: failed.runs[0].id.clone(),
    };
    let next = read_after(&[failed], vec![take(by)]);
    assert_eq!(next.said.as_deref(), Some("boom"));
    assert!(next.passes(WorkFilter::Failed));
}

/// The same result reads the same whether a task or a session delivered it;
/// only the way back to the work differs.
#[test]
fn a_task_and_a_session_that_finished_alike_read_alike() {
    let mut done = task_on(p1(), 5, "t1", 40);
    done.runs[0].outcome = Some(crate::workflow::Outcome::Done);
    let run = done.runs[0].id.clone();
    let by_task = read_after(
        &[done],
        vec![
            take(Holder::Task {
                task: "t1".into(),
                run: run.clone(),
            }),
            Change::Report {
                number: 5,
                task: "t1".into(),
                run,
                ended: RunEnd::Done { finishes: false },
                pull: None,
            },
        ],
    );
    let by_session = read_after(&[], vec![take(session()), finish_work()]);
    assert_eq!(by_task.said, by_session.said);
    assert_eq!(by_task.mark, by_session.mark);
    for filter in WorkFilter::ALL {
        assert_eq!(by_task.passes(filter), by_session.passes(filter));
    }
    assert!(by_task.secondary.contains(&Act::ShowTask));
    assert_eq!(by_session.primary, Some(Act::ResumeSession));
}

/// Once closed, by whatever closed it, nothing of the work is left to say.
#[test]
fn a_closed_issue_says_nothing_of_the_work_delivered_on_it() {
    let close = Change::SetOpen {
        number: 5,
        open: false,
        seen: None,
        at_work: false,
    };
    let next = read_after(&[], vec![take(session()), finish_work(), close]);
    assert_eq!((next.said, next.mark), (None, None));
}

#[test]
fn a_hold_is_at_work_only_while_its_own_task_in_hand_is() {
    use crate::issues::standing::Standing;
    use crate::issues::Hold;
    let tasks = [task_on(p1(), 5, "t10", 10), task_on(p1(), 5, "t30", 30)];
    let hold = |by: Holder| Hold { by, since: 1 };
    let task = |id: &str| {
        hold(Holder::Task {
            task: id.into(),
            run: "r".into(),
        })
    };
    let running = |task: &Task| (task.id == "t10").then_some(Working::Running);
    let on = |held: &Hold| {
        let holder = held.by.clone();
        of_file(&issues_file(&p1()), tasks.iter(), running, move |n| {
            (n == 5).then(|| holder.clone())
        })
        .remove(&5)
        .unwrap()
    };
    let (t10, t30) = (task("t10"), task("t30"));
    let live = Live::default();
    assert_eq!(
        on(&t10).held(Some(&t10), &live),
        Held::Task { at_work: true }
    );
    assert_eq!(
        on(&t30).held(Some(&t30), &live),
        Held::Task { at_work: false }
    );
    // A hold naming a task no longer kept is not at work, whatever is in hand.
    let gone = task("gone");
    assert_eq!(
        on(&gone).held(Some(&gone), &live),
        Held::Task { at_work: false }
    );
    let session = hold(Holder::Session { conversation: None });
    assert_eq!(
        on(&session).held(Some(&session), &live),
        Held::Session(None)
    );
    let starting = hold(Holder::Starting { start: "a".into() });
    assert_eq!(
        on(&starting).held(Some(&starting), &live),
        Held::Session(Some(Standing::Starting))
    );
    assert_eq!(on(&t10).held(None, &live), Held::Free);
}

#[test]
fn a_task_on_an_issue_is_offered_work_an_issue_first_and_no_checkout_workflow() {
    use crate::workflow::{Place, Template};
    let workflow = |id: &str, place| {
        let mut template = Template::blank(id);
        template.id = id.into();
        template.place = place;
        template
    };
    let all = [
        workflow("mine", Place::Worktree),
        workflow("builtin:checkout", Place::Checkout),
        workflow("builtin:issue", Place::Worktree),
        workflow("builtin:branch", Place::Worktree),
    ];
    let ids: Vec<&str> = start_offers(&all).iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["builtin:issue", "mine", "builtin:branch"]);
}

/// An issue whose title or body reads otherwise than the brief its holding
/// task works on has changed since that task started; a body differing only
/// in the blank lines a brief trims has not, and no other hold says so.
#[test]
fn an_issue_changed_since_its_task_started_is_told_by_its_holder() {
    use crate::issues::Hold;
    let tasks = [task_on(p1(), 5, "t10", 10)];
    let by = |task: &str| Hold {
        by: Holder::Task {
            task: task.into(),
            run: "r".into(),
        },
        since: 1,
    };
    let held = by("t10");
    let holder = held.by.clone();
    let on = of_file(
        &issues_file(&p1()),
        tasks.iter(),
        |_| None,
        move |n| (n == 5).then(|| holder.clone()),
    )
    .remove(&5)
    .unwrap();
    assert!(!on.changed_since_started(Some(&held), "Work t10", "\n"));
    assert!(on.changed_since_started(Some(&held), "Work t10, better", ""));
    assert!(on.changed_since_started(Some(&held), "Work t10", "More"));
    let other = by("t30");
    assert!(
        !on.changed_since_started(Some(&other), "Else", ""),
        "not in hand"
    );
    let session = Hold {
        by: Holder::Session { conversation: None },
        since: 1,
    };
    assert!(!on.changed_since_started(Some(&session), "Else", ""));
    assert!(!on.changed_since_started(None, "Else", ""));
}
