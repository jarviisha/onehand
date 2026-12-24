//! The keys in the conversation: an opened cluster's box answers them first,
//! then the conversation; Enter works the line and Escape goes back to the
//! composer.

use super::strain_tests::{pane, say, step, work};
use crate::shell::Shell;
use crate::shell::rig::strain::{bounds, same};
use gpui::{Entity, FocusHandle, Pixels, TestAppContext, VisualTestContext, px};
use onehand_core::acp::{AcpEvent, ToolStatus};
use onehand_core::chat::TranscriptItemId;

type Events = futures::channel::mpsc::Sender<AcpEvent>;

/// A conversation with more above the window than it holds, ending on a
/// stretch of 24 steps, the last still running; and its line, focused.
fn at_work<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Shell>,
    Events,
    FocusHandle,
    &'a mut VisualTestContext,
) {
    let (shell, mut events, cx) = pane(name, cx);
    cx.update(|_, cx| crate::keymap::init(cx));
    say(&shell, "go", cx);
    let text = (0..60).map(|i| format!("Line {i}\n\n")).collect();
    events
        .try_send(AcpEvent::AgentChunk {
            text,
            message: None,
        })
        .unwrap();
    cx.run_until_parked();
    work(24, &mut events, cx);
    let line = line(&shell, cx);
    cx.update(|window, cx| line.focus(window, cx));
    cx.run_until_parked();
    (shell, events, line, cx)
}

/// The cluster's anchor: after the prompt and what the agent said first.
const ANCHOR: TranscriptItemId = TranscriptItemId::Live(2);

fn line(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> FocusHandle {
    cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.read(cx).cluster_focus(ANCHOR, cx)
    })
}

fn inside(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Pixels {
    cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.read(cx).cluster_scroll(ANCHOR, true).offset().y
    })
}

fn press(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    // The test window sends a key's press alone, and a focused line is
    // pressed as the key comes up.
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse(keys).unwrap(),
    });
    cx.run_until_parked();
}

/// Whether the caret is in the composer.
fn in_composer(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|window, cx| pane.read(cx).composer_focused(window, cx))
}

#[gpui::test]
fn the_keys_move_the_box_and_past_its_end_the_conversation(cx: &mut TestAppContext) {
    let (shell, _events, line, cx) = at_work("keys-box", cx);
    let (end, at) = (inside(&shell, cx), bounds(cx, "cluster-line").top());
    press("up", cx);
    let up = inside(&shell, cx);
    assert!(up > end, "{up:?} {end:?}");
    press("pageup", cx);
    assert!(inside(&shell, cx) > up + (up - end) * 3.);
    press("home", cx);
    assert!(same(inside(&shell, cx), px(0.)));
    assert!(same(bounds(cx, "cluster-line").top(), at), "it alone moved");

    press("up", cx);
    let moved = bounds(cx, "cluster-line").top();
    assert!(moved > at, "the conversation comes down: {moved:?} {at:?}");
    press("down", cx);
    assert!(inside(&shell, cx) < px(0.), "back in the box first");
    assert!(same(bounds(cx, "cluster-line").top(), moved));
    press("end", cx);
    assert!(same(inside(&shell, cx), end));
    press("end", cx);
    assert!(same(bounds(cx, "cluster-line").top(), at), "then its end");
    assert!(cx.update(|window, _| line.is_focused(window)));
}

/// Kept down, the key goes on past where the line leaves the screen, rather
/// than landing in the composer halfway.
#[gpui::test]
fn a_key_goes_on_once_its_line_has_left_the_screen(cx: &mut TestAppContext) {
    let (shell, _events, line, cx) = at_work("keys-on", cx);
    press("home", cx);
    let top = |cx: &mut VisualTestContext| cx.debug_bounds("prompt").map(|at| at.top());
    let mut presses = 0;
    while top(cx).is_none_or(|top| top < px(0.)) {
        press("pageup", cx);
        presses += 1;
        assert!(presses < 40, "the first prompt is never reached");
    }
    assert!(!cx.update(|window, _| line.is_focused(window)), "gone");
    assert!(!in_composer(&shell, cx));
    press("escape", cx);
    assert!(in_composer(&shell, cx));
}

#[gpui::test]
fn enter_works_the_line_and_escape_goes_back_to_the_composer(cx: &mut TestAppContext) {
    let (shell, _events, line, cx) = at_work("keys-enter", cx);
    assert!(cx.debug_bounds("cluster-box").is_some());
    press("enter", cx);
    assert!(cx.debug_bounds("cluster-box").is_none(), "closed");
    assert!(cx.update(|window, _| line.is_focused(window)));
    press("enter", cx);
    assert!(cx.debug_bounds("cluster-box").is_some(), "and open again");
    press("escape", cx);
    assert!(in_composer(&shell, cx));
    // The composer's own keys are its own.
    let read = inside(&shell, cx);
    press("up", cx);
    assert!(same(inside(&shell, cx), read));
}

/// Home and End reach the ends of all the work, not of what is drawn of it.
#[gpui::test]
fn home_and_end_reach_the_ends_of_a_long_stretch(cx: &mut TestAppContext) {
    let (_shell, mut events, _line, cx) = at_work("keys-ends", cx);
    for i in 24..230 {
        step(i, ToolStatus::Completed, &mut events);
        if i % 10 == 0 {
            cx.run_until_parked();
        }
    }
    cx.run_until_parked();
    let cut = |cx: &mut VisualTestContext| {
        ["rows-earlier", "rows-later"].map(|end| cx.debug_bounds(end).is_some())
    };
    assert_eq!(cut(cx), [true, false]);
    press("home", cx);
    assert_eq!(cut(cx), [false, true]);
    press("end", cx);
    assert_eq!(cut(cx), [true, false]);
}

/// A subagent's float is what the keys scroll while it holds them, to its
/// ends and no further.
#[gpui::test]
fn the_keys_scroll_the_float_that_holds_them(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("keys-float", cx);
    cx.update(|_, cx| crate::keymap::init(cx));
    say(&shell, "go", cx);
    let child = |event: AcpEvent, events: &mut Events, cx: &mut VisualTestContext| {
        events
            .try_send(AcpEvent::InChild {
                child: "c1".into(),
                event: Box::new(event),
            })
            .unwrap();
        cx.run_until_parked();
    };
    events
        .try_send(AcpEvent::SubagentSpawned {
            id: "c1".into(),
            name: "Explore".into(),
            task: "look around".into(),
        })
        .unwrap();
    let text = (0..60).map(|i| format!("Line {i}\n\n")).collect();
    child(
        AcpEvent::AgentChunk {
            text,
            message: None,
        },
        &mut events,
        cx,
    );
    let session = cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        crate::windows::session(uid, cx).expect("live")
    });
    let key = session.read_with(cx, |session, _| session.chat().turn_subagents()[0].0);
    session.update(cx, |_, cx| {
        cx.emit(crate::chat::session::ChatEvent::OpenSubagent(key));
    });
    cx.run_until_parked();
    let at = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| session.card_scroll(key, true).offset().y)
    };
    let end = at(cx);
    press("up", cx);
    assert!(at(cx) > end);
    press("home", cx);
    assert!(same(at(cx), px(0.)));
    press("up", cx);
    press("end", cx);
    assert!(same(at(cx), end));
    press("escape", cx);
    assert!(
        cx.debug_bounds("subagent-float").is_none(),
        "its own Escape"
    );
    assert!(in_composer(&shell, cx));
}
