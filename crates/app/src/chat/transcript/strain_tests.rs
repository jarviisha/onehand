//! A parked card's answers in a narrow pane and a zoomed one: they stand on
//! one line while they fit, and past that they wrap whole, never cut, since
//! a cut grant is one nobody can read the reach of. A question card's two
//! answers, Skip and Send, fit the narrowest pane at every zoom, so only
//! their one line is held.

use crate::shell::rig::strain::{
    NARROWEST, WIDE, assert_inside, assert_one_line, bounds, long, same, selector, width,
    zoom_steps,
};
use crate::shell::rig::{folder, nowhere, shell_on, shown_session, zoom_pane};
use gpui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, px};
use onehand_core::acp::{AcpEvent, Elicitation, PermissionOption, PermissionRequest, ToolKind};
use onehand_core::config::PanelLayout;
use onehand_core::config::TranscriptView;
use onehand_core::workspace::Workspace;

/// A window whose pane is at its least beside the narrowest rail, a session
/// shown in it in the Detailed view, and the agent's channel.
pub(super) fn pane<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (
    Entity<crate::shell::Shell>,
    futures::channel::mpsc::Sender<AcpEvent>,
    &'a mut VisualTestContext,
) {
    let dir = folder(name);
    let mut ws = Workspace::seeded("/tmp");
    ws.layout.rail_w = PanelLayout::RAIL_MIN;
    let (_, shell, cx) = shell_on(cx, dir.join("tasks"), vec![nowhere()], ws);
    let (_, events, requests) = shown_session(&shell, "/tmp".into(), nowhere(), cx);
    std::mem::forget(requests);
    read_in(TranscriptView::Detailed, cx);
    (shell, events, cx)
}

/// Read every conversation in `view`, as its menu does.
pub(super) fn read_in(view: TranscriptView, cx: &mut VisualTestContext) {
    cx.update(|window, cx| crate::saves::set_transcript(view, window, cx));
    cx.run_until_parked();
}

fn option(id: &str, name: &str, kind: &str) -> PermissionOption {
    PermissionOption {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
    }
}

pub(super) fn ask_permission(
    options: Vec<PermissionOption>,
    events: &mut futures::channel::mpsc::Sender<AcpEvent>,
) {
    events
        .try_send(AcpEvent::Permission(PermissionRequest {
            rpc_id: serde_json::json!(1),
            tool_call_id: None,
            kind: ToolKind::Execute,
            title: "cargo build --release".into(),
            options,
            child: None,
            locations: Vec::new(),
        }))
        .unwrap();
}

/// The answers as the app words them: one of each kind.
pub(super) fn worded() -> Vec<PermissionOption> {
    vec![
        option("once", "Allow this once", "allow_once"),
        option(
            "always",
            "Always allow commands like this one",
            "allow_always",
        ),
        option("deny", "Deny", "reject_once"),
    ]
}

/// Answers the app cannot word, two of one kind, so each shows the agent's
/// own name for it.
fn long_worded() -> Vec<PermissionOption> {
    vec![
        option(
            "once",
            "Allow cargo build in this folder, this time only",
            "allow_once",
        ),
        option(
            "once-all",
            "Allow every cargo command in this folder, this time only",
            "allow_once",
        ),
        option(
            "deny",
            "Deny, and tell the agent to find another way",
            "reject_once",
        ),
        option(
            "deny-all",
            "Deny every command it asks for until the turn ends",
            "reject_once",
        ),
    ]
}

/// The foot and its first `n` answers, as drawn.
fn foot(
    prefix: &str,
    n: usize,
    cx: &mut VisualTestContext,
) -> (Bounds<Pixels>, Vec<Bounds<Pixels>>) {
    let foot = bounds(cx, selector(format!("{prefix}-foot")));
    let answers = (0..n)
        .map(|i| bounds(cx, selector(format!("{prefix}-answer-{i}"))))
        .collect();
    (foot, answers)
}

fn one_line_where_they_fit(prefix: &str, n: usize, cx: &mut VisualTestContext) {
    for w in [NARROWEST, WIDE] {
        width(cx, w);
        let (foot, answers) = foot(prefix, n, cx);
        assert_one_line(&answers, &format!("the answers at {w:?}"));
        for answer in answers {
            assert_inside(answer, foot, "an answer");
        }
    }
}

