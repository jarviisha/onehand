use super::*;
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
    of_file(&issues_file(&p1()), tasks.iter().map(|t| (t, None)))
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
fn a_board_task_from_before_is_found_by_its_origin() {
    let mut task = task_on(p1(), 9, "t1", 1);
    task.issue = None;
    task.origin = Some(crate::task::Origin::Board {
        project: p1(),
        issue: 9,
    });
    assert_eq!(of(&[task])[&9].in_hand.as_ref().unwrap().task, "t1");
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
