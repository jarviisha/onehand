//! What the Issues page's starts come to on a real shell when they find
//! nothing to start on, a conversation asked for again, and *Run check* on a
//! project with no check command.

use crate::shell::rig::{folder, shell};
use gpui::{TestAppContext, VisualTestContext};
use std::path::PathBuf;

/// How many notifications the shell's window has put up.
fn notes(cx: &mut VisualTestContext) -> usize {
    cx.update(onehand_ui::toasts_shown)
}

/// What the window was told of each refusal, in the words it was told.
fn refusals(shell: &gpui::Entity<super::Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| shell.read(cx).refused.clone())
}

/// *Run check* on the project selected, which has no check command, says so,
/// once.
#[gpui::test]
fn a_run_check_with_no_command_says_so(cx: &mut TestAppContext) {
    let dir = folder("issues-no-check");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run_check(window, cx)));
    cx.run_until_parked();
    assert_eq!(notes(cx), 1);
    assert_eq!(
        refusals(&shell, cx),
        ["This project has no check command to run"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

fn saved(root: PathBuf, agent: &str) -> Option<onehand_core::workspace::drive::Saved> {
    Some(onehand_core::workspace::drive::Saved {
        there: root.is_dir(),
        root,
        agent: agent.into(),
        resume: PathBuf::from("/nowhere/conversation"),
    })
}

fn agent() -> onehand_core::config::AgentSpec {
    onehand_core::config::AgentSpec {
        name: "a".into(),
        command: "true".into(),
        ..Default::default()
    }
}

/// A saved conversation whose agent is no longer set up is said once, and
/// its folder is not added back.
#[gpui::test]
fn a_conversation_whose_agent_is_gone_is_said(cx: &mut TestAppContext) {
    let dir = folder("conversation-agent-gone");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let root = dir.join("run");
    std::fs::create_dir_all(&root).unwrap();
    let found = saved(root.clone(), "gone");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.conversation_read(found, window, cx))
    });
    cx.run_until_parked();
    assert_eq!(notes(cx), 1);
    assert!(!cx.update(|_, cx| shell.read(cx).holds_root(&root)));
    let _ = std::fs::remove_dir_all(dir);
}

/// One whose agent is set up keeps its folder again, selects it and adds
/// one session resuming it.
#[gpui::test]
fn a_conversation_resumes_on_its_folder_kept_again(cx: &mut TestAppContext) {
    let dir = folder("conversation-kept");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![agent()]);
    let root = dir.join("run");
    std::fs::create_dir_all(&root).unwrap();
    let found = saved(root.clone(), "a");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.conversation_read(found, window, cx))
    });
    cx.run_until_parked();
    let (sessions, active) = cx.update(|_, cx| {
        let ws = &shell.read(cx).window.workspace;
        let idx = ws.local_index(&root).expect("kept again");
        (ws.roots[idx].sessions.len(), ws.active_root == idx)
    });
    assert_eq!(sessions, 1);
    assert!(active, "and selected");
    let _ = std::fs::remove_dir_all(dir);
}

/// A task holding the one place of `root`, then a second one waiting behind
/// it.
fn hold_two(root: &std::path::Path, window: gpui::AnyWindowHandle, cx: &mut gpui::App) {
    for id in ["first", "second"] {
        let task = onehand_core::task::Task::new(
            id.into(),
            onehand_core::workflow::builtin::all().remove(0),
            onehand_core::workflow::Brief {
                title: id.into(),
                body: String::new(),
                instructions: None,
                closes: None,
            },
            onehand_core::workflow::Setup {
                repo: root.to_path_buf(),
                dir: root.to_path_buf(),
                branch: None,
                agent: None,
                check: None,
                permissions: None,
                plan: None,
                mode: None,
                forge: None,
            },
        );
        crate::task::hold_place(task, window, cx);
    }
}

