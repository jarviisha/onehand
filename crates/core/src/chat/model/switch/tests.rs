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
