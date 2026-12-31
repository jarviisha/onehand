use super::body::away_from_tail;
use super::runs::lead_gap;
use super::{BLOCK_GAP, COMPACT_GAP, caret_to_composer, switching_away, waits_alone};
use crate::chat::viewport::{self, RunKind};
use gpui::rems;
use onehand_core::chat::{Link, TranscriptItemId};

/// The two sides of a prompt are one space, so they are one number —
/// whatever sits above the prompt and whatever follows it.
///
/// This is the property the old layout could not hold. Spacing hung off the
/// *upper* run, so the gap above a prompt was that run's own bottom padding
/// plus the prompt's, and it therefore changed with what happened to
/// precede it while the gap below never did.
#[test]
fn a_prompt_opens_a_turn_and_does_not_close_one() {
    // Above: the widest boundary in the conversation, whatever precedes it
    // -- that space is what a reader scrolling back finds the last question
    // by.
    for above in [RunKind::Block, RunKind::Compact, RunKind::Prompt] {
        assert_eq!(
            lead_gap(Some(above), RunKind::Prompt),
            rems(BLOCK_GAP.0 * 2.),
            "{above:?} above a prompt"
        );
    }
    // Below: an ordinary block gap, because what follows is the *reply*.
    // Symmetrical, the two said the prompt belonged to neither side.
    for below in [RunKind::Block, RunKind::Compact] {
        assert_eq!(
            lead_gap(Some(RunKind::Prompt), below),
            BLOCK_GAP,
            "{below:?} below a prompt"
        );
    }
    // **A prompt under a prompt is still a turn opening**, and opening wins
    // over closing: somebody who asked twice without waiting asked two
    // questions, and the space has to say so from the side that knows.
    assert_eq!(
        lead_gap(Some(RunKind::Prompt), RunKind::Prompt),
        rems(BLOCK_GAP.0 * 2.),
    );
}

/// Index rows close ranks with each other and with nothing else. The old
/// layout gave the *answer* after a folded strip the strip's own compact
/// cadence, gluing prose to a row it has nothing to do with.
#[test]
fn only_two_index_rows_close_ranks() {
    assert_eq!(
        lead_gap(Some(RunKind::Compact), RunKind::Compact),
        COMPACT_GAP
    );
    assert_eq!(
        lead_gap(Some(RunKind::Compact), RunKind::Block),
        BLOCK_GAP,
        "an answer under a folded strip is a block boundary"
    );
    assert_eq!(lead_gap(Some(RunKind::Block), RunKind::Compact), BLOCK_GAP);
    assert_eq!(lead_gap(Some(RunKind::Block), RunKind::Block), BLOCK_GAP);
}

/// Opening a group must not move the row that was clicked.
///
/// The gap above a run is a property of the boundary, and opening a group
/// changes nothing about the boundary above its own header — only about
/// what hangs below it. Decided from the run as a whole, that gap tripled
/// the moment the group opened: the header slid down under the pointer
/// that had just clicked it, and every row above appeared to shift.
#[test]
fn opening_a_group_leaves_the_space_above_it_alone() {
    let strip = |open: bool| viewport::RunPlan {
        members: vec![TranscriptItemId::Live(0)],
        strip: Some(viewport::ActivityPlan {
            summary: onehand_core::chat::ClusterSummary::default(),
            sections: Vec::new(),
            going: false,
        }),
        open,
        // What the layout classifies an opened group as: a block's worth
        // of reading, which is what the run *after* it has to answer to.
        kind: if open {
            RunKind::Block
        } else {
            RunKind::Compact
        },
        ..Default::default()
    };

    assert_eq!(
        lead_gap(Some(RunKind::Compact), strip(true).head_kind()),
        lead_gap(Some(RunKind::Compact), strip(false).head_kind()),
        "the space over a group's own header changed when it opened"
    );
    assert_eq!(
        lead_gap(Some(RunKind::Compact), strip(true).head_kind()),
        COMPACT_GAP
    );
    // What *does* change is the space under it: an opened group is a block,
    // and the index row after it no longer closes ranks with a header it
    // can no longer see the bottom of.
    assert_eq!(strip(true).tail_kind(), RunKind::Block);
    assert_eq!(
        lead_gap(Some(strip(true).tail_kind()), RunKind::Compact),
        BLOCK_GAP
    );
}