/// At the pane's least, zoomed as far as it goes when `zoomed`, the answers
/// no longer fit one line. Each is as tall and as wide as it is in a wide
/// window at the same zoom, or, longer than the whole foot, took another line
/// for its words; none was cut, and each stays in the foot.
fn whole_where_they_do_not(
    prefix: &str,
    n: usize,
    shell: &Entity<crate::shell::Shell>,
    zoomed: bool,
    cx: &mut VisualTestContext,
) {
    if zoomed {
        zoom_pane(shell, zoom_steps(crate::zoom::MAX), cx);
    }
    width(cx, WIDE);
    let (_, roomy) = foot(prefix, n, cx);
    width(cx, NARROWEST);
    let (foot, answers) = foot(prefix, n, cx);
    assert!(
        answers
            .iter()
            .any(|answer| !same(answer.top(), answers[0].top())),
        "the answers fit on one line here, so nothing had to wrap: {answers:?}"
    );
    for (i, (answer, roomy)) in answers.iter().zip(&roomy).enumerate() {
        let whole = same(answer.size.height, roomy.size.height)
            && same(answer.size.width, roomy.size.width);
        // One that wraps has a line of the foot to itself, less the foot's inset.
        let wrapped = answer.size.height > roomy.size.height + px(8.)
            && answer.size.width > foot.size.width * 0.9;
        assert!(
            whole || wrapped,
            "answer {i} was cut or broken: {answer:?}, against {roomy:?} in a wide window"
        );
        assert_inside(*answer, foot, "an answer");
    }
}

#[gpui::test]
fn a_cards_answers_as_worded_stand_on_one_line(cx: &mut TestAppContext) {
    let (_, mut events, cx) = pane("strain-perm-worded", cx);
    ask_permission(worded(), &mut events);
    cx.run_until_parked();
    one_line_where_they_fit("perm", 3, cx);
}

#[gpui::test]
fn answers_that_do_not_fit_wrap_whole(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("strain-perm-zoomed", cx);
    ask_permission(worded(), &mut events);
    cx.run_until_parked();
    whole_where_they_do_not("perm", 3, &shell, true, cx);
}

#[gpui::test]
fn answers_worded_long_wrap_whole(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("strain-perm-long", cx);
    ask_permission(long_worded(), &mut events);
    cx.run_until_parked();
    whole_where_they_do_not("perm", 4, &shell, false, cx);
}

fn ask_question(events: &mut futures::channel::mpsc::Sender<AcpEvent>) {
    let ask: Elicitation = serde_json::from_value(serde_json::json!({
        "rpc_id": 7, "tool_call_id": null, "message": "One thing", "child": null,
        "fields": [{
            "key": "one", "title": "What should the build be called?", "description": null,
            "kind": "Text", "custom_key": null,
        }],
    }))
    .unwrap();
    events.try_send(AcpEvent::Elicitation(ask)).unwrap();
}

#[gpui::test]
fn a_question_cards_answers_as_worded_stand_on_one_line(cx: &mut TestAppContext) {
    let (_, mut events, cx) = pane("strain-ask-worded", cx);
    ask_question(&mut events);
    cx.run_until_parked();
    one_line_where_they_fit("ask", 2, cx);
}

/// The time over a prompt stands at the bubble's right edge, at the pane's
/// least and zoomed as far as it goes.
#[gpui::test]
fn the_time_a_prompt_was_sent_stands_over_its_right_edge(cx: &mut TestAppContext) {
    use onehand_core::chat::drive::{Code, Origin};
    let (shell, _events, cx) = pane("strain-prompt-sent", cx);
    cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            let _ = session.prompt(&long(), &[], Origin::Person, Code::Here, cx);
        });
    });
    cx.run_until_parked();
    for zoomed in [false, true] {
        if zoomed {
            zoom_pane(&shell, zoom_steps(crate::zoom::MAX), cx);
        }
        for w in [NARROWEST, WIDE] {
            width(cx, w);
            let (sent, prompt) = (bounds(cx, "prompt-sent"), bounds(cx, "prompt"));
            assert!(same(sent.right(), prompt.right()), "{sent:?} {prompt:?}");
            assert!(sent.bottom() <= prompt.top(), "{sent:?} {prompt:?}");
            assert!(sent.left() >= prompt.left(), "{sent:?} {prompt:?}");
        }
    }
}

