use super::host::new_chat;
use onehand_core::chat::drive::Effect;
use onehand_core::chat::{ChatItem, SessionDrive};
use onehand_core::config::AgentSpec;
use std::path::PathBuf;

/// A host session's transcript is the host's to keep: nothing of it is
/// written to this machine's store.
#[test]
fn a_host_chat_has_no_store() {
    let spec = AgentSpec {
        name: "claude".into(),
        ..AgentSpec::default()
    };
    // A turn's end is when a transcript is written. The write is only built
    // here, and building it moves the mark, so the drop writes nothing either.
    let saves = |on_host: bool| {
        let mut chat = new_chat(1, PathBuf::from("/srv/app"), &spec, on_host, None);
        chat.session_id = Some("acp-1".into());
        chat.items.push(ChatItem::notice("said".to_string()));
        let mut drive = SessionDrive::new(chat);
        let (fx, _) = drive.apply(
            onehand_core::acp::AcpEvent::TurnEnded {
                stop_reason: "end_turn".into(),
            },
            onehand_core::Now::read(),
        );
        fx.iter().any(|effect| matches!(effect, Effect::Save(_)))
    };
    assert!(!saves(true), "a host chat writes nothing");
    assert!(saves(false), "a local chat writes its turn");
}

/// A host session at the host's Bypass is put in Claude Code's own bypass
/// mode, and a card the agent still sends is the host's to answer, not
/// onehand's.
#[test]
fn a_host_session_takes_the_native_mode_and_answers_no_card() {
    use onehand_core::acp::{AcpEvent, AcpRequest, Mode, PermissionOption, PermissionRequest};
    use onehand_core::chat::Permissions;
    use onehand_core::config::Preset;
    let spec = AgentSpec::of(Preset::ClaudeCode, &[]);
    let chat = new_chat(1, PathBuf::from("/srv/app"), &spec, true, None);
    let mut drive = SessionDrive::new(chat);
    drive.set_permissions(Permissions::Bypass);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let now = onehand_core::Now::read();
    let mut fx = drive
        .apply(
            AcpEvent::Connected {
                tx,
                resumed: false,
                forkable: false,
            },
            now,
        )
        .0;
    let modes = ["default", "acceptEdits", "bypassPermissions"];
    fx.extend(
        drive
            .apply(
                AcpEvent::Modes {
                    current: Some("default".into()),
                    available: modes
                        .iter()
                        .map(|id| Mode {
                            id: id.to_string(),
                            name: id.to_string(),
                        })
                        .collect(),
                },
                now,
            )
            .0,
    );
    let sent = |fx: &[Effect]| -> Vec<AcpRequest> {
        fx.iter()
            .filter_map(|effect| match effect {
                Effect::Request(request) => Some(request.clone()),
                _ => None,
            })
            .collect()
    };
    assert!(
        sent(&fx)
            .iter()
            .any(|r| matches!(r, AcpRequest::SetMode(id) if id == "bypassPermissions")),
        "{:?}",
        sent(&fx)
    );
    let (fx, _) = drive.apply(
        AcpEvent::Permission(PermissionRequest {
            rpc_id: serde_json::Value::from(7),
            tool_call_id: None,
            kind: onehand_core::acp::ToolKind::Execute,
            child: None,
            locations: Vec::new(),
            title: "run it".into(),
            options: vec![PermissionOption {
                id: "allow-1".into(),
                name: "Allow once".into(),
                kind: "allow_once".into(),
            }],
        }),
        now,
    );
    assert!(
        !sent(&fx)
            .iter()
            .any(|r| matches!(r, AcpRequest::PermissionResponse { .. })),
        "{:?}",
        sent(&fx)
    );
}

// The session's carrier: what it does with the drive's effects, held to its
// contract with a test context and a channel standing in for the adapter.

pub(crate) mod carrier {
    use super::super::{ChatEvent, ChatSession, Source};
    use futures::channel::mpsc;
    use gpui::{AppContext as _, Entity, TestAppContext};
    use onehand_core::acp::{AcpEvent, ReqTx};
    use onehand_core::chat::Chat;
    use onehand_core::chat::drive::{Code, Origin, QUIET_SAVE, Signal};
    use onehand_core::config::AgentSpec;
    use onehand_io::acp::Events;
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::Instant;

