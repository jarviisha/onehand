use super::*;
use crate::acp::{ToolCall, ToolContent, ToolKind, ToolStatus};
use crate::chat::drive::{Effect, Input, Signal};
use crate::chat::model::{Chat, Md, SubagentItem, SubagentState, SwitchKind, SwitchNote, ToolItem};
use crate::chat::Earlier;
use crate::project::ProjectId;
use crate::Now;
use std::sync::Arc;

/// One conversation's metadata, read back off disk.
///
/// Only the tests ask this: nothing in the app reads a single conversation
/// by directory — the pickers list a whole store through
/// [`list_conversations`], which reads the same file for its own reasons.
fn read_meta(dir: &Path) -> Option<ConvMeta> {
    meta_at(dir).map(|meta| describe(dir, meta))
}

/// A temp directory of this test's own, cleaned up on the way out.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onehand-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn chat_in(store: &Path, sid: &str) -> Chat {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/r"),
        "Claude".into(),
        Some(store.to_path_buf()),
        None,
    );
    chat.session_id = Some(sid.to_string());
    chat
}

fn save(chat: &mut Chat) {
    if let Some(write) = chat.flush() {
        commit(&write).unwrap();
    }
}

#[test]
fn sanitize_keeps_uuid_and_replaces_unsafe() {
    assert_eq!(sanitize("3ff1f752-4189-8601"), "3ff1f752-4189-8601");
    assert!(sanitize("a/b c").starts_with("a_b_c-"));
    assert_ne!(sanitize("a/b"), sanitize("a.b"));
    assert_ne!(sanitize("a/b"), "a_b");
}

/// The reason the format changed: a turn writes its own turn, not the
/// conversation it is part of.
#[test]
fn a_turn_appends_only_what_it_added() {
    let store = scratch("append");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("first".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);

    let items = conv_dir(&store, "s1").join("items.jsonl");
    let after_one = std::fs::read(&items).unwrap();

    chat.push_user("second".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);
    let after_two = std::fs::read(&items).unwrap();

    assert!(
        after_two.starts_with(&after_one),
        "the first turn's bytes were rewritten rather than kept"
    );
    assert_eq!(after_two.iter().filter(|b| **b == b'\n').count(), 2);
    let _ = std::fs::remove_dir_all(&store);
}

/// …and a save with nothing new does not move the conversation's date
/// either, which is what stops the picker reordering itself around
/// conversations that were merely opened.
#[test]
fn a_second_save_with_nothing_new_writes_no_line() {
    let store = scratch("nothing-new");
    let dir = conv_dir(&store, "s1");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("only".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);
    let items = dir.join("items.jsonl");
    let once = std::fs::read(&items).unwrap();
    let dated = read_meta(&dir).unwrap().updated;

    save(&mut chat);
    assert_eq!(std::fs::read(&items).unwrap(), once);
    assert_eq!(read_meta(&dir).unwrap().updated, dated);
    let _ = std::fs::remove_dir_all(&store);
}