/// Step `i` of a stretch of work, a read or a command in turn, having printed
/// thirty lines, one of them far wider than any pane.
pub(super) fn step(
    i: usize,
    status: onehand_core::acp::ToolStatus,
    events: &mut futures::channel::mpsc::Sender<AcpEvent>,
) {
    let (kind, title) = match i % 2 {
        0 => (ToolKind::Read, format!("Read src/{i}.rs")),
        _ => (ToolKind::Execute, format!("cargo test case_{i}")),
    };
    let printed: Vec<String> = (0..30)
        .map(|line| match line {
            28 => "x".repeat(600),
            _ => format!("line {line}"),
        })
        .collect();
    events
        .try_send(AcpEvent::ToolCall(onehand_core::acp::ToolCall {
            id: format!("step-{i}"),
            title,
            description: None,
            kind,
            status,
            content: vec![onehand_core::acp::ToolContent::Text(printed.join("\n"))],
        }))
        .unwrap();
}

/// `n` steps, the last still running.
pub(super) fn work(
    n: usize,
    events: &mut futures::channel::mpsc::Sender<AcpEvent>,
    cx: &mut VisualTestContext,
) {
    use onehand_core::acp::ToolStatus;
    for i in 0..n {
        let status = match i + 1 == n {
            true => ToolStatus::InProgress,
            false => ToolStatus::Completed,
        };
        step(i, status, events);
        cx.run_until_parked();
    }
}

pub(super) fn say(shell: &Entity<crate::shell::Shell>, words: &str, cx: &mut VisualTestContext) {
    use onehand_core::chat::drive::{Code, Origin};
    cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            let _ = session.prompt(words, &[], Origin::Person, Code::Here, cx);
        });
    });
    cx.run_until_parked();
}

/// A cluster still at work stands under its ceiling at every width and zoom,
/// inset from its line at both edges, at the step in hand; that step's box
/// shows ten lines of its thirty and keeps inside it.
#[gpui::test]
fn an_opened_cluster_keeps_to_its_ceiling(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("strain-cluster", cx);
    say(&shell, "go", cx);
    work(24, &mut events, cx);
    let mut zoomed = 0;
    for steps in [0, zoom_steps(1.5), zoom_steps(crate::zoom::MAX)] {
        zoom_pane(&shell, steps - zoomed, cx);
        zoomed = steps;
        for w in [NARROWEST, WIDE] {
            width(cx, w);
            let what = format!("{steps} steps in, {w:?} wide");
            let rem = gpui::px(16. * (1. + crate::zoom::STEP * steps as f32));
            let half = cx.update(|window, _| window.bounds().size.height / 2.);
            let ceiling = super::metrics::CLUSTER_MAX_H.to_pixels(rem).min(half);
            let (line, held, detail) = (
                bounds(cx, "cluster-line"),
                bounds(cx, "cluster-box"),
                bounds(cx, "detail-short"),
            );
            assert!(held.size.height <= ceiling, "{what}: {held:?} {ceiling:?}");
            assert!(
                detail.left() > line.left() + rem,
                "{what}: {detail:?} {line:?}"
            );
            assert!(
                detail.right() < held.right() - rem / 2.,
                "{what}: {detail:?} {held:?}"
            );
            assert!(
                detail.bottom() <= held.bottom() + super::metrics::LINE_H.to_pixels(rem) * 2.
                    && detail.bottom() > held.top(),
                "{what}: the step in hand is in sight, {detail:?} {held:?}"
            );
            let most = super::metrics::LINE_SM.to_pixels(rem) * 13.;
            assert!(detail.size.height < most, "{what}: ten lines, {detail:?}");
        }
    }
}