    pub(crate) type Seen = Rc<RefCell<Vec<Signal>>>;

    /// A session folding what is sent on the returned channel into `chat`,
    /// and every signal it gave, in order.
    pub(crate) fn driven(
        cx: &mut TestAppContext,
        chat: Chat,
    ) -> (Entity<ChatSession>, mpsc::Sender<AcpEvent>, Seen) {
        let (tx, rx) = mpsc::channel(64);
        let source = Source::Local(Events::from_channel(rx));
        let spec = AgentSpec::default();
        let session =
            cx.new(|cx| ChatSession::begin(chat, &spec, false, source, Instant::now(), None, cx));
        let seen = Seen::default();
        let heard = seen.clone();
        cx.update(|cx| {
            cx.subscribe(&session, move |_, event: &ChatEvent, _| {
                if let ChatEvent::Session(signal) = event {
                    heard.borrow_mut().push(signal.clone());
                }
            })
            .detach()
        });
        (session, tx, seen)
    }

    /// The agent comes up, and the session names its conversation.
    pub(crate) fn up(
        tx: &mut mpsc::Sender<AcpEvent>,
    ) -> tokio::sync::mpsc::UnboundedReceiver<onehand_core::acp::AcpRequest> {
        let (req, rx): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
        tx.try_send(AcpEvent::Connected {
            tx: req,
            resumed: false,
            forkable: false,
        })
        .unwrap();
        tx.try_send(AcpEvent::SessionId("s1".into())).unwrap();
        rx
    }

    fn prompt(session: &Entity<ChatSession>, cx: &mut TestAppContext) {
        session.update(cx, |session, cx| {
            // The code is here, so nothing is handed back to send.
            let _ = session.prompt("go", &[], Origin::Person, Code::Here, cx);
        });
    }

