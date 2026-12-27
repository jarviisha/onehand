//! A turn's work in the Compact view, as the pane draws it: when its block is
//! open, what the reader's hand on it changes, and the switch between the two
//! views.

use super::strain_tests::{pane, read_in, say, step, work};
use crate::chat::session::ChatSession;
use crate::shell::Shell;
use crate::shell::rig::strain::{NARROWEST, WIDE, assert_inside, bounds, same, width, zoom_steps};
use crate::shell::rig::zoom_pane;
use gpui::{Entity, Pixels, ScrollDelta, TestAppContext, VisualTestContext, point, px, size};
use onehand_core::acp::{AcpEvent, ToolStatus};
use onehand_core::chat::TranscriptItemId;
use onehand_core::config::TranscriptView;

type Events = futures::channel::mpsc::Sender<AcpEvent>;

/// What the first turn's block is known by: its prompt.
const BLOCK: TranscriptItemId = TranscriptItemId::Live(0);

/// A turn in the Compact view, `lines` said and done and still at work.
fn at_work<'a>(
    name: &str,
    lines: usize,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, Events, &'a mut VisualTestContext) {
    let (shell, mut events, cx) = pane(name, cx);
    cx.simulate_resize(size(px(1400.), px(1000.)));
    read_in(TranscriptView::Compact, cx);
    say(&shell, "go", cx);
    go_on(0..lines, &mut events, cx);
    (shell, events, cx)
}

fn go_on(steps: std::ops::Range<usize>, events: &mut Events, cx: &mut VisualTestContext) {
    for i in steps {
        words(&format!("Now step {i}."), events, cx);
        step(i, ToolStatus::Completed, events);
        cx.run_until_parked();
    }
}

fn words(text: &str, events: &mut Events, cx: &mut VisualTestContext) {
    let chunk = AcpEvent::AgentChunk {
        text: text.into(),
        message: None,
    };
    events.try_send(chunk).unwrap();
    cx.run_until_parked();
}

fn end(events: &mut Events, cx: &mut VisualTestContext) {
    let end = AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    };
    events.try_send(end).unwrap();
    cx.run_until_parked();
}

fn is_open(cx: &mut VisualTestContext) -> bool {
    bounds(cx, "block-line");
    cx.debug_bounds("block-box").is_some()
}

fn with_session<R>(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut ChatSession, &mut gpui::Context<ChatSession>) -> R,
) -> R {
    let out = cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            cx.notify();
            f(session, cx)
        })
    });
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|_, cx| pane.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    out
}

fn inside(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Pixels {
    with_session(shell, cx, |session, _| {
        session.block_scroll(BLOCK, false).offset().y
    })
}

fn wheel(position: gpui::Point<Pixels>, by: f32, cx: &mut VisualTestContext) {
    cx.simulate_event(gpui::ScrollWheelEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(by))),
        ..Default::default()
    });
    cx.run_until_parked();
}

#[gpui::test]
fn it_is_open_at_work_and_a_line_once_answered(cx: &mut TestAppContext) {
    let (_shell, mut events, cx) = at_work("block-answer", 4, cx);
    assert!(is_open(cx), "at work");
    words("Done.", &mut events, cx);
    assert!(is_open(cx), "the answer may yet go on");
    end(&mut events, cx);
    assert!(!is_open(cx), "answered");
    assert!(cx.debug_bounds("cluster-line").is_none(), "nothing in it");
    let (line, answer) = (bounds(cx, "block-line"), bounds(cx, "agent-words"));
    assert!(line.bottom() <= answer.top(), "{line:?} {answer:?}");
}

/// There is nothing under it to read, so it stays until the reader goes on.
#[gpui::test]
fn without_an_answer_it_stays_until_the_next_prompt(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = at_work("block-none", 4, cx);
    end(&mut events, cx);
    assert!(is_open(cx), "no answer");
    say(&shell, "and?", cx);
    // The new prompt stands at the top; what is over it is a notch away.
    wheel(point(px(900.), px(300.)), 60., cx);
    assert!(!is_open(cx), "asked on");
}