/// A wheel over an opened cluster moves its steps and leaves the conversation
/// where it is; what arrives then moves nothing, until the reader is back at
/// the cluster's end.
#[gpui::test]
fn a_wheel_over_a_cluster_moves_its_steps_alone(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("cluster-wheel", cx);
    say(&shell, "go", cx);
    work(24, &mut events, cx);
    let turn = |lines: f32, cx: &mut VisualTestContext| {
        let position = bounds(cx, "cluster-box").center();
        cx.simulate_event(gpui::ScrollWheelEvent {
            position,
            delta: gpui::ScrollDelta::Lines(gpui::point(0., lines)),
            ..Default::default()
        });
        cx.run_until_parked();
    };
    let at = |cx: &mut VisualTestContext| {
        (
            bounds(cx, "cluster-line").top(),
            bounds(cx, "detail-short").top(),
        )
    };
    let (line, detail) = at(cx);
    turn(2., cx);
    let (now, moved) = at(cx);
    assert!(same(line, now), "the conversation stays: {line:?} {now:?}");
    assert!(moved > detail, "its steps move: {detail:?} {moved:?}");

    let more = |steps: std::ops::Range<usize>, events: &mut _, cx: &mut VisualTestContext| {
        for i in steps {
            step(i, onehand_core::acp::ToolStatus::Completed, events);
            cx.run_until_parked();
        }
    };
    more(24..30, &mut events, cx);
    assert!(same(at(cx).1, moved), "a reader further up is left there");
    turn(-40., cx);
    let (_, end) = at(cx);
    more(30..32, &mut events, cx);
    assert!(at(cx).1 < end, "at the end, it follows");

    // Opening the row in hand's neighbour at the end leaves both in place.
    turn(-40., cx);
    let (_, read) = at(cx);
    cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            let running =
                onehand_core::chat::TranscriptItemId::Live(session.chat().items.len() - 9);
            session.toggle_out(running, 0);
            cx.notify();
        });
    });
    more(32..34, &mut events, cx);
    assert!(same(at(cx).1, read), "what the reader pressed stays");
}

/// Between two steps nothing runs, and the cluster stays open where the
/// reader is; it closes as the agent writes on.
#[gpui::test]
fn a_cluster_keeps_the_readers_place_between_two_steps(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("cluster-gap", cx);
    say(&shell, "go", cx);
    work(24, &mut events, cx);
    let place = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let uid = shell.read(cx).active_session_uid().expect("a session");
            let session = crate::windows::session(uid, cx).expect("live");
            let anchor = onehand_core::chat::TranscriptItemId::Live(1);
            session.read(cx).cluster_scroll(anchor, true).offset().y
        })
    };
    let end = place(cx);
    let position = bounds(cx, "cluster-box").center();
    cx.simulate_event(gpui::ScrollWheelEvent {
        position,
        // Past what the step in hand's box gives back as it folds.
        delta: gpui::ScrollDelta::Lines(gpui::point(0., 15.)),
        ..Default::default()
    });
    cx.run_until_parked();
    let read = place(cx);
    assert!(read > end, "scrolled up: {read:?} {end:?}");

    events
        .try_send(AcpEvent::ToolUpdate(onehand_core::acp::ToolCallUpdate {
            id: "step-23".into(),
            status: Some(onehand_core::acp::ToolStatus::Completed),
            ..Default::default()
        }))
        .unwrap();
    cx.run_until_parked();
    assert!(cx.debug_bounds("cluster-box").is_some(), "nothing runs");
    assert!(same(place(cx), read), "{:?} {read:?}", place(cx));
    step(24, onehand_core::acp::ToolStatus::InProgress, &mut events);
    cx.run_until_parked();
    assert!(cx.debug_bounds("cluster-box").is_some());
    assert!(same(place(cx), read), "{:?} {read:?}", place(cx));

    events
        .try_send(AcpEvent::ToolUpdate(onehand_core::acp::ToolCallUpdate {
            id: "step-24".into(),
            status: Some(onehand_core::acp::ToolStatus::Completed),
            ..Default::default()
        }))
        .unwrap();
    events
        .try_send(AcpEvent::AgentChunk {
            text: "So".into(),
            message: None,
        })
        .unwrap();
    cx.run_until_parked();
    assert!(cx.debug_bounds("cluster-box").is_none(), "it writes on");
}

