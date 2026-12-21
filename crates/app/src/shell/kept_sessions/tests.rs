use super::super::Shell;
use crate::shell::rig;
use crate::state::Shared;
use gpui::{Entity, TestAppContext, VisualTestContext};
use onehand_core::config::WorkspaceConfig;
use onehand_core::issues::standing::Standing;
use onehand_core::workspace::Workspace;
use onehand_core::workspace::drive::SAVE_DEBOUNCE;
use std::path::Path;
use std::time::Duration;

/// `/tmp` with two sessions of the rig's agent, the first of them shown when
/// `shown`.
fn file(shown: bool) -> WorkspaceConfig {
    toml::from_str(&format!(
        r#"
name = "Kept"

[[projects]]
path = "/tmp"

[[projects.sessions]]
conversation = "onehand-kept-one"
agent = "nowhere"
folder = "/tmp"
title = "Fix the parser"
shown = {shown}

[[projects.sessions]]
conversation = "onehand-kept-two"
agent = "nowhere"
folder = "/tmp"
title = "Write the docs"
"#
    ))
    .unwrap()
}

fn launched<'a>(
    name: &str,
    shown: bool,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let ws = Workspace::from_config(file(shown), "/unused".into(), &Default::default());
    let (_, shell, cx) = rig::shell_on(cx, rig::folder(name), vec![rig::nowhere()], ws);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.reopen_sessions(cx);
            shell.show_active_session(window, cx);
        })
    });
    (shell, cx)
}

fn up(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<bool> {
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        (shell.session_uids().into_iter())
            .map(|uid| shell.session_entity(uid, cx).is_some())
            .collect()
    })
}

fn written(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.executor().advance_clock(SAVE_DEBOUNCE * 2);
    cx.run_until_parked();
    let writer = cx.update(|_, cx| Shared::global(cx).writer.clone());
    assert!(writer.flush(Duration::from_secs(5)));
    let dir = shell.read_with(cx, |shell, _| shell.storage_dir().clone());
    std::fs::read_to_string(dir.join(WorkspaceConfig::FILE)).unwrap_or_default()
}

/// Every session is listed by name, and only the one on screen starts.
#[gpui::test]
fn a_launch_lists_the_sessions_and_starts_the_one_on_screen(cx: &mut TestAppContext) {
    let (shell, cx) = launched("kept-listed", true, cx);
    let names = cx.update(|_, cx| {
        let shell = shell.read(cx);
        (shell.session_uids().into_iter())
            .map(|uid| shell.session_label(uid, cx))
            .collect::<Vec<_>>()
    });
    assert_eq!(names, ["Fix the parser", "Write the docs"]);
    cx.run_until_parked();
    assert_eq!(up(&shell, cx), [true, false]);
}

/// Every window is told of a session listed and not started.
#[gpui::test]
fn a_session_not_started_is_open_to_the_issue_it_holds(cx: &mut TestAppContext) {
    let (shell, cx) = launched("kept-stands", false, cx);
    cx.run_until_parked();
    let stands = shell.read_with(cx, |shell, _| shell.live_sessions.of("onehand-kept-two"));
    assert_eq!(stands, Standing::Stopped);
}

/// One closed leaves the file, and one not started stays in it.
#[gpui::test]
fn a_closed_session_leaves_the_file_and_one_not_started_stays(cx: &mut TestAppContext) {
    let (shell, cx) = launched("kept-closed", false, cx);
    cx.run_until_parked();
    assert_eq!(up(&shell, cx), [false, false], "the page, nothing started");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let uid = shell.session_uids()[0];
            shell.end_session(uid, window, cx);
        })
    });
    let file = written(&shell, cx);
    assert!(!file.contains("onehand-kept-one"), "{file}");
    assert!(file.contains("onehand-kept-two"), "{file}");
}

/// A conversation listed and not started is the one gone back to, never
/// refused as open or opened a second time.
#[gpui::test]
fn a_past_conversation_already_listed_is_shown_and_started(cx: &mut TestAppContext) {
    let (shell, cx) = launched("kept-again", false, cx);
    let store = onehand_core::chat::conversations_dir();
    let dir = onehand_core::chat::conv_dir(&store, "onehand-kept-two");
    let (listed, opened) = cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let opened = shell.remote_open(Path::new("/tmp"), dir, None, window, cx);
            (shell.session_uids(), opened)
        })
    });
    assert_eq!((listed.len(), opened), (2, Some(listed[1])));
    cx.run_until_parked();
    assert_eq!(up(&shell, cx), [false, true]);
}

/// Renaming one not started shows it first, and asks once it is read.
#[gpui::test]
fn renaming_a_session_not_started_waits_for_it(cx: &mut TestAppContext) {
    let (shell, cx) = launched("kept-rename", false, cx);
    let uid = shell.read_with(cx, |shell, _| shell.session_uids()[1]);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.begin_rename(uid, window, cx);
            assert_eq!(shell.renaming, None);
        })
    });
    cx.run_until_parked();
    assert_eq!(shell.read_with(cx, |shell, _| shell.renaming), Some(uid));
}
