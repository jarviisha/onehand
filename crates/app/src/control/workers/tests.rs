//! A worker's open carried through a window, on a real shell, each agent
//! played over a channel: its session starts in the lead's window, is
//! watched, gets its first prompt once its agent is up, and the lead is
//! answered once; a window closed before the start, its lead with it or
//! with its lead in another window, is answered so, and leaves nothing of
//! the worker.

use super::super::{Token, drive, perform};
use crate::chat::session::tests::carrier::up;
use crate::shell::rig::{canned, folder, repo_with_worktree, shell};
use crate::state::Shared;
use futures::channel::oneshot;
use gpui::{BorrowAppContext as _, TestAppContext, VisualTestContext};
use onehand_core::acp::{AcpEvent, AcpRequest};
use onehand_core::config::AgentSpec;
use onehand_core::control::workers::Isolation;
use onehand_core::control::{Call, Peer};
use std::time::Duration;

fn agent() -> AgentSpec {
    AgentSpec {
        name: "a".into(),
        command: "true".into(),
        ..Default::default()
    }
}

/// A lead session on `/tmp`, switched on, and a token that speaks for it.
/// Its uid is `from` or later: the tools' drive is the process's, shared by
/// every test running at once.
fn lead(
    shell: &gpui::Entity<crate::shell::Shell>,
    from: u64,
    cx: &mut VisualTestContext,
) -> (u64, Token) {
    cx.update(|_, cx| cx.update_global::<Shared, _>(|shared, _| while shared.next_uid() < from {}));
    let token = Token::mint();
    let uid = cx.update(|_, cx| {
        shell
            .update(cx, |shell, cx| {
                shell.open_off_screen("/tmp".into(), agent(), Vec::new(), cx)
            })
            .expect("the lead")
            .0
    });
    token.claim(uid);
    let _ = drive().switch(uid, true);
    (uid, token)
}

fn open(project: &str, token: &Token) -> (Peer, Call) {
    let call = Call::OpenWorker {
        project: project.into(),
        agent: "a".into(),
        prompt: Some("go".into()),
        dirs: Vec::new(),
        request: format!("r-{project}"),
        turn: Some(1),
        model: None,
        name: None,
        isolation: Isolation::Folder,
        permissions: None,
    };
    (Peer::Session(token.0.clone()), call)
}

/// Run the loop until `done`, letting what runs off the UI thread land.
fn until(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    for _ in 0..300 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never came to pass");
}