#[gpui::test]
fn a_reader_up_in_it_keeps_it_open(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = at_work("block-reader", 40, cx);
    let (line, was) = (bounds(cx, "block-line"), inside(&shell, cx));
    wheel(bounds(cx, "block-box").center(), 200., cx);
    let read = inside(&shell, cx);
    assert!(read > was, "its rows move: {was:?} {read:?}");
    assert!(same(bounds(cx, "block-line").top(), line.top()), "alone");
    go_on(40..44, &mut events, cx);
    assert!(same(inside(&shell, cx), read), "and are left there");
    words("Done.", &mut events, cx);
    end(&mut events, cx);
    assert!(is_open(cx), "being read");
    assert!(same(inside(&shell, cx), read), "at the same row");
    // Their answer from here on, whatever is asked next.
    say(&shell, "and?", cx);
    let open = with_session(&shell, cx, |session, _| {
        crate::chat::viewport::Opened::block(session, BLOCK, false)
    });
    assert!(open);
}

/// Whatever it is they opened: a stretch of steps, or one step.
fn an_opened_row_keeps_it_open(
    name: &str,
    open: impl FnOnce(&mut ChatSession),
    cx: &mut TestAppContext,
) {
    let (shell, mut events, cx) = at_work(name, 4, cx);
    with_session(&shell, cx, |session, _| open(session));
    words("Done.", &mut events, cx);
    end(&mut events, cx);
    assert!(is_open(cx));
}

#[gpui::test]
fn a_stretch_opened_in_it_keeps_it_open(cx: &mut TestAppContext) {
    let open = |session: &mut ChatSession| {
        session.set_activity_open(TranscriptItemId::Live(2), true);
    };
    an_opened_row_keeps_it_open("block-stretch", open, cx);
}

#[gpui::test]
fn a_step_opened_in_it_keeps_it_open(cx: &mut TestAppContext) {
    let open = |session: &mut ChatSession| session.toggle_item(TranscriptItemId::Live(2), false);
    an_opened_row_keeps_it_open("block-step", open, cx);
}

#[gpui::test]
fn a_press_on_its_line_is_kept(cx: &mut TestAppContext) {
    let (_shell, mut events, cx) = at_work("block-press", 4, cx);
    cx.update(|_, cx| crate::keymap::init(cx));
    let press = |cx: &mut VisualTestContext| {
        let at = bounds(cx, "block-line").center();
        cx.simulate_click(at, gpui::Modifiers::default());
        cx.run_until_parked();
    };
    press(cx);
    assert!(!is_open(cx), "closed at work");
    go_on(4..6, &mut events, cx);
    assert!(!is_open(cx), "and it stays so");
    words("Done.", &mut events, cx);
    end(&mut events, cx);
    press(cx);
    assert!(is_open(cx), "opened again");
}

/// The keys work its line and scroll its rows, as a cluster's do.
#[gpui::test]
fn the_keys_work_it(cx: &mut TestAppContext) {
    let (shell, _events, cx) = at_work("block-keys", 40, cx);
    cx.update(|_, cx| crate::keymap::init(cx));
    let line = with_session(&shell, cx, |session, cx| session.block_focus(BLOCK, cx));
    cx.update(|window, cx| line.focus(window, cx));
    cx.run_until_parked();
    let press = |keys: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes(keys);
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(keys).unwrap(),
        });
        cx.run_until_parked();
    };
    let was = inside(&shell, cx);
    press("up", cx);
    assert!(inside(&shell, cx) > was, "a row up");
    press("home", cx);
    assert!(same(inside(&shell, cx), px(0.)), "to its first row");
    press("enter", cx);
    assert!(!is_open(cx));
    press("space", cx);
    assert!(is_open(cx));
}

/// What is opened in one turn is nothing to the block of another.
#[gpui::test]
fn a_step_opened_in_a_later_turn_opens_no_earlier_block(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = at_work("block-other", 4, cx);
    read_in(TranscriptView::Detailed, cx);
    words("Done.", &mut events, cx);
    end(&mut events, cx);
    say(&shell, "again", cx);
    let step = with_session(&shell, cx, |session, _| session.chat().items.len() + 1);
    go_on(10..11, &mut events, cx);
    with_session(&shell, cx, |session, _| {
        session.toggle_item(TranscriptItemId::Live(step), false)
    });
    read_in(TranscriptView::Compact, cx);
    let open = with_session(&shell, cx, |session, _| {
        crate::chat::viewport::Opened::block(session, BLOCK, false)
    });
    assert!(!open);
}

