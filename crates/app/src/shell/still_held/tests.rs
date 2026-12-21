//! What leaving a conversation says of the issue it holds, on a real shell.

use crate::holds::tests::{by_s1, holder, project, session_on, until};
use crate::shell::Shell;
use crate::shell::rig;
use gpui::{Entity, TestAppContext, VisualTestContext};
use onehand_core::issues::standing::Standing;

fn close(shell: &Entity<Shell>, uid: u64, cx: &mut VisualTestContext) {
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.end_session(uid, window, cx)));
}

fn said(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| shell.read(cx).refused.clone())
}

/// Let a read of the issues file, if one is on its way, land.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..20 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[gpui::test]
fn closing_a_session_says_its_issue_is_still_held(cx: &mut TestAppContext) {
    let (shell, uid, _, file, cx) = session_on(918_005, by_s1(), cx);
    close(&shell, uid, cx);
    until(cx, |cx| !said(&shell, cx).is_empty());
    assert_eq!(
        said(&shell, cx),
        ["Session closed; its draft issue is still held"]
    );
    assert_eq!(holder(&file), by_s1(), "and it is");
}

/// One listed again at launch holds its issue before it is ever shown: the
/// issue says it is there, and closing it says what it leaves.
#[gpui::test]
fn a_session_not_started_yet_stands_and_closes_as_one_that_is(cx: &mut TestAppContext) {
    let dir = rig::folder("still-held-not-started");
    let (handle, shell, cx) = rig::shell(cx, dir.join("tasks"), vec![rig::nowhere()]);
    let (_, root, file) = project(918_010, &dir, by_s1(), handle, &shell, cx);
    let uid = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            let archive = dir.join("archive");
            shell.add_unshown_resuming(root, rig::nowhere(), vec![], archive, "s1".into(), cx)
        })
    });
    let uid = uid.expect("listed");
    let stands = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| shell.live_sessions.of("s1"))
    };
    assert_eq!(stands(cx), Standing::Stopped);
    close(&shell, uid, cx);
    until(cx, |cx| !said(&shell, cx).is_empty());
    assert_eq!(
        said(&shell, cx),
        ["Session closed; its draft issue is still held"]
    );
    assert_eq!(stands(cx), Standing::Closed);
    assert_eq!(holder(&file), by_s1());
}

#[gpui::test]
fn closing_says_nothing_of_a_free_issue(cx: &mut TestAppContext) {
    let (shell, uid, _, _, cx) = session_on(918_006, None, cx);
    close(&shell, uid, cx);
    settle(cx);
    assert!(said(&shell, cx).is_empty());
}

/// A closed issue is over, whatever still holds it on disk.
#[gpui::test]
fn closing_says_nothing_of_a_closed_issue(cx: &mut TestAppContext) {
    let (shell, uid, _, file, cx) = session_on(918_007, by_s1(), cx);
    let mut kept: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    kept["issues"][0]["open"] = false.into();
    std::fs::write(&file, kept.to_string()).unwrap();
    close(&shell, uid, cx);
    settle(cx);
    assert!(said(&shell, cx).is_empty());
}

#[gpui::test]
fn leaving_a_conversation_says_its_issue_is_still_held(cx: &mut TestAppContext) {
    let (shell, _, _, _, cx) = session_on(918_008, by_s1(), cx);
    cx.update(|_, cx| {
        let pane = shell.read(cx).chat.clone();
        pane.update(cx, |pane, cx| pane.new_conversation_on_screen(cx));
    });
    until(cx, |cx| !said(&shell, cx).is_empty());
    assert_eq!(
        said(&shell, cx),
        ["Conversation left; its draft issue is still held"]
    );
}

#[gpui::test]
fn removing_a_project_says_nothing_of_held_issues(cx: &mut TestAppContext) {
    let (shell, _, root, _, cx) = session_on(918_009, by_s1(), cx);
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.drop_root(None, &root, window, cx)));
    settle(cx);
    assert!(said(&shell, cx).is_empty());
}
