//! The header's mark on a real shell: the issue its conversation holds, and
//! only while it holds it.

use crate::holds::tests::{by_s1, holder, session_on, until};
use crate::shell::Shell;
use crate::shell::rig::strain::{
    NARROWEST, TO_150, WIDE, assert_inside, bounds, long, unbroken, width,
};
use crate::shell::rig::{issues_shown, nowhere, pane, shown_session, zoom_pane};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use onehand_core::issues::drive::Change;

fn marked(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<u64> {
    let pane = pane(shell, cx);
    cx.update(|_, cx| pane.read(cx).issue_marked(cx))
}

/// No Issues view was opened: the mark reads the file by itself.
#[gpui::test]
fn the_header_names_the_issue_its_conversation_holds(cx: &mut TestAppContext) {
    let (shell, _, _, _, cx) = session_on(918_010, by_s1(), cx);
    until(cx, |cx| marked(&shell, cx) == Some(4));
}

#[gpui::test]
fn the_header_mark_goes_when_the_issue_is_handed_on(cx: &mut TestAppContext) {
    let (shell, _, root, file, cx) = session_on(918_011, by_s1(), cx);
    until(cx, |cx| marked(&shell, cx) == Some(4));
    let hand_on = Change::Release {
        number: 4,
        seen: holder(&file),
        at_work: false,
    };
    cx.update(|_, cx| crate::holds::write_in(&root, file.clone(), hand_on, "Handing on", cx));
    until(cx, |cx| marked(&shell, cx).is_none());
    assert_eq!(holder(&file), None);
}

/// On another project, whose issues do not name the conversation, nothing is
/// marked, though the project left has an issue that does.
#[gpui::test]
fn another_projects_issue_is_never_named(cx: &mut TestAppContext) {
    let (shell, _, root, _, cx) = session_on(918_012, by_s1(), cx);
    until(cx, |cx| marked(&shell, cx) == Some(4));
    let other = root.parent().unwrap().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let at = other.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let _up = shown_session(&shell, other, nowhere(), cx);
    for _ in 0..20 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(marked(&shell, cx), None);
}

#[gpui::test]
fn a_new_conversation_is_not_named_by_the_issue_left(cx: &mut TestAppContext) {
    let (shell, _, _, _, cx) = session_on(918_013, by_s1(), cx);
    until(cx, |cx| marked(&shell, cx) == Some(4));
    pane(&shell, cx).update(cx, |pane, cx| pane.new_conversation_on_screen(cx));
    cx.run_until_parked();
    assert_eq!(marked(&shell, cx), None);
}

#[gpui::test]
fn pressing_the_mark_shows_the_issue_in_the_workbench(cx: &mut TestAppContext) {
    let (shell, _, _, _, cx) = session_on(918_014, by_s1(), cx);
    until(cx, |cx| marked(&shell, cx) == Some(4));
    width(cx, WIDE);
    let mark = bounds(cx, "session-issue");
    cx.simulate_click(mark.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(issues_shown(&shell, cx));
}

/// However long the conversation's name and narrow the pane, the mark, the
/// name and the way to close the session stay in the header, none over
/// another.
#[gpui::test]
fn the_header_keeps_its_name_and_controls_beside_an_issues_mark(cx: &mut TestAppContext) {
    let (shell, uid, _, _, cx) = session_on(918_015, by_s1(), cx);
    until(cx, |cx| marked(&shell, cx) == Some(4));
    for steps in [0, TO_150] {
        zoom_pane(&shell, steps, cx);
        for name in [long(), unbroken()] {
            pane(&shell, cx).update(cx, |pane, cx| pane.rename(uid, &name, cx));
            for at in [NARROWEST, WIDE] {
                width(cx, at);
                let header = bounds(cx, "pane-header");
                let name = bounds(cx, "header-name");
                let mark = bounds(cx, "session-issue");
                let close = bounds(cx, "header-close");
                for (part, what) in [(name, "name"), (mark, "mark"), (close, "close")] {
                    assert_inside(part, header, what);
                }
                assert!(name.right() <= mark.left(), "{name:?} runs into {mark:?}");
                assert!(mark.right() <= close.left(), "{mark:?} runs into {close:?}");
            }
        }
    }
}

/// From where the switch between the views comes in, everything beside it
/// still has its room.
#[gpui::test]
fn the_header_holds_the_views_beside_a_mark_and_background_work(cx: &mut TestAppContext) {
    use onehand_core::acp::{AcpEvent, BackgroundReport};
    let (shell, uid, _, _, cx) = session_on(918_018, by_s1(), cx);
    until(cx, |cx| marked(&shell, cx) == Some(4));
    pane(&shell, cx).update(cx, |pane, cx| pane.rename(uid, &long(), cx));
    cx.update(|_, cx| {
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            let spawned = AcpEvent::Background(BackgroundReport::Spawned {
                id: "b".into(),
                name: "npm test".into(),
                kind: "shell".into(),
            });
            session.drive(cx, |chat, now| ((), chat.apply(spawned, now).0));
        });
    });
    let mut shown = 0;
    for step in 0..30 {
        width(cx, NARROWEST + gpui::px(24.) * step as f32);
        let header = bounds(cx, "pane-header");
        let Some(views) = cx.debug_bounds("header-views") else {
            continue;
        };
        shown += 1;
        let parts = [
            bounds(cx, "header-name"),
            views,
            bounds(cx, "session-issue"),
            bounds(cx, "header-background"),
            bounds(cx, "header-close"),
        ];
        for part in &parts {
            assert_inside(*part, header, "header");
        }
        for two in parts.windows(2) {
            assert!(two[0].right() <= two[1].left(), "{parts:?}");
        }
    }
    assert!(shown > 0 && shown < 30, "it comes in on the way: {shown}");
}

/// Its past conversations being chosen from, a session is up still, out of
/// sight: its issue does not read as closed, to be finished or resumed
/// beside it.
#[gpui::test]
fn a_session_held_under_its_picker_is_not_closed(cx: &mut TestAppContext) {
    use onehand_core::issues::standing::Standing;
    let (shell, uid, _, _, cx) = session_on(918_016, by_s1(), cx);
    let pane = pane(&shell, cx);
    let session = cx.update(|_, cx| pane.read(cx).session_entity(uid).expect("live"));
    let look = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            let pane = pane.read(cx);
            let standing = pane.live_sessions(cx).of("s1");
            (standing, pane.uid_of_conversation("s1", cx))
        })
    };
    assert_eq!(look(cx), (Standing::Stopped, Some(uid)));
    pane.update(cx, |pane, cx| {
        pane.choose_history(uid, Some(session.entity_id()), Vec::new());
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(look(cx), (Standing::Stopped, Some(uid)));
    cx.update(|_, cx| {
        session.update(cx, |session, cx| {
            use onehand_core::chat::drive::{Code, Origin};
            let _ = session.prompt("go", &[], Origin::Person, Code::Here, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(look(cx).0, Standing::Working);
    let told = cx.update(|_, cx| crate::live_sessions::all(cx).of("s1"));
    assert_eq!(told, Standing::Working, "and every window hears it");
}