/// The way back to the latest shows when the reader is parked above the
/// tail, and only then.
///
/// Both halves have failed. Asked of the list's measured height it was
/// backwards on any long transcript — the rows above the viewport have
/// never been measured, the answer came back "don't know", and the control
/// stayed hidden on exactly the conversations that need it. And a
/// transcript that fits on screen has no bottom to be away from, so a wheel
/// event that moves nothing must not summon a way back to where the reader
/// already is.
#[test]
fn the_way_back_appears_only_when_there_is_somewhere_to_go_back_to() {
    use gpui::{ListAlignment, ListOffset, ListState, px};

    let list = ListState::new(8, ListAlignment::Bottom, px(512.));
    list.set_follow_mode(gpui::FollowMode::Tail);
    assert!(
        !away_from_tail(&list),
        "a list at its tail is not away from it"
    );

    // Parked above the end: `scroll_to` stops the list following.
    list.scroll_to(ListOffset {
        item_ix: 3,
        offset_in_item: px(0.),
    });
    assert!(away_from_tail(&list));

    // Back at the end.
    list.scroll_to_end();
    list.set_follow_mode(gpui::FollowMode::Tail);
    assert!(!away_from_tail(&list));

    // Nothing to scroll: following stopped by hand, but the offset never
    // left the tail.
    let short = ListState::new(2, ListAlignment::Bottom, px(512.));
    short.set_follow_mode(gpui::FollowMode::Tail);
    short.pause_following_tail();
    assert!(
        !away_from_tail(&short),
        "a transcript that fits on screen has no bottom to be away from"
    );
}

/// A conversation is hidden while it comes up for the first time, and never
/// again after that.
///
/// The second half is the one worth a test: a restart drops the adapter and
/// spawns another, so the link goes back to connecting on a transcript the
/// user is in the middle of reading. Blanking it there looks exactly like
/// the restart having thrown the conversation away.
#[test]
fn only_a_conversation_that_was_never_live_is_hidden_while_it_connects() {
    assert!(waits_alone(Link::Connecting, false));
    assert!(
        !waits_alone(Link::Connecting, true),
        "a restart must not blank a transcript being read"
    );
    for link in [Link::Connected, Link::Lost] {
        assert!(!waits_alone(link, false));
        assert!(!waits_alone(link, true));
    }
}

/// The first run rests on the list's own top padding; a gap there would be
/// space between the header's rule and nothing.
#[test]
fn the_top_of_the_transcript_leads_with_nothing() {
    for kind in [RunKind::Block, RunKind::Compact, RunKind::Prompt] {
        assert_eq!(lead_gap(None, kind), gpui::rems(0.));
    }
}

/// Re-selecting the session already on screen is not a switch. It happens
/// on every rail click and on every window activation, so treating it as
/// one would stash the draft out from under somebody still typing it.
#[test]
fn reselecting_the_shown_session_changes_nothing() {
    assert!(!switching_away(Some(7), 7));
}

/// Both of the ways the pane stops showing a conversation count.
///
/// The second one is the case that was missed: after the pane has been
/// cleared, the composer still holds what was typed for the session that
/// was showing, and opening any session at all has to take it away first.
#[test]
fn every_other_move_is_a_switch() {
    assert!(switching_away(Some(7), 8), "one session to another");
    assert!(switching_away(None, 8), "from nothing showing to a session");
}

/// A session's first connect hands the composer the keyboard the wait left on
/// the pane, so typing goes where the new conversation is; a reconnect, or a
/// keyboard somewhere else (the Workbench, a terminal), is left alone.
#[test]
fn a_first_connect_gives_the_composer_the_keyboard_parked_on_the_pane() {
    assert!(caret_to_composer(Link::Connected, false, true));
    assert!(!caret_to_composer(Link::Connected, true, true));
    assert!(!caret_to_composer(Link::Connected, false, false));
    assert!(!caret_to_composer(Link::Connecting, false, true));
    assert!(!caret_to_composer(Link::Lost, false, true));
}