/// An issue's *Stop* on a task is the Tasks page's: the task waiting for its
/// place no longer waits.
#[gpui::test]
fn an_issues_stop_on_a_task_stops_it(cx: &mut TestAppContext) {
    use onehand_core::task::work::Act;
    use onehand_issues::IssuesEvent;
    let dir = folder("issues-task-stop");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("run");
    std::fs::create_dir_all(&root).unwrap();
    cx.update(|window, cx| hold_two(&root, window.window_handle(), cx));
    cx.run_until_parked();
    assert!(cx.update(|_, cx| crate::task::is_working("second", cx)));
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.on_issues_event(
                IssuesEvent::Task {
                    id: "second".into(),
                    act: Act::Stop,
                },
                window,
                cx,
            )
        })
    });
    cx.run_until_parked();
    assert!(!cx.update(|_, cx| crate::task::is_working("second", cx)));
    assert!(cx.update(|_, cx| crate::task::is_working("first", cx)));
    let _ = std::fs::remove_dir_all(dir);
}

/// *Show task* on an issue puts the Tasks page on screen.
#[gpui::test]
fn an_issues_show_task_shows_the_tasks_page(cx: &mut TestAppContext) {
    use onehand_core::task::work::Act;
    use onehand_issues::IssuesEvent;
    let dir = folder("issues-task-show");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.on_issues_event(
                IssuesEvent::Task {
                    id: "t1".into(),
                    act: Act::ShowTask,
                },
                window,
                cx,
            )
        })
    });
    cx.run_until_parked();
    let shown = cx.update(|_, cx| shell.read(cx).shown_page(cx));
    assert!(shown == Some(crate::chat::pane::PageKind::Tasks));
    let _ = std::fs::remove_dir_all(dir);
}

/// *Add to board* on an issue puts it last in its project's Backlog, with no
/// board page ever opened.
#[gpui::test]
fn an_issues_add_to_board_puts_it_in_the_backlog(cx: &mut TestAppContext) {
    use crate::shell::rig::keep_projects;
    use gpui::BorrowAppContext as _;
    use onehand_core::project::{Project, ProjectId};
    use onehand_issues::IssuesEvent;
    let dir = folder("issues-add-board");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let project = Project::new(ProjectId::mint(937), None, root.clone());
    let id = project.id.clone();
    let file = onehand_core::project::file::issues_file(&id);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{"next":3,"issues":[{"number":2,"title":"b"}]}"#).unwrap();
    keep_projects(handle, &shell, vec![project], cx);
    let at = root.clone();
    let opened = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(opened, window, cx)));
    let none = cx.update(|_, cx| crate::board::on_board_of_file(&file, cx));
    assert!(none.is_none(), "no board yet, so nothing offered");
    let i = id.clone();
    cx.update(|_, cx| {
        let board = onehand_core::board::Board::made("w".into(), 2, &[], 0);
        let fx = cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared.boards.set_board(&i, Some(board))
        });
        crate::board::carry(fx, cx);
    });
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.on_issues_event(IssuesEvent::AddToBoard { root, number: 2 }, window, cx)
        })
    });
    let backlog = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let boards = &crate::state::Shared::global(cx).boards;
            let board = boards.board(&id).unwrap();
            board.backlog().iter().map(|e| e.issue).collect::<Vec<_>>()
        })
    };
    for _ in 0..300 {
        cx.run_until_parked();
        if !backlog(cx).is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let on = cx.update(|_, cx| crate::board::on_board_of_file(&file, cx));
    assert_eq!(backlog(cx), [2]);
    // An issue handed on has the board look, seen here by its dropping one
    // closed on disk since.
    std::fs::write(
        &file,
        r#"{"next":3,"issues":[{"number":2,"title":"b","open":false}]}"#,
    )
    .unwrap();
    cx.run_until_parked();
    assert_eq!(backlog(cx), [2], "nothing looked yet");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.on_issues_event(IssuesEvent::HandedOn { root: at }, window, cx)
        })
    });
    for _ in 0..300 {
        cx.run_until_parked();
        if backlog(cx).is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(backlog(cx).is_empty(), "the board looked");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir_all(dir);
    assert!(
        on.is_some_and(|on| on.issues.contains(&2)),
        "the view reads it on the board"
    );
}

