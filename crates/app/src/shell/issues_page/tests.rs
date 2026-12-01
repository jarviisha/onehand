//! What the Issues page's starts come to on a real shell when they find
//! nothing to start on, a conversation asked for again, and *Run check* on a
//! project with no check command.

use crate::shell::rig::{folder, shell};
use gpui::{TestAppContext, VisualTestContext};
use std::path::PathBuf;

/// How many notifications the shell's window has put up.
fn notes(cx: &mut VisualTestContext) -> usize {
    use gpui_component::WindowExt as _;
    cx.update(|window, cx| window.notifications(cx).len())
}

/// What the window was told of each refusal, in the words it was told.
fn refusals(shell: &gpui::Entity<super::Shell>, cx: &mut VisualTestContext) -> Vec<&'static str> {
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