/// The question the whole format turns on: a `session/load` re-delivers the
/// conversation as ordinary content, so what stops it being written down a
/// second time?
///
/// Through the real file rather than in memory, because the answer is a
/// claim about the file: the mark says how much of the transcript is
/// already in it, the replay is not added while it is arriving, and what
/// settles it decides whether the file is left alone or becomes what was
/// replayed.
#[test]
fn a_replay_is_not_written_a_second_time() {
    use crate::acp::AcpEvent;

    let store = scratch("replay");
    let dir = conv_dir(&store, "s1");
    let mut first = chat_in(&store, "s1");
    first.push_user(
        "what does this do".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    first.apply(AcpEvent::AgentChunk {
        text: "it does this".into(),
        message: None,
    });
    save(&mut first);
    assert_eq!(load(&dir).unwrap().items.len(), 2);

    // Reopened, and the adapter replays exactly what is already there.
    let mut next = chat_in(&store, "s1");
    next.resume_from(load(&dir).unwrap());
    next.apply(AcpEvent::UserChunk("what does this do".into()));
    next.apply(AcpEvent::AgentChunk {
        text: "it does this".into(),
        message: None,
    });
    // Nothing is written while the replay is arriving.
    assert!(next.flush().is_none());

    next.push_user(
        "and now this".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    save(&mut next);

    let back = load(&dir).unwrap();
    assert_eq!(
        back.items.len(),
        3,
        "the conversation once, and the new prompt after it"
    );
    let _ = std::fs::remove_dir_all(&store);
}

/// The property that keeps a session nobody used from overwriting one
/// somebody did.
#[test]
fn an_empty_chat_creates_no_directory() {
    let store = scratch("empty");
    let mut chat = chat_in(&store, "s1");
    assert!(chat.flush().is_none());

    // …and neither does one that has never been given a session id.
    let mut nameless = Chat::new(
        1,
        PathBuf::from("/r"),
        "Claude".into(),
        Some(store.clone()),
        None,
    );
    nameless.push_user(
        "typed but never sent anywhere".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    assert!(nameless.flush().is_none());

    assert!(!conv_dir(&store, "s1").exists());
    let _ = std::fs::remove_dir_all(&store);
}

/// Listing is the operation that used to parse every transcript in full,
/// images included, to read a title off the front.
#[test]
fn listing_never_opens_the_transcript() {
    let store = scratch("listing");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "Fix the login flow".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    save(&mut chat);

    std::fs::write(conv_dir(&store, "s1").join("items.jsonl"), "not json").unwrap();
    let found = list_conversations(&store, &Scope::folder("/r"), Some("Claude"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "Fix the login flow");
    assert_eq!(found[0].session_id, "s1");
    // Another project's conversations are not this project's.
    assert!(list_conversations(&store, &Scope::folder("/other"), None).is_empty());
    // Nor another agent's.
    assert!(list_conversations(&store, &Scope::folder("/r"), Some("Other")).is_empty());
    // Found by its id alone, with the project it ran in, whatever is open.
    let (root, conv) = find_conversation(&store, "s1").unwrap();
    assert_eq!(
        (root, conv.title.as_str()),
        (PathBuf::from("/r"), "Fix the login flow")
    );
    assert!(find_conversation(&store, "gone").is_none());
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn listing_across_projects_names_each_ones_project() {
    let store = scratch("across");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "Fix the login flow".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    save(&mut chat);

    let projects = [Scope::folder("/other"), Scope::folder("/r")];
    let found = list_across(&store, &projects);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, PathBuf::from("/r"));
    assert_eq!(found[0].1.session_id, "s1");
    assert!(list_across(&store, &projects[..1]).is_empty());
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn an_unknown_format_is_neither_listed_nor_loaded() {
    let store = scratch("format");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("hello".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);

    let dir = conv_dir(&store, "s1");
    let text = std::fs::read_to_string(dir.join("meta.json")).unwrap();
    let bumped = text.replace(
        &format!("\"format\": {FORMAT}"),
        &format!("\"format\": {}", FORMAT + 1),
    );
    assert_ne!(bumped, text, "the format field must be what was replaced");
    std::fs::write(dir.join("meta.json"), bumped).unwrap();

    assert!(read_meta(&dir).is_none());
    assert!(load(&dir).is_none());
    assert!(list_conversations(&store, &Scope::folder("/r"), None).is_empty());
    assert!(dir.exists(), "and it is refused, not removed");
    let _ = std::fs::remove_dir_all(&store);
}

/// What append-only buys at the tail.
#[test]
fn a_torn_last_line_costs_one_item_not_the_conversation() {
    let store = scratch("torn");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("one".into(), Vec::new(), crate::chat::store::now_secs());
    chat.push_user("two".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);

    let items = conv_dir(&store, "s1").join("items.jsonl");
    let mut text = std::fs::read_to_string(&items).unwrap();
    text.push_str("{\"t\":\"user\",\"tex");
    std::fs::write(&items, text).unwrap();

    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert_eq!(back.items.len(), 2);
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn an_image_is_a_blob_and_the_transcript_stays_small() {
    let store = scratch("blob");
    let mut chat = chat_in(&store, "s1");
    chat.items.push(ChatItem::Tool(ToolItem::new(ToolCall {
        id: "t1".into(),
        title: "Read shot.png".into(),
        description: None,
        kind: ToolKind::parse("read"),
        status: ToolStatus::parse("completed"),
        content: vec![ToolContent::Image(Arc::new(b"pretend-png".to_vec()))],
    })));
    save(&mut chat);

    let dir = conv_dir(&store, "s1");
    let text = std::fs::read_to_string(dir.join("items.jsonl")).unwrap();
    assert!(
        !text.contains("pretend-png"),
        "the bytes are not in the line"
    );
    let blobs: Vec<_> = std::fs::read_dir(dir.join("blobs"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(blobs.len(), 1);
    assert_eq!(std::fs::read(blobs[0].path()).unwrap(), b"pretend-png");

    let back = load(&dir).unwrap();
    let ChatItem::Tool(t) = &back.items[0] else {
        panic!("expected a tool card")
    };
    let ToolContent::Image(bytes) = &t.call.content[0] else {
        panic!("expected an image")
    };
    assert_eq!(bytes.as_slice(), b"pretend-png");

    // And a blob that has gone missing degrades rather than disappearing.
    std::fs::remove_file(blobs[0].path()).unwrap();
    let back = load(&dir).unwrap();
    let ChatItem::Tool(t) = &back.items[0] else {
        panic!()
    };
    assert!(matches!(&t.call.content[0], ToolContent::Text(s) if s == "(image)"));
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn an_oversized_image_is_recorded_but_not_stored() {
    let store = scratch("big-blob");
    let mut chat = chat_in(&store, "s1");
    let huge = Arc::new(vec![0u8; (MAX_BLOB_BYTES + 1) as usize]);
    chat.items.push(ChatItem::Tool(ToolItem::new(ToolCall {
        id: "t1".into(),
        title: "Read huge.png".into(),
        description: None,
        kind: ToolKind::parse("read"),
        status: ToolStatus::parse("completed"),
        content: vec![ToolContent::Image(huge)],
    })));
    save(&mut chat);

    let dir = conv_dir(&store, "s1");
    assert!(!dir.join("blobs").exists(), "nothing that large is kept");
    let back = load(&dir).unwrap();
    let ChatItem::Tool(t) = &back.items[0] else {
        panic!()
    };
    // It says what was there, rather than leaving a card that looks wrong
    // about having held a picture.
    assert!(matches!(&t.call.content[0], ToolContent::Text(s) if s.contains("not archived")));
    let _ = std::fs::remove_dir_all(&store);
}

/// A rename is not new work, and the list must not reorder for it.
#[test]
fn a_rename_rewrites_only_the_metadata() {
    let store = scratch("rename");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "Fix the login flow".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    save(&mut chat);

    let dir = conv_dir(&store, "s1");
    let items = std::fs::read(dir.join("items.jsonl")).unwrap();
    let was = read_meta(&dir).unwrap().updated;

    assert!(chat.rename("Authentication cleanup"));
    commit(&chat.flush_meta().unwrap()).unwrap();

    assert_eq!(std::fs::read(dir.join("items.jsonl")).unwrap(), items);
    let meta = read_meta(&dir).unwrap();
    assert_eq!(meta.title, "Authentication cleanup");
    assert_eq!(meta.updated, was, "a rename is not a message");
    let _ = std::fs::remove_dir_all(&store);
}

/// A rename's metadata landing after a turn's save that was read later
/// leaves the turn's count alone; the turn's lines still land.
#[test]
fn a_rename_landing_late_does_not_write_back_an_older_count() {
    let store = scratch("rename-late");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("first".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);
    let dir = conv_dir(&store, "s1");

    assert!(chat.rename("Named"));
    let rename = chat.flush_meta().unwrap();
    chat.push_user("second".into(), Vec::new(), crate::chat::store::now_secs());
    let turn = chat.flush().unwrap();
    commit(&turn).unwrap();
    commit(&rename).unwrap();

    let meta = read_meta(&dir).unwrap();
    assert_eq!(meta.item_count, 2, "the turn's count stands");
    assert_eq!(
        meta.title, "Named",
        "read after the rename, the turn carries it"
    );
    let _ = std::fs::remove_dir_all(&store);
}

/// A turn's save landing after a rename that was read later keeps the name,
/// and still moves the conversation's date.
#[test]
fn a_turn_landing_late_keeps_the_newer_name() {
    let store = scratch("turn-late");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("first".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);
    let dir = conv_dir(&store, "s1");
    let lines = |dir: &Path| {
        std::fs::read_to_string(dir.join("items.jsonl"))
            .unwrap()
            .lines()
            .count()
    };

    chat.push_user("second".into(), Vec::new(), crate::chat::store::now_secs());
    let turn = chat.flush().unwrap();
    assert!(chat.rename("Named"));
    let rename = chat.flush_meta().unwrap();
    commit(&rename).unwrap();
    commit(&turn).unwrap();

    let meta = read_meta(&dir).unwrap();
    assert_eq!(meta.title, "Named", "the older read does not undo the name");
    assert_eq!(meta.item_count, 2);
    assert_eq!(lines(&dir), 2, "the turn's line still lands");
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn a_bounded_load_says_so_and_reads_the_rest_after() {
    let store = scratch("bounded");
    let mut chat = chat_in(&store, "s1");
    for i in 0..MAX_RESTORED_ITEMS + 10 {
        chat.push_user(
            format!("message {i}"),
            Vec::new(),
            crate::chat::store::now_secs(),
        );
    }
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert!(!back.complete);
    assert_eq!(back.items.len(), MAX_RESTORED_ITEMS);
    assert_eq!(back.unread.as_ref().unwrap().items, 10);
    let ChatItem::User(last) = back.items.last().unwrap() else {
        panic!()
    };
    assert_eq!(last.text, format!("message {}", MAX_RESTORED_ITEMS + 9));

    // The rest put in front: whole and in order, and what was shown is known
    // by what it was. Nothing of it is written a second time.
    let mut next = crate::chat::SessionDrive::new(chat_in(&store, "s1"));
    next.resume(back);
    let known = next.prompts();
    let asked = next.read_earlier();
    let [Effect::ReadEarlier { dir, before }] = &asked[..] else {
        panic!("one read");
    };
    assert!(next.read_earlier().is_empty(), "one at a time");
    let read = |result| Input::EarlierRead {
        dir: dir.clone(),
        before: *before,
        result,
    };
    let now = Now {
        secs: 1,
        at: std::time::Instant::now(),
    };
    assert_eq!(next.earlier(), Some(Earlier::Reading));
    let told = next.handle(read(Err("gone".into())), now);
    let [Effect::Signal(Signal::EarlierFailed(why)), Effect::Changed] = &told[..] else {
        panic!("said once");
    };
    assert_eq!(why, "gone");
    assert_eq!(next.earlier(), Some(Earlier::Kept));
    assert_eq!(
        next.derived_title().as_deref(),
        Some("Message 0"),
        "its own"
    );
    assert_eq!(next.read_earlier().len(), 1, "asked for again");
    next.handle(read(load_before(dir, *before)), now);
    assert_eq!(next.earlier(), None, "none is left");
    assert_eq!(next.prompts()[10..], known);
    for (ix, prompt) in next.prompts().iter().enumerate() {
        let Some(ChatItem::User(user)) = next.item_at(prompt.at) else {
            panic!("a prompt")
        };
        assert_eq!(user.text, format!("message {ix}"));
    }
    drop(next);
    let lines = std::fs::read_to_string(conv_dir(&store, "s1").join("items.jsonl")).unwrap();
    assert_eq!(lines.lines().count(), MAX_RESTORED_ITEMS + 10);
    let _ = std::fs::remove_dir_all(&store);
}

/// A page opens at a prompt, never inside a turn; and a save that fails after
/// the page before it was read in is sent again as it was, no line of that
/// page with it.
#[test]
fn a_page_starts_a_turn_and_moves_no_save() {
    let store = scratch("page");
    let mut chat = chat_in(&store, "s1");
    let turns = MAX_RESTORED_ITEMS;
    for i in 0..turns {
        chat.push_user(format!("message {i}"), Vec::new(), now_secs());
        chat.items.push(ChatItem::Agent(Md::parse("one")));
        chat.items.push(ChatItem::notice("two"));
    }
    save(&mut chat);
    drop(chat);

    let dir = conv_dir(&store, "s1");
    let back = load(&dir).unwrap();
    assert!(back.items.len() > MAX_RESTORED_ITEMS, "a whole turn");
    assert!(matches!(back.items[0], ChatItem::User(_)));
    let mut next = chat_in(&store, "s1");
    next.resume_from(back);
    next.push_user("since".into(), Vec::new(), now_secs());
    let failed = next.flush().expect("a line to write");
    let unread = next.begin_earlier().expect("some on disk");
    let page = load_before(&unread.dir, unread.items).unwrap();
    assert!(page.len() < unread.items, "one page of several");
    assert!(matches!(page[0], ChatItem::User(_)));
    let shown = next.history.len();
    next.put_earlier(&unread.dir, unread.items - 1, Ok(Vec::new()));
    assert_eq!(next.earlier(), Some(Earlier::Reading), "another place's");
    next.put_earlier(&unread.dir, unread.items, Ok(page));
    assert!(next.history.len() > shown);
    next.unflush(&failed);
    let again = next.flush().expect("the same again");
    assert_eq!(again.lines, failed.lines);
    drop(next);
    let _ = std::fs::remove_dir_all(&store);
}

/// A page that lands while the agent sends the conversation again is let go,
/// and can be asked for once that is over; a restart takes along where the
/// reading had come to.
#[test]
fn a_page_landing_in_a_replay_is_asked_for_again() {
    let store = scratch("page-replay");
    let mut chat = chat_in(&store, "s1");
    for i in 0..MAX_RESTORED_ITEMS + 10 {
        chat.push_user(format!("message {i}"), Vec::new(), now_secs());
    }
    save(&mut chat);
    drop(chat);
    let mut next = chat_in(&store, "s1");
    next.resume_from(load(&conv_dir(&store, "s1")).unwrap());
    let unread = next.begin_earlier().expect("some on disk");
    let page = load_before(&unread.dir, unread.items);
    next.consume_replay();
    assert_eq!(next.earlier(), None, "not known yet");
    next.put_earlier(&unread.dir, unread.items, page);
    next.settle_replay();
    assert_eq!(next.earlier(), Some(Earlier::Kept));
    assert_eq!(next.history.len(), MAX_RESTORED_ITEMS);
    assert_eq!(next.first(), 10);
    let taken = next.take_snapshot().unwrap();
    let mut last = chat_in(&store, "s1");
    last.resume_from(taken);
    assert_eq!((last.first(), last.earlier()), (10, Some(Earlier::Kept)));
    let _ = std::fs::remove_dir_all(&store);
}

/// A turn longer than another page is cut in two rather than read whole.
#[test]
fn one_long_turn_is_read_a_page_at_a_time() {
    let store = scratch("page-long");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("go".into(), Vec::new(), now_secs());
    for _ in 0..MAX_RESTORED_ITEMS * 3 {
        chat.items.push(ChatItem::notice("two"));
    }
    save(&mut chat);
    drop(chat);
    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert_eq!(back.items.len(), MAX_RESTORED_ITEMS);
    let _ = std::fs::remove_dir_all(&store);
}

/// Deleting takes the whole directory, which is the point of there being
/// one: the images a conversation collected are inside it, so nothing is
/// left holding megabytes that no line refers to any more.
#[test]
fn deleting_a_conversation_takes_its_images_with_it() {
    let store = scratch("delete");
    let mut chat = chat_in(&store, "s1");
    chat.items.push(ChatItem::Tool(ToolItem::new(ToolCall {
        id: "t1".into(),
        title: "Read shot.png".into(),
        description: None,
        kind: ToolKind::parse("read"),
        status: ToolStatus::parse("completed"),
        content: vec![ToolContent::Image(Arc::new(b"pretend-png".to_vec()))],
    })));
    save(&mut chat);

    let dir = conv_dir(&store, "s1");
    assert!(dir.join("blobs").exists());
    delete(&dir).unwrap();

    assert!(!dir.exists());
    assert!(read_meta(&dir).is_none());
    assert!(list_conversations(&store, &Scope::folder("/r"), None).is_empty());
    // Deleting what is already gone is the outcome asked for.
    assert!(delete(&dir).is_ok());
    // And it took only its own: the store is still there for the rest.
    assert!(store.exists());
    let _ = std::fs::remove_dir_all(&store);
}

/// Two writers on one conversation add whole turns, never halves of a line.
#[test]
fn two_writers_in_one_process_do_not_interleave() {
    let store = scratch("writers");
    let dir = conv_dir(&store, "s1");
    std::thread::scope(|scope| {
        for who in 0..2 {
            let store = store.clone();
            scope.spawn(move || {
                let mut chat = chat_in(&store, "s1");
                for i in 0..20 {
                    chat.push_user(
                        format!("writer {who} message {i}"),
                        Vec::new(),
                        crate::chat::store::now_secs(),
                    );
                    save(&mut chat);
                }
            });
        }
    });

    let text = std::fs::read_to_string(dir.join("items.jsonl")).unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 40);
    for line in lines {
        serde_json::from_str::<Line>(line).expect("every line parses whole");
    }
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn fnv1a_gives_the_published_values_so_a_saved_digest_survives_any_rebuild() {
    assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
}

/// A relaunch reads the session back from its file, so a failed turn's notice
/// has to come back failed, with the detail the agent attached, or the
/// session would read as idle beside a failure it still shows.
#[test]
fn a_failed_turn_comes_back_failed() {
    let store = scratch("failed");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    chat.items.push(ChatItem::failure(
        "The turn failed: rate limited",
        crate::chat::NoticeLevel::Failed,
        Some("{\"reason\": \"quota\"}".into()),
    ));
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert!(matches!(
        back.items.as_slice(),
        [
            ChatItem::User(_),
            ChatItem::Notice {
                level: crate::chat::NoticeLevel::Failed,
                detail: Some(_),
                ..
            }
        ]
    ));
    let _ = std::fs::remove_dir_all(&store);
}

/// A notice reads back at the level it was written at, whatever its text.
#[test]
fn a_notice_reads_back_at_its_own_level() {
    use crate::chat::NoticeLevel;
    let store = scratch("notice-level");
    let mut chat = chat_in(&store, "s1");
    for text in [
        "Error: {\"code\":-32000,\"message\":\"gave up\"}",
        "Error: session/load failed (x) — starting a fresh session",
    ] {
        chat.items
            .push(ChatItem::failure(text, NoticeLevel::Error, None));
    }
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    let levels: Vec<_> = back
        .items
        .iter()
        .filter_map(|it| match it {
            ChatItem::Notice { level, .. } => Some(*level),
            _ => None,
        })
        .collect();
    assert_eq!(levels, [NoticeLevel::Error, NoticeLevel::Error]);
    let _ = std::fs::remove_dir_all(&store);
}

/// **The save after a torn line starts on a line of its own.** Appended
/// straight onto the fragment, its first item became part of a line that does
/// not parse, and was lost with it.
#[test]
fn the_save_after_a_torn_line_keeps_its_first_item() {
    let store = scratch("torn-then-saved");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("one".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);

    let items = conv_dir(&store, "s1").join("items.jsonl");
    let mut text = std::fs::read_to_string(&items).unwrap();
    text.push_str("{\"t\":\"user\",\"tex");
    std::fs::write(&items, text).unwrap();

    chat.push_user("two".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert_eq!(back.items.len(), 2);
    let _ = std::fs::remove_dir_all(&store);
}

/// **A line this build cannot read is not a reason to throw it away.** A newer
/// build's item kind, or a torn line, is skipped on screen; a conversation read
/// with one skipped must not be taken as the whole file, or the one rewrite
/// there is would delete it from disk.
#[test]
fn a_load_that_skipped_a_line_is_not_whole() {
    let store = scratch("skipped");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("one".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);

    let items = conv_dir(&store, "s1").join("items.jsonl");
    let mut text = std::fs::read_to_string(&items).unwrap();
    text.push_str("{\"t\":\"from-a-newer-build\"}\n");
    std::fs::write(&items, text).unwrap();

    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert!(!back.complete);
    assert_eq!(back.items.len(), 1, "and no notice about older messages");
    let _ = std::fs::remove_dir_all(&store);
}

/// **A save that failed is tried again by the next one.** The mark moves when
/// a save is built, so without handing it back a turn that never reached the
/// disk was counted as written, and nothing would ever send it.
#[test]
fn a_failed_save_is_carried_by_the_next() {
    let store = scratch("failed-save");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("lost".into(), Vec::new(), crate::chat::store::now_secs());
    let failed = chat.flush().unwrap();
    chat.unflush(&failed);

    chat.push_user("next".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert_eq!(back.items.len(), 2);
    let _ = std::fs::remove_dir_all(&store);
}

/// **A step saved while it ran comes back stopped, not running.** A session
/// closed mid-turn writes its cards as they stand; restored as running, each
/// started a clock of its own and read as live work forever after.
#[test]
fn a_step_saved_running_comes_back_stopped() {
    let store = scratch("running-step");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "build it".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    chat.items.push(ChatItem::Tool(ToolItem::new(ToolCall {
        id: "t1".into(),
        title: "cargo build".into(),
        description: None,
        kind: ToolKind::Execute,
        status: ToolStatus::InProgress,
        content: Vec::new(),
    })));
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    let ChatItem::Tool(tool) = &back.items[1] else {
        panic!("the step came back");
    };
    assert_eq!(tool.call.status, ToolStatus::Failed);
    assert!(!tool.opens_by_itself(), "and it is not drawn as running");
    let _ = std::fs::remove_dir_all(&store);
}

/// Every new way a turn or a step ends is written and read back as it was,
/// and what a build before them wrote reads as it did.
#[test]
fn every_ending_comes_back_as_it_was_saved() {
    use crate::chat::model::{CutShort, NoticeLevel};
    let store = scratch("endings");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    let levels = [
        NoticeLevel::Info,
        NoticeLevel::Error,
        NoticeLevel::Failed,
        NoticeLevel::Stopped,
        NoticeLevel::CutShort(CutShort::OutputLimit),
        NoticeLevel::CutShort(CutShort::RequestLimit),
        NoticeLevel::CutShort(CutShort::Refused),
    ];
    for level in levels {
        chat.items.push(ChatItem::failure("said", level, None));
    }
    chat.items.push(ChatItem::Tool(ToolItem::new(ToolCall {
        id: "t1".into(),
        title: "cargo build".into(),
        description: None,
        kind: ToolKind::Execute,
        status: ToolStatus::Stopped,
        content: Vec::new(),
    })));
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    let read: Vec<NoticeLevel> = back
        .items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Notice { level, .. } => Some(*level),
            _ => None,
        })
        .collect();
    assert_eq!(read, levels);
    assert!(matches!(
        back.items.last(),
        Some(ChatItem::Tool(t)) if t.call.status == ToolStatus::Stopped
    ));
    let _ = std::fs::remove_dir_all(&store);
}

fn subagent(id: &str, state: SubagentState, items: Vec<ChatItem>) -> ChatItem {
    ChatItem::Subagent(SubagentItem {
        id: id.into(),
        name: format!("explore {id}"),
        task: Some("find the config loader".into()),
        state,
        items,
        started: None,
        secs: None,
    })
}

fn done_tool(id: &str) -> ChatItem {
    ChatItem::Tool(ToolItem::new(ToolCall {
        id: id.into(),
        title: "Read".into(),
        description: None,
        kind: ToolKind::Read,
        status: ToolStatus::Completed,
        content: vec![ToolContent::Text("fn main() {}".into())],
    }))
}

/// **A card still working holds the save back**, so the append-only file
/// never gets a half card: the card is written whole after it ends, once.
#[test]
fn a_working_card_holds_the_save_back() {
    use crate::acp::{AcpEvent, SubagentEnd};
    let store = scratch("working-card");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "look around".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    chat.items.push(subagent(
        "c1",
        SubagentState::Working,
        vec![ChatItem::Agent(Md::parse("reading"))],
    ));
    chat.items.push(ChatItem::Agent(Md::parse("meanwhile")));

    let first = chat.flush().expect("the prompt is new");
    assert_eq!(first.lines.len(), 1, "only the prompt: {:?}", first.lines);
    assert!(first.lines[0].contains("\"t\":\"user\""));
    assert_eq!(first.meta.items, 1, "the count stops where the lines do");
    commit(&first).unwrap();
    assert!(chat.flush().is_none(), "nothing new while the card works");

    chat.apply(AcpEvent::SubagentEnded {
        id: "c1".into(),
        end: SubagentEnd::Completed,
    });
    let second = chat.flush().expect("the card has ended");
    assert_eq!(second.lines.len(), 2, "{:?}", second.lines);
    assert!(second.lines[0].contains("\"t\":\"subagent\""));
    assert!(second.lines[0].contains("\"state\":\"completed\""));
    assert!(second.lines[0].contains("reading"), "with its steps");
    assert!(second.lines[1].contains("meanwhile"));
    commit(&second).unwrap();
    assert!(chat.flush().is_none(), "and written once");

    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert_eq!(back.items.len(), 3);
    let _ = std::fs::remove_dir_all(&store);
}

/// A finished card, nested card and all, reads back as it was written.
#[test]
fn a_subagent_card_round_trips() {
    let store = scratch("card-round-trip");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "look around".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    chat.items.push(subagent(
        "c1",
        SubagentState::Completed,
        vec![
            ChatItem::Agent(Md::parse("found **it**")),
            done_tool("t1"),
            subagent("c2", SubagentState::Failed, vec![done_tool("t2")]),
        ],
    ));
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    let ChatItem::Subagent(card) = &back.items[1] else {
        panic!("the card came back");
    };
    assert_eq!(card.id, "c1");
    assert_eq!(card.name, "explore c1");
    assert_eq!(card.task.as_deref(), Some("find the config loader"));
    assert_eq!(card.state, SubagentState::Completed);
    assert_eq!(card.items.len(), 3);
    let ChatItem::Subagent(nested) = &card.items[2] else {
        panic!("the nested card came back");
    };
    assert_eq!(nested.state, SubagentState::Failed);
    assert_eq!(nested.items.len(), 1);
    assert_eq!(
        line_of(&chat, &back.items[1]).unwrap().0,
        line_of(&chat, &chat.items[1]).unwrap().0,
        "the same line again"
    );
    let _ = std::fs::remove_dir_all(&store);
}

/// A card on disk as working (a nested one under a finished parent) has
/// nothing left to end it, so it comes back interrupted.
#[test]
fn a_card_saved_working_reads_back_interrupted() {
    let store = scratch("card-working");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "look around".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    save(&mut chat);
    let dir = conv_dir(&store, "s1");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join("items.jsonl"))
        .unwrap();
    use std::io::Write;
    writeln!(
        file,
        r#"{{"t":"subagent","id":"c1","name":"explore","state":"working","items":[{{"t":"agent","text":"half"}}]}}"#
    )
    .unwrap();

    let back = load(&dir).unwrap();
    let ChatItem::Subagent(card) = &back.items[1] else {
        panic!("the card came back");
    };
    assert_eq!(card.state, SubagentState::Interrupted);
    assert_eq!(card.task, None);
    assert_eq!(card.items.len(), 1);
    let _ = std::fs::remove_dir_all(&store);
}

/// A session closed while a card works still keeps it, and what came after
/// it: the card goes down as interrupted rather than held back for ever.
#[test]
fn a_card_working_at_close_is_kept_interrupted() {
    let store = scratch("card-at-close");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "look around".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    chat.items
        .push(subagent("c1", SubagentState::Working, Vec::new()));
    chat.items.push(ChatItem::Agent(Md::parse("meanwhile")));
    drop(chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    assert_eq!(back.items.len(), 3);
    let ChatItem::Subagent(card) = &back.items[1] else {
        panic!("the card came back");
    };
    assert_eq!(card.state, SubagentState::Interrupted);
    let _ = std::fs::remove_dir_all(&store);
}

/// A restart carries a working card into history; the adapter that would
/// end it is the one replaced, so it goes over interrupted and the next
/// save writes it, and what follows it.
#[test]
fn a_card_working_at_a_restart_is_written_interrupted() {
    let store = scratch("card-at-restart");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "look around".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    save(&mut chat);
    chat.items
        .push(subagent("c1", SubagentState::Working, Vec::new()));
    chat.items.push(ChatItem::Agent(Md::parse("meanwhile")));
    let snapshot = chat.take_snapshot().unwrap();

    let mut next = chat_in(&store, "s1");
    next.load_history(snapshot.items, snapshot.session_id, snapshot.written);
    let write = next.flush().expect("the card and what follows it");
    assert_eq!(write.lines.len(), 2, "{:?}", write.lines);
    assert!(write.lines[0].contains("\"state\":\"interrupted\""));
    assert!(write.lines[1].contains("meanwhile"));
    let _ = std::fs::remove_dir_all(&store);
}

/// A card that ends ends whatever still works inside it: a nested card
/// that never reports its end would otherwise hold the parent, and all
/// after it, out of the file.
#[test]
fn an_ended_card_interrupts_its_nested_cards() {
    use crate::acp::{AcpEvent, SubagentEnd};
    let store = scratch("card-nested-end");
    let mut chat = chat_in(&store, "s1");
    chat.push_user(
        "look around".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    chat.items.push(subagent(
        "c1",
        SubagentState::Working,
        vec![subagent("c2", SubagentState::Working, Vec::new())],
    ));
    assert_eq!(chat.subagents_working(), 2);
    chat.apply(AcpEvent::SubagentEnded {
        id: "c1".into(),
        end: SubagentEnd::Completed,
    });
    assert_eq!(chat.subagents_working(), 0);
    let ChatItem::Subagent(card) = &chat.items[1] else {
        panic!("the card");
    };
    let ChatItem::Subagent(nested) = &card.items[0] else {
        panic!("the nested card");
    };
    assert_eq!(card.state, SubagentState::Completed);
    assert_eq!(nested.state, SubagentState::Interrupted);
    let write = chat.flush().unwrap();
    assert_eq!(write.lines.len(), 2, "the parent is written");
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn agent_message_id_round_trips() {
    let store = scratch("message-id");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    let mut md = Md::parse("answer");
    md.message = Some("m1".into());
    chat.items.push(ChatItem::Agent(md));
    save(&mut chat);

    let dir = conv_dir(&store, "s1");
    let file = std::fs::read_to_string(dir.join("items.jsonl")).unwrap();
    assert!(file.contains(r#""message_id":"m1""#));
    let back = load(&dir).unwrap();
    let Some(ChatItem::Agent(md)) = back.items.get(1) else {
        panic!("the answer comes back");
    };
    assert_eq!(md.message.as_deref(), Some("m1"));
}

#[test]
fn an_old_agent_line_reads_without_an_id() {
    let store = scratch("old-agent-line");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    chat.items.push(ChatItem::Agent(Md::parse("answer")));
    save(&mut chat);

    let dir = conv_dir(&store, "s1");
    let file = std::fs::read_to_string(dir.join("items.jsonl")).unwrap();
    assert!(!file.contains("message_id"));
    let back = load(&dir).unwrap();
    let Some(ChatItem::Agent(md)) = back.items.get(1) else {
        panic!("the answer comes back");
    };
    assert_eq!(md.message, None);
}

/// A step's end survives the archive, so a reopened conversation times a
/// stretch of steps the way it was timed live.
#[test]
fn a_step_keeps_when_it_settled() {
    let store = scratch("settled");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    let mut tool = ToolItem::new(crate::acp::ToolCall {
        id: "t1".into(),
        title: "cargo test".into(),
        description: None,
        kind: crate::acp::ToolKind::Execute,
        status: crate::acp::ToolStatus::Completed,
        content: Vec::new(),
    });
    tool.elapsed_secs = Some(50);
    tool.settled_at = Some(1_050);
    chat.items.push(ChatItem::Tool(tool));
    save(&mut chat);

    let back = load(&conv_dir(&store, "s1")).unwrap();
    let Some(ChatItem::Tool(tool)) = back.items.last() else {
        panic!("the step did not come back")
    };
    assert_eq!(
        (tool.elapsed_secs, tool.settled_at),
        (Some(50), Some(1_050))
    );
    let _ = std::fs::remove_dir_all(&store);
}

/// A card's length is written with it and read back; one written before
/// lengths were kept reads back with none.
#[test]
fn a_cards_length_comes_back_as_it_was_saved() {
    let store = scratch("card-length");
    let mut chat = chat_in(&store, "s1");
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    let mut card = subagent("c1", SubagentState::Completed, vec![done_tool("t1")]);
    if let ChatItem::Subagent(card) = &mut card {
        card.secs = Some(42);
    }
    chat.items.push(card);
    chat.items.push(subagent(
        "c2",
        SubagentState::Completed,
        vec![done_tool("t2")],
    ));
    save(&mut chat);
    let back = load(&conv_dir(&store, "s1")).unwrap();
    let secs: Vec<Option<u64>> = back
        .items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Subagent(card) => Some(card.secs),
            _ => None,
        })
        .collect();
    assert_eq!(secs, [Some(42), None]);
    let _ = std::fs::remove_dir_all(&store);
}

// Which conversations a row lists.

/// A conversation of `sid`, ran in `root`, of `project` when one is named.
fn saved_in(store: &Path, sid: &str, root: &str, project: Option<ProjectId>) {
    let mut chat = Chat::new(
        1,
        PathBuf::from(root),
        "Claude".into(),
        Some(store.to_path_buf()),
        project,
    );
    chat.session_id = Some(sid.to_string());
    chat.push_user("hello".into(), Vec::new(), crate::chat::store::now_secs());
    save(&mut chat);
}

#[test]
fn a_scope_takes_its_folder_and_every_conversation_of_its_project() {
    let p = ProjectId::mint(1);
    let home = Scope {
        folder: "/a".into(),
        project: Some(p.clone()),
    };
    assert!(
        home.holds(Path::new("/a"), None),
        "its own folder, project or not"
    );
    assert!(home.holds(Path::new("/a-gone"), Some(&p)), "a stray");
    assert!(home.holds(Path::new("/a-x"), Some(&p)), "a worktree's");
    assert!(!home.holds(Path::new("/b"), Some(&ProjectId::mint(2))));
    assert!(!home.holds(Path::new("/b"), None));
}

#[test]
fn a_meta_without_a_project_reads_and_one_with_it_reads_in_an_older_shape() {
    let store = scratch("meta-shapes");
    saved_in(&store, "old", "/a", None);
    let text = std::fs::read_to_string(conv_dir(&store, "old").join("meta.json")).unwrap();
    assert!(!text.contains("\"project\""), "{text}");
    assert_eq!(
        list_conversations(&store, &Scope::folder("/a"), None).len(),
        1
    );
    let p = ProjectId::mint(1);
    saved_in(&store, "new", "/b", Some(p.clone()));
    let text = std::fs::read_to_string(conv_dir(&store, "new").join("meta.json")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["project"], p.as_str());
    for field in [
        "format",
        "session_id",
        "root",
        "agent",
        "created",
        "updated",
        "items",
        "preview",
        "prefs",
    ] {
        assert!(
            value.get(field).is_some(),
            "an older build still finds {field}"
        );
    }
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn a_write_keeps_the_project_on_disk_when_it_carries_none() {
    let store = scratch("meta-keeps-project");
    let p = ProjectId::mint(1);
    saved_in(&store, "s", "/a", Some(p.clone()));
    // The same conversation, written again by a chat that does not know its
    // project.
    saved_in(&store, "s", "/a", None);
    let text = std::fs::read_to_string(conv_dir(&store, "s").join("meta.json")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["project"], p.as_str());
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn listing_across_lists_each_conversation_once() {
    let store = scratch("across-once");
    let p = ProjectId::mint(1);
    saved_in(&store, "w", "/a-x", Some(p.clone()));
    saved_in(&store, "g", "/a-gone", Some(p.clone()));
    let scopes = [
        Scope {
            folder: "/a".into(),
            project: Some(p.clone()),
        },
        Scope {
            folder: "/a-x".into(),
            project: Some(p.clone()),
        },
    ];
    let mut found: Vec<(PathBuf, String)> = list_across(&store, &scopes)
        .into_iter()
        .map(|(folder, conv)| (folder, conv.session_id))
        .collect();
    found.sort();
    assert_eq!(
        found,
        vec![
            (PathBuf::from("/a"), "g".to_string()),
            (PathBuf::from("/a-x"), "w".to_string())
        ]
    );
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn a_listed_conversation_says_the_folder_it_ran_in() {
    let store = scratch("listed-root");
    let p = ProjectId::mint(1);
    saved_in(&store, "g", "/a-gone", Some(p.clone()));
    let home = Scope {
        folder: "/a".into(),
        project: Some(p),
    };
    let found = list_conversations(&store, &home, None);
    assert_eq!(found[0].root, PathBuf::from("/a-gone"));
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn listing_across_keys_a_conversation_by_its_own_folders_row_first() {
    let store = scratch("across-own-first");
    let p = ProjectId::mint(1);
    // A worker's folder, which its project does not record, stamped with it.
    saved_in(&store, "w", "/a-worker", Some(p.clone()));
    let scopes = [
        Scope {
            folder: "/a".into(),
            project: Some(p.clone()),
        },
        Scope::folder("/a-worker"),
    ];
    let found = list_across(&store, &scopes);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].0,
        PathBuf::from("/a-worker"),
        "its own folder's row, not the project's"
    );
    let _ = std::fs::remove_dir_all(&store);
}

/// onehand's note to the agent is kept as a note; a person's prompt writes
/// no `note` key, so files from before read as they did.
#[test]
fn a_note_round_trips_and_a_prompt_writes_no_key() {
    let store = scratch("note");
    let mut chat = chat_in(&store, "s1");
    let at = crate::chat::store::now_secs();
    chat.push_user("go".into(), Vec::new(), at);
    chat.push_user("onehand: worker a ended turn 1.".into(), Vec::new(), at);
    if let Some(ChatItem::User(user)) = chat.items.last_mut() {
        user.note = true;
    }
    save(&mut chat);

    let dir = conv_dir(&store, "s1");
    let file = std::fs::read_to_string(dir.join("items.jsonl")).unwrap();
    assert_eq!(file.matches(r#""note":true"#).count(), 1, "{file}");
    assert!(!file.contains(r#""note":false"#), "{file}");
    let back = load(&dir).unwrap();
    let notes: Vec<bool> = back
        .items
        .iter()
        .filter(|item| matches!(item, ChatItem::User(_)))
        .map(|item| matches!(item, ChatItem::User(user) if user.note))
        .collect();
    assert_eq!(notes, [false, true]);
    let _ = std::fs::remove_dir_all(&store);
}

// ── switching a session's agent ─────────────────────────────────────────────

fn note(n: u32, kind: SwitchKind) -> SwitchNote {
    SwitchNote {
        n,
        from: "Claude".into(),
        to: "Codex".into(),
        kind,
        anchor: 1,
    }
}

/// A conversation written before a session could change agent: its meta has
/// none of the new fields.
#[test]
fn an_old_meta_reads_as_before() {
    let store = scratch("old-meta");
    let dir = conv_dir(&store, "s1");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("meta.json"),
        r#"{"format":2,"session_id":"s1","root":"/r","agent":"Claude","created":1,
            "updated":2,"items":1,"title":null,"preview":"hi","prefs":{}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("items.jsonl"),
        "{\"t\":\"user\",\"text\":\"hi\"}\n",
    )
    .unwrap();

    let snapshot = load(&dir).unwrap();
    assert_eq!(snapshot.session_id, "s1");
    assert_eq!(snapshot.current_id.as_deref(), Some("s1"));
    assert_eq!(snapshot.switched, None);
    assert!(!snapshot.handoff_owed);
    let (_, found) = find_conversation(&store, "s1").unwrap();
    assert_eq!(found.current_id, "s1");
    let listed = list_conversations(&store, &Scope::folder("/r"), None);
    assert_eq!(listed, vec![found]);
    let _ = std::fs::remove_dir_all(&store);
}

/// The folder is the first agent's id; a later agent's id is only recorded.
#[test]
fn the_folder_key_outlives_a_new_acp_id() {
    let store = scratch("folder-key");
    let mut chat = chat_in(&store, "b");
    chat.conv_id = Some("a".into());
    chat.push_user("first".into(), Vec::new(), now_secs());
    save(&mut chat);

    let meta = meta_at(&conv_dir(&store, "a")).expect("kept under the first id");
    assert_eq!(meta.session_id, "a");
    assert_eq!(meta.current_id.as_deref(), Some("b"));
    assert!(!conv_dir(&store, "b").exists());
    let _ = std::fs::remove_dir_all(&store);
}

#[test]
fn a_switch_commit_writes_meta_then_line() {
    let store = scratch("commit-switch");
    let mut chat = chat_in(&store, "a");
    chat.push_user("first".into(), Vec::new(), now_secs());
    save(&mut chat);

    let write = chat
        .switch_write(note(1, SwitchKind::Handoff), true, "Codex", None)
        .unwrap();
    assert!(commit_switch(&write).unwrap(), "the line landed");

    let dir = conv_dir(&store, "a");
    let meta = meta_at(&dir).unwrap();
    assert_eq!(meta.switched.map(|s| s.n), Some(1));
    assert!(meta.handoff_owed);
    let text = std::fs::read_to_string(dir.join("items.jsonl")).unwrap();
    let last: Line = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert!(matches!(last, Line::Switched { n: 1, .. }));
    let _ = std::fs::remove_dir_all(&store);
}

/// Once the metadata names the new agent the switch is committed, the line
/// after it failing or not: the read rebuilds a missing one.
#[test]
fn a_switch_is_committed_once_its_meta_lands() {
    let store = scratch("commit-meta-only");
    let mut chat = chat_in(&store, "a");
    chat.push_user("first".into(), Vec::new(), now_secs());
    save(&mut chat);
    let dir = conv_dir(&store, "a");
    // The line has nowhere to go.
    std::fs::remove_file(dir.join("items.jsonl")).unwrap();
    std::fs::create_dir(dir.join("items.jsonl")).unwrap();

    let write = chat
        .switch_write(note(1, SwitchKind::Handoff), true, "Codex", None)
        .unwrap();
    let line = commit_switch(&write).expect("committed with its meta");
    assert!(!line, "its line did not land");
    assert_eq!(meta_at(&dir).unwrap().switched.map(|s| s.n), Some(1));
    let _ = std::fs::remove_dir_all(&store);
}

/// A crash between the meta and the line: the record says what the line
/// would have.
#[test]
fn a_record_without_its_line_gets_the_line_on_read() {
    let store = scratch("divider-rebuilt");
    let mut chat = chat_in(&store, "a");
    chat.push_user("first".into(), Vec::new(), now_secs());
    chat.items
        .push(ChatItem::Switched(note(1, SwitchKind::Resume)));
    save(&mut chat);
    let dir = conv_dir(&store, "a");
    let path = dir.join("meta.json");
    let mut meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    meta["switched"] = serde_json::to_value(note(2, SwitchKind::Handoff)).unwrap();
    std::fs::write(&path, meta.to_string()).unwrap();

    let snapshot = load(&dir).unwrap();
    match snapshot.items.last() {
        Some(ChatItem::Switched(last)) => assert_eq!(last.n, 2),
        _ => panic!("the divider was not rebuilt"),
    }
    let _ = std::fs::remove_dir_all(&store);
}

/// The freeze save landed and the commit never did: no switch happened.
#[test]
fn a_switch_never_committed_reads_as_none() {
    let store = scratch("never-committed");
    let mut chat = chat_in(&store, "a");
    chat.push_user("first".into(), Vec::new(), now_secs());
    save(&mut chat);

    let snapshot = load(&conv_dir(&store, "a")).unwrap();
    assert_eq!(snapshot.switched, None);
    assert_eq!(snapshot.current_id.as_deref(), Some("a"));
    let _ = std::fs::remove_dir_all(&store);
}

/// Where a conversation began is kept with it; one from before that is kept
/// began at its first prompt, however much of it is read back.
#[test]
fn where_a_conversation_began_is_read_back() {
    use crate::git::start::{Began, Start};
    let store = scratch("began");
    let dir = conv_dir(&store, "s1");
    let mut chat = chat_in(&store, "s1");
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    chat.tx = Some(tx);
    assert!(chat.submit("go", &[]));
    let stood = r#"{"commit":"c","git_dir":"/p/.git"}"#;
    chat.stood(serde_json::from_str(stood).unwrap());
    let began = chat.began().clone();
    assert!(matches!(&began, Began::At(start) if start.stood.is_some()));
    drop(chat);
    assert_eq!(load(&dir).unwrap().began, began);

    let path = dir.join("meta.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut meta: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(meta.as_object_mut().unwrap().remove("began").is_some());
    std::fs::write(&path, meta.to_string()).unwrap();
    let line = |at: u64| format!(r#"{{"t":"user","text":"go","sent_at":{at}}}"#);
    let lines: Vec<String> = (0..MAX_RESTORED_ITEMS as u64 + 5)
        .map(|n| line(100 + n))
        .collect();
    std::fs::write(dir.join("items.jsonl"), lines.join("\n")).unwrap();
    let first = Began::At(Start {
        at: 100,
        stood: None,
    });
    assert_eq!(load(&dir).unwrap().began, first);

    // A fork nobody prompted yet holds the prompts it was cut from, and
    // has not begun.
    let mut fork = chat_in(&store, "fork");
    fork.adopt_fork(crate::chat::model::ForkSeed::of(load(&dir).unwrap()));
    drop(fork);
    let back = load(&conv_dir(&store, "fork")).unwrap();
    assert!(!back.items.is_empty());
    assert_eq!(back.began, Began::NotYet);
    let _ = std::fs::remove_dir_all(&store);
}
