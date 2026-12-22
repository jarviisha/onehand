//! A task started on an issue it holds, its run's end told, and what the
//! link answers for that end applied to the issues in memory: done, the
//! issue is free with the run's result; handed on and queued again by a
//! person on the way, the late report is stale and the person's word stands. A task started to
//! finish its issue closes it on the success of a Retry, never on the
//! failure before it.

use super::harness::{repo, Flow};
use crate::acp::AcpEvent;
use crate::issues::drive::{Applied, Change};
use crate::issues::link::{owed_by_beginning, owed_by_end, take_for};
use crate::issues::{Draft, Issues};
use crate::project::ProjectId;
use crate::task::tasks::Signal;
use crate::task::{IssueRef, Origin, Starting};
use crate::workflow::{Brief, Outcome, PrOpened, StepKind, StepSpec, Template};
use std::path::Path;

const NOW: u64 = 1_800_000_000;

/// One step: an agent's turn, done once it ends.
fn one_turn() -> Template {
    let mut template = Template::blank("One turn");
    template.id = "one".into();
    template.steps = vec![StepSpec {
        limit: None,
        id: "work".into(),
        label: "Work".into(),
        kind: StepKind::Agent {
            prompt: "Work it.".into(),
            gates: Vec::new(),
            keep_answer: false,
            permissions: None,
            plan: None,
            mode: None,
            options: Default::default(),
            agent: None,
        },
    }];
    template
}

fn issue() -> IssueRef {
    IssueRef {
        project: ProjectId::mint(1),
        number: 1,
    }
}

fn starting(project: &Path, template: &Template) -> Starting {
    Starting {
        project: project.to_path_buf(),
        template: template.clone(),
        brief: Brief {
            title: "Issue one".into(),
            body: String::new(),
            instructions: None,
            closes: None,
        },
        origin: Some(Origin::Tool),
        issue: Some(issue()),
        grant: Default::default(),
        agent: None,
        permissions: None,
        plan: None,
        mode: None,
        column: None,
        finishes: false,
    }
}

/// Issue #1, accepted to run.
fn ready() -> Issues {
    let mut issues = Issues::default();
    let draft = Draft {
        title: "one".into(),
        ..Draft::default()
    };
    Change::Create(draft).apply(&mut issues, NOW).unwrap();
    queue(&mut issues);
    issues
}

/// Handed on from whatever holds it, then queued, by a person.
fn queue(issues: &mut Issues) {
    let hand_on = Change::Release {
        number: 1,
        seen: issues.get(1).unwrap().held().map(|hold| hold.by.clone()),
        at_work: false,
    };
    hand_on.apply(issues, NOW).unwrap();
    let accept = Change::Accept {
        number: 1,
        seen: None,
    };
    accept.apply(issues, NOW).unwrap();
}

/// What the link answers for every run the tasks told an issue of: those
/// that went to work, and those that ended.
fn told(flow: &Flow) -> (Vec<Change>, Vec<Change>) {
    let (mut begun, mut ended) = (Vec::new(), Vec::new());
    for signal in &flow.signals {
        match signal {
            Signal::IssueBegan { issue, task, run } => {
                begun.push(owed_by_beginning(issue.number, task, run))
            }
            Signal::IssueEnded {
                issue,
                task,
                run,
                outcome,
                finishes,
                session,
                pull,
            } => ended.push(owed_by_end(
                issue.number,
                task,
                run,
                outcome,
                *finishes,
                session.clone(),
                pull.as_ref(),
            )),
            Signal::Queued { .. }
            | Signal::NotResumed { .. }
            | Signal::CheckEnded { .. }
            | Signal::ScheduleEnded { .. }
            | Signal::BoardEnded { .. }
            | Signal::IssueAskedAgain { .. }
            | Signal::IssueLetGo { .. }
            | Signal::DismissFailed { .. }
            | Signal::NotRemoved { .. }
            | Signal::Removed { .. }
            | Signal::RemoveFailed { .. }
            | Signal::SaveFailed(_)
            | Signal::PinFailed(_) => {}
        }
    }
    (begun, ended)
}

/// What every ended run owes.
fn owed(flow: &Flow) -> Vec<Change> {
    told(flow).1
}

