//! A turn's block that closes as its answer is in leaves the words under it where they are,
//! from the first frame on, in the pane as it is drawn: its own list, holds,
//! padding and zoom.

use super::strain_tests::{pane, read_in, say, step};
use crate::shell::Shell;
use crate::shell::rig::strain::{bounds, zoom_steps};
use crate::shell::rig::zoom_pane;
use gpui::{Entity, Pixels, TestAppContext, VisualTestContext, px};
use onehand_core::acp::{AcpEvent, ToolStatus};
use onehand_core::config::TranscriptView;

type Events = futures::channel::mpsc::Sender<AcpEvent>;

fn words(text: impl Into<String>, events: &mut Events, cx: &mut VisualTestContext) {
    events
        .try_send(AcpEvent::AgentChunk {
            text: text.into(),
            message: None,
        })
        .unwrap();
    cx.run_until_parked();
}

fn end_turn(events: &mut Events, cx: &mut VisualTestContext) {
    events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    cx.run_until_parked();
}

/// What stands above the turn that is worked on.
#[derive(Clone, Copy, Debug)]
enum Above {
    Nothing,
    /// Less than a panel.
    Little,
    /// Several panels.
    Much,
}

/// A turn whose block of sixty lines is open over `answer`, still busy.
fn answered(
    above: Above,
    answer: &str,
    shell: &Entity<Shell>,
    events: &mut Events,
    cx: &mut VisualTestContext,
) {
    read_in(TranscriptView::Compact, cx);
    let lines = match above {
        Above::Nothing => 0,
        Above::Little => 3,
        Above::Much => 80,
    };
    if lines > 0 {
        say(shell, "before", cx);
        let text: String = (0..lines).map(|i| format!("Line {i}\n\n")).collect();
        words(text, events, cx);
        end_turn(events, cx);
    }
    say(shell, "go", cx);
    // Said and done in turn, so that the block holds a line for each.
    for i in 0..30 {
        words(format!("Now step {i}."), events, cx);
        step(i, ToolStatus::Completed, events);
    }
    words(answer, events, cx);
    // An answer that outgrew the room under the prompt is followed from the
    // frame after.
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|_, cx| pane.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
}

/// Ends the turn, which closes its block, and reads where the words under it
/// stand after each thing the app does about it; and the height the block had.
fn close(events: &mut Events, cx: &mut VisualTestContext) -> (Pixels, Vec<Pixels>) {
    let before = bounds(cx, "block-box").size.height;
    events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    let mut frames = Vec::new();
    while cx.executor().tick() {
        frames.push(bounds(cx, "agent-words").top());
    }
    for _ in 0..5 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        frames.push(bounds(cx, "agent-words").top());
    }
    assert!(cx.debug_bounds("block-box").is_none(), "closed");
    (before, frames)
}

fn still(at: Pixels, frames: &[Pixels], what: &str) {
    assert!(
        frames.iter().all(|top| (*top - at).abs() <= px(1.)),
        "{what}: from {at:?} to {frames:?}"
    );
}

