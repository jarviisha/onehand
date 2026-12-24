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

/// What one line's key scrolls by.
const ROW: Pixels = px(28.);

/// The keyboard on the conversation, as a press on a blank part of it leaves.
fn on_pane(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|window, cx| {
        let focus = gpui::Focusable::focus_handle(pane.read(cx), cx);
        focus.focus(window, cx);
    });
    cx.run_until_parked();
}

/// Where the conversation stands.
fn top(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (usize, Pixels) {
    let pane = crate::shell::rig::pane(shell, cx);
    let top = pane.read_with(cx, |pane, _| pane.conversation_top());
    (top.item_ix, top.offset_in_item)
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
    assert!(same(moved, at + ROW), "the conversation comes down a row");
    press("down", cx);
    assert!(inside(&shell, cx) < px(0.), "back in the box first");
    assert!(same(bounds(cx, "cluster-line").top(), moved));
    press("end", cx);
    assert!(same(inside(&shell, cx), end));
    press("end", cx);
    assert!(same(bounds(cx, "cluster-line").top(), at), "then its end");
    assert!(cx.update(|window, _| line.is_focused(window)));
}

/// With the keyboard on the conversation itself: at its end a key down stays
/// and goes on following, and from anywhere else it gets back there.
#[gpui::test]
fn the_conversations_end_is_reached_and_followed(cx: &mut TestAppContext) {
    let (shell, mut events, _line, cx) = at_work("keys-tail", cx);
    on_pane(&shell, cx);
    let at = |cx: &mut VisualTestContext| bounds(cx, "cluster-line").top();
    let end = at(cx);
    for key in ["down", "pagedown"] {
        press(key, cx);
        assert!(same(at(cx), end), "{key} at the end: {:?} {end:?}", at(cx));
    }
    press("up", cx);
    assert!(same(at(cx), end + ROW));
    press("down", cx);
    assert!(same(at(cx), end));
    press("pageup", cx);
    press("pageup", cx);
    for _ in 0..4 {
        press("pagedown", cx);
    }
    assert!(same(at(cx), end), "{:?} {end:?}", at(cx));
    events
        .try_send(AcpEvent::AgentChunk {
            text: "Line\n\n".repeat(6),
            message: None,
        })
        .unwrap();
    cx.run_until_parked();
    let top = top(&shell, cx);
    press("down", cx);
    assert_eq!(self::top(&shell, cx), top, "it followed what arrived");
}

/// A question held at the top, the room for its answer under it, stays there
/// for a key down and moves a row for a key up.
#[gpui::test]
fn a_held_question_is_the_conversations_end(cx: &mut TestAppContext) {
    let (shell, mut events, _line, cx) = at_work("keys-held", cx);
    events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    cx.run_until_parked();
    say(&shell, "again", cx);
    on_pane(&shell, cx);
    let at = |cx: &mut VisualTestContext| bounds(cx, "prompt").top();
    let held = at(cx);
    press("down", cx);
    press("pagedown", cx);
    assert!(same(at(cx), held), "{:?} {held:?}", at(cx));
    press("up", cx);
    assert!(same(at(cx), held + ROW), "{:?} {held:?}", at(cx));
    press("down", cx);
    assert!(same(at(cx), held), "{:?} {held:?}", at(cx));
}

/// Scrolling by key is no reason for the pane to keep the keyboard that
/// something else loses later.
#[gpui::test]
fn focus_lost_after_scrolling_goes_to_the_composer(cx: &mut TestAppContext) {
    let (shell, _events, _line, cx) = at_work("keys-lost", cx);
    on_pane(&shell, cx);
    press("pageup", cx);
    // Something that is in no frame.
    cx.update(|window, cx| cx.focus_handle().focus(window, cx));
    cx.run_until_parked();
    assert!(in_composer(&shell, cx));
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
    let text = (0..60).map(|i| format!("Line {i}\n\n")).collect();
    events
        .try_send(AcpEvent::AgentChunk {
            text,
            message: None,
        })
        .unwrap();
    cx.run_until_parked();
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
    let conversation = top(&shell, cx);
    press("up", cx);
    press("end", cx);
    assert!(same(at(cx), end));
    press("down", cx);
    assert_eq!(top(&shell, cx), conversation, "nothing behind it moves");
    press("escape", cx);
    assert!(
        cx.debug_bounds("subagent-float").is_none(),
        "its own Escape"
    );
    assert!(in_composer(&shell, cx));
}