/// Turn the wheel up over `over` until no earlier row is held back, and say
/// how many turns it took.
fn to_the_first(over: &'static str, cx: &mut VisualTestContext) -> usize {
    let mut turns = 0;
    while cx.debug_bounds("rows-earlier").is_some() {
        turns += 1;
        assert!(turns < 60, "the first row is never reached");
        // Clear of the step in hand's own box at the end, which in the float
        // keeps the wheel to itself.
        let over = bounds(cx, over);
        let position = gpui::point(over.center().x, over.top() + over.size.height / 4.);
        cx.simulate_event(gpui::ScrollWheelEvent {
            position,
            delta: gpui::ScrollDelta::Lines(gpui::point(0., 100.)),
            ..Default::default()
        });
        cx.run_until_parked();
    }
    turns
}

/// Every step of a long stretch of work can be scrolled to, in its cluster
/// and in the float of the subagent that did it; what is done meanwhile is
/// counted at the foot.
#[gpui::test]
fn all_of_a_long_stretch_of_work_is_reached(cx: &mut TestAppContext) {
    use onehand_core::acp::ToolStatus::{Completed, InProgress};
    let (shell, mut events, cx) = pane("cluster-long", cx);
    say(&shell, "go", cx);
    for i in 0..230 {
        step(
            i,
            if i == 229 { InProgress } else { Completed },
            &mut events,
        );
        if i % 10 == 0 {
            cx.run_until_parked();
        }
    }
    cx.run_until_parked();
    // The control over a cut start stands whole in the box, on one line,
    // however narrow the pane and however far it is zoomed.
    let mut zoomed = 0;
    for steps in [0, zoom_steps(1.5), zoom_steps(crate::zoom::MAX)] {
        zoom_pane(&shell, steps - zoomed, cx);
        zoomed = steps;
        let [narrow, wide] = [NARROWEST, WIDE].map(|w| {
            width(cx, w);
            let (control, held) = (bounds(cx, "rows-earlier"), bounds(cx, "cluster-box"));
            assert!(
                control.left() >= held.left() && control.right() <= held.right(),
                "{steps} steps in, {w:?} wide: {control:?} {held:?}"
            );
            control.size
        });
        assert!(
            same(narrow.height, wide.height) && same(narrow.width, wide.width),
            "{steps} steps in: {narrow:?} {wide:?}"
        );
    }
    assert!(to_the_first("cluster-box", cx) > 0, "it opened at its end");
    assert!(cx.debug_bounds("rows-new").is_none());
    step(230, Completed, &mut events);
    cx.run_until_parked();
    assert!(cx.debug_bounds("rows-new").is_some());
}

/// Files read one after another are one line that opens into a row each, and
/// those rows are held to the most drawn as any others are.
#[gpui::test]
fn a_long_run_of_reads_opens_into_no_more_rows_than_are_drawn(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("cluster-reads", cx);
    say(&shell, "go", cx);
    for i in 0..230 {
        // An even step reads.
        step(i * 2, onehand_core::acp::ToolStatus::Completed, &mut events);
        if i % 10 == 0 {
            cx.run_until_parked();
        }
    }
    step(1, onehand_core::acp::ToolStatus::InProgress, &mut events);
    cx.run_until_parked();
    assert!(cx.debug_bounds("rows-later").is_none(), "two rows");
    cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            session.toggle_section(onehand_core::chat::TranscriptItemId::Live(1));
            cx.notify();
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("rows-later").is_some(), "the rest are cut");
    assert!(
        cx.debug_bounds("rows-new").is_none(),
        "and none of it is new"
    );
}

