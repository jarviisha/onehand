//! A task started on an issue it holds, its run's end told, and what the
//! link answers for that end applied to the issues in memory: done, the
//! issue is free and in review; marked *Ready* by a person on the way, the
//! late report is stale and the person's mark stands. A task started to
//! finish its issue closes it on the success of a Retry, never on the
//! failure before it.

use super::harness::{repo, Flow};
use crate::acp::AcpEvent;
use crate::issues::drive::{Applied, Change};
use crate::issues::link::{owed_by_end, take_for};
use crate::issues::{ClosedAs, Draft, Issues, OpenAs, State};
use crate::project::ProjectId;
use crate::task::tasks::Signal;
use crate::task::{IssueRef, Origin, Starting};
use crate::workflow::{Brief, Outcome, StepKind, StepSpec, Template};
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

/// Issue #1, marked *Ready*.
fn ready() -> Issues {
    let mut issues = Issues::default();
    let draft = Draft {
        title: "one".into(),
        ..Draft::default()
    };
    Change::Create(draft).apply(&mut issues, NOW).unwrap();
    mark_ready(&mut issues);
    issues
}

fn mark_ready(issues: &mut Issues) {
    let ready = Change::SetState {
        number: 1,
        state: State::Open(OpenAs::Ready),
        seen: issues.get(1).unwrap().held().map(|hold| hold.by.clone()),
        at_work: false,
    };
    ready.apply(issues, NOW).unwrap();
}

/// What the link answers for every end the tasks told an issue of.
fn owed(flow: &Flow) -> Vec<Change> {
    flow.signals
        .iter()
        .filter_map(|signal| match signal {
            Signal::IssueEnded {
                issue,
                task,
                run,
                outcome,
                finishes,
                session,
                pull,
            } => Some(owed_by_end(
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
            | Signal::IssueLetGo { .. }
            | Signal::DismissFailed { .. }
            | Signal::NotRemoved { .. }
            | Signal::Removed { .. }
            | Signal::RemoveFailed { .. }
            | Signal::SaveFailed(_)
            | Signal::PinFailed(_) => None,
        })
        .collect()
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
fn a_run_done_leaves_its_issue_free_and_in_review() {
    let mut issues = ready();
    let owed = started_and_done("flow-holds-done", &mut issues, |issues| {
        let issue = issues.get(1).unwrap();
        assert!(issue.held().is_some());
        assert_eq!(issue.state(), State::Open(OpenAs::InProgress));
    });
    assert_eq!(owed.len(), 1, "{owed:?}");
    for change in owed {
        assert_eq!(change.apply(&mut issues, NOW + 1), Ok(Applied::Named(1)));
    }
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.held(), None);
    assert_eq!(issue.state(), State::Open(OpenAs::InReview));
}

/// A person marks the issue *Ready* while the run's success is on its way:
/// the mark lets the hold go, and the late report changes nothing.
#[test]
fn a_persons_ready_on_the_way_makes_the_late_report_stale() {
    let mut issues = ready();
    let owed = started_and_done("flow-holds-ready", &mut issues, mark_ready);
    let before = issues.clone();
    assert_eq!(owed.len(), 1, "{owed:?}");
    for change in owed {
        assert_eq!(change.apply(&mut issues, NOW + 1), Ok(Applied::Stale(1)));
    }
    assert_eq!(issues, before);
    let issue = issues.get(1).unwrap();
    assert_eq!(issue.held(), None);
    assert_eq!(issue.state(), State::Open(OpenAs::Ready));
}

/// A person's start ticked to finish its issue: its run fails, which keeps
/// the issue held and in progress; its Retry, taking the hold for the new
/// run, succeeds and closes the issue as *Done*.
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
    assert_eq!(issue.state(), State::Open(OpenAs::InProgress));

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
    assert_eq!(issue.state(), State::Closed(ClosedAs::Done));
    let _ = std::fs::remove_dir_all(project);
}