/// The cards waiting behind the one shown peek as a stack, at most two deep,
/// so a third and a ninth read the same and the stack never grows tall.
#[test]
fn no_more_than_two_cards_peek_behind_the_one_shown() {
    use super::body::peeks;
    assert_eq!(peeks(0), 0);
    assert_eq!(peeks(1), 1);
    assert_eq!(peeks(2), 2);
    assert_eq!(peeks(9), 2);
}

/// The session lifecycle as the pane carries it today: what opening, closing
/// and restarting a session leaves running.
mod lifecycle {
    use super::super::{ChatPane, Restart};
    use crate::state::Shared;
    use gpui::{Entity, TestAppContext, VisualTestContext};
    use std::path::PathBuf;

    use crate::shell::rig::nowhere;

    fn pane(cx: &mut TestAppContext) -> (Entity<ChatPane>, &mut VisualTestContext) {
        cx.executor().allow_parking();
        cx.update(onehand_ui::init);
        cx.update(|cx| cx.set_global(Shared::for_test()));
        let mut made = None;
        let window = onehand_ui::add_root_window(cx, |window, cx| {
            let pane = ChatPane::new(window, cx);
            made = Some(pane.clone());
            pane
        });
        let cx = VisualTestContext::from_window(window, cx).into_mut();
        (made.expect("the pane"), cx)
    }

    fn open(pane: &Entity<ChatPane>, uid: u64, cx: &mut VisualTestContext) {
        pane.update(cx, |pane, cx| {
            pane.open_unshown(uid, PathBuf::from("/tmp"), None, &nowhere(), Vec::new(), cx);
        });
    }

    fn session(
        pane: &Entity<ChatPane>,
        uid: u64,
        cx: &mut VisualTestContext,
    ) -> Option<gpui::WeakEntity<crate::chat::session::ChatSession>> {
        pane.read_with(cx, |pane, _| pane.session_of(uid).map(Entity::downgrade))
    }

    /// A session asked for twice starts once: the second ask finds the first.
    #[gpui::test]
    fn a_session_opened_twice_starts_once(cx: &mut TestAppContext) {
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let first = session(&pane, 1, cx).expect("a session");
        open(&pane, 1, cx);
        let second = session(&pane, 1, cx).expect("a session");
        assert_eq!(first.entity_id(), second.entity_id());
        assert_eq!(pane.read_with(cx, |pane, _| pane.conversations.len()), 1);
    }

    /// A session whose agent now knows it by another id (a hand-off) still
    /// holds its conversation, which is named by its folder's first id.
    #[gpui::test]
    fn a_switched_session_still_holds_its_conversation(cx: &mut TestAppContext) {
        use onehand_core::acp::AcpEvent;
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let session = session(&pane, 1, cx)
            .and_then(|s| s.upgrade())
            .expect("a session");
        session.update(cx, |session, cx| {
            session.drive(cx, |chat, now| {
                let mut fx = chat.apply(AcpEvent::SessionId("s1".into()), now).0;
                fx.extend(chat.apply(AcpEvent::SessionId("t1".into()), now).0);
                ((), fx)
            })
        });
        let dir = onehand_core::chat::conv_dir(&onehand_core::chat::conversations_dir(), "s1");
        pane.read_with(cx, |pane, cx| {
            assert_eq!(pane.open_ids(cx), ["s1"]);
            assert_eq!(pane.holding(&dir, cx), Some(1));
            assert_eq!(pane.uid_of_conversation("s1", cx), Some(1));
        });
    }

    /// Closing a session lets its session go, and with it its agent.
    #[gpui::test]
    fn a_closed_session_lets_its_agent_go(cx: &mut TestAppContext) {
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let held = session(&pane, 1, cx).expect("a session");
        pane.update(cx, |pane, cx| pane.close(1, cx));
        cx.run_until_parked();
        assert!(held.upgrade().is_none(), "nothing of it is left");
        assert!(pane.read_with(cx, |pane, _| pane.conversations.is_empty()));
    }

