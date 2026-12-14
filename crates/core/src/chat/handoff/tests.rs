use super::*;

#[test]
fn the_lead_in_follows_the_words() {
    let text = lead_in(
        "fix the parser",
        Path::new("/p/.onehand/continued/a.md"),
        "Parser",
        false,
    );
    assert!(text.starts_with("fix the parser"));
    assert!(text.contains("\"Parser\""));
    assert!(text.contains("/p/.onehand/continued/a.md"));
    assert!(!text.contains("summary"));
    let summarised = lead_in("go", Path::new("/a.md"), "T", true);
    assert!(summarised.contains("summary"));
}

#[test]
fn a_hand_off_is_written_where_git_ignores_it() {
    let root = std::env::temp_dir().join(format!("onehand-handoff-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (store, folder) = (root.join("store"), root.join("work"));
    std::fs::create_dir_all(&folder).unwrap();
    let mut chat = crate::chat::Chat::new(1, folder.clone(), "agent".into(), Some(store), None);
    chat.session_id = Some("sess-1".into());
    chat.items
        .push(crate::chat::ChatItem::notice("hello there"));
    let write = chat.flush().expect("a write");
    crate::chat::store::commit(&write).unwrap();
    let kept = chat.conversation_dir().unwrap();
    let file = write_blocking(&kept, &folder).unwrap();
    assert!(file.starts_with(folder.join(".onehand/continued")));
    assert!(std::fs::read_to_string(&file)
        .unwrap()
        .contains("onehand conversation"));
    assert_eq!(
        std::fs::read_to_string(folder.join(".onehand/.gitignore")).unwrap(),
        "*\n"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_continued_conversation_says_what_it_continued() {
    let root = std::env::temp_dir().join(format!("onehand-continued-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store = root.join("store");
    let mut chat = crate::chat::Chat::new(
        1,
        root.join("work"),
        "agent".into(),
        Some(store.clone()),
        None,
    );
    chat.session_id = Some("sess-2".into());
    chat.continues("Parser work".into());
    chat.items.push(crate::chat::ChatItem::notice("hi"));
    let write = chat.flush().expect("a write");
    crate::chat::store::commit(&write).unwrap();
    let (_, meta) = crate::chat::store::find_conversation(&store, "sess-2").expect("listed");
    assert_eq!(meta.continued.as_deref(), Some("Parser work"));
    let _ = std::fs::remove_dir_all(root);
}

/// Two conversations whose ids begin alike are handed off to two files.
#[test]
fn two_hand_offs_never_share_a_file() {
    let root = std::env::temp_dir().join(format!("onehand-handoff-two-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (store, folder) = (root.join("store"), root.join("work"));
    std::fs::create_dir_all(&folder).unwrap();
    let kept = |id: &str| {
        let mut chat =
            crate::chat::Chat::new(1, folder.clone(), "agent".into(), Some(store.clone()), None);
        chat.session_id = Some(id.into());
        chat.items
            .push(crate::chat::ChatItem::notice(id.to_string()));
        crate::chat::store::commit(&chat.flush().unwrap()).unwrap();
        chat.conversation_dir().unwrap()
    };
    let (a, b) = (kept("mock-ui-1234567-1"), kept("mock-ui-1234567-2"));
    let (fa, fb) = (
        write_blocking(&a, &folder).unwrap(),
        write_blocking(&b, &folder).unwrap(),
    );
    assert_ne!(fa, fb);
    let _ = std::fs::remove_dir_all(root);
}

/// A hand-off holds every item before the conversation's last hand-off,
/// however long, and nothing after it.
#[test]
fn the_handoff_holds_the_whole_prefix_of_a_long_conversation() {
    use crate::chat::{ChatItem, SwitchKind, SwitchNote, UserMsg};
    let root = std::env::temp_dir().join(format!("onehand-handoff-long-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (store, folder) = (root.join("store"), root.join("work"));
    std::fs::create_dir_all(&folder).unwrap();
    let mut chat = crate::chat::Chat::new(1, folder.clone(), "agent".into(), Some(store), None);
    chat.session_id = Some("sess-long".into());
    for i in 0..2400 {
        chat.items
            .push(ChatItem::User(UserMsg::text(format!("before-{i}."))));
    }
    chat.items.push(ChatItem::Switched(SwitchNote {
        n: 1,
        from: "agent".into(),
        to: "other".into(),
        kind: SwitchKind::Handoff,
        anchor: 0,
    }));
    for i in 0..99 {
        chat.items
            .push(ChatItem::User(UserMsg::text(format!("after-{i}."))));
    }
    crate::chat::store::commit(&chat.flush().unwrap()).unwrap();
    let kept = chat.conversation_dir().unwrap();
    let file = write_prefix_blocking(&kept, &folder).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("before-0."));
    assert!(text.contains("before-2399."));
    assert!(!text.contains("after-"));
    let _ = std::fs::remove_dir_all(root);
}

/// Each hand-off has a file of its own, so a write for an earlier one that
/// lands late never stands over a later one's.
#[test]
fn each_handoff_writes_a_file_of_its_own() {
    use crate::chat::{ChatItem, SwitchKind, SwitchNote, UserMsg};
    let root = std::env::temp_dir().join(format!("onehand-handoff-each-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (store, folder) = (root.join("store"), root.join("work"));
    std::fs::create_dir_all(&folder).unwrap();
    let mut chat = crate::chat::Chat::new(1, folder.clone(), "agent".into(), Some(store), None);
    chat.session_id = Some("sess-each".into());
    let divider = |n| {
        ChatItem::Switched(SwitchNote {
            n,
            from: "agent".into(),
            to: "other".into(),
            kind: SwitchKind::Handoff,
            anchor: 0,
        })
    };
    chat.items
        .push(ChatItem::User(UserMsg::text("one.".to_string())));
    chat.items.push(divider(1));
    crate::chat::store::commit(&chat.flush().unwrap()).unwrap();
    let kept = chat.conversation_dir().unwrap();
    let first = write_prefix_blocking(&kept, &folder).unwrap();
    chat.items
        .push(ChatItem::User(UserMsg::text("two.".to_string())));
    chat.items.push(divider(2));
    crate::chat::store::commit(&chat.flush().unwrap()).unwrap();
    let second = write_prefix_blocking(&kept, &folder).unwrap();
    assert_ne!(first, second);
    assert!(!std::fs::read_to_string(&first).unwrap().contains("two."));
    assert!(std::fs::read_to_string(&second).unwrap().contains("two."));
    let _ = std::fs::remove_dir_all(root);
}