/// A project whose board cannot be read is read by the Issues view as one
/// refusing every addition, in the drive's words.
#[gpui::test]
fn an_unreadable_board_refuses_additions_up_front(cx: &mut TestAppContext) {
    use crate::shell::rig::keep_projects;
    use gpui::BorrowAppContext as _;
    use onehand_core::project::{Project, ProjectId};
    let dir = folder("issues-unread-board");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let project = Project::new(ProjectId::mint(941), None, root);
    let id = project.id.clone();
    keep_projects(handle, &shell, vec![project], cx);
    let (i, store) = (id.clone(), dir.join("projects"));
    cx.update(|_, cx| {
        cx.update_global::<crate::state::Shared, _>(|shared, _| {
            let unreadable = [(i, "bad".to_string())].into();
            shared.boards =
                onehand_core::board::drive::BoardDrive::new(Default::default(), unreadable, store);
        })
    });
    let file = onehand_core::project::file::issues_file(&id);
    let on = cx.update(|_, cx| crate::board::on_board_of_file(&file, cx));
    let _ = std::fs::remove_dir_all(dir);
    let on = on.expect("a board kept, unread, is still a board");
    assert_eq!(on.refused.as_deref(), Some("Its board cannot be read: bad"));
}

/// *Add to board* for a folder of no project kept here says so.
#[gpui::test]
fn an_add_to_board_off_every_project_says_so(cx: &mut TestAppContext) {
    use onehand_issues::IssuesEvent;
    let dir = folder("issues-add-nowhere");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("elsewhere");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.on_issues_event(IssuesEvent::AddToBoard { root, number: 2 }, window, cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(refusals(&shell, cx), ["Its project is not kept here"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// *Start task…* on an issue puts its dialog up, on that issue.
#[gpui::test]
fn start_task_on_an_issue_opens_its_dialog(cx: &mut TestAppContext) {
    let dir = folder("issues-start-task");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    let event = onehand_issues::IssuesEvent::StartTask {
        root: root.clone(),
        number: 4,
        title: "Ship it".into(),
        closes_itself: true,
    };
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.on_issues_event(event, window, cx)));
    let open = cx.update(|_, cx| {
        let draft = shell.read(cx).start_task_draft();
        draft.map(|d| (d.root.clone(), d.number, d.closes_itself, d.finishes))
    });
    assert_eq!(open, Some((root, 4, true, false)));
    let _ = std::fs::remove_dir_all(dir);
}

/// The work on an issue reads the issue's hold from its file: the task
/// holding it is in hand, over a newer one.
#[gpui::test]
fn the_work_on_an_issue_has_its_holder_in_hand(cx: &mut TestAppContext) {
    use crate::holds::tests::{project, until};
    use onehand_core::issues::work::fixture;
    let dir = folder("issues-holder-in-hand");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, root, file) = project(74, &dir, None, window, &shell, cx);
    let on = onehand_core::task::IssueRef {
        project: id,
        number: 4,
    };
    for task in ["t1", "t2"] {
        let task = fixture::on_issue(fixture::done_task(task, "b", "Forge"), on.clone(), None);
        cx.update(|_, cx| crate::task::keep(task, cx));
    }
    let in_hand = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            let by = crate::task::work_of_file(&file, cx);
            by.get(&4)
                .and_then(|w| w.in_hand.as_ref())
                .map(|w| w.task.clone())
        })
    };
    // With no hold, one of them is in hand; the hold names the other.
    let newest = in_hand(cx).expect("a task in hand");
    let holder = if newest == "t1" { "t2" } else { "t1" };
    let issues = serde_json::json!({"next": 5, "issues": [{
        "number": 4, "title": "Ship it", "open_as": "in_progress",
        "held": {"by": {"kind": "task", "task": holder, "run": "r"}, "since": 1}}]});
    std::fs::write(&file, issues.to_string()).unwrap();
    let _view = cx.update(|_, cx| onehand_issues::testing::OpenView::new(&root, &file, cx));
    until(cx, |cx| in_hand(cx).as_deref() == Some(holder));
    let _ = std::fs::remove_dir_all(dir);
}