    /// A hand-off being written keeps nothing of a session closed meanwhile.
    #[gpui::test]
    fn a_closed_session_is_let_go_while_its_handoff_is_written(cx: &mut TestAppContext) {
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let held = session(&pane, 1, cx).expect("a session");
        cx.update(|window, cx| {
            let session = held.upgrade().expect("open");
            let composer = pane.read(cx).composer.clone();
            ChatPane::write_handoff(&session, &composer, "go".into(), 1, window, cx);
        });
        pane.update(cx, |pane, cx| pane.close(1, cx));
        assert!(held.upgrade().is_none(), "the write holds the session");
        cx.run_until_parked();
    }

    /// A hand-off written for one draft is not sent from another session's
    /// draft of the same words, which the pane put back meanwhile.
    #[gpui::test]
    fn a_handoff_is_not_sent_from_another_sessions_same_words(cx: &mut TestAppContext) {
        use crate::chat::session::tests::carrier::{driven, up};
        use onehand_core::chat::drive::{Code, Origin};
        use onehand_core::chat::{Chat, ChatItem, UserMsg};
        let (pane, cx) = pane(cx);
        let mut chat = Chat::new(1, PathBuf::from("/repo"), "agent".into(), None, None);
        chat.history
            .push(ChatItem::User(UserMsg::text("earlier".to_string())));
        let (session, mut tx, _) = driven(cx, chat);
        let _rx = up(&mut tx);
        cx.run_until_parked();
        let token = session.update(cx, |s, cx| {
            let prompted = s.prompt("go", &[], Origin::Person, Code::Here, cx);
            prompted.write_handoff.expect("a hand-off to write")
        });
        let composer = pane.read_with(cx, |pane, _| pane.composer.clone());
        let mark = cx.update(|window, cx| {
            composer.update(cx, |composer, cx| {
                composer.state.set_value("go", window, cx);
                let mark = composer.mark(cx);
                // Another session shown, its draft the same words.
                let other = composer.take_draft(window, cx);
                composer.restore_draft(other, window, cx);
                mark
            })
        });
        cx.update(|window, cx| {
            let written = Ok(PathBuf::from("/repo/a.md"));
            ChatPane::handoff_written(&session, &composer, &mark, token, written, window, cx);
        });
        cx.run_until_parked();
        let text = composer.read_with(cx, |composer, cx| composer.text(cx));
        assert_eq!(text, "go", "the other session's draft is left alone");
    }

    fn unseen(pane: &Entity<ChatPane>, uid: u64, cx: &mut VisualTestContext) -> bool {
        pane.read_with(cx, |pane, cx| {
            pane.session_of(uid)
                .is_some_and(|session| session.read(cx).chat().unseen())
        })
    }