/// The question is held at the top as its answer arrives: the block closes
/// between the two and the answer does not move, whatever stands above.
fn short_answer_stays(above: Above, zoom: f32, cx: &mut TestAppContext) {
    let what = format!("{above:?} above, zoomed {zoom}");
    let name = format!("close-{above:?}-{zoom}").to_lowercase();
    let (shell, mut events, cx) = pane(&name, cx);
    cx.simulate_resize(gpui::size(px(1400.), px(1200. * zoom)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    answered(above, "Done.", &shell, &mut events, cx);
    let at = bounds(cx, "agent-words").top();
    let (lost, frames) = close(&mut events, cx);
    // For the numbers, with `--nocapture`.
    println!("{what}: at {at:?}, lost {lost:?}, {frames:?}");
    assert!(lost > px(300.), "{what}: {lost:?} to make up for");
    still(at, &frames, &what);
    // And what comes after finds the prompt at the top again.
    say(&shell, "again", cx);
    let prompt = bounds(cx, "prompt").top();
    assert!(prompt < px(160. * zoom), "{what}: {prompt:?}");
}

/// A turn longer than the panel, its tail followed: the answer goes with what
/// the turn ends on, as with any new line, and never with the block.
fn followed_tail_stays(zoom: f32, cx: &mut TestAppContext) {
    let what = format!("followed, zoomed {zoom}");
    let (shell, mut events, cx) = pane(&format!("tail-{zoom}"), cx);
    cx.simulate_resize(gpui::size(px(1400.), px(700.)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    answered(Above::Much, "Done.", &shell, &mut events, cx);
    let at = bounds(cx, "agent-words").top();
    let (_, frames) = close(&mut events, cx);
    println!("{what}: at {at:?}, {frames:?}");
    // The line that said the turn was running, for the answer's foot.
    let ends_on = px(12. * zoom);
    assert!(
        frames.iter().all(|top| (*top - at).abs() <= ends_on),
        "{what}: from {at:?} to {frames:?}"
    );
    still(frames[0], &frames, &what);
}

/// Where in a long answer its reader is.
#[derive(Clone, Copy, Debug)]
enum Read {
    /// Its first line is on screen, under the block.
    Top,
    /// Its first line has gone up out of sight.
    Middle,
}

/// A reader part way down a long answer keeps the line they are on.
fn long_answer_read_stays(above: Above, read: Read, zoom: f32, cx: &mut TestAppContext) {
    let what = format!("{read:?} of it read, {above:?} above, zoomed {zoom}");
    let name = format!("read-{read:?}-{above:?}-{zoom}").to_lowercase();
    let (shell, mut events, cx) = pane(&name, cx);
    cx.simulate_resize(gpui::size(px(1400.), px(1000.)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    let answer: String = (0..60).map(|i| format!("Answer {i}\n\n")).collect();
    answered(above, &answer, &shell, &mut events, cx);
    let least = match read {
        Read::Top => px(300.),
        Read::Middle => px(-500.),
    };
    // Up from the tail until that much of the answer is in the panel.
    for _ in 0..200 {
        if bounds(cx, "agent-words").top() > least {
            break;
        }
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: gpui::point(px(900.), px(120.)),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(120.))),
            ..Default::default()
        });
        cx.run_until_parked();
    }
    let at = bounds(cx, "agent-words").top();
    assert!(at > least, "{what}: {at:?}");
    if let Read::Middle = read {
        assert!(at < px(0.), "{what}: {at:?}");
        events
            .try_send(AcpEvent::TurnEnded {
                stop_reason: "end_turn".into(),
            })
            .unwrap();
        cx.run_until_parked();
        still(at, &[bounds(cx, "agent-words").top()], &what);
        return;
    }
    let (_, frames) = close(&mut events, cx);
    println!("{what}: at {at:?}, {frames:?}");
    still(at, &frames, &what);
}

/// One test a case, at the zooms the block has to hold at: each has a window
/// of its own, and they run side by side.
macro_rules! at_every_zoom {
    ($($case:ident: $check:ident($($with:expr),*);)*) => {$(
        mod $case {
            use super::*;
            #[gpui::test]
            fn at_100(cx: &mut TestAppContext) {
                $check($($with,)* 1., cx);
            }
            #[gpui::test]
            fn at_150(cx: &mut TestAppContext) {
                $check($($with,)* 1.5, cx);
            }
            #[gpui::test]
            fn at_200(cx: &mut TestAppContext) {
                $check($($with,)* 2., cx);
            }
        }
    )*};
}

at_every_zoom! {
    a_short_answer_stays_under_much: short_answer_stays(Above::Much);
    a_short_answer_stays_under_little: short_answer_stays(Above::Little);
    a_short_answer_stays_under_nothing: short_answer_stays(Above::Nothing);
    a_followed_tail_stays: followed_tail_stays();
    a_long_answer_being_read_stays: long_answer_read_stays(Above::Much, Read::Top);
    it_stays_under_little: long_answer_read_stays(Above::Little, Read::Top);
    it_stays_under_nothing: long_answer_read_stays(Above::Nothing, Read::Top);
    its_middle_being_read_stays: long_answer_read_stays(Above::Much, Read::Middle);
}
