//! The marks down the left margin take the reader to their prompts, in the
//! pane as it is drawn.

use super::strain_tests::{ask_permission, pane, read_in, say, step, worded};
use crate::shell::rig::strain::{NARROWEST, SHORT, TO_150, WIDE, bounds, long, same, unbroken};
use crate::shell::rig::zoom_pane;
use crate::shell::{FocusedPanel, ShowPrompts};
use crate::tokens::ROW_H;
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

/// More prompts than marks: an end cut short opens the list, and so do the key
/// and the menu; typing narrows it, Enter goes to the prompt, Escape leaves
/// the view where it was, and the composer has the keyboard after each.
#[gpui::test]
fn the_list_takes_the_reader_to_a_prompt(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("prompt-list", cx);
    cx.simulate_resize(gpui::size(px(1400.), px(500.)));
    cx.update(|_, cx| crate::keymap::init(cx));
    // The rig's window counts as in front only once it has been behind.
    cx.deactivate_window();
    cx.update(|window, _| window.activate_window());
    settle(cx);
    assert!(cx.update(|window, _| window.is_window_active()));
    for ix in 0..40 {
        say(&shell, &format!("prompt number {ix} end"), cx);
        words(6, &mut events, cx);
        events
            .try_send(AcpEvent::TurnEnded {
                stop_reason: "end_turn".into(),
            })
            .unwrap();
        settle(cx);
    }
    let shown = |cx: &mut VisualTestContext| cx.debug_bounds("prompt-list").is_some();
    let press = |keys: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes(keys);
        settle(cx);
    };
    let chat = crate::shell::rig::pane(&shell, cx);
    let composer = cx.update(|window, cx| {
        chat.update(cx, |pane, cx| pane.focus_composer(window, cx));
        window.focused(cx).expect("the composer")
    });
    let typing = |cx: &mut VisualTestContext| cx.update(|window, _| composer.is_focused(window));
    assert!(cx.debug_bounds("prompts-later").is_none(), "none is later");
    press_mark("prompts-earlier", cx);
    assert!(shown(cx), "the cut end opens it");
    let (list, composer) = (bounds(cx, "prompt-list"), bounds(cx, "composer"));
    assert!(list.bottom() <= composer.top(), "{list:?} {composer:?}");
    bounds(cx, "prompt-row-39");
    press_mark("prompts-earlier", cx);
    assert!(!shown(cx) && typing(cx), "and closes it");
    press_mark("prompts-earlier", cx);
    assert!(shown(cx), "and opens it again");
    assert!(cx.debug_bounds("prompt-row-0").is_none(), "scrolled to");

    cx.simulate_input("NUMBER 17");
    settle(cx);
    assert!(cx.debug_bounds("prompt-row-39").is_none(), "narrowed");
    // A press on no row leaves the field typed in.
    let note = bounds(cx, "prompts-note").center();
    for button in [gpui::MouseButton::Left, gpui::MouseButton::Right] {
        cx.simulate_mouse_down(note, button, Modifiers::none());
        cx.simulate_mouse_up(note, button, Modifiers::none());
        settle(cx);
    }
    assert!(shown(cx));
    press("enter", cx);
    assert_eq!(read(&shell, cx), (Some(17), true), "Enter goes to it");
    assert!(!shown(cx) && typing(cx));
    bounds(cx, "prompts-earlier");
    bounds(cx, "prompts-later");

    // The keyboard is the composer's again, which has the key still.
    press("ctrl-p", cx);
    assert!(shown(cx), "the key opens it");
    press("up up enter", cx);
    assert_eq!(read(&shell, cx), (Some(15), true), "from the one read");

    press("ctrl-p", cx);
    press("escape", cx);
    assert!(!shown(cx) && typing(cx), "Escape puts it away");
    assert_eq!(read(&shell, cx), (Some(15), true), "and moves nothing");

    press_mark("conversation-menu", cx);
    press("down down down down enter", cx);
    assert!(shown(cx), "the menu opens it");
    let row = bounds(cx, "prompt-row-16").center();
    cx.simulate_click(row, Modifiers::none());
    settle(cx);
    assert_eq!(read(&shell, cx), (Some(16), true), "a press goes to it");
    assert!(!shown(cx) && typing(cx));

    // A press elsewhere, and the keyboard going elsewhere, put it away.
    press("ctrl-p", cx);
    cx.simulate_click(gpui::point(px(1200.), px(200.)), Modifiers::none());
    settle(cx);
    assert!(!shown(cx), "a press off it");
    press("ctrl-p", cx);
    let lasting = cx.update(|window, cx| {
        let lasting = chat.read(cx).lasting_focus(window, cx);
        chat.update(cx, |pane, cx| pane.focus_composer(window, cx));
        lasting == window.focused(cx)
    });
    assert!(
        lasting,
        "a dialog over it gives the keyboard to the composer"
    );
    settle(cx);
    assert!(!shown(cx), "the keyboard elsewhere");

    // A card is answered over the list's foot, never under it.
    say(&shell, "go", cx);
    ask_permission(worded(), &mut events);
    settle(cx);
    press("ctrl-p", cx);
    let (list, foot) = (bounds(cx, "prompt-list"), bounds(cx, "perm-foot"));
    assert!(list.bottom() <= foot.top(), "{list:?} {foot:?}");
    press("escape", cx);

    // Beside a panel that fills the window, or behind the Workbench, it takes
    // no keyboard.
    let maximize = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.toggle_maximize_panel(FocusedPanel::Terminal, window, cx)
            })
        });
        settle(cx);
    };
    maximize(cx);
    cx.update(|window, cx| window.dispatch_action(Box::new(ShowPrompts), cx));
    settle(cx);
    maximize(cx);
    assert!(!shown(cx), "the terminal over it all");
    let held = cx.update(|window, cx| {
        chat.update(cx, |pane, cx| {
            pane.set_shown(false, cx);
            pane.toggle_prompts(window, cx);
            pane.holds_caret(window, cx)
        })
    });
    assert!(held, "hidden, it is not opened");
}

