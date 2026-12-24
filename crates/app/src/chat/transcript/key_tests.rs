//! The keys in the conversation: an opened cluster's box answers them first,
//! then the conversation; Enter works the line and Escape goes back to the
//! composer.

use super::strain_tests::{ask_permission, pane, say, step, worded, work};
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

/// Scrolling from a card to read what led to it is no reason for the pane to
/// keep the keyboard once the card is answered and gone.
#[gpui::test]
fn a_card_scrolled_from_and_answered_goes_back_to_the_composer(cx: &mut TestAppContext) {
    let (shell, mut events, _line, cx) = at_work("keys-card", cx);
    press("escape", cx);
    ask_permission(worded(), &mut events);
    cx.run_until_parked();
    assert!(!in_composer(&shell, cx), "the card holds the keys");
    let before = top(&shell, cx);
    press("pageup", cx);
    assert_ne!(top(&shell, cx), before, "it scrolls from the card");
    press("enter", cx);
    assert!(cx.debug_bounds("perm-foot").is_none(), "answered");
    assert!(in_composer(&shell, cx));
}

/// A page up from the end stands a page over it, however much of the middle
/// has never been drawn.
#[gpui::test]
fn a_page_up_passes_nothing_that_was_never_drawn(cx: &mut TestAppContext) {
    let (shell, mut events, _line, cx) = at_work("keys-page", cx);
    for i in 24..124 {
        events
            .try_send(AcpEvent::AgentChunk {
                text: format!("Part {i}"),
                message: None,
            })
            .unwrap();
        step(i, ToolStatus::Completed, &mut events);
        cx.run_until_parked();
    }
    // Another width, at which no row has been measured yet, and a view taller
    // than what is measured past its edges.
    cx.simulate_resize(gpui::size(px(1400.), px(1600.)));
    on_pane(&shell, cx);
    press("home", cx);
    assert_eq!(top(&shell, cx).0, 0);
    press("end", cx);
    press("pageup", cx);
    let (row, _) = top(&shell, cx);
    assert!(row > 100, "{row}: a page over the end of some 200 rows");
}

/// What the agent does with no turn open stays open between two steps too,
/// and closes by itself once it has been quiet.
#[gpui::test]
fn work_of_its_own_closes_after_a_quiet_spell(cx: &mut TestAppContext) {
    let (_shell, mut events, _line, cx) = at_work("keys-own", cx);
    events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    cx.run_until_parked();
    assert!(cx.debug_bounds("cluster-box").is_none(), "the turn is over");
    step(50, ToolStatus::Completed, &mut events);
    cx.run_until_parked();
    assert!(cx.debug_bounds("cluster-box").is_some(), "its own work");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(10));
    cx.run_until_parked();
    assert!(cx.debug_bounds("cluster-box").is_none());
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

    // A line of it that a key puts out of the rows drawn leaves the keys to
    // the float.
    let (mut steps, mut said) = futures::channel::mpsc::channel(300);
    for i in 0..235 {
        if i == 230 {
            let more = AcpEvent::AgentChunk {
                text: "And more".into(),
                message: None,
            };
            child(more, &mut events, cx);
        }
        step(i, ToolStatus::Completed, &mut steps);
        child(said.try_recv().unwrap(), &mut events, cx);
    }
    // The long stretch is over, and closed until the reader opens it.
    session.update(cx, |session, cx| {
        session.set_activity_open(
            TranscriptItemId::InCard {
                card: key,
                index: 1,
            },
            true,
        );
        cx.notify();
    });
    cx.run_until_parked();
    press("end", cx);
    let last = TranscriptItemId::InCard {
        card: key,
        index: 232,
    };
    let line = session.read_with(cx, |session, cx| session.cluster_focus(last, cx));
    cx.update(|window, cx| line.focus(window, cx));
    cx.run_until_parked();
    assert!(!in_composer(&shell, cx), "it is drawn");
    press("home", cx);
    assert!(
        !cx.update(|window, _| line.is_focused(window)),
        "it has gone"
    );
    assert!(!in_composer(&shell, cx));
    press("escape", cx);
    assert!(
        cx.debug_bounds("subagent-float").is_none(),
        "its own Escape"
    );
    assert!(in_composer(&shell, cx));
}