/// The issue taken for the flow's first task, that task started on it and
/// its run done: what its end owes the issue.
fn started_and_done(
    name: &str,
    issues: &mut Issues,
    between: impl FnOnce(&mut Issues),
) -> Vec<Change> {
    let project = repo(name);
    let template = one_turn();
    let mut flow = Flow::new(vec![template.clone()], NOW);
    let take = Change::Take {
        number: 1,
        by: take_for("t1", "t1"),
    };
    assert_eq!(take.apply(issues, NOW), Ok(Applied::Named(1)));
    let id = flow.start(starting(&project, &template));
    assert_eq!(id, "t1", "the id the take named");
    between(issues);
    flow.agent(
        &id,
        AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        },
    );
    assert!(flow.runs.is_empty(), "{:?}", flow.said);
    assert_eq!(flow.tasks.task(&id).unwrap().outcome(), Some(Outcome::Done));
    let _ = std::fs::remove_dir_all(project);
    owed(&flow)
}

#[test]
fn a_run_done_leaves_its_issue_free_with_its_result() {
    let mut issues = ready();
    let owed = started_and_done("flow-holds-done", &mut issues, |issues| {
        let issue = issues.get(1).unwrap();
        assert!(issue.held().is_some());
    });
    assert_eq!(owed.len(), 1, "{owed:?}");
    for change in owed {
        assert_eq!(change.apply(&mut issues, NOW + 1), Ok(Applied::Named(1)));
    }
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.held(), None);
    assert!(issue.open());
    assert_eq!(issue.finished().unwrap().by, take_for("t1", "t1"));
}

/// A person hands the issue on and queues it while the run's success is on
/// its way: the late report changes nothing.
#[test]
fn a_persons_queue_on_the_way_makes_the_late_report_stale() {
    let mut issues = ready();
    let owed = started_and_done("flow-holds-ready", &mut issues, queue);
    let before = issues.clone();
    assert_eq!(owed.len(), 1, "{owed:?}");
    for change in owed {
        assert_eq!(change.apply(&mut issues, NOW + 1), Ok(Applied::Stale(1)));
    }
    assert_eq!(issues, before);
    let issue = issues.get(1).unwrap();
    assert!(issue.accepted());
}

/// A person's start ticked to finish its issue: its run fails, which keeps
/// the issue held and open; its Retry, taking the hold for the new
/// run, succeeds and closes the issue.
#[test]
fn a_task_that_finishes_closes_its_issue_on_its_retrys_success_only() {
    let mut issues = ready();
    let project = repo("flow-holds-finishes");
    let template = one_turn();
    let mut flow = Flow::new(vec![template.clone()], NOW);
    let take = |run: &str| Change::Take {
        number: 1,
        by: take_for("t1", run),
    };
    assert_eq!(take("t1").apply(&mut issues, NOW), Ok(Applied::Named(1)));
    let ticked = Starting {
        origin: None,
        finishes: true,
        ..starting(&project, &template)
    };
    let id = flow.start(ticked);
    assert!(flow.tasks.task(&id).unwrap().finishes());
    flow.agent(
        &id,
        AcpEvent::Error {
            text: "The turn failed".into(),
            detail: None,
        },
    );
    flow.agent(
        &id,
        AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        },
    );
    assert!(matches!(
        flow.tasks.task(&id).unwrap().outcome(),
        Some(Outcome::Failed(_))
    ));
    let failed = owed(&flow);
    assert_eq!(failed.len(), 1, "{failed:?}");
    for change in failed {
        assert_eq!(change.apply(&mut issues, NOW + 1), Ok(Applied::Named(1)));
    }
    let issue = issues.get(1).unwrap();
    assert!(issue.held().is_some(), "the failure keeps the hold");
    assert!(issue.open());

    assert_eq!(
        take("r2").apply(&mut issues, NOW + 2),
        Ok(Applied::Named(1))
    );
    flow.retry(&id, "r2", template);
    assert!(flow.tasks.task(&id).unwrap().finishes(), "the choice kept");
    flow.agent(
        &id,
        AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        },
    );
    assert_eq!(flow.tasks.task(&id).unwrap().outcome(), Some(Outcome::Done));
    let done: Vec<Change> = owed(&flow).into_iter().skip(1).collect();
    assert_eq!(done.len(), 1, "{done:?}");
    for change in done {
        assert_eq!(change.apply(&mut issues, NOW + 3), Ok(Applied::Named(1)));
    }
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.held(), None);
    assert!(!issue.open());
    let _ = std::fs::remove_dir_all(project);
}