/// Prompts of any length on one line each, the time whole beside them, inside
/// the list and the list inside the pane, at every width and zoom.
#[gpui::test]
fn the_list_holds_long_prompts(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("prompt-list-strain", cx);
    for words in [SHORT.to_string(), long(), unbroken()] {
        say(&shell, &words, cx);
        events
            .try_send(AcpEvent::TurnEnded {
                stop_reason: "cancelled".into(),
            })
            .unwrap();
        settle(cx);
    }
    for (steps, zoomed) in [(0, 1.), (TO_150, 1.5)] {
        zoom_pane(&shell, steps, cx);
        let chat = crate::shell::rig::pane(&shell, cx);
        cx.update(|window, cx| chat.update(cx, |pane, cx| pane.toggle_prompts(window, cx)));
        for w in [NARROWEST, WIDE] {
            cx.simulate_resize(gpui::size(w, px(500.)));
            settle(cx);
            let what = format!("{zoomed} at {w:?}");
            let (list, composer) = (bounds(cx, "prompt-list"), bounds(cx, "composer"));
            let header = bounds(cx, "pane-header");
            assert!(list.top() >= header.bottom(), "{what}: {list:?}");
            assert!(list.bottom() <= composer.top(), "{what}: {list:?}");
            assert!(list.right() <= header.right(), "{what}: {list:?}");
            let tall = px(ROW_H.0 * 16. * zoomed);
            for ix in 0..3 {
                let of = |part: &str| -> &'static str { format!("prompt-{part}-{ix}").leak() };
                let (row, words) = (bounds(cx, of("row")), bounds(cx, of("words")));
                let sent = bounds(cx, of("sent"));
                assert!(same(row.size.height, tall), "{what} {ix}: {row:?}");
                assert!(row.right() <= list.right(), "{what} {ix}: {row:?}");
                assert!(words.right() <= sent.left(), "{what} {ix}: {words:?}");
                assert!(
                    ix == 0 || words.size.width > px(80.),
                    "{what} {ix}: {words:?}"
                );
                assert!(sent.right() <= row.right(), "{what} {ix}: {sent:?}");
            }
        }
        cx.update(|window, cx| chat.update(cx, |pane, cx| pane.toggle_prompts(window, cx)));
        settle(cx);
    }
}

/// A list left open by a change of session is not there on the way back.
#[gpui::test]
fn the_list_goes_with_its_session(cx: &mut TestAppContext) {
    let (shell, mut events, cx) = pane("prompt-list-left", cx);
    turn(&shell, 2, &mut events, cx);
    let chat = crate::shell::rig::pane(&shell, cx);
    let first = cx.update(|_, cx| shell.read(cx).active_session_uid().expect("a session"));
    cx.update(|window, cx| chat.update(cx, |pane, cx| pane.toggle_prompts(window, cx)));
    settle(cx);
    bounds(cx, "prompt-list");
    let agent = crate::shell::rig::nowhere();
    let _other = crate::shell::rig::shown_session(&shell, "/tmp".into(), agent, cx);
    settle(cx);
    assert!(cx.debug_bounds("prompt-list").is_none(), "another's");
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_session(first, window, cx)));
    settle(cx);
    assert_eq!(read(&shell, cx).0, Some(0), "back");
    assert!(cx.debug_bounds("prompt-list").is_none(), "come back to");
}

