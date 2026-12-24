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

/// Said and done in turn, so that the block holds a line for each.
fn work(steps: std::ops::Range<usize>, events: &mut Events, cx: &mut VisualTestContext) {
    for i in steps {
        words(format!("Now step {i}."), events, cx);
        step(i, ToolStatus::Completed, events);
    }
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
    work(0..30, events, cx);
    words(answer, events, cx);
    // An answer that outgrew the room under the prompt is followed from the
    // frame after.
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|_, cx| pane.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
}

/// Ends the turn, and reads where the last `part` on screen stands after each
/// thing the app does about it.
fn ending(part: &'static str, events: &mut Events, cx: &mut VisualTestContext) -> Vec<Pixels> {
    events
        .try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    let mut frames = Vec::new();
    while cx.executor().tick() {
        frames.push(bounds(cx, part).top());
    }
    for _ in 0..5 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        frames.push(bounds(cx, part).top());
    }
    frames
}

/// Ends the turn, which closes its block: the height the block had, and where
/// the words under it stand from then on.
fn close(events: &mut Events, cx: &mut VisualTestContext) -> (Pixels, Vec<Pixels>) {
    let before = bounds(cx, "block-box").size.height;
    let frames = ending("agent-words", events, cx);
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
    // And what comes after finds the prompt at the top again, with no room
    // left over the first row.
    let held = first_row(&shell, cx);
    say(&shell, "again", cx);
    let prompt = bounds(cx, "prompt").top();
    assert!(prompt < px(160. * zoom), "{what}: {prompt:?}");
    let after = first_row(&shell, cx);
    assert_eq!(after.0, px(0.), "{what}: no room over it");
    assert!(
        (held.1 - after.1 - held.0).abs() <= px(1.),
        "{what}: measured without it, {held:?} then {after:?}"
    );
}

/// The room over the first row, and the height the list knows it by.
fn first_row(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Pixels, Pixels) {
    let pane = crate::shell::rig::pane(shell, cx);
    pane.read_with(cx, |pane, _| pane.conversation_first_row())
}

/// The answer to a first question stays as the view is switched, and again as
/// it is switched back.
fn a_switch_keeps_the_answer(above: Above, zoom: f32, cx: &mut TestAppContext) {
    let what = format!("switched, {above:?} above, zoomed {zoom}");
    let name = format!("switch-{above:?}-{zoom}").to_lowercase();
    let (shell, mut events, cx) = pane(&name, cx);
    cx.simulate_resize(gpui::size(px(1400.), px(1200. * zoom)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    answered(above, "Done.", &shell, &mut events, cx);
    let at = bounds(cx, "agent-words").top();
    close(&mut events, cx);
    for view in [TranscriptView::Detailed, TranscriptView::Compact] {
        read_in(view, cx);
        still(
            at,
            &[bounds(cx, "agent-words").top()],
            &format!("{what}: {view:?}"),
        );
    }
}

/// The question being worked on keeps the top as the view is switched, with
/// the turn above it drawn in other rows.
fn a_switch_keeps_the_question(above: Above, zoom: f32, cx: &mut TestAppContext) {
    let what = format!("asked, {above:?} above, zoomed {zoom}");
    let name = format!("asked-{above:?}-{zoom}").to_lowercase();
    let (shell, mut events, cx) = pane(&name, cx);
    cx.simulate_resize(gpui::size(px(1400.), px(1200. * zoom)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    answered(above, "Done.", &shell, &mut events, cx);
    end_turn(&mut events, cx);
    say(&shell, "again", cx);
    words("Looking.", &mut events, cx);
    let at = bounds(cx, "prompt").top();
    for view in [TranscriptView::Detailed, TranscriptView::Compact] {
        read_in(view, cx);
        let top = bounds(cx, "prompt").top();
        still(at, &[top], &format!("{what}: {view:?}"));
    }
}

/// A turn the agent split with a prompt of its own: its first part closes at
/// the end, above another block that stays open, and moves nothing.
fn a_part_closes(above: Above, zoom: f32, cx: &mut TestAppContext) {
    let what = format!("a part, {above:?} above, zoomed {zoom}");
    let name = format!("part-{above:?}-{zoom}").to_lowercase();
    let (shell, mut events, cx) = pane(&name, cx);
    cx.simulate_resize(gpui::size(px(1400.), px(1200. * zoom)));
    zoom_pane(&shell, zoom_steps(zoom), cx);
    answered(above, "Half of it.", &shell, &mut events, cx);
    events
        .try_send(AcpEvent::UserChunk("and the rest".into()))
        .unwrap();
    cx.run_until_parked();
    work(30..34, &mut events, cx);
    words("Done.", &mut events, cx);
    // Up from that prompt, to the end of the first block.
    up_until("prompt", px(300. * zoom), cx);
    let at = bounds(cx, "prompt").top();
    let frames = ending("prompt", &mut events, cx);
    println!("{what}: at {at:?}, {frames:?}");
    still(at, &frames, &what);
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

/// Wheels up until the last `part` on screen starts further down than `least`,
/// beside the column: a block's box under the pointer would take the wheel.
fn up_until(part: &'static str, least: Pixels, cx: &mut VisualTestContext) {
    let beside = bounds(cx, "agent-words").left() - px(8.);
    for _ in 0..200 {
        if bounds(cx, part).top() > least {
            break;
        }
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: gpui::point(beside, px(120.)),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(120.))),
            ..Default::default()
        });
        cx.run_until_parked();
    }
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
    up_until("agent-words", least, cx);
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
    a_switch_under_nothing: a_switch_keeps_the_answer(Above::Nothing);
    a_switch_under_much: a_switch_keeps_the_answer(Above::Much);
    a_question_under_nothing: a_switch_keeps_the_question(Above::Nothing);
    a_question_under_much: a_switch_keeps_the_question(Above::Much);
    a_part_closes_under_nothing: a_part_closes(Above::Nothing);
    a_part_closes_under_much: a_part_closes(Above::Much);
    a_followed_tail_stays: followed_tail_stays();
    a_long_answer_being_read_stays: long_answer_read_stays(Above::Much, Read::Top);
    it_stays_under_little: long_answer_read_stays(Above::Little, Read::Top);
    it_stays_under_nothing: long_answer_read_stays(Above::Nothing, Read::Top);
    its_middle_being_read_stays: long_answer_read_stays(Above::Much, Read::Middle);
}