/// A subagent's float, open and holding the keys, on words and 120 steps; the
/// session, its agent's channel and the card it shows.
fn float_of_steps<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Shell>,
    Events,
    Entity<crate::chat::session::ChatSession>,
    u64,
    &'a mut VisualTestContext,
) {
    let (shell, mut events, cx) = pane(name, cx);
    cx.update(|_, cx| crate::keymap::init(cx));
    say(&shell, "go", cx);
    events
        .try_send(AcpEvent::SubagentSpawned {
            id: "c1".into(),
            name: "Explore".into(),
            task: "look around".into(),
        })
        .unwrap();
    let (mut child, mut said) = futures::channel::mpsc::channel(300);
    child
        .try_send(AcpEvent::AgentChunk {
            text: "Pineapples grow here".into(),
            message: None,
        })
        .unwrap();
    for i in 0..120 {
        step(i, ToolStatus::Completed, &mut child);
    }
    while let Ok(event) = said.try_recv() {
        let event = Box::new(event);
        let child = "c1".into();
        events.try_send(AcpEvent::InChild { child, event }).unwrap();
        cx.run_until_parked();
    }
    let session = cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        crate::windows::session(uid, cx).expect("live")
    });
    let key = session.read_with(cx, |session, _| session.chat().turn_subagents()[0].0);
    session.update(cx, |_, cx| {
        cx.emit(crate::chat::session::ChatEvent::OpenSubagent(key));
    });
    cx.run_until_parked();
    (shell, events, session, key, cx)
}

/// Words selected in the float and scrolled away, further than it draws, are
/// still what Copy takes, and the float still holds the keys.
#[gpui::test]
fn words_selected_in_the_float_are_copied_from_afar(cx: &mut TestAppContext) {
    let (shell, _events, session, key, cx) = float_of_steps("copy-float", cx);
    press("home", cx);
    let words = bounds(cx, "agent-words");
    let y = words.top() + px(8.);
    let (from, to) = (
        gpui::point(words.left() + px(1.), y),
        words.right() - px(1.),
    );
    let left = gpui::MouseButton::Left;
    cx.simulate_mouse_down(from, left, Default::default());
    cx.simulate_mouse_move(gpui::point(to, y), left, Default::default());
    cx.simulate_mouse_up(gpui::point(to, y), left, Default::default());
    cx.run_until_parked();
    let float = bounds(cx, "subagent-float");
    // What was in sight is drawn for a frame more.
    for _ in 0..2 {
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: float.center(),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-750.))),
            ..Default::default()
        });
        cx.run_until_parked();
    }
    assert!(cx.debug_bounds("agent-words").is_none(), "far from it");
    assert!(!in_composer(&shell, cx));
    press("ctrl-c", cx);
    let copied = |cx: &mut VisualTestContext| cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied(cx).as_deref(), Some("Pineapples grow here"));
    let at = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| session.card_scroll(key, true).offset().y)
    };
    let read = at(cx);
    press("up", cx);
    assert!(at(cx) > read, "the keys are the float's");

    // With the caret in the composer, which has nothing of its own selected.
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("before".into()));
    let pane = crate::shell::rig::pane(&shell, cx);
    cx.update(|window, cx| pane.update(cx, |pane, cx| pane.reclaim_focus(window, cx)));
    cx.run_until_parked();
    assert!(in_composer(&shell, cx));
    press("ctrl-c", cx);
    assert_eq!(copied(cx).as_deref(), Some("Pineapples grow here"));
}

/// A session put on screen from the float, and not up yet, draws neither the
/// float nor a composer: the keys go to the conversation, never to what is
/// not drawn.
#[gpui::test]
fn a_session_shown_from_the_float_leaves_the_keys_somewhere(cx: &mut TestAppContext) {
    let (shell, _events, _, _, cx) = float_of_steps("switch-float", cx);
    let pane = crate::shell::rig::pane(&shell, cx);
    let holds = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            gpui::Focusable::focus_handle(pane.read(cx), cx).contains_focused(window, cx)
        })
    };
    assert!(holds(cx) && !in_composer(&shell, cx), "the float has them");
    let _connecting = crate::shell::rig::canned(cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let dir = crate::shell::rig::folder("switch-float-next");
            let agent = crate::shell::rig::nowhere();
            let (uid, _) = shell
                .open_off_screen(dir, agent, Vec::new(), cx)
                .expect("a session");
            shell.show_session(uid, window, cx);
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("subagent-float").is_none());
    assert!(holds(cx));
}