/// A conversation read back short: the row over it, then the list's first one,
/// read the rest in, a page at a time. The prompt at the top stays there, held
/// or not, the keyboard stays on its prompt in the list, and the conversation
/// keeps its name.
#[gpui::test]
fn earlier_messages_are_read_in_front(cx: &mut TestAppContext) {
    let (shell, _events, cx) = pane("earlier", cx);
    cx.simulate_resize(gpui::size(px(1400.), px(700.)));
    cx.update(|_, cx| crate::keymap::init(cx));
    let dir = crate::shell::rig::folder("earlier-kept").join("kept");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("meta.json"),
        r#"{"format":2,"session_id":"kept","root":"/tmp","agent":"nowhere","created":1,
            "updated":1,"items":6400,"title":null,"preview":"prompt 0","prefs":{}}"#,
    )
    .unwrap();
    let lines: Vec<String> = (0..3200)
        .map(|ix| {
            let end = if ix == 7 { "lonely" } else { "end" };
            format!(
                "{{\"t\":\"user\",\"text\":\"prompt {ix} {end}\"}}\n\
                 {{\"t\":\"agent\",\"text\":\"answer {ix}\"}}"
            )
        })
        .collect();
    std::fs::write(dir.join("items.jsonl"), lines.join("\n")).unwrap();
    let kept = onehand_core::chat::load(&dir).expect("read");
    let uid = cx.update(|_, cx| shell.read(cx).active_session_uid().expect("a session"));
    let session = cx.update(|_, cx| crate::windows::session(uid, cx).expect("live"));
    cx.update(|_, cx| session.update(cx, |session, cx| session.adopt(kept, cx)));
    settle(cx);
    let chat = crate::shell::rig::pane(&shell, cx);
    let at_top = |cx: &mut VisualTestContext| {
        let at = chat
            .read_with(cx, |pane, _| pane.conversation_item())
            .expect("a row");
        session.read_with(cx, |session, _| match session.chat().item_at(at) {
            Some(onehand_core::chat::ChatItem::User(user)) => user.text.clone(),
            _ => "no prompt".to_string(),
        })
    };
    let prompts = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| session.chat().prompts().len())
    };
    assert_eq!(prompts(cx), 1000);
    let title = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| session.chat().conversation_title())
    };
    let named = title(cx);

    let to_start = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            chat.update(cx, |pane, cx| {
                pane.travel_for_test(onehand_ui::Travel::Start);
                cx.notify();
            })
        });
        settle(cx);
    };
    to_start(cx);
    press_mark("earlier-messages", cx);
    assert_eq!(prompts(cx), 2000);
    assert_eq!(at_top(cx), "prompt 2200 end", "what was read stays");

    assert_eq!(title(cx), named, "and its name");

    // From the list, where nothing it holds matches.
    let keys = |keys: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes(keys);
        settle(cx);
    };
    keys("ctrl-p", cx);
    cx.simulate_input("lonely");
    settle(cx);
    bounds(cx, "prompts-older");
    keys("enter", cx);
    assert_eq!(prompts(cx), 3000);
    keys("escape", cx);

    // On a prompt held at the top, with the list open at it: both stay.
    keys("ctrl-p", cx);
    cx.simulate_input("1500");
    settle(cx);
    keys("enter", cx);
    assert_eq!(read(&shell, cx), (Some(1300), true));
    keys("ctrl-p", cx);
    cx.update(|_, cx| session.update(cx, |session, cx| session.read_earlier(cx)));
    settle(cx);
    assert_eq!(prompts(cx), 3200);
    assert_eq!(read(&shell, cx), (Some(1500), true), "held");
    bounds(cx, "prompt-row-1500");
    assert!(cx.debug_bounds("prompts-older").is_none(), "none is left");
    keys("enter", cx);
    assert_eq!(read(&shell, cx), (Some(1500), true), "the list's own");

    keys("ctrl-p", cx);
    cx.simulate_input("lonely");
    settle(cx);
    keys("enter", cx);
    assert_eq!(read(&shell, cx), (Some(7), true));
    assert!(cx.debug_bounds("earlier-messages").is_none());
}
