//! How long a frame of the conversation takes, drawn whole with the real text
//! system: scrolled with everything closed, with blocks open, and as it
//! streams. Ignored by default; run in a release build, one at a time:
//! `cargo test --release -p onehand --lib -- --ignored --nocapture
//! --test-threads=1 transcript::timing`.

use super::strain_tests::{pane, read_in, say, step};
use crate::shell::Shell;
use gpui::{Entity, TestAppContext, TestDispatcher, VisualTestContext, point, px, size};
use onehand_core::acp::{AcpEvent, ToolCallUpdate, ToolContent, ToolStatus};
use onehand_core::chat::TranscriptItemId;
use onehand_core::config::TranscriptView::{self, Compact, Detailed};
use std::time::{Duration, Instant};

type Events = futures::channel::mpsc::Sender<AcpEvent>;

/// Frames timed in a scenario, and those drawn before to warm its caches.
const FRAMES: usize = 1000;
const WARM: usize = 100;
/// How far each scrolls, as a brisk wheel does.
const STEP: f32 = 90.;

/// A context whose words are shaped and measured as on screen: the stand-in a
/// test has by default costs next to nothing.
fn real_text() -> TestAppContext {
    let text = gpui_platform::current_platform(true).text_system();
    let cx = TestAppContext::build_with_text_system(TestDispatcher::new(0), None, text);
    cx.update(onehand_ui::fonts::register);
    cx
}

fn report(name: &str, mut times: Vec<Duration>) {
    times.sort();
    let at = |share: f32| times[((times.len() - 1) as f32 * share) as usize];
    println!(
        "timing {name}: p50 {:?} p95 {:?} p99 {:?} max {:?} over {}",
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.),
        times.len()
    );
}

fn words(text: String, events: &mut Events) {
    let chunk = AcpEvent::AgentChunk {
        text,
        message: None,
    };
    events.try_send(chunk).unwrap();
}

fn end_turn(events: &mut Events, cx: &mut VisualTestContext) {
    let end = AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    };
    events.try_send(end).unwrap();
    cx.run_until_parked();
}

/// A turn of `steps` steps between two paragraphs, ended; the first of its
/// steps.
fn turn(
    steps: usize,
    shell: &Entity<Shell>,
    events: &mut Events,
    cx: &mut VisualTestContext,
) -> TranscriptItemId {
    say(shell, "Look into why the build is slow", cx);
    words(
        "I will look through the crates **first**, then the build.\n\n".into(),
        events,
    );
    cx.run_until_parked();
    let first = items(shell, cx);
    for i in 0..steps {
        step(first * 1000 + i, ToolStatus::Completed, events);
        if i % 40 == 39 {
            cx.run_until_parked();
        }
    }
    words(
        "The build is slow because `gpui` is compiled *twice*.\n\n- once for the app\n- once for the tests\n"
            .into(),
        events,
    );
    cx.run_until_parked();
    end_turn(events, cx);
    TranscriptItemId::Live(first)
}

/// Opens the work whose first step is `first`: its stretch, and the block of
/// its turn, which its prompt began two items before.
fn open(session: &mut crate::chat::session::ChatSession, first: TranscriptItemId) {
    session.set_block_open(TranscriptItemId::Live(first.index() - 2), true);
    session.set_activity_open(first, true);
}

fn with_session<R>(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut crate::chat::session::ChatSession) -> R,
) -> R {
    let out = cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            cx.notify();
            f(session)
        })
    });
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|_, cx| pane.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    out
}

fn items(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> usize {
    with_session(shell, cx, |session| session.chat().items.len())
}

/// Scrolls by the wheel over `over`, a notch `by` a frame, turned round every
/// `leg` frames, timing each.
fn scrolled(name: &str, over: (f32, f32), by: f32, leg: usize, cx: &mut VisualTestContext) {
    let mut times = Vec::with_capacity(FRAMES);
    for n in 0..WARM + FRAMES {
        let delta = if (n / leg).is_multiple_of(2) { by } else { -by };
        let at = Instant::now();
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: point(px(over.0), px(over.1)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(delta))),
            touch_phase: match n % 40 {
                0 => gpui::TouchPhase::Started,
                _ => gpui::TouchPhase::Moved,
            },
            ..Default::default()
        });
        if n >= WARM {
            times.push(at.elapsed());
        }
    }
    report(name, times);
}

/// The conversation's right margin, where no block takes the wheel.
const MARGIN: f32 = 1262.;

fn rig<'a>(
    name: &str,
    view: TranscriptView,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, Events, &'a mut VisualTestContext) {
    println!("timing {name}, {}", view.label());
    let (shell, events, cx) = pane(&format!("{name}-{}", view.label()), cx);
    read_in(view, cx);
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.run_until_parked();
    (shell, events, cx)
}

