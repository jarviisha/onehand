//! A block that closes by itself leaves the words under it where they are,
//! from the first frame on, in the pane as it is drawn: its own list, holds,
//! padding and zoom.

use super::strain_tests::{pane, say, step};
use crate::shell::Shell;
use crate::shell::rig::strain::{bounds, zoom_steps};
use crate::shell::rig::zoom_pane;
use gpui::{Entity, Pixels, TestAppContext, VisualTestContext, px};
use onehand_core::acp::{AcpEvent, ToolStatus};
use onehand_core::chat::TranscriptItemId;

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

fn with_session<R>(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(
        &mut crate::chat::session::ChatSession,
        &mut gpui::Context<crate::chat::session::ChatSession>,
    ) -> R,
) -> R {
    cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, f)
    })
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

/// A turn whose block of thirty steps is open over `answer`, still busy.
/// Gives back the block's anchor.
fn answered(
    above: Above,
    answer: &str,
    shell: &Entity<Shell>,
    events: &mut Events,
    cx: &mut VisualTestContext,
) -> TranscriptItemId {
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
    let anchor = with_session(shell, cx, |session, _| {
        TranscriptItemId::Live(session.chat().items.len())
    });
    for i in 0..30 {
        step(i, ToolStatus::Completed, events);
        if i % 10 == 0 {
            cx.run_until_parked();
        }
    }
    words(answer, events, cx);
    with_session(shell, cx, |session, cx| {
        session.set_activity_open(anchor, true);
        cx.notify();
    });
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|_, cx| pane.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    anchor
}

/// Closes the block and reads where the words under it stand on each of the
/// next frames; and how much height it lost.
fn close(
    anchor: TranscriptItemId,
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> (Pixels, Vec<Pixels>) {
    let before = bounds(cx, "cluster-box").size.height;
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| pane.close_block(anchor, window, cx));
    });
    let frames = (0..5)
        .map(|_| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            bounds(cx, "agent-words").top()
        })
        .collect();
    cx.run_until_parked();
    assert!(cx.debug_bounds("cluster-box").is_none(), "closed");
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
    cx.simulate_resize(gpui::size(px(1400.), px(1400.)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    let anchor = answered(above, "Done.", &shell, &mut events, cx);
    let at = bounds(cx, "agent-words").top();
    let (lost, frames) = close(anchor, &shell, cx);
    // For the numbers, with `--nocapture`.
    println!("{what}: at {at:?}, lost {lost:?}, {frames:?}");
    assert!(lost > px(300.), "{what}: {lost:?} to make up for");
    still(at, &frames, &what);
}

/// The turn ends with it: its running line goes and its foot comes, under the
/// answer, in the same frames.
fn ending_turn_stays(above: Above, zoom: f32, cx: &mut TestAppContext) {
    let what = format!("{above:?} above, zoomed {zoom}, the turn ending");
    let name = format!("end-{above:?}-{zoom}").to_lowercase();
    let (shell, mut events, cx) = pane(&name, cx);
    // Tall enough for the question to stay held: a tail being followed goes
    // with whatever the turn ends on, as it does with any new line.
    cx.simulate_resize(gpui::size(px(1400.), px(1200. * zoom)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    let anchor = answered(above, "Done.", &shell, &mut events, cx);
    let at = bounds(cx, "agent-words").top();
    let (_, frames) = close(anchor, &shell, cx);
    still(at, &frames, &what);
    end_turn(&mut events, cx);
    let after = bounds(cx, "agent-words").top();
    println!("{what}: at {at:?}, then {after:?}");
    still(at, &[after], &what);
    // And what comes after finds the prompt at the top again.
    say(&shell, "again", cx);
    let prompt = bounds(cx, "prompt").top();
    assert!(prompt < px(160. * zoom), "{what}: {prompt:?}");
}

/// A turn longer than the panel, its tail followed: nothing under the block
/// moves, and following goes on.
fn followed_tail_stays(zoom: f32, cx: &mut TestAppContext) {
    let what = format!("followed, zoomed {zoom}");
    let (shell, mut events, cx) = pane(&format!("tail-{zoom}"), cx);
    cx.simulate_resize(gpui::size(px(1400.), px(700.)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    let anchor = answered(Above::Much, "Done.", &shell, &mut events, cx);
    let at = bounds(cx, "agent-words").top();
    let (_, frames) = close(anchor, &shell, cx);
    println!("{what}: at {at:?}, {frames:?}");
    still(at, &frames, &what);
}

/// A reader part way down a long answer keeps the line they are on.
fn long_answer_read_stays(zoom: f32, cx: &mut TestAppContext) {
    let what = format!("read, zoomed {zoom}");
    let (shell, mut events, cx) = pane(&format!("read-{zoom}"), cx);
    cx.simulate_resize(gpui::size(px(1400.), px(1000.)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    let answer: String = (0..60).map(|i| format!("Answer {i}\n\n")).collect();
    let anchor = answered(Above::Much, &answer, &shell, &mut events, cx);
    // Up from the tail until the answer's top is in the panel.
    for _ in 0..200 {
        if bounds(cx, "agent-words").top() > px(300.) {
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
    assert!(at > px(300.), "{what}: {at:?}");
    let (_, frames) = close(anchor, &shell, cx);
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
    it_stays_as_the_turn_ends_under_much: ending_turn_stays(Above::Much);
    it_stays_as_the_turn_ends_under_little: ending_turn_stays(Above::Little);
    it_stays_as_the_turn_ends_under_nothing: ending_turn_stays(Above::Nothing);
    a_followed_tail_stays: followed_tail_stays();
    a_long_answer_being_read_stays: long_answer_read_stays();
}
