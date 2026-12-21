//! Working an issue by hand on a real shell, where it cannot be: a project
//! no longer in the workspace, and a workspace keeping no issues, each said
//! once and starting nothing.

use crate::shell::rig::{folder, shell};
use gpui::{TestAppContext, VisualTestContext};
use std::path::Path;

/// The refusals the window said since the last ask.
fn said(shell: &gpui::Entity<super::Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| shell.update(cx, |shell, _| std::mem::take(&mut shell.refused)))
}

/// How many sessions the window's workspace holds, and how many notices
/// the window has put up.
fn standing(shell: &gpui::Entity<super::Shell>, cx: &mut VisualTestContext) -> (usize, usize) {
    cx.run_until_parked();
    let sessions = cx.update(|_, cx| {
        let shell = shell.read(cx);
        shell
            .window
            .workspace
            .roots
            .iter()
            .map(|root| root.sessions.len())
            .sum()
    });
    let notes = cx.update(onehand_ui::toasts_shown);
    (sessions, notes)
}

fn work_here(root: &Path, shell: &gpui::Entity<super::Shell>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.work_issue_here(root, 1, "work it", window, cx)
        })
    });
}

/// A project gone from the workspace starts nothing, and says so once.
#[gpui::test]
fn a_project_gone_starts_nothing(cx: &mut TestAppContext) {
    let dir = folder("work-here-gone");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let before = standing(&shell, cx);
    said(&shell, cx);
    work_here(&dir.join("gone"), &shell, cx);
    assert_eq!(standing(&shell, cx), (before.0, before.1 + 1));
    assert_eq!(
        said(&shell, cx),
        ["That project is no longer in this workspace"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// An issue another task holds is refused with who works it, and starts no
/// session.
#[gpui::test]
fn an_issue_held_by_a_task_starts_nothing(cx: &mut TestAppContext) {
    use crate::holds::tests::{holder, other, project};
    let dir = folder("work-here-held");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, file) = project(75, &dir, Some(other()), handle, &shell, cx);
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    let before = standing(&shell, cx);
    said(&shell, cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.work_issue_here(&root, 4, "work it", window, cx)
        })
    });
    crate::holds::tests::until(cx, |cx| {
        cx.update(|_, cx| !shell.read(cx).refused.is_empty())
    });
    assert_eq!(said(&shell, cx), ["#4 is being worked by another task"]);
    assert_eq!(standing(&shell, cx), (before.0, before.1 + 1));
    assert_eq!(holder(&file), Some(other()));
    let _ = std::fs::remove_dir_all(dir);
}

/// Issue 4 of project `mint`, free, worked here with `agents` configured:
/// the window's shell, the project's folder, the issues file and the test's
/// folder.
fn taken_here(
    mint: u64,
    agents: Vec<onehand_core::config::AgentSpec>,
    cx: &mut TestAppContext,
) -> (
    gpui::Entity<super::Shell>,
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
    &mut VisualTestContext,
) {
    use crate::holds::tests::project;
    let dir = folder(&format!("work-here-{mint}"));
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), agents);
    let (_, root, file) = project(mint, &dir, None, handle, &shell, cx);
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.work_issue_here(&root, 4, "work it", window, cx)
        })
    });
    (shell, root, file, dir, cx)
}

/// The start holding issue 4 of `file`, if one does.
fn starting(file: &Path) -> Option<String> {
    use onehand_core::issues::Holder;
    match crate::holds::tests::holder(file)? {
        Holder::Starting { start } => Some(start),
        Holder::Task { .. } | Holder::Session { .. } => None,
    }
}

/// Whether issue 4 of `file` was taken by a session at some point.
fn was_taken(file: &Path) -> bool {
    let kept = onehand_core::issues::load_blocking(file).unwrap();
    let notes = kept.get(4).unwrap().notes();
    notes.iter().any(|note| note.text == "Taken by a session")
}

/// Taken, and then no session could start (no agent): the issue is given
/// back.
#[gpui::test]
fn an_issue_taken_with_no_session_to_hold_it_is_given_back(cx: &mut TestAppContext) {
    use crate::holds::tests::{holder, until};
    let (shell, _, file, dir, cx) = taken_here(78, Vec::new(), cx);
    until(cx, |_| was_taken(&file) && holder(&file).is_none());
    let sessions = cx.update(|_, cx| {
        let roots = &shell.read(cx).window.workspace.roots;
        roots.iter().map(|root| root.sessions.len()).sum::<usize>()
    });
    assert_eq!(sessions, 0);
    let _ = std::fs::remove_dir_all(dir);
}

/// The session closed before its agent named the conversation: the issue
/// is given back.
#[gpui::test]
fn a_session_closed_before_it_was_named_gives_the_issue_back(cx: &mut TestAppContext) {
    use crate::holds::tests::{holder, until};
    let agent = crate::shell::rig::nowhere();
    let (shell, _, file, dir, cx) = taken_here(79, vec![agent], cx);
    until(cx, |cx| {
        starting(&file).is_some() && standing(&shell, cx).0 == 1
    });
    let uid = cx.update(|_, cx| {
        let roots = &shell.read(cx).window.workspace.roots;
        roots
            .iter()
            .flat_map(|root| &root.sessions)
            .next()
            .unwrap()
            .uid
    });
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.end_session(uid, window, cx)));
    until(cx, |_| holder(&file).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// The window closed while its session was not named yet: the shell goes
/// before the session does, and the issue is given back all the same.
#[gpui::test]
fn a_window_closed_before_its_session_was_named_gives_the_issue_back(cx: &mut TestAppContext) {
    use crate::holds::tests::{holder, until};
    let agent = crate::shell::rig::nowhere();
    let (shell, _, file, dir, cx) = taken_here(80, vec![agent], cx);
    until(cx, |_| starting(&file).is_some());
    cx.update(|window, _| window.remove_window());
    drop(shell);
    // An update of the app's own, so what was let go is released.
    cx.cx.update(|_| {});
    until(cx, |_| holder(&file).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// Pressed again while the first session's agent has not named its
/// conversation: refused with who works it, and no second session.
#[gpui::test]
fn a_second_press_before_the_agent_is_named_starts_nothing(cx: &mut TestAppContext) {
    use crate::holds::tests::until;
    let agent = crate::shell::rig::nowhere();
    let (shell, root, file, dir, cx) = taken_here(918_003, vec![agent], cx);
    until(cx, |cx| {
        starting(&file).is_some() && standing(&shell, cx).0 == 1
    });
    let first = starting(&file);
    let before = standing(&shell, cx).0;
    said(&shell, cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.work_issue_here(&root, 4, "work it", window, cx)
        })
    });
    until(cx, |cx| {
        cx.update(|_, cx| !shell.read(cx).refused.is_empty())
    });
    assert_eq!(said(&shell, cx), ["#4 is being worked by a session"]);
    assert_eq!((before, standing(&shell, cx).0), (1, 1));
    assert_eq!(starting(&file), first, "the first still holds it");
    let _ = std::fs::remove_dir_all(dir);
}