fn memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    line.and_then(|line| line.split_whitespace().nth(1)?.parse().ok())
        .unwrap_or(0)
        / 1024
}

/// Two thousand items, everything closed.
fn a_long_conversation(view: TranscriptView) {
    let mut cx = real_text();
    let (shell, mut events, cx) = rig("timing-long", view, &mut cx);
    while items(&shell, cx) < 2000 {
        turn(12, &shell, &mut events, cx);
    }
    println!("timing long: {} items", items(&shell, cx));
    scrolled("long", (MARGIN, 300.), STEP, FRAMES / 2, cx);
    println!("timing long memory: {} MB", memory());

    // Fifty chunks a second for a minute, into the latest words.
    say(&shell, "And now?", cx);
    let mut times = Vec::new();
    // What one more word costs the layout of it all, by itself.
    let mut viewport = crate::chat::viewport::Viewport::default();
    let mut replans = Vec::new();
    for n in 0..3000 {
        let at = Instant::now();
        let end = if n % 12 == 11 { "\n\n" } else { " " };
        words(format!("word {n} of the answer{end}"), &mut events);
        cx.run_until_parked();
        times.push(at.elapsed());
        if n < FRAMES {
            cx.update(|_, cx| {
                let uid = shell.read(cx).active_session_uid().expect("a session");
                let session = crate::windows::session(uid, cx).expect("live");
                let session = session.read(cx);
                let at = Instant::now();
                viewport.replan(session.chat(), view, 0, session);
                replans.push(at.elapsed());
            });
        }
    }
    report("replan 2000", replans);
    let late = times.split_off(times.len() - 500);
    report("stream words, first ten seconds", times[..500].to_vec());
    report("stream words, last ten seconds", late);
}

/// One block of two hundred steps, ten of them opened, scrolled inside; then
/// a command in it that goes on printing.
fn one_open_block(view: TranscriptView) {
    let mut cx = real_text();
    let (shell, mut events, cx) = rig("timing-mixed", view, &mut cx);
    turn(12, &shell, &mut events, cx);
    let first = turn(200, &shell, &mut events, cx);
    with_session(&shell, cx, |session| {
        open(session, first);
        for n in 0..10 {
            session.toggle_item(TranscriptItemId::Live(first.index() + n * 20), false);
        }
    });
    // It opens at its start, and is crossed in fewer frames than a leg of the
    // conversation's.
    scrolled("mixed, inside the block", (560., 330.), -STEP, 80, cx);
    let whole = FRAMES / 2;
    scrolled("mixed, the conversation", (MARGIN, 330.), STEP, whole, cx);

    say(&shell, "Run it", cx);
    for i in 0..199 {
        step(900_000 + i, ToolStatus::Completed, &mut events);
        if i % 40 == 39 {
            cx.run_until_parked();
        }
    }
    step(999_999, ToolStatus::InProgress, &mut events);
    cx.run_until_parked();
    let mut times = Vec::new();
    let mut printed = String::new();
    for n in 0..3000 {
        printed.push_str(&format!("line {n} of what it prints\n"));
        let update = AcpEvent::ToolUpdate(ToolCallUpdate {
            id: "step-999999".into(),
            content: Some(vec![ToolContent::Text(printed.clone())]),
            ..Default::default()
        });
        let at = Instant::now();
        events.try_send(update).unwrap();
        cx.run_until_parked();
        times.push(at.elapsed());
    }
    let late = times.split_off(times.len() - 500);
    report("stream command, first ten seconds", times[..500].to_vec());
    report("stream command, last ten seconds", late);
}

/// Ten turns with every block of two hundred steps open.
fn several_open_blocks(view: TranscriptView) {
    let mut cx = real_text();
    let (shell, mut events, cx) = rig("timing-several", view, &mut cx);
    let firsts: Vec<_> = (0..10)
        .map(|_| turn(200, &shell, &mut events, cx))
        .collect();
    with_session(&shell, cx, |session| {
        for first in firsts {
            open(session, first);
        }
    });
    scrolled("several", (MARGIN, 330.), STEP, FRAMES / 2, cx);
}

macro_rules! in_both_views {
    ($($scenario:ident)*) => {$(
        mod $scenario {
            use super::*;
            #[test]
            #[ignore = "a timing, run alone"]
            fn compact() {
                super::$scenario(Compact);
            }
            #[test]
            #[ignore = "a timing, run alone"]
            fn detailed() {
                super::$scenario(Detailed);
            }
        }
    )*};
}

in_both_views! { a_long_conversation one_open_block several_open_blocks }
