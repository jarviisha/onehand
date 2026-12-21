use super::*;
use crate::issues::Holder;
use crate::project::ProjectId;
use crate::task::IssueRef;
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
        |_| None,
    );
    assert_eq!(asked.into_inner(), ["t-here"]);
    let worked = by[&5].in_hand.as_ref().unwrap();
    assert_eq!(worked.work.group, Group::Running);
}

#[test]
fn the_newest_task_on_an_issue_is_in_hand_and_the_rest_are_earlier() {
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
    assert_eq!(by[&5].in_hand.as_ref().unwrap().task, "t30");
    assert_eq!(
        by[&5]
            .earlier
            .iter()
            .map(|w| w.task.as_str())
            .collect::<Vec<_>>(),
        ["t20", "t10"]
    );
    assert_eq!(by[&6].earlier.len(), 0);
    assert_eq!(by.len(), 2);
}

/// The task holding an issue is in hand over a newer one; a session's hold
/// puts none in hand, every task earlier; a hold of a task not among them
/// leaves the newest in hand.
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
    for session in [Holder::Session { conversation: None }, starting] {
        let by = held(Some(session));
        assert!(by[&5].in_hand.is_none());
        assert_eq!(by[&5].earlier.len(), 2);
    }
    assert_eq!(
        held(Some(task("gone")))[&5].in_hand.as_ref().unwrap().task,
        "t30"
    );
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
    assert_eq!(on.earlier_left_out, 3);
}

#[test]
fn the_pull_request_a_run_kept_is_carried() {
    let mut task = task_on(p1(), 3, "t1", 1);
    task.runs[0].pull_request = Some(crate::workflow::PrOpened {
        number: 7,
        url: "https://forge/pr/7".into(),
    });
    let by = of(&[task, task_on(p1(), 4, "t2", 1)]);
    assert_eq!(
        by[&3].in_hand.as_ref().unwrap().kept.as_ref().unwrap().url,
        "https://forge/pr/7"
    );
    assert!(by[&4].in_hand.as_ref().unwrap().kept.is_none());
}

/// Each task on an issue says when it last moved, so two of one workflow
/// are told apart.
#[test]
fn each_task_carries_when_it_last_moved() {
    let by = of(&[task_on(p1(), 5, "t10", 10), task_on(p1(), 5, "t30", 30)]);
    assert_eq!(by[&5].in_hand.as_ref().unwrap().moved, 30);
    assert_eq!(by[&5].earlier[0].moved, 10);
}

/// The row's mark follows the work in hand for every group, and a closed
/// issue keeps a mark only while its work is still active.
#[test]
fn an_issue_is_marked_by_its_work_and_a_closed_one_only_while_it_works() {
    let on = |group| {
        let mut worked = fixture::running("1");
        worked.work.group = group;
        OnIssue {
            in_hand: Some(worked),
            earlier: Vec::new(),
            earlier_left_out: 0,
        }
    };
    for (group, open, closed) in [
        (Group::Running, Some(Mark::AtWork), Some(Mark::AtWork)),
        (Group::Queued, Some(Mark::Queued), Some(Mark::Queued)),
        (
            Group::Waiting,
            Some(Mark::NeedsPerson),
            Some(Mark::NeedsPerson),
        ),
        (Group::Ended, Some(Mark::NeedsPerson), None),
        (Group::Finished, None, None),
    ] {
        assert_eq!(on(group).mark(true), open, "{group:?} open");
        assert_eq!(on(group).mark(false), closed, "{group:?} closed");
    }
    let none = OnIssue {
        in_hand: None,
        earlier: Vec::new(),
        earlier_left_out: 0,
    };
    assert_eq!(none.mark(true), None);
}

#[test]
fn a_hold_is_at_work_only_while_its_own_task_in_hand_is() {
    use crate::issues::standing::{Live, Standing};
    use crate::issues::Hold;
    use crate::task::work::Held;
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