#[gpui::test]
fn all_of_a_subagents_work_is_reached_in_its_float(cx: &mut TestAppContext) {
    use onehand_core::acp::ToolStatus::{Completed, InProgress};
    let (shell, mut events, cx) = pane("float-long", cx);
    say(&shell, "go", cx);
    events
        .try_send(AcpEvent::SubagentSpawned {
            id: "c1".into(),
            name: "Explore".into(),
            task: "look around".into(),
        })
        .unwrap();
    cx.run_until_parked();
    let (mut child, mut said) = futures::channel::mpsc::channel(300);
    let mut hand_on = |events: &mut futures::channel::mpsc::Sender<AcpEvent>| {
        let event = Box::new(said.try_recv().unwrap());
        events
            .try_send(AcpEvent::InChild {
                child: "c1".into(),
                event,
            })
            .unwrap();
    };
    for i in 0..230 {
        step(i, if i == 229 { InProgress } else { Completed }, &mut child);
        hand_on(&mut events);
        if i % 10 == 0 {
            cx.run_until_parked();
        }
    }
    cx.run_until_parked();
    cx.update(|_, cx| {
        let uid = shell.read(cx).active_session_uid().expect("a session");
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            let key = session.chat().turn_subagents()[0].0;
            cx.emit(crate::chat::session::ChatEvent::OpenSubagent(key));
        });
    });
    cx.run_until_parked();
    assert!(
        to_the_first("subagent-float", cx) > 0,
        "it opened at its end"
    );

    // Between two steps nothing runs and nothing moves; the next one is the
    // one row new to the reader.
    let turn = |lines: f32, cx: &mut VisualTestContext| {
        let float = bounds(cx, "subagent-float");
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: gpui::point(float.center().x, float.top() + float.size.height / 2.),
            delta: gpui::ScrollDelta::Lines(gpui::point(0., lines)),
            ..Default::default()
        });
        cx.run_until_parked();
    };
    turn(-20., cx);
    let place = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let uid = shell.read(cx).active_session_uid().expect("a session");
            let session = crate::windows::session(uid, cx).expect("live");
            let session = session.read(cx);
            let key = session.chat().turn_subagents()[0].0;
            session.card_scroll(key, true).offset().y
        })
    };
    let read = place(cx);
    assert!(read < gpui::px(-100.), "{read:?}");
    child
        .try_send(AcpEvent::ToolUpdate(onehand_core::acp::ToolCallUpdate {
            id: "step-229".into(),
            status: Some(Completed),
            ..Default::default()
        }))
        .unwrap();
    hand_on(&mut events);
    cx.run_until_parked();
    assert!(same(place(cx), read), "{:?} {read:?}", place(cx));
    assert!(cx.debug_bounds("rows-new").is_none());
    step(230, InProgress, &mut child);
    hand_on(&mut events);
    cx.run_until_parked();
    assert!(same(place(cx), read), "{:?} {read:?}", place(cx));
    assert!(cx.debug_bounds("rows-new").is_some());
}

/// An edit of several files in a cluster keeps to its ten rows, the files'
/// names among them.
#[gpui::test]
fn an_edit_of_many_files_keeps_to_ten_rows(cx: &mut TestAppContext) {
    use onehand_core::acp::{ToolCall, ToolContent, ToolStatus};
    let (shell, mut events, cx) = pane("cluster-edit", cx);
    say(&shell, "go", cx);
    step(0, ToolStatus::Completed, &mut events);
    events
        .try_send(AcpEvent::ToolCall(ToolCall {
            id: "edit".into(),
            title: "Edit".into(),
            description: None,
            kind: ToolKind::Edit,
            status: ToolStatus::InProgress,
            content: (0..12)
                .map(|i| ToolContent::Diff {
                    path: format!("src/{i}.rs"),
                    old: Some("one\n".into()),
                    new: "two\n".into(),
                })
                .collect(),
        }))
        .unwrap();
    cx.run_until_parked();
    let detail = bounds(cx, "detail-short").size.height;
    assert!(detail <= gpui::px(16. * 1.5 * 10. + 24.), "{detail:?}");
}

/// The time of another day, date and all, in a room of a set width.
struct Dated(Pixels);

impl gpui::Render for Dated {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{ParentElement as _, Styled as _};
        use onehand_ui::Layout as _;
        gpui::div()
            .v_flex()
            .items_end()
            .w(self.0)
            .child(super::user::sent("2026-12-21 09:24".into(), cx))
    }
}

/// It never breaks between its date and its hour, however little room it has.
#[gpui::test]
fn a_dated_time_stays_on_one_line(cx: &mut TestAppContext) {
    cx.update(onehand_ui::init);
    let [little, enough] = [40., 400.].map(|w| {
        let (_, cx) = cx.add_window_view(|_, _| Dated(gpui::px(w)));
        cx.run_until_parked();
        bounds(cx, "prompt-sent").size.height
    });
    assert!(same(little, enough), "{little:?} against {enough:?}");
}