/// Ctrl+T changes the view, and changes nothing the reader opened, scrolled
/// or was reading.
#[gpui::test]
fn a_switch_of_views_leaves_the_reader_where_they_were(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = at_work("block-switch", 40, cx);
    cx.update(|_, cx| crate::keymap::init(cx));
    let cluster = TranscriptItemId::Live(2);
    with_session(&shell, cx, |session, _| {
        session.set_activity_open(cluster, true)
    });
    wheel(bounds(cx, "block-box").center(), 200., cx);
    let read = inside(&shell, cx);
    words("Done.", &mut events, cx);
    end(&mut events, cx);
    for i in 0..3 {
        say(&shell, &format!("again {i}"), cx);
        let long: String = (0..60).map(|i| format!("Line {i}\n\n")).collect();
        words(&long, &mut events, cx);
        end(&mut events, cx);
    }
    // Into the middle of what was said.
    for _ in 0..12 {
        wheel(point(px(900.), px(300.)), 200., cx);
    }
    let pane = crate::shell::rig::pane(&shell, cx);
    let at_top = |cx: &mut VisualTestContext| {
        pane.read_with(cx, |pane, _| {
            let item = pane.conversation_item().expect("a row");
            (item, pane.conversation_top().offset_in_item)
        })
    };
    let first = at_top(cx);
    assert!(first.1 > px(20.), "inside a row: {first:?}");
    let view = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| crate::state::Shared::global(cx).settings.transcript)
    };
    for expect in [TranscriptView::Detailed, TranscriptView::Compact] {
        cx.simulate_keystrokes("ctrl-t");
        cx.run_until_parked();
        assert_eq!(view(cx), expect);
        assert_eq!(at_top(cx), first, "{expect:?}: what is read stays");
        assert!(same(inside(&shell, cx), read), "{expect:?}");
        assert!(with_session(&shell, cx, |session, _| {
            session.activity_is_open(cluster, false)
        }));
    }
}

/// The conversation's menu switches the view, there and back, from its third
/// row.
#[gpui::test]
fn the_menu_switches_the_view(cx: &mut TestAppContext) {
    let (_shell, _events, cx) = at_work("block-menu", 2, cx);
    cx.update(|_, cx| crate::keymap::init(cx));
    for expect in [TranscriptView::Detailed, TranscriptView::Compact] {
        let dots = bounds(cx, "conversation-menu").center();
        cx.simulate_click(dots, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.simulate_keystrokes("down down down enter");
        cx.run_until_parked();
        let view = cx.update(|_, cx| crate::state::Shared::global(cx).settings.transcript);
        assert_eq!(view, expect);
    }
}

/// At every width and zoom the block keeps under its ceiling and inside the
/// column, and its line and the pane's header stay one line each.
#[gpui::test]
fn it_keeps_to_its_ceiling_and_its_line(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = at_work("block-strain", 30, cx);
    work(33, &mut events, cx);
    let mut zoomed = 0;
    for steps in [0, zoom_steps(1.5), zoom_steps(crate::zoom::MAX)] {
        zoom_pane(&shell, steps - zoomed, cx);
        zoomed = steps;
        for w in [NARROWEST, WIDE] {
            width(cx, w);
            let what = format!("{steps} steps in, {w:?} wide");
            let rem = px(16. * (1. + crate::zoom::STEP * steps as f32));
            let half = cx.update(|window, _| window.bounds().size.height / 2.);
            let ceiling = super::metrics::CLUSTER_MAX_H.to_pixels(rem).min(half);
            let (line, held) = (bounds(cx, "block-line"), bounds(cx, "block-box"));
            assert!(held.size.height <= ceiling, "{what}: {held:?} {ceiling:?}");
            assert!(held.right() <= line.right(), "{what}: {held:?} {line:?}");
            assert!(line.size.height < rem * 1.5, "{what}: one line, {line:?}");
            let (header, close) = (bounds(cx, "pane-header"), bounds(cx, "header-close"));
            assert_inside(close, header, &what);
            assert!(bounds(cx, "header-name").right() <= close.left(), "{what}");
        }
    }
}