    /// The pane answers a session's look with where the person is: news of
    /// a session not on screen marks its row unread; news of the one on
    /// screen in the active window leaves it read.
    #[gpui::test]
    fn a_look_marks_news_unread_only_out_of_sight(cx: &mut TestAppContext) {
        use onehand_core::chat::Away;
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        open(&pane, 2, cx);
        cx.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                pane.show(
                    2,
                    PathBuf::from("/tmp"),
                    None,
                    &nowhere(),
                    onehand_core::workspace::drive::StartsOn::Fresh,
                    window,
                    cx,
                )
            })
        });
        // The window in front: a turn's news is a badge at most, never said
        // on the desktop.
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        let front = pane.read_with(cx, |pane, cx| cx.active_window() == Some(pane.window));
        assert!(front, "the pane's window is in front");
        let look = |uid, cx: &mut VisualTestContext| {
            pane.update(cx, |pane, cx| {
                pane.look(uid, Away::TurnEnded, "nowhere", "tmp", cx)
            })
        };
        look(1, cx);
        assert!(unseen(&pane, 1, cx), "out of sight: unread");
        look(2, cx);
        assert!(!unseen(&pane, 2, cx), "on screen in this window: read");
    }

    /// A session resuming a kept conversation reads it off the UI thread:
    /// it connects once the read lands, not inside the show, and one closed
    /// while it reads is not brought back.
    #[gpui::test]
    fn a_resume_reads_its_conversation_off_the_ui_thread(cx: &mut TestAppContext) {
        use onehand_core::workspace::drive::StartsOn;
        let (pane, cx) = pane(cx);
        let show = |uid, cx: &mut VisualTestContext| {
            let starts = StartsOn::Resume(PathBuf::from("/nonexistent/onehand-kept"));
            cx.update(|window, cx| {
                pane.update(cx, |pane, cx| {
                    pane.show(
                        uid,
                        PathBuf::from("/tmp"),
                        None,
                        &nowhere(),
                        starts,
                        window,
                        cx,
                    )
                })
            });
        };
        show(1, cx);
        assert!(session(&pane, 1, cx).is_none(), "not inside the show");
        cx.run_until_parked();
        assert!(session(&pane, 1, cx).is_some(), "once the read lands");
        show(2, cx);
        pane.update(cx, |pane, cx| pane.close(2, cx));
        cx.run_until_parked();
        assert!(session(&pane, 2, cx).is_none(), "a closed one stays closed");
    }

    /// A past conversation chosen leaves the picker at once, and a choice
    /// made while it is read is the one that stands.
    #[gpui::test]
    fn a_choice_made_while_another_is_read_stands(cx: &mut TestAppContext) {
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let live = session(&pane, 1, cx).expect("a session");
        pane.update(cx, |pane, _| {
            pane.choose_history(1, Some(live.entity_id()), past())
        });
        let chosen = past().remove(0);
        pane.update(cx, |pane, cx| pane.start(1, Some(chosen), cx));
        assert!(
            !pane.read_with(cx, |pane, _| pane.is_choosing(1)),
            "off the picker"
        );
        pane.update(cx, |pane, cx| pane.start(1, None, cx));
        let fresh = session(&pane, 1, cx).expect("the later choice");
        cx.run_until_parked();
        let now = session(&pane, 1, cx).expect("a session");
        assert_eq!(
            now.entity_id(),
            fresh.entity_id(),
            "the read lands on nothing"
        );
    }

    /// A new conversation puts a fresh session in the live one's place, lets
    /// the old one go, and carries none of its name over.
    #[gpui::test]
    fn a_new_conversation_replaces_the_session_without_its_name(cx: &mut TestAppContext) {
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let old = session(&pane, 1, cx).expect("a session");
        let renamed = old
            .update(cx, |session, cx| session.rename("the old one", cx))
            .expect("still live");
        assert!(renamed);
        let started = pane.update(cx, |pane, cx| pane.new_conversation(1, cx));
        assert!(started);
        cx.run_until_parked();
        let new = session(&pane, 1, cx).expect("a session");
        assert_ne!(old.entity_id(), new.entity_id());
        assert!(old.upgrade().is_none(), "the old adapter is let go");
        let title = new
            .read_with(cx, |session, _| session.chat().custom_title.clone())
            .expect("live");
        assert_eq!(title, None, "the new conversation has no name yet");
        let nothing = pane.update(cx, |pane, cx| pane.new_conversation(9, cx));
        assert!(!nothing, "no session, nothing started");
    }

    /// `/clear` sent alone starts a new conversation and leaves the composer
    /// empty; with words after it, it is a prompt and the session stays.
    #[gpui::test]
    fn clear_sent_alone_starts_a_new_conversation(cx: &mut TestAppContext) {
        use onehand_core::workspace::drive::StartsOn;
        let (pane, cx) = pane(cx);
        cx.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                let (root, starts) = (PathBuf::from("/tmp"), StartsOn::Fresh);
                pane.show(1, root, None, &nowhere(), starts, window, cx)
            })
        });
        cx.run_until_parked();
        let type_and_send = |text: &'static str, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                pane.update(cx, |pane, cx| {
                    pane.composer.update(cx, |composer, cx| {
                        composer.state.set_value(text, window, cx)
                    });
                    pane.submit(window, cx);
                })
            });
            cx.run_until_parked();
        };
        let text = |cx: &mut VisualTestContext| {
            pane.read_with(cx, |pane, cx| pane.composer.read(cx).text(cx))
        };

        let old = session(&pane, 1, cx).expect("a session");
        type_and_send("/clear now", cx);
        let same = session(&pane, 1, cx).expect("a session");
        assert_eq!(
            old.entity_id(),
            same.entity_id(),
            "a prompt, not the command"
        );

        type_and_send("/clear", cx);
        let new = session(&pane, 1, cx).expect("a session");
        assert_ne!(old.entity_id(), new.entity_id(), "a fresh conversation");
        assert_eq!(text(cx), "", "the command does not stay in the field");
    }

    /// `/agent` with a name no entry has keeps its words; with one an entry
    /// has, in any case, it is emptied as the switch is asked.
    #[gpui::test]
    fn agent_with_an_unknown_name_keeps_its_words(cx: &mut TestAppContext) {
        use gpui::BorrowAppContext as _;
        use onehand_core::workspace::drive::StartsOn;
        let (pane, cx) = pane(cx);
        cx.update(|_, cx| {
            cx.update_global::<Shared, _>(|shared, _| {
                let codex = onehand_core::config::AgentSpec {
                    name: "Codex".into(),
                    ..Default::default()
                };
                shared.settings = onehand_core::config::drive::SettingsDrive::new(
                    vec![codex],
                    Default::default(),
                    Vec::new(),
                );
            })
        });
        cx.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                let (root, starts) = (PathBuf::from("/tmp"), StartsOn::Fresh);
                pane.show(1, root, None, &nowhere(), starts, window, cx)
            })
        });
        cx.run_until_parked();
        let send = |text: &'static str, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                pane.update(cx, |pane, cx| {
                    pane.composer.update(cx, |composer, cx| {
                        composer.state.set_value(text, window, cx)
                    });
                    pane.submit(window, cx);
                })
            });
            cx.run_until_parked();
            pane.read_with(cx, |pane, cx| pane.composer.read(cx).text(cx))
        };
        assert_eq!(send("/agent Codx", cx), "/agent Codx");
        assert_eq!(send("/agent codex", cx), "");
    }

    /// The picker's fresh start leaves the conversation held live behind it,
    /// as a new conversation does, carrying no name over; a picker put up
    /// before anything connected left nothing.
    #[gpui::test]
    fn the_pickers_fresh_start_leaves_what_it_held(cx: &mut TestAppContext) {
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let live = session(&pane, 1, cx).expect("a session");
        live.update(cx, |session, cx| session.rename("the old one", cx))
            .expect("still live");
        pane.update(cx, |pane, _| {
            pane.choose_history(1, Some(live.entity_id()), past())
        });
        assert!(
            pane.update(cx, |pane, cx| pane.start_fresh(1, cx)),
            "it left one"
        );
        cx.run_until_parked();
        let new = session(&pane, 1, cx).expect("a session");
        assert_ne!(live.entity_id(), new.entity_id());
        let title = new
            .read_with(cx, |session, _| session.chat().custom_title.clone())
            .expect("live");
        assert_eq!(title, None);
        let unheld = pane.update(cx, |pane, cx| {
            pane.conversations.get_mut(&1).expect("open").disconnect();
            pane.choose_history(1, None, past());
            pane.start_fresh(1, cx)
        });
        assert!(!unheld, "nothing was live to leave");
    }

    /// A restart puts a new session in the old one's place, and the old one
    /// is gone by then; one with nothing live restarts nothing.
    #[gpui::test]
    fn a_restart_replaces_the_session_and_lets_the_old_one_go(cx: &mut TestAppContext) {
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let old = session(&pane, 1, cx).expect("a session");
        let restarted = pane.update(cx, |pane, cx| pane.restart(1, false, None, cx));
        assert!(matches!(restarted, Restart::Restarted));
        cx.run_until_parked();
        let new = session(&pane, 1, cx).expect("a session");
        assert_ne!(old.entity_id(), new.entity_id());
        assert!(old.upgrade().is_none());
        let nothing = pane.update(cx, |pane, cx| pane.restart(9, false, None, cx));
        assert!(matches!(nothing, Restart::Nothing));
    }
    fn past() -> Vec<onehand_core::chat::ConvMeta> {
        vec![onehand_core::chat::ConvMeta {
            dir: PathBuf::from("/nonexistent/onehand-past"),
            session_id: "past".into(),
            current_id: "past".into(),
            root: PathBuf::from("/tmp"),
            agent: "nowhere".into(),
            updated: 0,
            title: "a past conversation".into(),
            item_count: 1,
            continued: None,
        }]
    }

    /// Going back to choose a past conversation keeps the session that was
    /// live running until a choice is made, and the choice lets it go; a
    /// list read for a session restarted meanwhile puts nothing up.
    #[gpui::test]
    fn choosing_a_past_conversation_keeps_the_live_one_until_the_choice(cx: &mut TestAppContext) {
        let (pane, cx) = pane(cx);
        open(&pane, 1, cx);
        let live = session(&pane, 1, cx).expect("a session");
        pane.update(cx, |pane, _| {
            pane.choose_history(1, Some(live.entity_id()), past())
        });
        assert!(pane.read_with(cx, |pane, _| pane.is_choosing(1)));
        cx.run_until_parked();
        assert!(live.upgrade().is_some(), "held while the choice is open");
        pane.update(cx, |pane, cx| pane.start(1, None, cx));
        cx.run_until_parked();
        assert!(live.upgrade().is_none(), "the choice lets it go");

        let now = session(&pane, 1, cx).expect("a session");
        pane.update(cx, |pane, _| {
            pane.choose_history(1, Some(live.entity_id()), past())
        });
        assert!(!pane.read_with(cx, |pane, _| pane.is_choosing(1)));
        assert!(now.upgrade().is_some(), "a stale list takes nothing off");
    }
}