    pub(crate) fn turn(tx: &mut mpsc::Sender<AcpEvent>) {
        tx.try_send(AcpEvent::AgentChunk {
            text: "done".into(),
            message: None,
        })
        .unwrap();
        tx.try_send(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        })
        .unwrap();
    }

    fn count(seen: &Seen, wanted: &Signal) -> usize {
        seen.borrow().iter().filter(|s| *s == wanted).count()
    }

    /// A chat whose transcript cannot be written: its store is under a
    /// file, so no directory can be made there.
    fn unwritable() -> (Chat, PathBuf) {
        let file = crate::shell::rig::scratch("carrier-test").join("file");
        std::fs::write(&file, b"").unwrap();
        let store = file.join("conversations");
        (
            Chat::new(1, PathBuf::from("/repo"), "agent".into(), Some(store), None),
            file,
        )
    }

    #[gpui::test]
    fn signals_reach_watchers_in_order_and_once(cx: &mut TestAppContext) {
        let (session, mut tx, seen) = driven(cx, Chat::default());
        let _rx = up(&mut tx);
        cx.run_until_parked();
        prompt(&session, cx);
        turn(&mut tx);
        cx.run_until_parked();
        let seen = seen.borrow();
        let tail = &seen[seen.len() - 3..];
        assert_eq!(
            tail,
            [Signal::Appended, Signal::Appended, Signal::TurnEnded],
            "{seen:?}"
        );
        assert_eq!(seen.iter().filter(|s| **s == Signal::TurnEnded).count(), 1);
    }

    /// What the drive asks of the agent is sent on its channel, in order:
    /// the prompt, then the stop.
    #[gpui::test]
    fn requests_reach_the_agent_in_order(cx: &mut TestAppContext) {
        let (session, mut tx, _) = driven(cx, Chat::default());
        let mut rx = up(&mut tx);
        cx.run_until_parked();
        prompt(&session, cx);
        session.update(cx, |s, cx| s.stop(cx));
        assert!(matches!(
            rx.try_recv(),
            Ok(onehand_core::acp::AcpRequest::Prompt { text, .. }) if text == "go"
        ));
        assert!(matches!(
            rx.try_recv(),
            Ok(onehand_core::acp::AcpRequest::Cancel)
        ));
        assert!(rx.try_recv().is_err(), "each once");
    }

    #[gpui::test]
    fn a_failed_save_reaches_the_drive_and_is_said_once(cx: &mut TestAppContext) {
        let (chat, file) = unwritable();
        let (session, mut tx, seen) = driven(cx, chat);
        let _rx = up(&mut tx);
        cx.run_until_parked();
        for _ in 0..2 {
            prompt(&session, cx);
            turn(&mut tx);
            cx.run_until_parked();
        }
        let said = seen
            .borrow()
            .iter()
            .filter(|s| matches!(s, Signal::SaveFailed(_)))
            .count();
        assert_eq!(said, 1, "{:?}", seen.borrow());
        drop(session);
        cx.run_until_parked();
        std::fs::remove_file(file).ok();
    }

    /// The save is carried out and its answer comes back: the store cannot
    /// be written, so the answer is a failure the drive says.
    #[gpui::test]
    fn the_quiet_wait_runs_out_into_a_save(cx: &mut TestAppContext) {
        let (chat, file) = unwritable();
        let (session, mut tx, seen) = driven(cx, chat);
        let _rx = up(&mut tx);
        cx.run_until_parked();
        tx.try_send(AcpEvent::AgentChunk {
            text: "by itself".into(),
            message: None,
        })
        .unwrap();
        cx.run_until_parked();
        assert!(session.read_with(cx, |s, _| s._armed.is_some()));
        cx.executor().advance_clock(QUIET_SAVE * 2);
        cx.run_until_parked();
        assert_eq!(count(&seen, &Signal::CycleEnded), 1, "{:?}", seen.borrow());
        let failed = seen
            .borrow()
            .iter()
            .filter(|s| matches!(s, Signal::SaveFailed(_)))
            .count();
        assert_eq!(failed, 1, "{:?}", seen.borrow());
        drop(session);
        cx.run_until_parked();
        std::fs::remove_file(file).ok();
    }

    #[gpui::test]
    fn a_stream_that_ends_calls_off_the_wait_and_its_answer(cx: &mut TestAppContext) {
        let (session, mut tx, seen) = driven(cx, Chat::default());
        let _rx = up(&mut tx);
        cx.run_until_parked();
        tx.try_send(AcpEvent::AgentChunk {
            text: "by itself".into(),
            message: None,
        })
        .unwrap();
        cx.run_until_parked();
        drop(tx);
        cx.run_until_parked();
        assert!(session.read_with(cx, |s, _| s._armed.is_none()));
        cx.executor().advance_clock(QUIET_SAVE * 2);
        cx.run_until_parked();
        assert_eq!(count(&seen, &Signal::CycleEnded), 0);
        assert_eq!(
            count(
                &seen,
                &Signal::Disconnected(onehand_core::chat::drive::Ended::Lost)
            ),
            1
        );
    }

    #[gpui::test]
    fn a_closed_session_leaves_nothing_running(cx: &mut TestAppContext) {
        let (chat, file) = unwritable();
        let (session, mut tx, seen) = driven(cx, chat);
        let _rx = up(&mut tx);
        cx.run_until_parked();
        prompt(&session, cx);
        turn(&mut tx);
        tx.try_send(AcpEvent::AgentChunk {
            text: "by itself".into(),
            message: None,
        })
        .unwrap();
        // One task at a time, which moves no clock, until the pump has folded
        // all three: the turn's save is on its way and a quiet wait is armed.
        while session.read_with(cx, |s, _| s._armed.is_none()) {
            assert!(cx.executor().tick(), "the pump stalled");
        }
        let failed = |seen: &Seen| {
            seen.borrow()
                .iter()
                .filter(|s| matches!(s, Signal::SaveFailed(_)))
                .count()
        };
        assert_eq!(failed(&seen), 0, "the save has not answered yet");
        drop(session);
        // An entity is released when the app next flushes its effects, as
        // any update does.
        cx.update(|_| {});
        cx.run_until_parked();
        cx.executor().advance_clock(QUIET_SAVE * 2);
        cx.run_until_parked();
        assert!(tx.is_closed(), "the pump went with the session");
        // Neither the wait nor the save's answer ran anything for it.
        assert_eq!(count(&seen, &Signal::CycleEnded), 0, "{:?}", seen.borrow());
        assert_eq!(failed(&seen), 0, "{:?}", seen.borrow());
        std::fs::remove_file(file).ok();
    }

    /// The text of every notice the session's transcript holds, in order.
    fn notices(session: &Entity<ChatSession>, cx: &mut TestAppContext) -> Vec<String> {
        session.read_with(cx, |s, _| {
            s.chat
                .items
                .iter()
                .filter_map(|item| match item {
                    onehand_core::chat::ChatItem::Notice { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect()
        })
    }

    /// A watch on a host session that ends with its connection, closed
    /// without another machine taking it, is out of reach rather than lost:
    /// the copy's line is said instead of the agent's end, and the session
    /// stays to be restarted once the host is back.
    #[gpui::test]
    fn a_lost_host_connection_is_said_as_out_of_reach(cx: &mut TestAppContext) {
        use onehand_core::host::client::HostConn;
        use onehand_core::workspace::HostName;
        let (session, mut tx, seen) = driven(cx, Chat::default());
        let _rx = up(&mut tx);
        cx.run_until_parked();
        let vps = HostName("vps".into());
        session.update(cx, |s, _| {
            s.host_conn = Some((vps.clone(), HostConn::closed("vps")));
        });
        tx.try_send(AcpEvent::Disconnected("lost the connection to vps".into()))
            .unwrap();
        drop(tx);
        cx.run_until_parked();
        assert_eq!(
            session.read_with(cx, |s, _| s.chat.host_away().cloned()),
            Some(vps)
        );
        let said = notices(&session, cx);
        assert!(
            said.last()
                .is_some_and(|line| line.starts_with("Not connected to vps.")),
            "{said:?}"
        );
        assert!(
            !said.iter().any(|line| line.contains("lost the connection")),
            "the agent's end is not said: {said:?}"
        );
        let out = onehand_core::chat::drive::Ended::OutOfReach(HostName("vps".into()));
        assert_eq!(count(&seen, &Signal::Disconnected(out)), 1);
    }

    /// One taken by another machine is not that: the session ends on why,
    /// as a lost agent does, and nothing waits for the host to be back.
    #[gpui::test]
    fn a_taken_host_connection_ends_the_session(cx: &mut TestAppContext) {
        use onehand_core::host::client::HostConn;
        use onehand_core::workspace::HostName;
        let (session, mut tx, seen) = driven(cx, Chat::default());
        let _rx = up(&mut tx);
        cx.run_until_parked();
        session.update(cx, |s, _| {
            s.host_conn = Some((HostName("vps".into()), HostConn::taken_from("vps")));
        });
        tx.try_send(AcpEvent::Disconnected(
            "vps was attached from another machine".into(),
        ))
        .unwrap();
        drop(tx);
        cx.run_until_parked();
        assert_eq!(
            session.read_with(cx, |s, _| s.chat.host_away().cloned()),
            None
        );
        let said = notices(&session, cx);
        assert!(
            !said.iter().any(|line| line.starts_with("Not connected to")),
            "{said:?}"
        );
        assert_eq!(
            count(
                &seen,
                &Signal::Disconnected(onehand_core::chat::drive::Ended::Lost)
            ),
            1
        );
    }

    // A switch of the session's agent, carried.

    /// A session whose conversation is kept in a folder of its own, its
    /// agent up and one turn saved, its next adapter waiting on the returned
    /// channel.
    fn switchable(
        cx: &mut TestAppContext,
        name: &str,
    ) -> (
        Entity<ChatSession>,
        mpsc::Sender<AcpEvent>,
        mpsc::Sender<AcpEvent>,
        Seen,
    ) {
        cx.update(|cx| cx.set_global(crate::state::Shared::for_test()));
        let store = crate::shell::rig::scratch(name);
        let chat = Chat::new(1, PathBuf::from("/repo"), "agent".into(), Some(store), None);
        let (session, mut tx, seen) = driven(cx, chat);
        let _rx = up(&mut tx);
        cx.run_until_parked();
        prompt(&session, cx);
        turn(&mut tx);
        cx.run_until_parked();
        (session, tx, next_adapter(cx), seen)
    }

    /// The channel the next adapter started plays.
    fn next_adapter(cx: &mut TestAppContext) -> mpsc::Sender<AcpEvent> {
        use gpui::BorrowAppContext as _;
        let (tx, rx) = mpsc::channel(64);
        cx.update(|cx| {
            cx.update_global::<crate::state::Shared, _>(|shared, _| {
                shared.canned.push_back(Events::from_channel(rx))
            })
        });
        tx
    }

    fn other() -> AgentSpec {
        AgentSpec {
            name: "other".into(),
            command: "x".into(),
            ..Default::default()
        }
    }

    /// Ask the drive to switch to [`other`], whose sessions are kept apart.
    fn switch(session: &Entity<ChatSession>, cx: &mut TestAppContext) {
        use onehand_core::chat::drive::{Storage, SwitchAsk, Switching};
        let ask = SwitchAsk {
            from: AgentSpec {
                name: "agent".into(),
                ..Default::default()
            },
            to: other(),
            run: false,
            on_host: false,
            starts: Ok(()),
            storage: Storage {
                from: Ok(PathBuf::from("/a")),
                to: Ok(PathBuf::from("/b")),
            },
        };
        let switching = session.update(cx, |s, cx| s.drive(cx, |chat, now| chat.switch(ask, now)));
        assert!(matches!(switching, Switching::Started(_)), "{switching:?}");
    }

    fn switched(seen: &Seen) -> usize {
        seen.borrow()
            .iter()
            .filter(|s| matches!(s, Signal::Switched { .. }))
            .count()
    }

    fn failed(seen: &Seen) -> usize {
        seen.borrow()
            .iter()
            .filter(|s| matches!(s, Signal::SwitchFailed(_)))
            .count()
    }

    #[gpui::test]
    fn a_switch_runs_its_effects_in_order_once(cx: &mut TestAppContext) {
        let (session, _old, mut next, seen) = switchable(cx, "switch-order");
        switch(&session, cx);
        cx.run_until_parked();
        assert_eq!(
            session.read_with(cx, |s, _| s.agent().name.clone()),
            "other"
        );
        assert_eq!(switched(&seen), 0, "nothing adopted before the handshake");
        let _rx = up(&mut next);
        cx.run_until_parked();
        assert_eq!(switched(&seen), 1, "{:?}", seen.borrow());
        assert_eq!(failed(&seen), 0);
        session.read_with(cx, |s, _| {
            assert_eq!(s.chat.agent, "other");
            assert!(matches!(
                s.chat.items.last(),
                Some(onehand_core::chat::ChatItem::Switched(_))
            ));
        });
    }

    #[gpui::test]
    fn a_failed_commit_reaches_the_drive(cx: &mut TestAppContext) {
        let (session, _old, mut next, seen) = switchable(cx, "switch-commit");
        switch(&session, cx);
        cx.run_until_parked();
        // The folder turns into a file once the freeze save is in: the
        // commit cannot be written.
        let dir = session.read_with(cx, |s, _| s.chat.conversation_dir().unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, b"").unwrap();
        let mut back = next_adapter(cx);
        let _rx = up(&mut next);
        cx.run_until_parked();
        assert_eq!(failed(&seen), 1, "{:?}", seen.borrow());
        assert_eq!(switched(&seen), 0);
        assert_eq!(
            session.read_with(cx, |s, _| s.agent().name.clone()),
            "agent"
        );
        assert!(next.is_closed(), "the target let go of");
        let _rx = up(&mut back);
        cx.run_until_parked();
        std::fs::remove_file(dir).ok();
    }

    #[gpui::test]
    fn a_switch_drops_the_old_adapter_before_the_new_starts(cx: &mut TestAppContext) {
        let (session, old, next, _) = switchable(cx, "switch-drop");
        switch(&session, cx);
        // Let go of as the switch is asked, before anything else runs: with
        // nothing left to save, the next adapter has already started.
        assert!(old.is_closed(), "the old adapter still runs");
        cx.run_until_parked();
        assert_eq!(
            session.read_with(cx, |s, _| s.agent().name.clone()),
            "other"
        );
        assert!(!next.is_closed());
    }

    #[gpui::test]
    fn a_session_closed_mid_switch_leaves_nothing_running(cx: &mut TestAppContext) {
        let (session, _old, next, seen) = switchable(cx, "switch-closed");
        switch(&session, cx);
        cx.run_until_parked();
        assert!(!next.is_closed(), "the next adapter started");
        drop(session);
        cx.update(|_| {});
        cx.run_until_parked();
        assert!(next.is_closed(), "the next adapter went with the session");
        assert_eq!(switched(&seen), 0);
    }

    #[gpui::test]
    fn a_late_handoff_write_is_dropped(cx: &mut TestAppContext) {
        let mut chat = Chat::new(1, PathBuf::from("/repo"), "agent".into(), None, None);
        chat.history.push(onehand_core::chat::ChatItem::User(
            onehand_core::chat::UserMsg::text("earlier"),
        ));
        let (session, mut tx, _) = driven(cx, chat);
        let _rx = up(&mut tx);
        cx.run_until_parked();
        let token = |session: &Entity<ChatSession>, cx: &mut TestAppContext| {
            session.update(cx, |s, cx| {
                let prompted = s.prompt("go", &[], Origin::Person, Code::Here, cx);
                prompted.write_handoff.expect("a hand-off to write")
            })
        };
        let (first, second) = (token(&session, cx), token(&session, cx));
        let again = |token, cx: &mut TestAppContext| {
            session.update(cx, |s, cx| {
                s.handoff_written(token, Ok(PathBuf::from("/repo/a.md")), true, cx)
            })
        };
        assert!(!again(first, cx), "a late answer sends nothing");
        assert!(again(second, cx));
    }
}

// What the reader has open, on top of what an item does by itself.

mod folds {
    use super::super::{ChatSession, Source};
    use futures::channel::mpsc;
    use gpui::{AppContext as _, Entity, TestAppContext};
    use onehand_core::chat::{Chat, TranscriptItemId};
    use onehand_core::config::AgentSpec;
    use onehand_io::acp::Events;
    use std::time::Instant;

    fn session(
        cx: &mut TestAppContext,
    ) -> (
        Entity<ChatSession>,
        mpsc::Sender<onehand_core::acp::AcpEvent>,
    ) {
        let (tx, rx) = mpsc::channel(8);
        let source = Source::Local(Events::from_channel(rx));
        let spec = AgentSpec::default();
        let session = cx.new(|cx| {
            ChatSession::begin(
                Chat::default(),
                &spec,
                false,
                source,
                Instant::now(),
                None,
                cx,
            )
        });
        (session, tx)
    }

    const STEP: TranscriptItemId = TranscriptItemId::Live(0);

    /// **A failure opens a step, and the reader can still shut it.** Were the
    /// failure to force the row open, the control that shuts it would do
    /// nothing in the one state that most wants a way out.
    #[gpui::test]
    fn a_step_that_opens_by_itself_shuts_when_told_and_stays_shut(cx: &mut TestAppContext) {
        let (session, _tx) = session(cx);
        session.update(cx, |s, _| {
            assert!(s.item_is_open(STEP, true), "open by itself");
            s.toggle_item(STEP, true);
            assert!(!s.item_is_open(STEP, true), "shut when told");
            // What the item does by itself moves on; the reader's choice keeps.
            assert!(!s.item_is_open(STEP, false));
            s.toggle_item(STEP, false);
            assert!(s.item_is_open(STEP, false), "and opens when told");
        });
    }

    #[gpui::test]
    fn output_wells_open_apart_and_move_no_layout(cx: &mut TestAppContext) {
        let (session, _tx) = session(cx);
        session.update(cx, |s, _| {
            let before = s.folds();
            s.toggle_out(STEP, 0);
            assert!(s.out_is_open(STEP, 0));
            assert!(!s.out_is_open(STEP, 1));
            assert!(!s.item_is_open(STEP, false), "the card itself stays shut");
            assert_eq!(s.folds(), before, "an output well moves no run");
            s.toggle_item(STEP, false);
            assert_eq!(s.folds(), before + 1, "a card's fold does");
        });
    }

    /// Kept by position, a choice made before the transcript was numbered
    /// afresh would land on another item.
    #[gpui::test]
    fn a_renumbered_transcript_forgets_what_was_open(cx: &mut TestAppContext) {
        let (session, _tx) = session(cx);
        session.update(cx, |s, cx| {
            let fx = s
                .chat
                .wait_on_host(onehand_core::workspace::HostName("vps".into()), 1, 0);
            s.perform(fx, cx);
            let fx = s.chat.note("after it".to_string());
            s.perform(fx, cx);
            let after = TranscriptItemId::Live(1);
            s.toggle_item(after, false);
            s.toggle_out(after, 0);
            s.forget_host_wait(cx);
            s.sync_md(cx);
            // The item moved up to where the line was; its old place is now
            // nobody's, and what was chosen there is gone with the numbering.
            assert!(!s.item_is_open(after, false));
            assert!(!s.out_is_open(after, 0));
        });
    }
}
