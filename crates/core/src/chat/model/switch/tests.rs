use super::super::*;
use crate::acp::AcpEvent;
use crate::chat::store::ConversationSnapshot;
use std::path::PathBuf;

fn prompt(text: &str) -> ChatItem {
    ChatItem::User(UserMsg::text(text.to_string()))
}

fn answer() -> ChatItem {
    ChatItem::Agent(Md::parse("ok"))
}

fn divider(n: u32, kind: SwitchKind, anchor: usize) -> ChatItem {
    ChatItem::Switched(SwitchNote {
        n,
        from: "Claude".into(),
        to: "Codex".into(),
        kind,
        anchor,
    })
}

/// A chat adopting `items`, whole unless `bounded`.
fn adopting(items: Vec<ChatItem>, bounded: bool) -> Chat {
    let mut chat = Chat::new(1, PathBuf::from("/r"), "Codex".into(), None, None);
    chat.resume_from(ConversationSnapshot {
        session_id: "sid".into(),
        written: items.len(),
        items,
        complete: !bounded,
        ..Default::default()
    });
    chat
}

/// The agent replays `prompts`, each answered in `chunks` pieces, and says the
/// load is done.
fn replay(chat: &mut Chat, prompts: &[&str], chunks: usize) {
    for text in prompts {
        chat.apply(AcpEvent::UserChunk((*text).into()));
        for _ in 0..chunks {
            chat.apply(AcpEvent::AgentChunk {
                text: "ok ".into(),
                message: None,
            });
        }
    }
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: true,
        forkable: false,
    });
}

fn view(chat: &Chat) -> Vec<&ChatItem> {
    chat.history.iter().chain(&chat.items).collect()
}

fn prompts(chat: &Chat) -> Vec<String> {
    view(chat)
        .into_iter()
        .filter_map(|item| match item {
            ChatItem::User(user) => Some(user.text.clone()),
            _ => None,
        })
        .collect()
}

/// Where the first divider stands in the view.
fn divider_at(chat: &Chat) -> Option<usize> {
    view(chat)
        .iter()
        .position(|item| matches!(item, ChatItem::Switched(_)))
}

#[test]
fn a_long_replay_replaces_only_the_current_segment() {
    let mut chat = adopting(
        vec![
            prompt("p1"),
            answer(),
            prompt("p2"),
            answer(),
            prompt("p3"),
            answer(),
            divider(1, SwitchKind::Handoff, 0),
            prompt("q1"),
            answer(),
        ],
        false,
    );
    replay(&mut chat, &["r1", "r2", "r3", "r4", "r5"], 1);

    assert_eq!(
        prompts(&chat),
        ["p1", "p2", "p3", "r1", "r2", "r3", "r4", "r5"]
    );
    assert_eq!(divider_at(&chat), Some(6), "the prefix is kept verbatim");
}

#[test]
fn a_native_divider_survives_a_replay() {
    let mut chat = adopting(
        vec![
            prompt("a"),
            answer(),
            prompt("b"),
            answer(),
            divider(1, SwitchKind::Resume, 2),
            prompt("c"),
            answer(),
        ],
        false,
    );
    // Longer than the copy, so the replay is the record that wins.
    replay(&mut chat, &["a", "b", "c", "d"], 2);

    let at = divider_at(&chat).expect("the divider survived the replay");
    match view(&chat).get(at + 1) {
        Some(ChatItem::User(user)) => assert_eq!(user.text, "c"),
        _ => panic!("the divider is not just before the third prompt"),
    }
}

#[test]
fn a_native_divider_goes_last_when_the_replay_is_short() {
    let mut chat = adopting(vec![prompt("a"), divider(1, SwitchKind::Resume, 4)], false);
    replay(&mut chat, &["a", "b"], 1);

    assert_eq!(prompts(&chat), ["a", "b"]);
    assert_eq!(divider_at(&chat), Some(view(&chat).len() - 1));
}

#[test]
fn a_bounded_restore_still_never_rewrites() {
    let mut chat = adopting(
        vec![
            prompt("p1"),
            answer(),
            divider(1, SwitchKind::Handoff, 0),
            prompt("q1"),
        ],
        true,
    );
    replay(&mut chat, &["r1", "r2", "r3"], 1);

    assert!(!chat.rewrite, "the file is longer than what is on screen");
    assert_eq!(prompts(&chat), ["p1", "q1"]);
}

#[test]
fn rebind_drops_the_old_agents_offer_and_keeps_the_transcript() {
    let mut chat = adopting(vec![prompt("a"), answer()], false);
    chat.custom_title = Some("Ship it".into());
    chat.commands = vec![crate::acp::SlashCommand {
        name: "review".into(),
        description: String::new(),
    }];
    chat.modes = vec![crate::acp::Mode {
        id: "plan".into(),
        name: "Plan".into(),
    }];
    chat.current_mode = Some("plan".into());
    chat.pending_config = vec![("model".into(), "opus".into())];
    chat.start_picks = vec![("effort".into(), "high".into())];
    chat.native_sent = Some("plan".into());
    chat.refused_modes = vec!["auto".into()];
    chat.context = Some((1, 2));
    chat.forkable = true;

    chat.rebind("Codex", None, Some("log in".into()));

    assert_eq!(chat.agent, "Codex");
    assert_eq!(chat.login_hint.as_deref(), Some("log in"));
    assert!(chat.commands.is_empty() && chat.modes.is_empty());
    assert_eq!(chat.current_mode, None);
    assert!(chat.config_options.is_empty());
    assert!(chat.pending_config.is_empty() && chat.start_picks.is_empty());
    assert_eq!(chat.native_sent, None);
    assert!(chat.refused_modes.is_empty());
    assert_eq!(chat.context, None);
    assert!(!chat.forkable, "until the next agent says it forks");
    assert_eq!(prompts(&chat), ["a"]);
    assert_eq!(chat.conv_id.as_deref(), Some("sid"));
    assert_eq!(chat.custom_title.as_deref(), Some("Ship it"));
}

#[test]
fn settle_interrupted_lets_everything_be_saved() {
    let mut chat = Chat::new(1, PathBuf::from("/r"), "Claude".into(), None, None);
    chat.apply(AcpEvent::UserChunk("go".into()));
    chat.apply(AcpEvent::SubagentSpawned {
        id: "t1".into(),
        name: "Explore".into(),
        task: "look".into(),
    });
    chat.apply(AcpEvent::AgentChunk {
        text: "after".into(),
        message: None,
    });
    let all = chat.history.len() + chat.items.len();
    assert!(
        chat.saveable_len() < all,
        "a working card holds back the save"
    );

    chat.settle_interrupted();

    assert_eq!(chat.saveable_len(), chat.history.len() + chat.items.len());
}

#[test]
fn a_divider_says_how_the_conversation_carried_over() {
    let note = |from: &str, to: &str, kind| SwitchNote {
        n: 1,
        from: from.into(),
        to: to.into(),
        kind,
        anchor: 0,
    };
    assert_eq!(
        note("Claude A", "Claude B", SwitchKind::Resume).said(),
        "Switched from Claude A to Claude B"
    );
    assert_eq!(
        note("Claude A", "Codex", SwitchKind::Handoff).said(),
        "Switched from Claude A to Codex; the next prompt hands it the conversation"
    );
    assert_eq!(
        note("Codex", "Codex", SwitchKind::Handoff).said(),
        "Codex could not reopen its session; the next prompt hands it the conversation"
    );
}