/// Resuming a past conversation from a row runs it where it ran: on the row's
/// own folder, a session there; from another folder (one its project no
/// longer holds), by its id, which refuses a folder that is gone.
#[test]
fn a_past_conversation_resumes_where_it_ran() {
    use super::ChatPaneEvent;
    use std::path::{Path, PathBuf};
    let meta = |root: &str| onehand_core::chat::ConvMeta {
        dir: PathBuf::from("/store/s"),
        session_id: "s".into(),
        current_id: "s".into(),
        root: PathBuf::from(root),
        agent: "a".into(),
        updated: 0,
        title: "t".into(),
        item_count: 1,
        continued: None,
    };
    assert!(matches!(
        super::project_page::resume_of(Path::new("/a"), &meta("/a")).event(),
        ChatPaneEvent::StartSession {
            resume: Some(_),
            ..
        }
    ));
    assert!(matches!(
        super::project_page::resume_of(Path::new("/a"), &meta("/a-gone")).event(),
        ChatPaneEvent::OpenConversation(id) if id == "s"
    ));
}

/// A conversation open in a session of this window is found by its folder,
/// so pressing it on the project's page shows that session.
#[test]
fn an_open_conversation_is_found_by_its_folder() {
    let store = onehand_core::chat::conversations_dir();
    let dir = onehand_core::chat::conv_dir(&store, "abc");
    let open = [(5, "xyz".to_string()), (9, "abc".to_string())];
    assert_eq!(super::history::held_by(&open, &dir), Some(9));
    assert_eq!(super::history::held_by(&open[..1], &dir), None);
}

/// A host's switch reads as a level once the host has said how it stands.
#[test]
fn a_hosts_switch_reads_as_permissions() {
    use super::page_options::host_permissions;
    use onehand_core::chat::Permissions;
    assert_eq!(
        host_permissions(None),
        None,
        "nothing drawn until the host says"
    );
    assert_eq!(host_permissions(Some(false)), Some(Permissions::Manual));
    assert_eq!(host_permissions(Some(true)), Some(Permissions::Bypass));
}

/// With no project the pane holds one line, and it stands in the middle.
#[gpui::test]
fn the_line_of_an_empty_workspace_stands_in_the_middle(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::{folder, nowhere, shell_on};
    let dir = folder("empty-pane");
    let mut ws = onehand_core::workspace::Workspace::seeded("/tmp");
    ws.roots.clear();
    let (_, _, cx) = shell_on(cx, dir.join("tasks"), vec![nowhere()], ws);
    cx.run_until_parked();
    let line = cx.debug_bounds("hint").expect("the line").center().y;
    let tall = cx.update(|window, _| window.bounds().size.height);
    assert!(
        line > tall * 0.4 && line < tall * 0.6,
        "it stands at {line:?} of {tall:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
