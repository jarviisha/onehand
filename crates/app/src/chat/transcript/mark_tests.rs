//! The marks down the left margin take the reader to their prompts, in the
//! pane as it is drawn.

use super::strain_tests::{pane, read_in, say, step};
use crate::shell::rig::strain::{NARROWEST, TO_150, WIDE, bounds, same};
use crate::shell::rig::zoom_pane;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px};
use onehand_core::acp::{AcpEvent, ToolStatus};
use onehand_core::config::TranscriptView;

type Events = futures::channel::mpsc::Sender<AcpEvent>;

fn words(lines: usize, events: &mut Events, cx: &mut VisualTestContext) {
    let text = (0..lines).map(|i| format!("Line {i}\n\n")).collect();
    events
        .try_send(AcpEvent::AgentChunk {
            text,
            message: None,
        })
        .unwrap();
    settle(cx);
}

fn turn(
    shell: &gpui::Entity<crate::shell::Shell>,
    lines: usize,
    events: &mut Events,
    cx: &mut VisualTestContext,
) {
    say(shell, "go", cx);
    words(lines, events, cx);
    events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    settle(cx);
}

/// Every frame the app asks for by itself, and none besides.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| window.simulate_next_frame(cx));
    }
    cx.run_until_parked();
}

fn press_mark(name: &'static str, cx: &mut VisualTestContext) {
    let at = bounds(cx, name).center();
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

/// Which prompt is read, and whether the view starts right at it.
fn read(
    shell: &gpui::Entity<crate::shell::Shell>,
    cx: &mut VisualTestContext,
) -> (Option<usize>, bool) {
    let pane = crate::shell::rig::pane(shell, cx);
    pane.read_with(cx, |pane, _| pane.prompt_read_for_test())
}

/// A long turn, a long one and a short one: a press puts each at the top and
/// it stays there, and the keys go from one to the next.
#[gpui::test]
fn a_mark_takes_the_reader_to_its_prompt(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("marks", cx);
    cx.simulate_resize(gpui::size(px(1400.), px(900.)));
    for lines in [80, 80, 2] {
        turn(&shell, lines, &mut events, cx);
    }
    settle(cx);
    assert_eq!(read(&shell, cx).0, Some(2), "the end is the last turn's");
    for (mark, ix) in [
        ("prompt-mark-0", 0),
        ("prompt-mark-1", 1),
        ("prompt-mark-2", 2),
    ] {
        press_mark(mark, cx);
        assert_eq!(read(&shell, cx), (Some(ix), true), "{mark}");
    }
    // From the composer, where the caret mostly is.
    let chat = crate::shell::rig::pane(&shell, cx);
    cx.update(|window, cx| {
        crate::keymap::init(cx);
        chat.update(cx, |pane, cx| pane.focus_composer(window, cx));
    });
    settle(cx);
    for (key, ix) in [
        ("ctrl-shift-up", 1),
        ("ctrl-shift-up", 0),
        ("ctrl-shift-up", 0),
        ("ctrl-shift-down", 1),
    ] {
        cx.simulate_keystrokes(key);
        settle(cx);
        assert_eq!(read(&shell, cx), (Some(ix), true), "{key} to {ix}");
    }
}

/// More prompts than stand in the pane: the marks drawn hold the one read,
/// each tall enough to press, over the composer and clear of the text, at
/// every width and zoom.
#[gpui::test]
fn the_marks_keep_to_the_margin(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("marks-strain", cx);
    for _ in 0..40 {
        turn(&shell, 1, &mut events, cx);
    }
    for (steps, zoomed) in [(0, 1.), (TO_150, 1.5)] {
        zoom_pane(&shell, steps, cx);
        for w in [NARROWEST, WIDE] {
            cx.simulate_resize(gpui::size(w, px(500.)));
            settle(cx);
            let what = format!("{zoomed} at {w:?}");
            let marks: Vec<_> = (0..40)
                .filter_map(|ix| {
                    let name: &'static str = format!("prompt-mark-{ix}").leak();
                    Some((ix, cx.debug_bounds(name)?))
                })
                .collect();
            assert!(
                marks.len() > 5 && marks.len() < 40,
                "{what}: {}",
                marks.len()
            );
            let read = read(&shell, cx).0.expect("a prompt");
            assert!(marks.iter().any(|(ix, _)| *ix == read), "{what}");
            let (header, words) = (bounds(cx, "pane-header"), bounds(cx, "agent-words"));
            let composer = bounds(cx, "composer");
            let line = bounds(cx, format!("prompt-line-{read}").leak());
            assert!(
                line.size.width >= px(10. * zoomed - 0.5),
                "{what}: {line:?}"
            );
            for (ix, mark) in &marks {
                assert!(
                    mark.size.height >= px(12. * zoomed - 0.5),
                    "{what}: {mark:?}"
                );
                assert!(mark.size.width >= px(12.), "{what}: {mark:?}");
                assert!(
                    mark.top() >= header.bottom() - px(1.),
                    "{what} {ix}: {mark:?}"
                );
                assert!(
                    mark.right() <= words.left() + px(1.),
                    "{what}: {mark:?} {words:?}"
                );
            }
            let (last, first) = (marks[marks.len() - 1].1, marks[0].1);
            assert!(last.bottom() <= composer.top() + px(1.), "{what}: {last:?}");
            assert!(line.right() <= first.right() + px(0.5), "{what}: {line:?}");
            for two in marks.windows(2) {
                assert!(same(two[0].1.bottom(), two[1].1.top()), "{what}: {two:?}");
            }
        }
    }
}

/// A prompt gone back to stays at the top as the turn under it outgrows the
/// pane, through a switch of views, until the reader scrolls.
#[gpui::test]
fn a_prompt_gone_back_to_stays(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("marks-stay", cx);
    cx.simulate_resize(gpui::size(px(1400.), px(900.)));
    for _ in 0..2 {
        turn(&shell, 2, &mut events, cx);
    }
    say(&shell, "go", cx);
    words(2, &mut events, cx);
    press_mark("prompt-mark-1", cx);
    for _ in 0..12 {
        words(8, &mut events, cx);
        assert_eq!(read(&shell, cx), (Some(1), true), "as it streams");
    }
    read_in(TranscriptView::Compact, cx);
    settle(cx);
    assert_eq!(read(&shell, cx), (Some(1), true), "in the other view");
    let latest = |cx: &mut VisualTestContext| {
        let pane = crate::shell::rig::pane(&shell, cx);
        pane.update(cx, |pane, cx| pane.jump_to_latest(cx));
        settle(cx);
        read(&shell, cx)
    };
    assert_eq!(latest(cx).0, Some(2), "the way to the latest leaves it");
    press_mark("prompt-mark-0", cx);
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: gpui::point(px(900.), px(400.)),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-4000.))),
        ..Default::default()
    });
    settle(cx);
    words(8, &mut events, cx);
    assert_eq!(read(&shell, cx), (Some(2), false), "scrolled to the end");
}

/// In Compact a block closing over a short answer takes the place at the top
/// from its prompt, and the turn read is that prompt's still: at any height,
/// as the end the view then stands at is only sometimes told as the end.
#[gpui::test]
fn a_block_that_closes_keeps_the_turn_read(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("marks-compact", cx);
    read_in(TranscriptView::Compact, cx);
    turn(&shell, 60, &mut events, cx);
    for (at, tall) in [900., 871.3, 843.7, 1012.9, 777.1].into_iter().enumerate() {
        cx.simulate_resize(gpui::size(px(1400.), px(tall)));
        say(&shell, "go", cx);
        for i in 0..30 {
            step(at * 30 + i, ToolStatus::Completed, &mut events);
        }
        settle(cx);
        words(1, &mut events, cx);
        assert_eq!(read(&shell, cx).0, Some(at + 1), "answering, {tall}");
        events
            .try_send(AcpEvent::TurnEnded {
                stop_reason: "end_turn".into(),
            })
            .unwrap();
        settle(cx);
        assert_eq!(read(&shell, cx).0, Some(at + 1), "closed, {tall}");
    }
}