/// Issue #1 free, standing on the pull request an earlier task delivered,
/// whose merge was to close it.
fn delivered() -> Issues {
    let mut issues = ready();
    let by = take_for("t0", "r0");
    (Change::Take { number: 1, by })
        .apply(&mut issues, NOW)
        .unwrap();
    let pull = PrOpened {
        number: 7,
        url: "https://forge/pr/7".into(),
        at: 0,
    };
    let done = owed_by_end(1, "t0", "r0", &Outcome::Done, true, None, Some(&pull));
    done.apply(&mut issues, NOW).unwrap();
    assert!(issues.get(1).unwrap().finished().unwrap().close_on_merge);
    issues
}

/// The number of the pull request the issue stands on.
fn stands_on(issues: &Issues) -> Option<u64> {
    let finished = issues.get(1).unwrap().finished()?;
    assert!(!finished.close_on_merge, "no older merge closes it");
    finished.pull.as_ref().map(|pull| pull.number)
}

/// A start that fails before its agent is given anything keeps what was
/// delivered before it, without its right to close; the Retry that goes to
/// work makes it history, its note still telling of it, and failing after
/// that brings nothing back.
#[test]
fn only_a_start_that_goes_to_work_makes_the_earlier_result_history() {
    let mut issues = delivered();
    queue(&mut issues);
    assert_eq!(stands_on(&issues), Some(7), "queued only");
    let project = repo("flow-holds-start-fails");
    let template = one_turn();
    let mut flow = Flow::new(vec![template.clone()], NOW);
    let by = take_for("t1", "t1");
    (Change::Take { number: 1, by })
        .apply(&mut issues, NOW + 1)
        .unwrap();
    assert_eq!(stands_on(&issues), Some(7), "taken only");
    // Its folder goes before it begins, so nothing reaches an agent.
    std::fs::remove_dir_all(&project).unwrap();
    let board = Origin::Board {
        project: issue().project,
        issue: 1,
    };
    let id = flow.start(Starting {
        origin: Some(board),
        ..starting(&project, &template)
    });
    let project = repo("flow-holds-start-fails");
    let task = flow.tasks.task(&id).unwrap();
    assert!(matches!(task.outcome(), Some(Outcome::Failed(_))));
    assert_eq!(told(&flow).0, []);
    for change in owed(&flow) {
        change.apply(&mut issues, NOW + 2).unwrap();
    }
    assert!(
        issues.get(1).unwrap().held().is_some(),
        "its error is shown"
    );
    assert_eq!(stands_on(&issues), Some(7), "the start failed");

    let by = take_for("t1", "r2");
    (Change::Take { number: 1, by })
        .apply(&mut issues, NOW + 3)
        .unwrap();
    assert_eq!(stands_on(&issues), Some(7), "started again");
    flow.retry(&id, "r2", template);
    let begun = told(&flow).0;
    assert_eq!(begun, [owed_by_beginning(1, "t1", "r2")]);
    for change in begun {
        assert_eq!(change.apply(&mut issues, NOW + 4), Ok(Applied::Named(1)));
    }
    assert_eq!(issues.get(1).unwrap().finished(), None, "at work");
    let notes = issues.get(1).unwrap().notes();
    assert!(notes
        .iter()
        .any(|note| note.text.contains("https://forge/pr/7")));

    for event in [
        AcpEvent::Error {
            text: "The turn failed".into(),
            detail: None,
        },
        AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        },
    ] {
        flow.agent(&id, event);
    }
    let failed = owed(&flow).pop().unwrap();
    assert_eq!(failed.apply(&mut issues, NOW + 5), Ok(Applied::Named(1)));
    let issue = issues.get(1).unwrap();
    assert!(issue.held().is_some());
    assert_eq!(issue.finished(), None, "begun, then failed");
    let _ = std::fs::remove_dir_all(project);
}
