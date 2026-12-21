//! Where the sessions of real windows stand, as every window hears it.

use super::*;
use crate::chat::session::tests::carrier::up;
use crate::shell::rig::{another, canned, folder, nowhere, shell, shown_session};
use crate::windows::with_shell;
use futures::channel::mpsc::Sender;
use gpui::TestAppContext;
use onehand_core::acp::AcpEvent;
use onehand_core::issues::standing::Standing;
use std::cell::Cell;
use std::rc::Rc;

fn chunk(events: &mut Sender<AcpEvent>) {
    let chunk = AcpEvent::AgentChunk {
        text: "more ".into(),
        message: None,
    };
    events.try_send(chunk).unwrap();
}

/// A session working in the second window: the first one's Issues views are
/// told so, then that it stopped, and once the second window has gone, that
/// its session is closed.
#[gpui::test]
fn a_window_hears_of_a_session_working_in_another(cx: &mut TestAppContext) {
    let dir = folder("live-elsewhere");
    let (_, one, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let root = dir.join("other");
    std::fs::create_dir_all(&root).unwrap();
    let (second, two) = another(cx, &root);
    let mut events = canned(cx);
    cx.update(|_, cx| {
        with_shell(second, cx, |shell, window, cx| {
            shell.start_session(None, None, window, cx)
        })
    });
    let _requests = up(&mut events);
    cx.run_until_parked();
    let heard =
        |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| one.read(cx).live_sessions.of("s1"));
    assert_eq!(heard(cx), Standing::Stopped);
    let uid = cx.update(|_, cx| two.read(cx).active_session_uid().expect("a session"));
    cx.update(|_, cx| {
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            use onehand_core::chat::drive::{Code, Origin};
            let _ = session.prompt("go", &[], Origin::Person, Code::Here, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(heard(cx), Standing::Working);
    cx.update(|_, cx| crate::windows::forget(second.window_id(), cx));
    cx.run_until_parked();
    assert_eq!(heard(cx), Standing::Closed);
}

#[gpui::test]
fn a_lost_agent_is_failed_not_closed(cx: &mut TestAppContext) {
    let dir = folder("live-lost");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let (_, events, _requests) = shown_session(&shell, "/tmp".into(), nowhere(), cx);
    drop(events);
    cx.run_until_parked();
    let heard = cx.update(|_, cx| shell.read(cx).live_sessions.of("s1"));
    assert_eq!(heard, Standing::Failed);
}

/// A turn's words move nothing: only its start and its end do.
#[gpui::test]
fn streaming_tells_the_views_nothing_new(cx: &mut TestAppContext) {
    let dir = folder("live-stream");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let (uid, mut events, _requests) = shown_session(&shell, "/tmp".into(), nowhere(), cx);
    let told = Rc::new(Cell::new(0));
    let count = told.clone();
    cx.update(|_, cx| {
        cx.observe_global::<LiveSessions>(move |_| count.set(count.get() + 1))
            .detach();
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            use onehand_core::chat::drive::{Code, Origin};
            let _ = session.prompt("go", &[], Origin::Person, Code::Here, cx);
        });
    });
    cx.run_until_parked();
    let started = told.get();
    assert!(started > 0, "the turn's start is told");
    for _ in 0..2 {
        chunk(&mut events);
        cx.run_until_parked();
    }
    assert_eq!(told.get(), started);
}