#[gpui::test]
fn a_worker_opens_through_its_window_and_gets_its_prompt_once(cx: &mut TestAppContext) {
    let dir = folder("worker-open");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_100, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    // Its session starts in the lead's window, watched.
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let on = cx.update(|_, cx| shell.read(cx).session_project(worker));
    assert_eq!(on, Some(project.clone()), "in the lead's window");
    assert!(
        answer.try_recv().unwrap().is_none(),
        "not answered before it is up"
    );
    // Its agent comes up: the first prompt goes, once, and the lead hears.
    let mut requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    assert!(said.contains("turn: 1 accepted"), "{said}");
    assert_eq!(
        super::super::lead_of(worker),
        Some(lead),
        "the relation kept"
    );
    let mut prompts = 0;
    while let Ok(request) = requests.try_recv() {
        match request {
            AcpRequest::Prompt { text, .. } => {
                assert_eq!(text, "go");
                prompts += 1;
            }
            AcpRequest::Cancel
            | AcpRequest::PermissionResponse { .. }
            | AcpRequest::ElicitationResponse { .. }
            | AcpRequest::SetMode(_)
            | AcpRequest::SetConfigOption { .. }
            | AcpRequest::StopBackground { .. } => {}
        }
    }
    assert_eq!(prompts, 1);
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn a_window_closed_before_the_start_answers_so_and_leaves_nothing(cx: &mut TestAppContext) {
    let dir = folder("worker-closed");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_200, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let _worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    // Asked, then the window goes before the folder's read lands.
    cx.update(|window, cx| {
        perform(peer, call, tx, cx);
        window.remove_window();
    });
    drop(shell);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let why = said.unwrap().expect_err("refused");
    // The lead was a session of that window, so it went with it.
    assert!(why.contains("the lead went"), "{why}");
    assert!(super::super::workers_of(lead).is_empty());
    // The window is gone: the app is reached without it.
    let canned_left = cx.cx.update(|cx| Shared::global(cx).canned.len());
    assert_eq!(canned_left, 1, "no worker session started");
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// An open asked from a window that closes before its start, while its lead
/// lives in another window, is answered that the window closed, and starts
/// no session.
#[gpui::test]
fn an_open_whose_window_closed_before_its_start_says_so(cx: &mut TestAppContext) {
    let dir = folder("worker-window-closed");
    let (asked_window, asked, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let (_, lead_shell) = crate::shell::rig::another(cx, &home);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&lead_shell, 910_300, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let _worker_events = canned(cx);
    let projects = vec![onehand_core::control::Named::new(
        "project",
        project.clone(),
    )];
    let (tx, mut answer) = oneshot::channel();
    // Asked from the rig's window, which goes before the folder's read lands.
    cx.update(|window, cx| {
        let mut answer = Some(tx);
        let open = onehand_core::control::drive::Open {
            lead,
            project: "project".into(),
            agent: "a".into(),
            prompt: Some("go".into()),
            dirs: Vec::new(),
            request: "r-closed".into(),
            turn: Some(1),
            model: None,
            name: None,
            isolation: Isolation::Folder,
            permissions: None,
            back: None,
        };
        let begun = super::open(
            open,
            asked_window,
            asked.clone(),
            &projects,
            &mut answer,
            cx,
        );
        assert_eq!(begun, Ok(String::new()), "answered later");
        window.remove_window();
    });
    drop(asked);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let why = said.unwrap().expect_err("refused");
    assert!(why.contains("the window closed"), "{why}");
    assert!(super::super::workers_of(lead).is_empty());
    let canned_left = cx.cx.update(|cx| Shared::global(cx).canned.len());
    assert_eq!(canned_left, 1, "no worker session started");
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// Ask `call` for `peer` and wait for its answer.
fn asked(peer: Peer, call: Call, cx: &mut VisualTestContext) -> Result<String, String> {
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    said.unwrap()
}

/// A lead closes its idle worker: the session leaves its window, the
/// handle reads closed, and closing again answers the same. A turn still
/// running refuses the close.
#[gpui::test]
fn a_lead_closes_its_idle_worker(cx: &mut TestAppContext) {
    let dir = folder("worker-close");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_400, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let _requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    let handle = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    let peer = || Peer::Session(token.0.clone());
    let close = || Call::CloseWorker {
        session: handle.clone(),
        remove_worktree: false,
    };
    assert_eq!(
        asked(peer(), close(), cx),
        Err("a turn is running; cancel it first".into())
    );
    worker_events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    until(cx, |cx| {
        cx.update(|_, cx| {
            super::session_of(worker, cx).is_some_and(|session| !session.read(cx).chat().busy)
        })
    });
    assert_eq!(asked(peer(), close(), cx), Ok("closed".into()));
    until(cx, |cx| {
        cx.update(|_, cx| shell.read(cx).session_project(worker))
            .is_none()
    });
    let state = Call::SessionState {
        session: handle.clone(),
    };
    assert_eq!(asked(peer(), state, cx), Ok("link: closed".into()));
    assert_eq!(asked(peer(), close(), cx), Ok("closed".into()));
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// A lead gives its idle worker the next turn: answered once it went, and
/// the same turn again is told it already went.
#[gpui::test]
fn a_lead_gives_its_idle_worker_its_next_turn(cx: &mut TestAppContext) {
    let dir = folder("worker-turn");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_500, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let _requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    let handle = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    worker_events
        .try_send(AcpEvent::AgentChunk {
            text: "done".into(),
            message: None,
        })
        .unwrap();
    worker_events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    until(cx, |cx| {
        cx.update(|_, cx| {
            super::session_of(worker, cx).is_some_and(|session| !session.read(cx).chat().busy)
        })
    });
    let peer = || Peer::Session(token.0.clone());
    let read = |session: &str| Call::ReadWorker {
        session: session.into(),
    };
    assert_eq!(
        asked(peer(), read(&handle), cx),
        Ok("turn: 1 ended\n\ndone".into())
    );
    let stranger = "w-00000000000000000000000000000000";
    let state = Call::SessionState {
        session: stranger.into(),
    };
    assert_eq!(
        asked(peer(), read(stranger), cx),
        asked(peer(), state, cx),
        "a handle not the lead's is refused as session_state refuses it"
    );
    let send = || Call::SendPrompt {
        session: handle.clone(),
        text: "next".into(),
        turn: 2,
        model: None,
        when: onehand_core::control::turns::When::Now,
    };
    assert_eq!(asked(peer(), send(), cx), Ok("turn 2 accepted".into()));
    assert_eq!(asked(peer(), send(), cx), Ok("turn 2 already sent".into()));
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// A turn under way on a folder in one window counts against offloading it
/// from another: the offload moves the sessions of every window holding it.
#[gpui::test]
fn a_turn_in_another_window_counts_as_busy_on_its_folder(cx: &mut TestAppContext) {
    let dir = folder("busy-elsewhere");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_900, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    until(cx, |_| !super::super::workers_of(lead).is_empty());
    let _requests = up(&mut worker_events);
    until(cx, |_| answer.try_recv().unwrap().is_some());
    // The worker's first turn goes on; another window holds the folder too.
    let (_, other) = crate::shell::rig::another(cx, &project);
    let busy = cx.update(|_, cx| other.update(cx, |other, cx| other.busy_here(&project, cx)));
    assert_eq!(busy, 1, "the turn in the first window counts");
    let _ = std::fs::remove_dir_all(dir);
}

/// A worker opened on a linked worktree of a project's repository that the
/// project does not record yet: the project records it as the worker's, the
/// worker runs on the project's row in that folder, and closing it leaves the
/// row.
#[gpui::test]
fn a_worker_on_a_worktree_records_it_and_runs_in_its_project(cx: &mut TestAppContext) {
    use onehand_core::project::{MadeBy, Project, ProjectId};
    let dir = folder("worker-worktree");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_600, cx);
    let (main, wt) = repo_with_worktree(&dir);
    let project = Project::new(ProjectId::mint(910_601), None, main.clone());
    crate::shell::rig::keep_projects(handle, &shell, vec![project.clone()], cx);
    let at = main.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open(wt.to_str().unwrap(), &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let _requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    cx.update(|_, cx| {
        let recorded = Shared::global(cx)
            .projects
            .get(&project.id)
            .cloned()
            .unwrap();
        let worktree = recorded.worktrees.iter().find(|w| w.path == wt);
        assert_eq!(
            worktree.map(|w| (w.made_by, w.branch.as_str())),
            Some((MadeBy::Worker, "w")),
            "{recorded:?}"
        );
        let workspace = &shell.read(cx).workspace_window().workspace;
        let row = workspace.local_index(&main).expect("the project's row");
        assert_eq!(workspace.locate(worker).map(|(root, _)| root), Some(row));
        assert_eq!(workspace.folder_of(worker), Some(wt.clone()));
        assert!(!workspace.roots[row].transient);
    });
    worker_events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    until(cx, |cx| {
        cx.update(|_, cx| {
            super::session_of(worker, cx).is_some_and(|session| !session.read(cx).chat().busy)
        })
    });
    let handle = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    let close = Call::CloseWorker {
        session: handle,
        remove_worktree: false,
    };
    assert_eq!(
        asked(Peer::Session(token.0.clone()), close, cx),
        Ok("closed".into())
    );
    until(cx, |cx| {
        cx.update(|_, cx| shell.read(cx).session_project(worker))
            .is_none()
    });
    cx.update(|_, cx| {
        let workspace = &shell.read(cx).workspace_window().workspace;
        assert!(workspace.local_index(&main).is_some(), "the row stays");
    });
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// A worker on a worktree of a project the window does not hold (the window
/// holds another project, a sub-folder of the same repository) brings that
/// project's row in for it alone, nested under its lead, and takes it out as
/// it closes.
#[gpui::test]
fn a_worker_on_a_project_not_in_the_window_brings_it_in_and_takes_it_out(cx: &mut TestAppContext) {
    use onehand_core::project::{Project, ProjectId};
    let dir = folder("worker-elsewhere");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_700, cx);
    let (main, wt) = repo_with_worktree(&dir);
    let sub = main.join("sub");
    let held = Project::new(ProjectId::mint(910_701), None, sub.clone());
    let other = Project::new(ProjectId::mint(910_702), None, main.clone());
    crate::shell::rig::keep_projects(handle, &shell, vec![held, other.clone()], cx);
    let at = sub.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open(wt.to_str().unwrap(), &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let _requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    cx.update(|_, cx| {
        assert_eq!(crate::control::lead_of(worker), Some(lead), "nested");
        let workspace = &shell.read(cx).workspace_window().workspace;
        let row = workspace.local_index(&wt).expect("a row holding it");
        assert_eq!(workspace.roots[row].path, main, "the project's own row");
        assert!(workspace.roots[row].transient, "added for the worker alone");
        assert_eq!(workspace.folder_of(worker), Some(wt.clone()));
    });
    worker_events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    until(cx, |cx| {
        cx.update(|_, cx| {
            super::session_of(worker, cx).is_some_and(|session| !session.read(cx).chat().busy)
        })
    });
    let handle = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    let close = Call::CloseWorker {
        session: handle,
        remove_worktree: false,
    };
    assert_eq!(
        asked(Peer::Session(token.0.clone()), close, cx),
        Ok("closed".into())
    );
    until(cx, |cx| {
        cx.update(|_, cx| shell.read(cx).session_project(worker))
            .is_none()
    });
    cx.update(|_, cx| {
        let workspace = &shell.read(cx).workspace_window().workspace;
        assert!(
            workspace.local_index(&main).is_none(),
            "gone with its worker"
        );
        assert!(workspace.local_index(&sub).is_some(), "the person's stays");
    });
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// An open whose window closed before its start records nothing in the
/// project store: a failure leaves nothing behind.
#[gpui::test]
fn an_open_that_cannot_start_records_no_worktree(cx: &mut TestAppContext) {
    use onehand_core::project::{Project, ProjectId};
    let dir = folder("worker-no-record");
    let (asked_window, asked, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let (_, lead_shell) = crate::shell::rig::another(cx, &home);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&lead_shell, 910_800, cx);
    let (main, wt) = repo_with_worktree(&dir);
    let project = Project::new(ProjectId::mint(910_801), None, main.clone());
    crate::shell::rig::keep_projects(asked_window, &asked, vec![project.clone()], cx);
    let projects = vec![onehand_core::control::Named::new("main", main.clone())];
    let (tx, mut answer) = oneshot::channel();
    cx.update(|window, cx| {
        let mut answer = Some(tx);
        let open = onehand_core::control::drive::Open {
            lead,
            project: wt.display().to_string(),
            agent: "a".into(),
            prompt: Some("go".into()),
            dirs: Vec::new(),
            request: "r-no-record".into(),
            turn: Some(1),
            model: None,
            name: None,
            isolation: onehand_core::control::workers::Isolation::Folder,
            permissions: None,
            back: None,
        };
        let begun = super::open(
            open,
            asked_window,
            asked.clone(),
            &projects,
            &mut answer,
            cx,
        );
        assert_eq!(begun, Ok(String::new()), "answered later");
        window.remove_window();
    });
    drop(asked);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    assert!(said.unwrap().is_err());
    let recorded = cx.cx.update(|cx| {
        Shared::global(cx)
            .projects
            .get(&project.id)
            .map(|p| p.worktrees.len())
    });
    assert_eq!(recorded, Some(0), "nothing recorded");
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// The branches named `onehand/worker-…` in the repository at `main`.
fn worker_branches(main: &std::path::Path) -> Vec<String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(main)
        .args([
            "for-each-ref",
            "--format=%(refname:short)",
            "refs/heads/onehand",
        ])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

/// **A worker given a worktree of its own** works on a branch onehand cut
/// from its project's HEAD, recorded in the project as the worker's.
#[gpui::test]
fn a_worker_on_a_cut_worktree_works_there(cx: &mut TestAppContext) {
    use onehand_core::project::{MadeBy, Project, ProjectId};
    let dir = folder("worker-cut");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_900, cx);
    let (main, _) = repo_with_worktree(&dir);
    let project = Project::new(ProjectId::mint(910_901), None, main.clone());
    crate::shell::rig::keep_projects(handle, &shell, vec![project.clone()], cx);
    let at = main.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, mut call) = open(main.to_str().unwrap(), &token);
    if let Call::OpenWorker { isolation, .. } = &mut call {
        *isolation = Isolation::Worktree;
    }
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let _requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    let branch = said
        .lines()
        .find_map(|line| line.strip_prefix("branch: "))
        .expect("names its branch")
        .to_string();
    assert_eq!(worker_branches(&main), std::slice::from_ref(&branch));
    let folder_of = cx.update(|_, cx| {
        let workspace = &shell.read(cx).workspace_window().workspace;
        workspace.folder_of(worker).expect("on its folder")
    });
    assert_ne!(folder_of, main);
    cx.update(|_, cx| {
        let recorded = Shared::global(cx)
            .projects
            .get(&project.id)
            .cloned()
            .unwrap();
        let worktree = recorded.worktrees.iter().find(|w| w.path == folder_of);
        assert_eq!(
            worktree.map(|w| (w.made_by, w.branch.as_str())),
            Some((MadeBy::Worker, branch.as_str())),
            "{recorded:?}"
        );
    });
    // Closed with its worktree: a clean one goes, branch and all.
    let session = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    worker_events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    until(cx, |cx| {
        cx.update(|_, cx| {
            super::session_of(worker, cx).is_some_and(|session| !session.read(cx).chat().busy)
        })
    });
    let close = Call::CloseWorker {
        session,
        remove_worktree: true,
    };
    assert_eq!(
        asked(Peer::Session(token.0.clone()), close, cx),
        Ok("closed\nworktree: removed\nbranch: removed".into())
    );
    assert!(!folder_of.exists(), "{}", folder_of.display());
    assert!(worker_branches(&main).is_empty());
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// **A worktree with work in it stays**: git refuses to remove it, and the
/// close says so; the worker is closed all the same.
#[gpui::test]
fn closing_a_worker_keeps_a_cut_worktree_with_changes(cx: &mut TestAppContext) {
    use onehand_core::project::{Project, ProjectId};
    let dir = folder("worker-cut-dirty");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_960, cx);
    let (main, _) = repo_with_worktree(&dir);
    let project = Project::new(ProjectId::mint(910_961), None, main.clone());
    crate::shell::rig::keep_projects(handle, &shell, vec![project], cx);
    let at = main.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, mut call) = open(main.to_str().unwrap(), &token);
    if let Call::OpenWorker { isolation, .. } = &mut call {
        *isolation = Isolation::Worktree;
    }
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let _requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    let session = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    let folder_of = cx.update(|_, cx| {
        let workspace = &shell.read(cx).workspace_window().workspace;
        workspace.folder_of(worker).expect("on its folder")
    });
    std::fs::write(folder_of.join("work.txt"), "not committed").unwrap();
    worker_events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    until(cx, |cx| {
        cx.update(|_, cx| {
            super::session_of(worker, cx).is_some_and(|session| !session.read(cx).chat().busy)
        })
    });
    let close = Call::CloseWorker {
        session,
        remove_worktree: true,
    };
    let said = asked(Peer::Session(token.0.clone()), close, cx).unwrap();
    assert!(said.starts_with("closed\nworktree: kept: "), "{said}");
    assert!(folder_of.join("work.txt").exists());
    until(cx, |cx| {
        cx.update(|_, cx| shell.read(cx).session_project(worker))
            .is_none()
    });
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// **A worktree cut for an open that fails goes with it**, branch and all.
#[gpui::test]
fn a_failed_open_leaves_no_cut_worktree(cx: &mut TestAppContext) {
    use onehand_core::project::{Project, ProjectId};
    let dir = folder("worker-cut-failed");
    let (asked_window, asked, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let (_, lead_shell) = crate::shell::rig::another(cx, &home);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&lead_shell, 910_950, cx);
    let (main, _) = repo_with_worktree(&dir);
    let project = Project::new(ProjectId::mint(910_951), None, main.clone());
    crate::shell::rig::keep_projects(asked_window, &asked, vec![project.clone()], cx);
    let projects = vec![onehand_core::control::Named::new("main", main.clone())];
    let (tx, mut answer) = oneshot::channel();
    cx.update(|window, cx| {
        let mut answer = Some(tx);
        let open = onehand_core::control::drive::Open {
            lead,
            project: "main".into(),
            agent: "a".into(),
            prompt: Some("go".into()),
            dirs: Vec::new(),
            request: "r-cut-failed".into(),
            turn: Some(1),
            model: None,
            name: None,
            isolation: Isolation::Worktree,
            permissions: None,
            back: None,
        };
        let begun = super::open(
            open,
            asked_window,
            asked.clone(),
            &projects,
            &mut answer,
            cx,
        );
        assert_eq!(begun, Ok(String::new()), "answered later");
        window.remove_window();
    });
    drop(asked);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    assert!(said.unwrap().is_err());
    until(cx, |_| worker_branches(&main).is_empty());
    let worktrees = std::process::Command::new("git")
        .arg("-C")
        .arg(&main)
        .args(["worktree", "list", "--porcelain"])
        .output()
        .unwrap();
    let listed = String::from_utf8_lossy(&worktrees.stdout);
    assert_eq!(listed.matches("worktree ").count(), 2, "{listed}");
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// **A lead queues a turn while its worker's runs**: answered at once, and
/// sent once that turn ends.
#[gpui::test]
fn a_queued_turn_goes_once_the_running_one_ends(cx: &mut TestAppContext) {
    let dir = folder("worker-queue");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_970, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let _requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    let handle = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    let prompts = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            super::session_of(worker, cx).map(|session| session.read(cx).chat().prompts_sent)
        })
    };
    let send = Call::SendPrompt {
        session: handle,
        text: "next".into(),
        turn: 2,
        model: None,
        when: onehand_core::control::turns::When::Queue,
    };
    assert_eq!(
        asked(Peer::Session(token.0.clone()), send, cx),
        Ok("turn 2 queued".into())
    );
    assert_eq!(prompts(cx), Some(1), "held while turn 1 runs");
    worker_events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    until(cx, |cx| prompts(cx) == Some(2));
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// **A lead answers its worker's question**: told what it asks, it answers
/// by the card's number, and the agent gets the answer.
#[gpui::test]
fn a_lead_answers_its_workers_question(cx: &mut TestAppContext) {
    use onehand_core::acp::{ElicitField, Elicitation};
    let dir = folder("worker-question");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 910_980, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let mut requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let handle = said
        .unwrap()
        .expect("opened")
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    let field: ElicitField = serde_json::from_value(serde_json::json!({
        "key": "db",
        "title": "Database",
        "description": null,
        "kind": {"Select": [
            {"value": "pg", "label": "Postgres", "description": null},
            {"value": "lite", "label": "SQLite", "description": null},
        ]},
        "custom_key": null,
    }))
    .unwrap();
    worker_events
        .try_send(AcpEvent::Elicitation(Elicitation {
            rpc_id: serde_json::Value::from(9),
            tool_call_id: None,
            message: "Which database?".into(),
            fields: vec![field],
            child: None,
        }))
        .unwrap();
    let mut card = None;
    until(cx, |cx| {
        card = cx.update(|_, cx| {
            super::session_of(worker, cx).and_then(|session| {
                session
                    .read(cx)
                    .chat()
                    .pending_asks()
                    .first()
                    .map(|(i, _)| *i)
            })
        });
        card.is_some()
    });
    let card = card.unwrap();
    let answer = |answers: Vec<String>| Call::AnswerQuestion {
        session: handle.clone(),
        card,
        answers,
    };
    let peer = || Peer::Session(token.0.clone());
    assert_eq!(
        asked(peer(), answer(vec!["MySQL".into()]), cx),
        Err("`MySQL` is not one of: Postgres | SQLite".into())
    );
    assert_eq!(
        asked(peer(), answer(vec!["sqlite".into()]), cx),
        Ok(format!("card {card} answered"))
    );
    let mut went = None;
    until(cx, |_| {
        while let Ok(request) = requests.try_recv() {
            if let AcpRequest::ElicitationResponse { .. } = &request {
                went = Some(format!("{request:?}"));
            }
        }
        went.is_some()
    });
    assert!(went.unwrap().contains("lite"));
    assert_eq!(
        asked(peer(), answer(vec!["sqlite".into()]), cx),
        Err(format!("no question waits as card {card}"))
    );
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// **The person stopping a lead stops its worker's turn.**
#[gpui::test]
fn a_lead_stopped_stops_its_workers_turn(cx: &mut TestAppContext) {
    let dir = folder("worker-lead-stopped");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 911_030, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    let _requests = up(&mut worker_events);
    until(cx, |_| answer.try_recv().unwrap().is_some());
    let cancelled = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            super::session_of(worker, cx).is_some_and(|session| session.read(cx).chat().cancelled)
        })
    };
    assert!(!cancelled(cx), "turn 1 runs");
    cx.update(|_, cx| crate::control::lead_stopped(lead, cx));
    until(cx, cancelled);
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

/// **A wait answers once the worker's turn ends**, with what it said.
#[gpui::test]
fn a_wait_answers_when_the_workers_turn_ends(cx: &mut TestAppContext) {
    let dir = folder("worker-wait");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 911_090, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let mut worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, mut answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    until(cx, |_| !super::super::workers_of(lead).is_empty());
    let _requests = up(&mut worker_events);
    let mut said = None;
    until(cx, |_| {
        said = answer.try_recv().unwrap();
        said.is_some()
    });
    let said = said.unwrap().expect("opened");
    let handle = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap()
        .to_string();
    let wait = Call::WaitWorker {
        session: handle,
        seconds: 30,
    };
    let (tx, mut waited) = oneshot::channel();
    let peer = Peer::Session(token.0.clone());
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, wait, tx, cx)));
    cx.run_until_parked();
    assert_eq!(waited.try_recv().unwrap(), None, "turn 1 runs");
    worker_events
        .try_send(AcpEvent::AgentChunk {
            text: "done".into(),
            message: None,
        })
        .unwrap();
    worker_events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    let mut said = None;
    until(cx, |_| {
        said = waited.try_recv().unwrap();
        said.is_some()
    });
    assert_eq!(said.unwrap(), Ok("turn: 1 ended\n\ndone".to_string()));
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn a_board_lanes_worker_is_held_under_the_lanes_ceiling(cx: &mut TestAppContext) {
    use onehand_core::chat::Permissions;
    let dir = folder("worker-cap");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let _lead_events = canned(cx);
    let (lead, token) = lead(&shell, 917_001, cx);
    let hold = |uid: u64, level: Permissions, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let session = crate::windows::session(uid, cx).expect("a session");
            session.update(cx, |session, cx| {
                session.drive(cx, |chat, _| ((), chat.set_board(Some(level), true)))
            });
        })
    };
    let cap_of = |uid: u64, cx: &mut VisualTestContext| {
        cx.update(|_, cx| crate::windows::session(uid, cx).and_then(|s| s.read(cx).chat().cap()))
    };
    // The lead is a board lane allowed edits.
    hold(lead, Permissions::AllowEdits, cx);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let at = project.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let _worker_events = canned(cx);
    let (peer, call) = open("project", &token);
    let (tx, _answer) = oneshot::channel();
    cx.update(|_, cx| cx.defer(move |cx| perform(peer, call, tx, cx)));
    let mut worker = None;
    until(cx, |_| {
        worker = super::super::workers_of(lead).first().map(|w| w.uid);
        worker.is_some()
    });
    let worker = worker.unwrap();
    assert_eq!(
        cap_of(worker, cx),
        Some(Permissions::AllowEdits),
        "opened under it"
    );
    // The board is lowered: the lane's worker follows.
    hold(lead, Permissions::Manual, cx);
    cx.update(|_, cx| crate::control::cap_workers(lead, cx));
    assert_eq!(
        cap_of(worker, cx),
        Some(Permissions::Manual),
        "lowered with it"
    );
    let _ = drive().forget(lead);
    drop(token);
    let _ = std::fs::remove_dir_all(dir);
}
