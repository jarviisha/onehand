//! Working an issue by hand on a real shell, where it cannot be: a project
//! no longer in the workspace, and a workspace keeping no issues, each said
//! once and starting nothing.

use crate::shell::rig::{folder, shell};
use gpui::{TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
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
    let notes = cx.update(|window, cx| window.notifications(cx).len());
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
