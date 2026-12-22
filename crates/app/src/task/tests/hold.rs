//! What a task on an issue owes it, as the run's carrier writes it into the
//! real file: a run ended done lets the issue go with its result, one a person
//! took over leaves it held by that person's conversation, and a dismissed
//! task gives it back.

use super::{app, begun, brief, dismiss, kept, one_agent_step, placed, repo, settle, setup, start};
use crate::chat::session::tests::carrier;
use crate::holds::tests::{holder, until_file};
use gpui::{AnyWindowHandle, BorrowAppContext as _, TestAppContext};
use onehand_core::chat::Chat;
use onehand_core::issues::{Holder, LocalIssue};
use onehand_core::project::{Project, ProjectId, ProjectsDrive};
use onehand_core::task::{IssueRef, Task};
use std::path::PathBuf;

/// Project `mint` kept by the process, its issues file holding issue 4
/// held by `by` when some: the issue and its file.
fn issue_kept(mint: u64, by: Option<Holder>, cx: &mut TestAppContext) -> (IssueRef, PathBuf) {
    let root = super::temp_dir(&format!("hold-project-{mint}"));
    let project = Project::new(ProjectId::mint(mint), None, root);
    let issue = IssueRef {
        project: project.id.clone(),
        number: 4,
    };
    let file = onehand_core::project::file::issues_file(&project.id);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut held = serde_json::json!({"number": 4, "title": "Ship it"});
    if let Some(by) = by {
        held["held"] = serde_json::json!({"by": by, "since": 1});
        held["finished"] = serde_json::json!({"by": {"kind": "task", "task": "old", "run": "old"}});
    }
    let issues = serde_json::json!({"next": 5, "issues": [held]});
    std::fs::write(&file, issues.to_string()).unwrap();
    let store = onehand_core::project::file::store_dir();
    cx.update(|cx| {
        cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared.projects = ProjectsDrive::new(vec![project].into_iter().collect(), store);
        })
    });
    (issue, file)
}

/// Agent task `id` on issue 4 of project `mint`, its run begun on session
/// `uid` up to its prompt, the issue held by that run: the window, the
/// session, its events and requests, and the issues file.
#[allow(clippy::type_complexity)]
fn prompted_on_issue(
    id: &str,
    mint: u64,
    uid: u64,
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    gpui::Entity<crate::chat::session::ChatSession>,
    futures::channel::mpsc::Sender<onehand_core::acp::AcpEvent>,
    tokio::sync::mpsc::UnboundedReceiver<onehand_core::acp::AcpRequest>,
    PathBuf,
) {
    let (work, store) = (repo(&format!("hold-{id}")), super::temp_dir("store"));
    let window = app(cx, &store);
    let by = Holder::Task {
        task: id.into(),
        run: id.into(),
    };
    let (issue, file) = issue_kept(mint, Some(by), cx);
    let task = Task::new(id.into(), one_agent_step(), brief(), setup(&work));
    let task = onehand_core::issues::work::fixture::on_issue(task, issue, None);
    let id = placed(task, window, cx);
    let (session, mut tx, _seen) = carrier::driven(cx, Chat::default());
    let started = begun(&id, cx);
    assert_eq!(
        kept(&id, cx).runs().last().unwrap().id,
        id,
        "held by its run"
    );
    cx.update(|cx| start(uid, &session, window, id.clone(), started, cx));
    cx.run_until_parked();
    let requests = carrier::up(&mut tx);
    cx.run_until_parked();
    (window, session, tx, requests, file)
}

/// Issue 4 of `file`, as written.
fn issue(file: &std::path::Path) -> LocalIssue {
    let kept = onehand_core::issues::load_blocking(file).unwrap();
    kept.get(4).unwrap().clone()
}

#[gpui::test]
fn a_run_on_an_issue_ended_done_lets_it_go_in_review(cx: &mut TestAppContext) {
    let (_, _session, mut tx, _requests, file) = prompted_on_issue("40", 101, 40, cx);
    // Its first prompt gone, the result before it is history already.
    let old = || issue(&file).finished().is_some();
    until_file(cx, || !old());
    assert!(holder(&file).is_some(), "at work");
    carrier::turn(&mut tx);
    settle(cx);
    until_file(cx, || holder(&file).is_none());
    let issue = issue(&file);
    assert!(issue.open() && issue.finished().is_some());
}

/// The run's session's conversation, as its agent named it, is what the
/// issue passes to: the carrier hands the session's chat to the run's end.
#[gpui::test]
fn a_run_on_an_issue_taken_over_leaves_it_to_the_session(cx: &mut TestAppContext) {
    use onehand_core::chat::drive::{Code, Origin};
    let (_, session, mut tx, _requests, file) = prompted_on_issue("41", 102, 41, cx);
    // A person's prompt, queued behind the run's turn, then the agent's
    // next words: the run hears it is no longer its own.
    session.update(cx, |session, cx| {
        let _ = session.prompt("mine now", &[], Origin::Person, Code::Here, cx);
    });
    tx.try_send(onehand_core::acp::AcpEvent::AgentChunk {
        text: "working".into(),
        message: None,
    })
    .unwrap();
    cx.run_until_parked();
    // Its place, and so the end it owes the issue, goes once that turn is.
    tx.try_send(onehand_core::acp::AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    })
    .unwrap();
    settle(cx);
    let by = Holder::Session {
        conversation: Some("s1".into()),
    };
    until_file(cx, || holder(&file) == Some(by.clone()));
    let issue = issue(&file);
    assert!(issue.open() && issue.finished().is_none());
}

#[gpui::test]
fn a_dismissed_task_on_an_issue_gives_it_back(cx: &mut TestAppContext) {
    let store = super::temp_dir("store");
    let window = app(cx, &store);
    let by = Holder::Task {
        task: "42".into(),
        run: "r1".into(),
    };
    let (issue, file) = issue_kept(103, Some(by), cx);
    let task = Task::check(
        "42".into(),
        "true".into(),
        setup(&super::temp_dir("hold-42")),
    );
    let task = onehand_core::issues::work::fixture::on_issue(task, issue, None);
    cx.update(|cx| super::add(task, cx));
    window
        .update(cx, |_, window, cx| dismiss("42", window, cx))
        .unwrap();
    settle(cx);
    until_file(cx, || holder(&file).is_none());
}
