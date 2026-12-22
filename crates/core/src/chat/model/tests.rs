use super::meta::TITLE_MAX_CHARS;
use super::*;
use crate::acp::ConfigChoice;
use crate::acp::{
    AcpEvent, AcpRequest, ConfigOption, ElicitKind, ElicitOutcome, ElicitValue, Elicitation, Mode,
    PermissionRequest, PlanEntry, PlanStatus, ToolCall, ToolContent, ToolStatus,
};
use crate::attachment::StagedAttachment;
use crate::chat::store::{ConfigPick, ConversationSnapshot, Prefs};
use crate::workflow::Pick;
use std::path::PathBuf;

#[test]
fn title_uses_first_nonblank_line_collapsed() {
    assert_eq!(
        summarize_title("\n\n  fix   the   bug \nsecond line").as_deref(),
        Some("Fix the bug"),
    );
}

#[test]
fn title_removes_request_filler_and_question_suffixes() {
    assert_eq!(
        summarize_title("Could you please fix the flaky login test?").as_deref(),
        Some("Fix the flaky login test"),
    );
    assert_eq!(
        summarize_title("Có thể giúp mình sửa luồng đăng nhập được không nhỉ?").as_deref(),
        Some("Sửa luồng đăng nhập"),
    );
}

#[test]
fn title_rewrites_make_better_as_a_task() {
    assert_eq!(
        summarize_title("có thể làm cho phần tên Conversation đẹp hơn được không nhỉ").as_deref(),
        Some("Cải thiện phần tên Conversation"),
    );
    assert_eq!(
        summarize_title("Can you make the conversation names better?").as_deref(),
        Some("Improve the conversation names"),
    );
}

#[test]
fn title_caps_at_a_word_boundary() {
    let t = summarize_title(
        "Implement OAuth callback handling for the desktop application and document every edge case discovered",
    )
    .unwrap();
    assert_eq!(
        t,
        "Implement OAuth callback handling for the desktop application and document every edge case…",
    );
    assert!(t.chars().count() <= TITLE_MAX_CHARS + 1);
}

#[test]
fn title_keeps_a_quote_pair_it_cuts_after() {
    assert_eq!(
        summarize_title("show me `everything` please").as_deref(),
        Some("Show me `everything`"),
    );
    assert_eq!(
        summarize_title("`cargo test`").as_deref(),
        Some("Cargo test")
    );
    assert_eq!(
        summarize_title("rename foo`").as_deref(),
        Some("Rename foo")
    );
}

#[test]
fn title_is_none_for_blank_prompt() {
    assert_eq!(summarize_title("   \n\t "), None);
}

#[test]
fn derived_title_prefers_first_user_prompt() {
    let mut chat = Chat::default();
    chat.items.push(ChatItem::Agent(Md::parse("hi")));
    chat.items
        .push(ChatItem::User(UserMsg::text("Add a title per session")));
    chat.items
        .push(ChatItem::User(UserMsg::text("second prompt")));
    assert_eq!(
        chat.derived_title().as_deref(),
        Some("Add a title per session")
    );
}

#[test]
fn derived_title_is_none_before_any_prompt() {
    let chat = Chat::default();
    assert_eq!(chat.derived_title(), None);
}

#[test]
fn custom_title_overrides_and_reset_restores_automatic_title() {
    let mut chat = Chat::default();
    chat.items
        .push(ChatItem::User(UserMsg::text("Fix the login flow")));

    assert!(chat.rename("  Auth   cleanup\n"));
    assert_eq!(chat.conversation_title().as_deref(), Some("Auth cleanup"));

    chat.reset_title();
    assert_eq!(
        chat.conversation_title().as_deref(),
        Some("Fix the login flow")
    );
}

#[test]
fn a_stand_in_title_comes_before_the_prompt_and_after_a_rename() {
    let mut chat = Chat::default();
    chat.items
        .push(ChatItem::User(UserMsg::text("Turn 2: write the report")));
    chat.stand_in_title = Some("onehand-sim-b".into());
    assert_eq!(chat.conversation_title().as_deref(), Some("onehand-sim-b"));

    assert!(chat.rename("b · report r1"));
    assert_eq!(chat.conversation_title().as_deref(), Some("b · report r1"));

    chat.reset_title();
    assert_eq!(chat.conversation_title().as_deref(), Some("onehand-sim-b"));
}

#[test]
fn a_restart_carries_both_titles_over() {
    let mut old = Chat::default();
    old.stand_in_title = Some("onehand-sim-b".into());
    old.custom_title = Some("b · report r1".into());
    let mut fresh = Chat::default();
    fresh.carry_titles(old.custom_title.clone(), old.stand_in_title.clone());
    assert_eq!(fresh.custom_title.as_deref(), Some("b · report r1"));
    fresh.reset_title();
    assert_eq!(fresh.conversation_title().as_deref(), Some("onehand-sim-b"));
}

#[test]
fn blank_custom_title_is_ignored() {
    let mut chat = Chat::default();
    assert!(!chat.rename("  \n\t "));
    assert!(chat.custom_title.is_none());
}

#[test]
fn only_running_tools_start_open() {
    let call = |status| ToolCall {
        id: "t".into(),
        title: String::new(),
        description: None,
        kind: crate::acp::ToolKind::Other,
        status,
        content: vec![],
    };
    assert!(ToolItem::new(call(ToolStatus::InProgress)).opens_by_itself());
    assert!(!ToolItem::new(call(ToolStatus::Completed)).opens_by_itself());
    assert!(!ToolItem::new(call(ToolStatus::Pending)).opens_by_itself());
    // A failure opens itself too, but only as it happens, in `apply` -- see
    // `a_failure_opens_itself`. One read back from disk does not.
    assert!(!ToolItem::new(call(ToolStatus::Failed)).opens_by_itself());
}

/// A thought runs open and settles closed: what the reader chooses on top of
/// that is the front end's.
#[test]
fn a_thought_runs_then_settles() {
    let mut chat = Chat::default();
    told(&mut chat);
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    chat.apply(AcpEvent::ThoughtChunk("hm".into()));
    let running = |chat: &Chat| match &chat.items[1] {
        ChatItem::Thought(th) => th.is_running(),
        _ => panic!(),
    };
    assert!(running(&chat), "a live thought runs");
    chat.apply(AcpEvent::AgentChunk {
        text: "done".into(),
        message: None,
    });
    assert!(!running(&chat), "and settles once the answer starts");
}

/// The paragraph the footer copies is the turn's last, a blank line inside
/// a fenced block not ending one.
#[test]
fn the_closing_paragraph_is_the_last_one() {
    use super::turn::last_paragraph;
    assert_eq!(last_paragraph("one\n\ntwo\nlines\n"), "two\nlines");
    assert_eq!(last_paragraph("only"), "only");
    assert_eq!(last_paragraph("a\n\nb\n\n\n"), "b");
    assert_eq!(
        last_paragraph("a\n\n```rust\nx\n\ny\n```"),
        "```rust\nx\n\ny\n```"
    );
    let mut chat = Chat::default();
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    chat.apply(AcpEvent::AgentChunk {
        text: "First.\n\nThen this.".into(),
        message: None,
    });
    assert_eq!(chat.turn_closing(TranscriptItemId::Live(1)), "Then this.");
}

/// **A failure opens itself**, as it happens: arriving failed, or breaking
/// mid-turn. That the reader can still shut it is the front end's, which
/// keeps the reader's choice above this.
#[test]
fn a_failure_opens_itself() {
    let mut chat = Chat::default();
    let opens = |chat: &Chat, at: usize| match &chat.items[at] {
        ChatItem::Tool(tool) => tool.opens_by_itself(),
        _ => panic!("not a step"),
    };
    // Arriving already failed is how an adapter reports a step it never
    // started, and it opens on the same rule.
    chat.apply(crate::acp::AcpEvent::ToolCall(ToolCall {
        id: "late".into(),
        title: "cargo build".into(),
        description: None,
        kind: crate::acp::ToolKind::Execute,
        status: ToolStatus::Failed,
        content: vec![],
    }));
    assert!(opens(&chat, chat.items.len() - 1), "a failure opens itself");

    chat.apply(crate::acp::AcpEvent::ToolCall(ToolCall {
        id: "running".into(),
        title: "cargo test".into(),
        description: None,
        kind: crate::acp::ToolKind::Execute,
        status: ToolStatus::InProgress,
        content: vec![],
    }));
    chat.apply(crate::acp::AcpEvent::ToolUpdate(
        crate::acp::ToolCallUpdate {
            id: "running".into(),
            status: Some(ToolStatus::Failed),
            title: None,
            description: None,
            content: None,
        },
    ));
    assert!(
        opens(&chat, chat.items.len() - 1),
        "a step that breaks opens itself"
    );

    chat.apply(crate::acp::AcpEvent::ToolCall(ToolCall {
        id: "done".into(),
        title: "ls".into(),
        description: None,
        kind: crate::acp::ToolKind::Execute,
        status: ToolStatus::InProgress,
        content: vec![],
    }));
    chat.apply(crate::acp::AcpEvent::ToolUpdate(
        crate::acp::ToolCallUpdate {
            id: "done".into(),
            status: Some(ToolStatus::Completed),
            title: None,
            description: None,
            content: None,
        },
    ));
    assert!(
        !opens(&chat, chat.items.len() - 1),
        "a step that finishes closes"
    );
}

#[test]
fn plan_updates_replace_in_place_per_turn() {
    // The agent republishes the full checklist on every change: within one
    // turn the card updates in place, so it keeps its place and whatever the
    // reader chose for it; a new turn gets its own card.
    let entry = |s: &str, st| PlanEntry {
        content: s.into(),
        status: st,
    };
    let mut chat = Chat::default();
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    chat.apply(AcpEvent::Plan(vec![entry("a", PlanStatus::Pending)]));
    chat.apply(AcpEvent::Plan(vec![
        entry("a", PlanStatus::Completed),
        entry("b", PlanStatus::InProgress),
    ]));
    let plans: Vec<&PlanItem> = chat
        .items
        .iter()
        .filter_map(|i| match i {
            ChatItem::Plan(p) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(plans.len(), 1, "same turn replaces in place");
    assert_eq!(plans[0].entries.len(), 2);
    assert!(
        matches!(chat.items[1], ChatItem::Plan(_)),
        "at the place it was first put"
    );

    chat.push_user("next".into(), Vec::new(), crate::chat::store::now_secs());
    chat.apply(AcpEvent::Plan(vec![entry("c", PlanStatus::Pending)]));
    let count = chat
        .items
        .iter()
        .filter(|i| matches!(i, ChatItem::Plan(_)))
        .count();
    assert_eq!(count, 2, "a new turn gets its own card");
}

#[test]
fn streamed_chunks_append_to_one_block() {
    let mut md = Md::parse("```rust\nlet x = 1;\n");
    md.push("```\n\ntext\n");
    assert_eq!(md.source, "```rust\nlet x = 1;\n```\n\ntext\n");
}

/// An earlier turn's item is not part of the turn running now, so a step it
/// left in hand does not turn while a later prompt runs.
#[test]
fn only_the_last_turn_is_the_running_one() {
    let mut chat = Chat::default();
    chat.items.push(ChatItem::User(UserMsg::text("one")));
    chat.items.push(ChatItem::notice("first turn"));
    chat.items.push(ChatItem::User(UserMsg::text("two")));
    chat.items.push(ChatItem::notice("second turn"));
    let running = |chat: &Chat, idx| chat.in_running_turn(TranscriptItemId::Live(idx));

    assert!(!running(&chat, 3), "nothing runs while the session is idle");
    chat.busy = true;
    assert!(!running(&chat, 1), "the earlier turn is over");
    assert!(running(&chat, 3));
    assert!(!chat.in_running_turn(TranscriptItemId::History(3)));
}

#[test]
fn turn_answer_combines_a_turn_and_marks_the_last_block() {
    // A turn split across a tool: two agent blocks bracketing one tool call.
    let mut chat = Chat::default();
    let mut user = UserMsg::text("hi");
    user.sent_at = Some(100);
    user.completed_at = Some(112);
    chat.items.push(ChatItem::User(user));
    chat.items.push(ChatItem::Agent(Md::parse("first")));
    chat.items.push(ChatItem::notice("a tool ran"));
    chat.items.push(ChatItem::Agent(Md::parse("second")));

    // Copy from either block takes the whole turn, not the fragment…
    let a = chat.turn_answer(TranscriptItemId::Live(1)).unwrap();
    let b = chat.turn_answer(TranscriptItemId::Live(3)).unwrap();
    assert_eq!(
        chat.turn_prose(TranscriptItemId::Live(1)),
        "first\n\nsecond"
    );
    assert_eq!(
        chat.turn_prose(TranscriptItemId::Live(3)),
        "first\n\nsecond"
    );
    // …but only the trailing block is the turn's last (one Copy per turn).
    assert!(!a.is_last);
    assert!(b.is_last);
    // Idle transcript → not the active streaming turn.
    assert!(!b.is_active);
    assert_eq!(b.elapsed_secs, Some(12));
    // A non-agent index has no turn answer.
    assert!(chat.turn_answer(TranscriptItemId::Live(0)).is_none());
    assert!(chat.turn_answer(TranscriptItemId::Live(2)).is_none());
}

#[test]
fn a_failed_turn_closes_on_its_failure_not_on_processed() {
    let mut chat = Chat::default();
    let mut user = UserMsg::text("hi");
    user.sent_at = Some(100);
    user.completed_at = Some(117);
    chat.items.push(ChatItem::User(user));
    chat.items
        .push(ChatItem::Agent(Md::parse("done, or so it said")));
    let answer = |chat: &Chat| chat.turn_answer(TranscriptItemId::Live(1)).unwrap();
    assert_eq!(
        answer(&chat).closing_line().as_deref(),
        Some("Processed in 17s")
    );

    // Stopped, by a cancel or at a limit, is not a failure to say.
    chat.items
        .push(ChatItem::failure("Stopped", NoticeLevel::Stopped, None));
    assert_eq!(
        answer(&chat).closing_line().as_deref(),
        Some("Stopped after 17s")
    );
    chat.items.pop();
    chat.items.push(ChatItem::failure(
        CutShort::OutputLimit.sentence(),
        NoticeLevel::CutShort(CutShort::OutputLimit),
        None,
    ));
    assert_eq!(
        answer(&chat).closing_line().as_deref(),
        Some("Stopped after 17s")
    );
    chat.items.pop();

    chat.items.push(ChatItem::failure(
        "needs a login",
        NoticeLevel::Failed,
        None,
    ));
    assert_eq!(
        answer(&chat).closing_line().as_deref(),
        Some("Failed after 17s")
    );
}

/// The card carries its hunks, and a later report of the same tool call
/// replaces them. The view draws what is here and computes nothing: an edit
/// script is quadratic in the worst case, and a redraw happens for every
/// notch of a scroll wheel.
#[test]
fn a_card_holds_the_hunks_its_edit_produced() {
    let diff = |new: &str| ToolContent::Diff {
        path: "a.rs".into(),
        old: Some("x\ny\n".into()),
        new: new.into(),
    };
    let mut chat = Chat::default();
    chat.apply(AcpEvent::ToolCall(ToolCall {
        id: "t1".into(),
        title: "edit".into(),
        description: None,
        kind: crate::acp::ToolKind::Edit,
        status: ToolStatus::InProgress,
        content: vec![diff("x\ny\nz\n")],
    }));

    let hunks = |chat: &Chat| match &chat.items[0] {
        ChatItem::Tool(t) => t.diff_rows.get(&0).cloned().unwrap_or_default(),
        _ => panic!("expected a tool card"),
    };
    assert!(
        hunks(&chat).contains(&crate::diff::Row::Added("z".to_string())),
        "the added line is in the card's hunks"
    );

    chat.apply(AcpEvent::ToolUpdate(crate::acp::ToolCallUpdate {
        id: "t1".into(),
        title: None,
        description: None,
        status: Some(ToolStatus::Completed),
        content: Some(vec![diff("x\ny\nw\n")]),
    }));
    let after = hunks(&chat);
    assert!(after.contains(&crate::diff::Row::Added("w".to_string())));
    assert!(
        !after.contains(&crate::diff::Row::Added("z".to_string())),
        "a re-reported edit replaces the hunks rather than adding to them"
    );
}

/// **A card's counts are its rows'.** Worked out by a second diff with a
/// bound of its own, the +N/−M in the header could disagree with the rows
/// drawn under it.
#[test]
fn a_cards_counts_are_the_rows_it_draws() {
    let old: String = (0..600).map(|i| format!("x{i}\n")).collect();
    let new: String = (0..600).rev().map(|i| format!("x{i}\n")).collect();
    let tool = ToolItem::new(ToolCall {
        id: "e".into(),
        title: "Edit".into(),
        description: None,
        kind: crate::acp::ToolKind::Edit,
        status: ToolStatus::Completed,
        content: vec![ToolContent::Diff {
            path: "f".into(),
            old: Some(old),
            new,
        }],
    });
    let rows = &tool.diff_rows[&0];
    let added = rows
        .iter()
        .filter(|r| matches!(r, crate::diff::Row::Added(_)))
        .count();
    let removed = rows
        .iter()
        .filter(|r| matches!(r, crate::diff::Row::Removed(_)))
        .count();
    assert_eq!(tool.diff_summary, vec![("f".to_string(), added, removed)]);
}

#[test]
fn line_change_counts_reports_actual_edits() {
    assert_eq!(line_change_counts(Some("a\nb\nc\n"), "a\nx\nc\n"), (1, 1));
    assert_eq!(line_change_counts(Some("a\nb\n"), "a\nb\nc\n"), (1, 0));
    assert_eq!(line_change_counts(Some("a\nb\n"), "a\n"), (0, 1));
    assert_eq!(line_change_counts(Some("same\n"), "same\n"), (0, 0));
    assert_eq!(line_change_counts(None, "new\nfile\n"), (2, 0));
}

#[test]
fn history_turns_keep_label_and_copy_metadata() {
    let mut chat = Chat::default();
    chat.history
        .push(ChatItem::User(UserMsg::text("old prompt")));
    chat.history.push(ChatItem::Agent(Md::parse("first")));
    chat.history.push(ChatItem::notice("tool finished"));
    chat.history.push(ChatItem::Agent(Md::parse("second")));

    let first = chat.turn_answer(TranscriptItemId::History(1)).unwrap();
    let last = chat.turn_answer(TranscriptItemId::History(3)).unwrap();
    assert!(!first.is_last);
    assert!(last.is_last);
    assert!(!last.is_active);
    assert_eq!(
        chat.turn_prose(TranscriptItemId::History(3)),
        "first\n\nsecond",
        "a resumed turn copies out of history, not out of the live tail"
    );
}

#[test]
fn turn_answer_marks_the_streaming_turn_active() {
    let mut chat = Chat::default();
    chat.items.push(ChatItem::User(UserMsg::text("hi")));
    chat.items.push(ChatItem::Agent(Md::parse("streaming")));
    // No user prompt after it + a turn in flight ⇒ active (Copy hidden).
    chat.busy = true;
    assert!(
        chat.turn_answer(TranscriptItemId::Live(1))
            .unwrap()
            .is_active
    );
    // Once the turn settles it is copyable.
    chat.busy = false;
    assert!(
        !chat
            .turn_answer(TranscriptItemId::Live(1))
            .unwrap()
            .is_active
    );
}

#[test]
fn finishing_a_turn_stamps_only_the_latest_timed_prompt() {
    let mut chat = Chat::default();
    chat.items.push(ChatItem::User(UserMsg::text("legacy")));
    let mut current = UserMsg::text("current");
    current.sent_at = Some(40);
    chat.items.push(ChatItem::User(current));

    chat.finish_active_turn(47);

    let ChatItem::User(legacy) = &chat.items[0] else {
        panic!("expected legacy prompt")
    };
    let ChatItem::User(current) = &chat.items[1] else {
        panic!("expected current prompt")
    };
    assert_eq!(legacy.completed_at, None);
    assert_eq!(current.completed_at, Some(47));
}

#[test]
fn terminal_output_trim_lands_on_char_boundary() {
    // Force the retained-tail cut to land mid-'→' (3 bytes each): one ASCII
    // byte shifts every char boundary to 1+3k, and the raw cut offset is
    // not on that grid. The old byte-slice trim panicked here.
    let mut chat = Chat::default();
    let big = "→".repeat((MAX_TERM_BYTES / 3) + 100);
    chat.apply(AcpEvent::TerminalOutput {
        terminal_id: "t1".into(),
        chunk: format!("a{big}"),
    });
    let view = &chat.terminals["t1"];
    assert!(view.output.len() <= MAX_TERM_BYTES);
    assert!(view.output.chars().all(|c| c == '→'));
}

#[test]
fn load_history_resets_the_live_transcript() {
    // Restart keeps the chat; loading the archive over live items must not
    // leave both — the view chains history ⧺ items (double render) and the
    // next save would double the archive.
    let mut chat = Chat::default();
    chat.items.push(ChatItem::User(UserMsg::text("hi")));
    chat.items.push(ChatItem::Agent(Md::parse("reply")));
    chat.load_history(vec![ChatItem::User(UserMsg::text("hi"))], "sid-1".into(), 1);
    assert!(chat.items.is_empty());
    assert_eq!(chat.history.len(), 1);
    assert!(chat.replay_pending());
    assert_eq!(chat.session_id.as_deref(), Some("sid-1"));
}

#[test]
fn user_prompt_keeps_unreplayed_history() {
    // A resume whose `session/load` replays nothing: the first user prompt
    // must keep the loaded history (it is the only copy of the
    // conversation), while real replayed content still consumes it.
    let mut chat = resumed_chat(1);
    chat.push_user(
        "new prompt".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );
    assert_eq!(chat.history.len(), 1, "history must survive a user prompt");
    assert!(!chat.replay_pending());
    // And the prompt is added to the conversation, not written as the whole
    // of it: one line, after the one already there.
    let write = chat.flush().expect("the prompt is new");
    assert_eq!(write.lines.len(), 1);
    assert!(!write.rewrite);

    let mut chat = resumed_chat(1);
    chat.apply(AcpEvent::AgentChunk {
        text: "replayed".into(),
        message: None,
    });
    assert!(chat.history.is_empty(), "a real replay still drops history");
}

/// A conversation of `n` messages, resumed from a store it will never be
/// written to — every assertion here is about what a save *would* carry.
fn resumed_chat(n: usize) -> Chat {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/r"),
        "Claude".into(),
        Some(PathBuf::from("/store")),
        None,
    );
    chat.resume_from(ConversationSnapshot {
        session_id: "sid-1".into(),
        title: None,
        updated: 1,
        prefs: Prefs::default(),
        items: (0..n)
            .map(|i| ChatItem::User(UserMsg::text(format!("message {i}"))))
            .collect(),
        written: n,
        complete: true,
        rewrite: false,
        ..Default::default()
    });
    chat
}

/// The headline rule: a replay that stops halfway is not written down.
///
/// A `session/load` re-delivers the conversation as ordinary content, so the
/// first piece of it takes the adopted copy off the screen — and at that
/// moment an adapter that dies leaves two messages standing where fifty
/// were. What `items` holds then is a re-delivery of lines already on disk,
/// so nothing about it can be added to the file without saying those lines
/// twice or writing a fragment as though it were the whole.
#[test]
fn an_interrupted_replay_is_never_written() {
    let mut chat = resumed_chat(3);
    chat.apply(AcpEvent::AgentChunk {
        text: "first replayed answer".into(),
        message: None,
    });
    // On screen the adopted copy is gone, exactly as before.
    assert!(chat.history.is_empty());
    assert!(chat.flush().is_none(), "and nothing is written from it");

    // The adapter then dies. Closing the session still writes nothing, so
    // the three messages on disk stay three messages.
    chat.apply(AcpEvent::Disconnected("adapter exited".into()));
    assert!(chat.flush().is_none());
}

/// A resume that succeeds can still deliver less than the file holds.
///
/// The replay is the conversation as the *agent* holds it, and the file
/// holds things the agent has no reason to send back — the tool cards, the
/// plans, the reasoning. Trading the full transcript for the agent's summary
/// of it would be permanent, so the shorter side never wins, however the
/// load went.
#[test]
fn a_short_replay_loses_to_the_file_even_when_the_load_succeeded() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = resumed_chat(4);
    chat.apply(AcpEvent::AgentChunk {
        text: "a summary of all that".into(),
        message: None,
    });
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: true,
        forkable: false,
    });

    assert_eq!(chat.history.len(), 4, "the conversation is back on screen");
    assert!(chat.flush().is_none(), "and the file is left as it was");
}

/// …and once the load has answered with everything, the replay *is* the
/// record — which means the file has to become it rather than gain it.
#[test]
fn a_completed_replay_rewrites_the_file_with_what_was_replayed() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = resumed_chat(2);
    chat.apply(AcpEvent::UserChunk("message 0".into()));
    chat.apply(AcpEvent::AgentChunk {
        text: "answer".into(),
        message: None,
    });
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: true,
        forkable: false,
    });

    assert!(chat.history.is_empty());
    assert!(!chat.replay_pending());
    let write = chat.flush().expect("the replay has to be written down");
    assert!(write.rewrite, "spliced onto the old lines, it would seam");
    assert_eq!(write.lines.len(), 2, "the replayed transcript, not the old");
    // And it is written once: the mark now says the file holds it.
    assert!(chat.flush().is_none());
}

/// A resume the adapter could not honour puts the conversation back.
///
/// The client falls back to a fresh session and says so; the file it failed
/// to load is the only copy there is, and what the adapter managed to
/// stream before failing is a fragment of it.
#[test]
fn a_failed_resume_puts_the_conversation_back() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = resumed_chat(3);
    chat.apply(AcpEvent::UserChunk("message 0".into()));
    chat.apply(AcpEvent::Error {
        text: "session/load failed".into(),
        detail: None,
    });
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });

    assert_eq!(chat.history.len(), 3, "the conversation is back on screen");
    assert_eq!(
        chat.items.len(),
        1,
        "and the fragment is gone, but not the reason"
    );
    assert!(matches!(chat.items[0], ChatItem::Notice { .. }));
    // The three are already on disk; only the reason is new.
    let write = chat.flush().expect("the notice is worth keeping");
    assert!(!write.rewrite);
    assert_eq!(write.lines.len(), 1);
}

/// A replay longer than the file is the better record, and survives
/// settling. That happens when a previous run died between the last save
/// and the end of a turn: the agent has the turn, the file does not.
#[test]
fn a_replay_that_delivered_more_is_kept() {
    let mut chat = resumed_chat(2);
    for i in 0..3 {
        chat.apply(AcpEvent::UserChunk(format!("message {i}")));
        chat.apply(AcpEvent::AgentChunk {
            text: "answer".into(),
            message: None,
        });
    }
    chat.push_user(
        "carry on".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );

    assert!(chat.history.is_empty(), "the shorter copy is not put back");
    let write = chat.flush().unwrap();
    assert!(write.rewrite);
    assert_eq!(write.lines.len(), 7);
}

/// A transcript that came back as its tail must never be written back over
/// the file it is a tail of.
#[test]
fn a_bounded_transcript_never_rewrites_the_file() {
    let mut chat = resumed_chat(2);
    chat.bounded = true;
    for i in 0..3 {
        chat.apply(AcpEvent::UserChunk(format!("message {i}")));
        chat.apply(AcpEvent::AgentChunk {
            text: "answer".into(),
            message: None,
        });
    }
    chat.push_user(
        "carry on".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );

    let write = chat.flush().unwrap();
    assert!(!write.rewrite, "the file is longer than what is on screen");
    assert_eq!(write.lines.len(), 1, "only the new prompt is added");
}

/// A restart carries the mark, so the replacement session continues the
/// file rather than writing the conversation into it again.
#[test]
fn a_restart_carries_the_mark() {
    let mut chat = resumed_chat(2);
    chat.push_user(
        "and one more".into(),
        Vec::new(),
        crate::chat::store::now_secs(),
    );

    let snapshot = chat.take_snapshot().expect("there is a conversation");
    assert_eq!(snapshot.items.len(), 3);
    assert_eq!(snapshot.written, 2, "two of the three are already on disk");
    // The chat it came from has nothing left to write, which is what keeps
    // its own drop from saying all of it a second time.
    assert!(chat.flush().is_none());

    let mut next = Chat::new(
        2,
        PathBuf::from("/r"),
        "Claude".into(),
        Some(PathBuf::from("/store")),
        None,
    );
    next.resume_from(snapshot);
    let write = next.flush().expect("the unwritten prompt still is");
    assert_eq!(write.lines.len(), 1);
}

#[test]
fn replayed_user_messages_split_across_intervening_content() {
    let mut chat = Chat::default();
    // One message replayed in two chunks merges into one bubble…
    chat.apply(AcpEvent::UserChunk("hello ".into()));
    chat.apply(AcpEvent::UserChunk("world".into()));
    assert_eq!(
        chat.items
            .iter()
            .filter(|i| matches!(i, ChatItem::User(_)))
            .count(),
        1
    );
    // …but a second prompt after agent content is its own bubble.
    chat.apply(AcpEvent::AgentChunk {
        text: "reply".into(),
        message: None,
    });
    chat.apply(AcpEvent::UserChunk("second prompt".into()));
    assert_eq!(
        chat.items
            .iter()
            .filter(|i| matches!(i, ChatItem::User(_)))
            .count(),
        2
    );
}

/// A two-question elicitation: one single-select with an "Other" box, one
/// multi-select without.
fn ask_item() -> AskItem {
    let choice = |v: &str| crate::acp::ElicitChoice {
        value: v.into(),
        label: v.to_uppercase(),
        description: None,
    };
    AskItem::new(Elicitation {
        rpc_id: serde_json::json!(1),
        tool_call_id: None,
        child: None,
        message: "pick".into(),
        fields: vec![
            crate::acp::ElicitField {
                key: "question_0".into(),
                title: None,
                description: None,
                kind: ElicitKind::Select(vec![choice("a"), choice("b")]),
                custom_key: Some("question_0_custom".into()),
            },
            crate::acp::ElicitField {
                key: "question_1".into(),
                title: None,
                description: None,
                kind: ElicitKind::MultiSelect(vec![choice("x"), choice("y")]),
                custom_key: None,
            },
        ],
    })
}

#[test]
fn tab_clamps_and_answered_tracks_picks_and_text() {
    let mut a = ask_item();
    let mut place = AskPlace::default();
    assert_eq!(place.active_field(&a), 0);
    place.go_to(1);
    assert_eq!(place.active_field(&a), 1);
    place.go_to(9); // a stale place never points off the end of the form
    assert_eq!(place.active_field(&a), 1);

    assert!(!a.field_answered(0) && !a.field_answered(1));
    a.toggle(1, 0);
    assert!(a.field_answered(1));
    a.set_custom(0, "  ".into()); // blank text isn't an answer
    assert!(!a.field_answered(0));
    a.set_custom(0, "mine".into());
    assert!(a.field_answered(0));
}

fn settled(skip: Option<bool>, pick: bool) -> Option<String> {
    let mut chat = Chat::default();
    chat.busy = true;
    chat.apply(AcpEvent::Elicitation(ask_item().req));
    if let Some(ChatItem::Ask(a)) = chat.items.last_mut() {
        assert_eq!(a.outcome_words(), None, "an open form has no outcome");
        if pick {
            a.toggle(0, 0);
        }
    }
    match skip {
        Some(skip) => chat.answer_ask(chat.items.len() - 1, skip),
        None => chat.cancel_turn(),
    }
    match chat.items.last() {
        Some(ChatItem::Ask(a)) => a.outcome_words(),
        _ => panic!("the form is gone"),
    }
}

#[test]
fn a_settled_form_counts_only_answers_that_were_sent() {
    assert_eq!(settled(Some(false), true).as_deref(), Some("1 answer"));
    assert_eq!(settled(Some(false), false).as_deref(), Some("Skipped"));
    // Picked, then skipped or stopped: nothing reached the agent.
    assert_eq!(settled(Some(true), true).as_deref(), Some("Skipped"));
    assert_eq!(settled(None, true).as_deref(), Some("Cancelled"));
}

#[test]
fn answered_counts_only_the_questions_given_an_answer() {
    let mut a = ask_item();
    assert_eq!(a.answered(), 0);
    a.toggle(1, 0);
    assert_eq!(a.answered(), 1);
    a.set_custom(0, "  ".into()); // blank text isn't an answer
    assert_eq!(a.answered(), 1);
    a.set_custom(0, "mine".into());
    assert_eq!(a.answered(), 2);
}

#[test]
fn single_select_replaces_multi_select_toggles() {
    let mut a = ask_item();
    a.toggle(0, 0);
    a.toggle(0, 1);
    assert_eq!(a.picked[0], vec![1]); // replaced, not accumulated
    a.toggle(1, 0);
    a.toggle(1, 1);
    assert_eq!(a.picked[1], vec![0, 1]);
    a.toggle(1, 0); // toggling an on choice turns it off
    assert_eq!(a.picked[1], vec![1]);
}

/// The card's forward button: enabled by *this* question carrying an
/// answer, and reading Send only on the last one.
#[test]
fn forward_needs_this_question_answered_and_ends_on_the_last() {
    let mut a = ask_item();
    assert!(!a.field_answered(0), "nothing picked yet, so Next refuses");
    assert!(!a.is_last(0));
    a.toggle(0, 0);
    assert!(a.field_answered(0));
    // Question one being answered says nothing about question two.
    assert!(!a.field_answered(1));
    assert!(a.is_last(1), "the second of two is where Send appears");
}

#[test]
fn skipping_drops_the_answer_and_walks_on() {
    let mut a = ask_item();
    a.toggle(0, 0);
    a.set_custom(0, "mine".into());
    // Not stepped over: a half-typed line left behind would be sent.
    assert!(!a.skip_field(0), "there is a question after this one");
    assert!(!a.field_answered(0));
    assert_eq!(a.custom[0], "");
    // The last question has nowhere to walk to, so skipping it settles the
    // form instead.
    assert!(a.skip_field(1));
}

#[test]
fn a_tab_jumped_back_to_still_holds_its_answer() {
    let mut a = ask_item();
    let mut place = AskPlace::default();
    a.toggle(0, 1);
    place.go_to(1);
    place.move_cursor(&a, 1, 1);
    a.toggle(1, 0);
    place.go_to(0);
    assert_eq!(a.picked[0], vec![1], "the earlier pick survived the trip");
    assert_eq!(
        place.cursor_row(&a, 0),
        Some(AskRow::Choice(0)),
        "and the keyboard starts at the top of it"
    );
}

#[test]
fn the_cursor_walks_the_choices_and_the_typed_answer_as_one_list() {
    let a = ask_item();
    // Two choices and an "Other" box.
    assert_eq!(a.row_count(0), 3);
    assert_eq!(a.row(0, 2), Some(AskRow::Custom));
    assert_eq!(a.row(0, 3), None, "a number nobody offered names nothing");
    // The second field has no "Other" box, so it is choices alone.
    assert_eq!(a.row_count(1), 2);
    assert_eq!(a.row(1, 2), None);

    let mut place = AskPlace::default();
    assert_eq!(place.cursor_row(&a, 0), Some(AskRow::Choice(0)));
    place.move_cursor(&a, 0, 1);
    assert_eq!(place.cursor_row(&a, 0), Some(AskRow::Choice(1)));
    place.move_cursor(&a, 0, 1);
    assert_eq!(place.cursor_row(&a, 0), Some(AskRow::Custom));
    place.move_cursor(&a, 0, 1);
    assert_eq!(place.cursor_row(&a, 0), Some(AskRow::Choice(0)), "it wraps");
    place.move_cursor(&a, 0, -1);
    assert_eq!(place.cursor_row(&a, 0), Some(AskRow::Custom), "both ways");
    // A cursor left past the end of a shorter question (on row 2 of the
    // first) lands on its last row rather than on nothing.
    assert_eq!(place.cursor_row(&a, 1), Some(AskRow::Choice(1)));
}

#[test]
fn answers_use_wire_values_and_skip_empty_fields() {
    let mut a = ask_item();
    a.toggle(0, 1);
    assert_eq!(
        a.answers(),
        vec![("question_0".to_string(), ElicitValue::Text("b".into()))],
    );
    a.toggle(1, 0);
    assert_eq!(
        a.answers()[1],
        (
            "question_1".to_string(),
            ElicitValue::List(vec!["x".into()])
        ),
    );
    // The summary is the *labels*, not the wire values.
    assert_eq!(a.summary(), "B, X");
}

#[test]
fn typed_text_answers_under_the_custom_key_and_clears_the_pick() {
    let mut a = ask_item();
    a.toggle(0, 0);
    a.set_custom(0, "  something else  ".into());
    assert!(a.picked[0].is_empty());
    assert_eq!(
        a.answers(),
        vec![(
            "question_0_custom".to_string(),
            ElicitValue::Text("something else".into())
        )],
    );
    assert_eq!(a.summary(), "something else");
    // …and picking again drops the text, so the two never both apply.
    a.toggle(0, 0);
    assert_eq!(a.custom[0], "");
    assert_eq!(
        a.answers(),
        vec![("question_0".into(), ElicitValue::Text("a".into()))]
    );
}

#[test]
fn quick_form_is_one_single_select_only() {
    let a = ask_item();
    assert!(!a.is_quick()); // two questions
    assert!(!a.has_answer());
    let mut one = AskItem::new(Elicitation {
        fields: vec![a.req.fields[0].clone()],
        ..a.req.clone()
    });
    assert!(one.is_quick());
    one.toggle(0, 0);
    assert!(one.has_answer());
}

#[test]
fn a_parked_question_reads_as_awaiting_the_user() {
    let mut chat = Chat::default();
    chat.apply(AcpEvent::Elicitation(ask_item().req));
    assert!(chat.awaiting_permission());
    assert_eq!(chat.pending_asks().len(), 1);
    // Answering settles the card and empties the sticky bar.
    chat.answer_ask(0, false);
    assert!(!chat.awaiting_permission());
    assert!(chat.pending_asks().is_empty());
}

/// A chat wired to a request channel, with the drain end returned so a test
/// can read back what `reapply_prefs` sent to the adapter.
/// `submit` is the one rule both front ends route through, so the refusals
/// matter as much as the send: each one is a way a prompt could be silently
/// lost or double-counted if a front end reimplemented the guard.
#[test]
fn submit_sends_a_prompt_and_opens_a_turn() {
    let (mut chat, _rx) = chat_with_tx();

    assert!(chat.submit("  build it  ", &[]));
    assert!(chat.busy, "a sent prompt opens a turn");
    assert!(matches!(
        recv(&mut chat),
        Ok(AcpRequest::Prompt { text, .. }) if text == "build it"
    ));
    assert!(matches!(chat.items.last(), Some(ChatItem::User(u)) if u.text == "build it"));
}

#[test]
fn submit_refuses_and_records_nothing() {
    let (mut chat, _rx) = chat_with_tx();

    // Blank with no attachments.
    assert!(!chat.submit("   ", &[]));
    // A turn already in flight.
    chat.busy = true;
    assert!(!chat.submit("second", &[]));
    chat.busy = false;
    // No live channel.
    chat.tx = None;
    assert!(!chat.submit("third", &[]));

    assert!(
        chat.items.is_empty(),
        "a refused prompt leaves no transcript"
    );
    assert!(!chat.busy);
    assert!(recv(&mut chat).is_err());
}

/// The blocker is what a front end draws on Send, so it has to name the
/// *same* refusals `submit` acts on. Answering "Empty" while `submit`
/// refused for a dead channel is a Send that looks fixable by typing.
#[test]
fn the_blocker_names_every_refusal_submit_makes() {
    let (mut chat, _rx) = chat_with_tx();

    assert_eq!(chat.submit_blocker("   ", &[]), Some(SubmitBlock::Empty));
    assert_eq!(chat.submit_blocker("go", &[]), None);

    // A path that is not there reads back as unreadable, which is the
    // state the tray marks in the danger tint.
    let unreadable = StagedAttachment::inspect(
        PathBuf::from("/tmp/onehand-no-such-file.png"),
        crate::attachment::AttachmentSource::Picker,
    );
    assert_eq!(
        chat.submit_blocker("go", std::slice::from_ref(&unreadable)),
        Some(SubmitBlock::UnreadableAttachment(
            "onehand-no-such-file.png".to_string()
        )),
        "the file is named, so the tray does not have to be searched"
    );

    // A turn in flight outranks the prompt's own problems: Stop is the
    // only thing the user can do about it.
    chat.busy = true;
    assert_eq!(chat.submit_blocker("   ", &[]), Some(SubmitBlock::Busy));
    chat.busy = false;

    chat.tx = None;
    assert_eq!(
        chat.submit_blocker("go", &[]),
        Some(SubmitBlock::NotConnected)
    );
}

/// Only a prompt this app sent is counted. An adapter can deliver user
/// chunks of its own mid-turn, and each lands in the transcript as a user
/// row; counting those as prompts is how a run nobody touched was reported
/// as taken over by hand.
#[test]
fn a_user_chunk_from_the_agent_is_not_a_prompt_sent() {
    let (mut chat, _rx) = chat_with_tx();
    assert_eq!(chat.prompts_sent, 0);
    assert!(chat.submit("first", &[]));
    assert_eq!(chat.prompts_sent, 1);
    chat.apply(AcpEvent::AgentChunk {
        text: "working".into(),
        message: None,
    });
    chat.apply(AcpEvent::UserChunk("echoed by the adapter".into()));
    assert_eq!(
        chat.items
            .iter()
            .filter(|item| matches!(item, ChatItem::User(_)))
            .count(),
        2,
        "the transcript shows it"
    );
    assert_eq!(chat.prompts_sent, 1, "but nobody sent it");
}

/// The queue is for the one blocker that time fixes. Everything else is
/// still a refusal, or a prompt would sit waiting for a turn to end and
/// then be refused all over again, silently.
#[test]
fn only_a_running_turn_queues() {
    let (mut chat, _rx) = chat_with_tx();
    assert!(!chat.queue("idle", &[]), "nothing is in the way");

    chat.busy = true;
    assert!(!chat.queue("   ", &[]), "an empty prompt is still empty");
    let unreadable = StagedAttachment::inspect(
        PathBuf::from("/tmp/onehand-no-such-file.png"),
        crate::attachment::AttachmentSource::Picker,
    );
    assert!(!chat.queue("go", std::slice::from_ref(&unreadable)));
    assert!(chat.queued.is_none());

    assert!(chat.queue("first", &[]));
    assert!(
        chat.queue("second", &[]),
        "the later prompt is the one meant"
    );
    assert_eq!(chat.unqueue().map(|q| q.text).as_deref(), Some("second"));
}

fn chat_with(items: Vec<ChatItem>) -> Chat {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/tmp/p"),
        "Claude Code".to_string(),
        None,
        None,
    );
    chat.items = items;
    chat
}

fn agent(source: &str) -> ChatItem {
    ChatItem::Agent(Md::parse(source))
}

/// A short answer goes whole and unmarked: an ellipsis in front of a
/// complete reply is the notification claiming something was cut off.
#[test]
fn a_short_answer_is_carried_whole() {
    let chat = chat_with(vec![agent("  Done — the test passes now.  ")]);
    assert_eq!(
        chat.answer_tail(200).as_deref(),
        Some("Done — the test passes now.")
    );
}

/// The point of the whole thing: an answer opens by restating the problem
/// and closes by saying what was done, so the end is the half worth sending.
#[test]
fn a_long_answer_is_carried_from_its_end() {
    // The closing paragraph is most of what the excerpt can hold, so its
    // break is inside the search window and the excerpt starts on it.
    let last = "So the fix is one line in the parser, and a test now covers it.";
    let source = format!("{}\n\n{last}", "x".repeat(400));
    let tail = chat_with(vec![agent(&source)]).answer_tail(80).unwrap();
    assert_eq!(tail, format!("…{last}"));
}

/// A boundary hunted far enough would throw away most of what was asked
/// for, so past a quarter of the excerpt the cut simply stands. One
/// unbroken run that long is a URL or a blob, and starting inside one costs
/// nothing worth the rest of the answer.
#[test]
fn a_distant_boundary_is_not_worth_the_text_it_would_cost() {
    let source = format!("{}\n\nend", "y".repeat(300));
    let tail = chat_with(vec![agent(&source)]).answer_tail(100).unwrap();
    assert!(tail.starts_with("…y"), "got {tail:?}");
    assert!(tail.ends_with("end"));
    // Still about the length that was asked for, rather than three letters.
    assert!(
        tail.chars().count() > 90,
        "got {} chars",
        tail.chars().count()
    );
}

/// In prose the cut almost always lands inside a word, and the space after
/// it is a character or two away — so the common case is an excerpt that
/// opens on a whole word for almost no cost.
#[test]
fn an_excerpt_does_not_open_in_the_middle_of_a_word() {
    let source = "the quick brown fox jumps over the lazy dog and keeps on going";
    // 20 characters back from the end lands on the "d" of "dog"; the space
    // one character later is what the excerpt actually starts after.
    let tail = chat_with(vec![agent(source)]).answer_tail(20).unwrap();
    assert_eq!(tail, "…and keeps on going");
    assert!(source.ends_with(tail.trim_start_matches('…')));
}

/// A turn can end on a tool call or be cancelled before the agent says
/// anything. Inventing a sentence for that is worse than the headline alone.
#[test]
fn a_turn_with_no_prose_has_no_tail() {
    assert_eq!(chat_with(vec![]).answer_tail(100), None);
    assert_eq!(chat_with(vec![agent("   \n  ")]).answer_tail(100), None);
    assert_eq!(
        chat_with(vec![ChatItem::User(UserMsg::text("hi"))]).answer_tail(100),
        None
    );
}

/// **The turn, not the transcript.** A turn that ran a tool and said
/// nothing must not reach back past the prompt that started it and announce
/// the *previous* turn's closing paragraph as this one's result -- a wrong
/// answer in the shape of a right one, which the reader has no way to catch.
#[test]
fn a_silent_turn_does_not_borrow_the_last_one_s_summary() {
    let chat = chat_with(vec![
        ChatItem::User(UserMsg::text("first ask")),
        agent("All done — the parser is fixed."),
        ChatItem::User(UserMsg::text("second ask")),
        ChatItem::notice("a tool ran"),
    ]);
    assert_eq!(chat.answer_tail(200), None);
}

/// The *last* answer of the turn, not the first: a turn that spoke, ran a
/// tool and spoke again ends on the second one, and that is the summary.
#[test]
fn the_last_answer_of_the_turn_is_the_one_that_is_carried() {
    let chat = chat_with(vec![
        ChatItem::User(UserMsg::text("go")),
        agent("Let me look at the parser."),
        ChatItem::notice("a tool ran"),
        agent("Fixed it."),
    ]);
    assert_eq!(chat.answer_tail(200).as_deref(), Some("Fixed it."));
}

/// Cutting by bytes would split a multi-byte character and produce an
/// excerpt that is not text at all. Every boundary here is a character.
#[test]
fn a_tail_is_cut_by_characters_and_not_by_bytes() {
    let source = "Đã sửa xong phần phân tích cú pháp của trình biên dịch nhé";
    let tail = chat_with(vec![agent(source)]).answer_tail(10).unwrap();
    assert!(tail.ends_with("nhé"), "got {tail:?}");
    assert!(source.ends_with(tail.trim_start_matches('…')));
}

/// The level, the plan and the config options are one question to anything
/// describing them from outside. The level leads and takes the reserved id;
/// the plan follows where the agent has one; the agent's own modes are not
/// offered.
#[test]
fn selectors_list_the_level_the_plan_and_the_config_groups() {
    let mut chat = Chat::default();
    chat.modes = vec![Mode {
        id: "default".into(),
        name: "Default".into(),
    }];
    chat.config_options = vec![ConfigOption {
        id: "effort".into(),
        name: "Effort".into(),
        category: None,
        current: None,
        choices: vec![ConfigChoice {
            value: "high".into(),
            name: "High".into(),
            description: None,
        }],
    }];
    let ids = |chat: &Chat| {
        chat.selectors()
            .into_iter()
            .map(|s| s.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&chat), [PERMISSIONS_SELECTOR, "effort"]);
    chat.set_native(Some(&crate::config::Preset::ClaudeCode.info().native));
    assert_eq!(ids(&chat), [PERMISSIONS_SELECTOR, PLAN_SELECTOR, "effort"]);
    let level = &chat.selectors()[0];
    assert_eq!(level.current.as_deref(), Some("manual"));
    assert_eq!(level.choices.len(), 4);
}

/// Choosing a level sets it, the plan switches it, and a config group goes
/// down its own path.
#[test]
fn choosing_sends_the_request_the_picker_belongs_to() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    chat.tx = Some(tx);
    chat.config_options = vec![ConfigOption {
        id: "effort".into(),
        name: "Effort".into(),
        category: None,
        current: None,
        choices: vec![ConfigChoice {
            value: "high".into(),
            name: "High".into(),
            description: None,
        }],
    }];

    assert_eq!(
        chat.choose(PERMISSIONS_SELECTOR, 3).as_deref(),
        Some("Permissions → Bypass")
    );
    assert_eq!(chat.permissions(), crate::chat::Permissions::Bypass);

    assert_eq!(
        chat.choose("effort", 0).as_deref(),
        Some("Effort → High"),
        "the sentence is read from the picker, not from what the caller thought it chose"
    );
    assert!(matches!(
        recv(&mut chat),
        Ok(AcpRequest::SetConfigOption { config_id, value }) if config_id == "effort" && value == "high"
    ));
    assert_eq!(chat.config_options[0].current.as_deref(), Some("high"));
}

/// What the agent offers is live, so a button sitting in a chat can point at
/// something that has moved. Guessing at the nearest one would change a
/// model nobody asked for, quietly -- and send nothing to say it had.
#[test]
fn choosing_something_that_is_not_there_changes_nothing() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    chat.tx = Some(tx);
    chat.modes = vec![Mode {
        id: "plan".into(),
        name: "Plan".into(),
    }];

    assert_eq!(chat.choose(PERMISSIONS_SELECTOR, 9), None, "no such choice");
    assert_eq!(chat.choose("model", 0), None, "no such group");
    assert_eq!(chat.current_mode, None);
    assert!(recv(&mut chat).is_err(), "nothing may reach the adapter");
}

/// Until the handshake lands there is no agent to be doing anything, so
/// that is what the status says -- ahead of every other answer it could
/// give. A resumed conversation puts its archive on screen the moment it is
/// picked, which is several seconds before anything can be sent to it.
#[test]
fn connecting_outranks_everything_the_status_could_say() {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/tmp/p"),
        "Claude Code".to_string(),
        None,
        None,
    );
    assert_eq!(
        chat.link,
        Link::Connecting,
        "a fresh chat has no adapter yet"
    );
    assert_eq!(
        chat.activity_status().as_deref(),
        Some("Connecting to Claude Code…")
    );

    // Even mid-turn: a turn cannot be in flight down a channel that is not
    // up yet, and saying "Working…" there is the pane claiming otherwise.
    chat.busy = true;
    assert_eq!(
        chat.activity_status().as_deref(),
        Some("Connecting to Claude Code…")
    );

    chat.link = Link::Connected;
    assert_eq!(chat.activity_status().as_deref(), Some("Working…"));
    assert_eq!(chat.turn_activity(), Some(TurnActivity::Working));
    // A step in hand is named by its own row: a kind to mark, no words.
    chat.items.push(ChatItem::Tool(ToolItem::new(ToolCall {
        id: "t".into(),
        title: "cargo build".into(),
        description: None,
        kind: crate::acp::ToolKind::Execute,
        status: ToolStatus::Pending,
        content: Vec::new(),
    })));
    assert_eq!(chat.turn_activity(), Some(TurnActivity::InStep));
    assert_eq!(chat.activity_status(), None);
    chat.items.clear();
    chat.busy = false;
    assert_eq!(
        chat.activity_status(),
        None,
        "connected and idle says nothing"
    );
}

/// A parked question asks for an answer, not an approval; with both parked,
/// the approval is the one named.
#[test]
fn a_question_waits_for_an_answer_and_a_permission_for_approval() {
    let mut chat = Chat::default();
    chat.link = Link::Connected;
    chat.busy = true;
    chat.items.push(ChatItem::Ask(ask_item()));
    assert_eq!(
        chat.activity_status().as_deref(),
        Some("Waiting for your answer…")
    );

    chat.items.push(ChatItem::Permission(PermItem {
        req: permission("cargo test"),
        resolved: None,
        asker: None,
    }));
    assert_eq!(
        chat.activity_status().as_deref(),
        Some("Waiting for your approval…")
    );
}

use crate::acp::PermissionOption;

fn permission(title: &str) -> PermissionRequest {
    PermissionRequest {
        rpc_id: serde_json::Value::from(7),
        tool_call_id: None,
        kind: crate::acp::ToolKind::Execute,
        child: None,
        locations: Vec::new(),
        title: title.into(),
        options: vec![
            PermissionOption {
                id: "allow-1".into(),
                name: "Allow once".into(),
                kind: "allow_once".into(),
            },
            PermissionOption {
                id: "reject-1".into(),
                name: "Deny".into(),
                kind: "reject_once".into(),
            },
        ],
    }
}

/// A tool call announced ahead of its permission, as an adapter does.
fn pending_call(id: &str, title: &str) -> AcpEvent {
    AcpEvent::ToolCall(ToolCall {
        id: id.into(),
        title: title.into(),
        description: None,
        kind: crate::acp::ToolKind::Execute,
        status: ToolStatus::Pending,
        content: vec![],
    })
}

/// The card shows the newest card's command, which is the permission's.
fn parked_command(chat: &Chat) -> &str {
    let Some(ChatItem::Permission(p)) = chat.items.last() else {
        panic!("a permission card is last")
    };
    p.command()
}

/// One adapter puts the command in the request's own title and another a
/// generic label; the call the request names carries the command either way.
#[test]
fn permission_takes_the_title_of_the_call_it_names() {
    let mut chat = Chat::default();
    chat.apply(pending_call(
        "call-1",
        "curl -sI https://example.com | head -1",
    ));
    let mut req = permission("Run command");
    req.tool_call_id = Some("call-1".into());
    chat.apply(AcpEvent::Permission(req));
    assert_eq!(
        parked_command(&chat),
        "curl -sI https://example.com | head -1"
    );
}

#[test]
fn permission_without_a_known_call_keeps_its_own_title() {
    let mut chat = Chat::default();
    let mut req = permission("Run command");
    req.tool_call_id = Some("never-seen".into());
    chat.apply(AcpEvent::Permission(req));
    assert_eq!(parked_command(&chat), "Run command");

    // A known call with a blank title does not blank the card.
    let mut chat = Chat::default();
    chat.apply(pending_call("call-2", "  "));
    let mut req = permission("Run command");
    req.tool_call_id = Some("call-2".into());
    chat.apply(AcpEvent::Permission(req));
    assert_eq!(parked_command(&chat), "Run command");
}

/// All four halves of a resume have to land. Each one that does not is a
/// silent loss: the transcript, the user's own title, the selector state
/// the adapter will *not* rebuild, and the date the rail shows.
#[test]
fn resuming_adopts_transcript_title_prefs_and_date() {
    let mut chat = Chat::default();
    chat.resume_from(ConversationSnapshot {
        session_id: "sess-9".into(),
        title: Some("Ship the parser".into()),
        updated: 1_700_000_000,
        prefs: Prefs {
            plan: true,
            config: vec![ConfigPick {
                id: "effort".into(),
                value: "high".into(),
            }],
            ..Prefs::default()
        },
        items: Vec::new(),
        written: 0,
        complete: true,
        rewrite: false,
        ..Default::default()
    });

    assert_eq!(chat.session_id.as_deref(), Some("sess-9"));
    assert_eq!(chat.custom_title.as_deref(), Some("Ship the parser"));
    assert!(chat.plan(), "the plan resumes");
    assert_eq!(
        chat.pending_config,
        vec![("effort".to_string(), "high".to_string())]
    );
    // The rail dates a resumed session from its last real turn, not from
    // the moment it was reopened.
    assert_eq!(chat.last_activity, Some(1_700_000_000));
    assert!(chat.replay_pending(), "a resume arms the replay window");
}

/// Cancelling must resolve parked permissions *before* it cancels: ACP
/// leaves a `session/request_permission` dangling otherwise, and the card
/// keeps buttons whose click would answer a request nobody is waiting on.
#[test]
fn cancelling_resolves_parked_permissions_first() {
    let (mut chat, _rx) = chat_with_tx();
    chat.busy = true;
    chat.items.push(ChatItem::Permission(PermItem {
        req: permission("rm -rf build"),
        resolved: None,
        asker: None,
    }));

    chat.cancel_turn();

    assert!(
        matches!(
            recv(&mut chat),
            Ok(AcpRequest::PermissionResponse {
                option_id: None,
                ..
            })
        ),
        "the parked permission is answered before the cancel"
    );
    assert!(matches!(recv(&mut chat), Ok(AcpRequest::Cancel)));
    assert!(!chat.awaiting_permission());
}

/// Answering has to reach the adapter *and* mark the card. Losing either
/// half is how a turn ends up parked forever with live-looking buttons.
#[test]
fn answering_a_permission_replies_and_records_the_choice() {
    let (mut chat, _rx) = chat_with_tx();
    chat.items.push(ChatItem::Permission(PermItem {
        req: permission("rm -rf build"),
        resolved: None,
        asker: None,
    }));

    chat.answer_permission(0, "allow-1");

    assert!(matches!(
        recv(&mut chat),
        Ok(AcpRequest::PermissionResponse { option_id: Some(id), .. }) if id == "allow-1"
    ));
    // The card records the *name*, the wire carries the id.
    assert!(matches!(
        chat.items.first(),
        Some(ChatItem::Permission(p)) if p.resolved.as_deref() == Some("Allow once")
    ));
    assert!(!chat.awaiting_permission());
}

/// **Copy hands back the whole command, fold or no fold.** It is offered on
/// a collapsed block precisely so a long script can be read somewhere
/// else, and one that stopped where the block does would hand back
/// something that runs to a different end than the one being approved.
/// The lines come back in the agent's own order and wording -- tabs,
/// blank lines and non-ASCII included.
#[test]
fn copying_a_collapsed_command_takes_all_of_it() {
    let script = format!(
        "#!/bin/sh\n{}\techo 'đã xong ✓'\n",
        "printf 'x'\n".repeat(200)
    );
    let item = PermItem {
        req: permission(&script),
        resolved: None,
        asker: None,
    };

    assert_eq!(item.command(), script);

    let long_line = "A".repeat(2_000);
    let one = PermItem {
        req: permission(&long_line),
        resolved: None,
        asker: None,
    };
    assert_eq!(one.command(), long_line);
}

/// A second click on an answered card would echo an rpc id the adapter has
/// already resolved -- and after a restart, one it never issued at all.
#[test]
fn answering_twice_sends_only_once() {
    let (mut chat, _rx) = chat_with_tx();
    chat.items.push(ChatItem::Permission(PermItem {
        req: permission("rm -rf build"),
        resolved: None,
        asker: None,
    }));

    chat.answer_permission(0, "allow-1");
    chat.answer_permission(0, "reject-1");

    assert!(recv(&mut chat).is_ok());
    assert!(recv(&mut chat).is_err(), "the second click must not reply");
    assert!(matches!(
        chat.items.first(),
        Some(ChatItem::Permission(p)) if p.resolved.as_deref() == Some("Allow once")
    ));
}

fn chat_with_tx() -> (Chat, tokio::sync::mpsc::UnboundedReceiver<AcpRequest>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    chat.tx = Some(tx);
    chat.modes = vec![
        Mode {
            id: "default".into(),
            name: "Default".into(),
        },
        Mode {
            id: "plan".into(),
            name: "Plan".into(),
        },
    ];
    chat.current_mode = Some("default".into());
    chat.config_options = vec![
        ConfigOption {
            id: "effort".into(),
            name: "Effort".into(),
            category: None,
            current: Some("default".into()),
            choices: vec![
                crate::acp::ConfigChoice {
                    value: "default".into(),
                    name: "Default".into(),
                    description: None,
                },
                crate::acp::ConfigChoice {
                    value: "high".into(),
                    name: "High".into(),
                    description: None,
                },
            ],
        },
        ConfigOption {
            id: "model".into(),
            name: "Model".into(),
            category: None,
            current: Some("opus[1m]".into()),
            choices: vec![crate::acp::ConfigChoice {
                value: "opus".into(),
                name: "Opus".into(),
                description: None,
            }],
        },
    ];
    (chat, rx)
}

#[test]
fn resume_replays_effort_but_never_model() {
    let (mut chat, _rx) = chat_with_tx();
    chat.arm_prefs(vec![
        ("effort".into(), "high".into()),
        // The archive recorded the picker alias; on resume the option's
        // current is the verbatim live id — a naive diff would re-push
        // it, which is exactly what we must NOT do.
        ("model".into(), "opus".into()),
    ]);
    chat.reapply_prefs();

    let mut sent = Vec::new();
    while let Ok(req) = recv(&mut chat) {
        sent.push(req);
    }
    // Effort replayed; model deliberately absent.
    assert!(sent.iter().any(|r| matches!(
        r,
        AcpRequest::SetConfigOption { config_id, value } if config_id == "effort" && value == "high"
    )));
    assert!(!sent.iter().any(
        |r| matches!(r, AcpRequest::SetConfigOption { config_id, .. } if config_id == "model")
    ));
    // Optimistic UI: the effort selector reflects the restored pick at once.
    assert_eq!(chat.config_options[0].current.as_deref(), Some("high"));
}

#[test]
fn resume_skips_values_already_current_or_no_longer_offered() {
    let (mut chat, _rx) = chat_with_tx();
    chat.arm_prefs(vec![
        ("effort".into(), "default".into()), // already current → skip
        ("phantom".into(), "x".into()),      // option gone → skip
        ("effort".into(), "bogus".into()),   // value not offered → skip
    ]);
    // Only the last write per id survives the arm list; use a fresh arm for
    // the "not offered" case to keep the assertion unambiguous.
    chat.pending_config = vec![("effort".into(), "bogus".into())];
    chat.reapply_prefs();
    assert!(recv(&mut chat).is_err()); // nothing sent
}

#[test]
fn fresh_session_fallback_drops_armed_prefs_unused() {
    let (mut chat, _rx) = chat_with_tx();
    chat.arm_prefs(vec![("effort".into(), "high".into())]);
    // A `session/new` fallback: resumed=false must not replay anything.
    chat.apply(AcpEvent::Connected {
        tx: chat.tx.clone().unwrap(),
        resumed: false,
        forkable: false,
    });
    assert!(recv(&mut chat).is_err());
    assert!(chat.pending_config.is_empty());
}

/// The three states have to be distinguishable, because the rail draws a
/// different thing for each: nothing while connecting, nothing once live,
/// and a danger dot once lost. Reading `tx.is_none()` instead would make
/// "coming up" and "died" the same answer.
#[test]
fn link_separates_coming_up_from_gone() {
    let (mut chat, _rx) = chat_with_tx();
    // `chat_with_tx` hands the channel over directly, so the reducer has
    // not seen a handshake yet.
    assert_eq!(chat.link, Link::Connecting);
    assert!(chat.tx.is_some(), "a channel alone must not mean connected");

    chat.apply(AcpEvent::Connected {
        tx: chat.tx.clone().unwrap(),
        resumed: false,
        forkable: false,
    });
    assert_eq!(chat.link, Link::Connected);

    chat.apply(AcpEvent::Disconnected("adapter exited".into()));
    assert_eq!(chat.link, Link::Lost);
    assert!(chat.tx.is_none());
    assert!(!chat.busy, "a lost adapter cannot still be mid-turn");
}

/// Advertising modes or commands is bookkeeping, not conversation. A view
/// that rebuilt its run layout for these would rebuild it several times
/// during a handshake, before there is anything to lay out.
#[test]
fn session_metadata_does_not_touch_the_transcript() {
    let (mut chat, _rx) = chat_with_tx();
    let before = chat.revision();

    let outcome = chat.apply(AcpEvent::ModeChanged("plan".into()));

    assert!(!outcome.transcript_changed);
    assert_eq!(chat.revision(), before, "nothing rendered moved");
}

/// The case a count of items cannot see. Two chunks of one answer leave the
/// transcript exactly one item long both times, while what that item *says*
/// is different -- so anything cached against a length would go on showing
/// the first chunk.
#[test]
fn streaming_into_one_block_still_counts_as_a_change() {
    let (mut chat, _rx) = chat_with_tx();
    chat.apply(AcpEvent::AgentChunk {
        text: "half ".into(),
        message: None,
    });
    let (after_first, len) = (chat.revision(), chat.items.len());

    let outcome = chat.apply(AcpEvent::AgentChunk {
        text: "an answer".into(),
        message: None,
    });

    assert!(outcome.transcript_changed);
    assert_eq!(chat.items.len(), len, "still one answer block");
    assert_ne!(chat.revision(), after_first, "and it is not the same block");
}

/// The reducer says the turn settled, rather than every caller matching on
/// the event a second time to find out.
/// A turn ending settles the steps it left in flight.
///
/// Nothing more arrives for a call the adapter never finished -- a
/// cancelled turn is the ordinary way that happens -- so a step left
/// running stays that way for the rest of the conversation, and everything
/// downstream reads it as live.
#[test]
fn a_turn_ending_settles_what_it_left_running() {
    let running = || {
        let mut chat = Chat::new(
            1,
            std::path::PathBuf::from("/tmp/p"),
            "a".into(),
            None,
            None,
        );
        chat.busy = true;
        chat.items.push(ChatItem::Tool(ToolItem::new(ToolCall {
            id: "slow".into(),
            title: "cargo build".into(),
            description: None,
            kind: crate::acp::ToolKind::Execute,
            status: ToolStatus::InProgress,
            content: Vec::new(),
        })));
        chat
    };
    let mut chat = running();
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    let ChatItem::Tool(tool) = &chat.items[0] else {
        panic!("the step is still there");
    };
    // Failed and not completed: what is known is that it never reported
    // finishing, and a card claiming a write went through is the one
    // reading a transcript cannot recover from.
    assert_eq!(tool.call.status, ToolStatus::Failed);
    assert!(
        tool.elapsed_secs.is_some(),
        "it stopped, so it has a length"
    );

    // Cancelled, it was stopped: nothing went wrong, somebody decided, and
    // the turn says so once.
    let mut chat = running();
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "cancelled".into(),
    });
    let ChatItem::Tool(tool) = &chat.items[0] else {
        panic!("the step is still there");
    };
    assert_eq!(tool.call.status, ToolStatus::Stopped);
    assert!(tool.elapsed_secs.is_some());
    let stopped = chat
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                ChatItem::Notice {
                    level: NoticeLevel::Stopped,
                    ..
                }
            )
        })
        .count();
    assert_eq!(stopped, 1);
    assert!(!chat.failed(), "a stop is not a failure");
}

/// **A lost adapter settles what it left running**, as a turn's end does:
/// nothing more will arrive for those calls, and a card left spinning was saved
/// that way and read as live for the rest of the conversation. A terminal it
/// was streaming died with it and is folded into its card.
#[test]
fn a_lost_adapter_settles_what_it_left_running() {
    for lost in [true, false] {
        let mut chat = Chat::new(
            1,
            std::path::PathBuf::from("/tmp/p"),
            "a".into(),
            None,
            None,
        );
        chat.busy = true;
        chat.items.push(ChatItem::Tool(ToolItem::new(ToolCall {
            id: "slow".into(),
            title: "cargo build".into(),
            description: None,
            kind: crate::acp::ToolKind::Execute,
            status: ToolStatus::InProgress,
            content: vec![ToolContent::Terminal("term-1".into())],
        })));
        chat.apply(AcpEvent::TerminalOutput {
            terminal_id: "term-1".into(),
            chunk: "Compiling".into(),
        });

        if lost {
            chat.apply(AcpEvent::Disconnected("adapter exited".into()));
        } else {
            chat.stream_ended();
        }

        let ChatItem::Tool(tool) = &chat.items[0] else {
            panic!("the step is still there");
        };
        assert_eq!(tool.call.status, ToolStatus::Failed, "lost: {lost}");
        assert!(chat.terminals.is_empty(), "lost: {lost}");
        assert!(
            matches!(&tool.call.content[0], ToolContent::Text(t) if t.starts_with("Compiling")),
            "lost: {lost}"
        );
    }
}

/// A prompt beyond the ones a run sent, or one waiting behind the turn, is
/// somebody else driving the session.
#[test]
fn a_prompt_beyond_the_ones_sent_is_somebody_elses() {
    let (mut chat, _rx) = chat_with_tx();
    assert!(!chat.prompted_beyond(0));
    assert!(chat.submit("the run's", &[]));
    assert!(!chat.prompted_beyond(1));
    assert!(chat.prompted_beyond(0));
    chat.busy = true;
    assert!(chat.queue("a person's, queued behind the turn", &[]));
    assert!(chat.prompted_beyond(1));
}

/// Whether the last turn was cancelled is kept, so something driving the
/// session can tell a Stop from a turn that finished.
#[test]
fn a_cancelled_turn_is_told_from_a_finished_one() {
    let (mut chat, _rx) = chat_with_tx();
    assert!(!chat.cancelled);
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "cancelled".into(),
    });
    assert!(chat.cancelled);
    assert!(chat.submit("next", &[]));
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    assert!(!chat.cancelled);

    // A Stop the adapter answers with an error still ends a turn as
    // "end_turn"; the cancel asked for is what counts, until the next prompt.
    chat.busy = true;
    chat.cancel_turn();
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    assert!(chat.cancelled);
    assert!(chat.submit("again", &[]));
    assert!(!chat.cancelled);
}

#[test]
fn the_turn_ending_is_reported_once() {
    let (mut chat, _rx) = chat_with_tx();
    assert!(
        !chat
            .apply(AcpEvent::AgentChunk {
                text: "working".into(),
                message: None,
            })
            .turn_ended
    );

    let outcome = chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });

    assert!(outcome.turn_ended);
    assert!(outcome.transcript_changed, "the turn's card settles too");
    assert!(!chat.busy);
}

/// The reducer reports the *moment* a session starts waiting on the user,
/// which is not a question the transcript can answer.
///
/// `awaiting_permission` stays true for as long as the card is unanswered,
/// so a caller reading it would say "waiting" again on every chunk that
/// arrived afterwards -- and something that says a session is blocked, out
/// loud and outside the window, must say it once per ask.
#[test]
fn an_ask_is_reported_once_and_says_which_kind_it_was() {
    let (mut chat, _rx) = chat_with_tx();
    assert!(chat
        .apply(AcpEvent::AgentChunk {
            text: "working".into(),
            message: None,
        })
        .asked_user
        .is_none());

    let parked = chat.apply(AcpEvent::Permission(permission("Run cargo test")));
    assert_eq!(parked.asked_user, Some(UserAsk::Permission));

    // The card is still up, so the transcript still reads as waiting --
    // and the next event must not announce it a second time.
    let after = chat.apply(AcpEvent::AgentChunk {
        text: "still here".into(),
        message: None,
    });
    assert!(chat.awaiting_permission());
    assert!(after.asked_user.is_none());

    let asked = chat.apply(AcpEvent::Elicitation(ask_item().req));
    assert_eq!(asked.asked_user, Some(UserAsk::Question));
}

/// The two asks are named apart. Both stop the turn dead and draw the same
/// mark, so the sentence is the only thing that says which one is waiting --
/// and telling someone an agent wants "approval" when it asked them a
/// question sends them looking for a button that is not there.
#[test]
fn each_ask_names_itself_and_the_agent() {
    assert_eq!(
        UserAsk::Permission.headline("Claude Code"),
        "Claude Code is waiting for your approval"
    );
    assert_eq!(
        UserAsk::Question.headline("Claude Code"),
        "Claude Code has a question for you"
    );
}

#[test]
fn a_turn_that_said_nothing_answers_nothing_rather_than_the_turn_before() {
    let mut chat = Chat::default();
    chat.items.push(ChatItem::User(UserMsg::text("plan it")));
    chat.items.push(ChatItem::Agent(Md::parse("the plan")));
    let from = chat.items.len();
    chat.items
        .push(ChatItem::User(UserMsg::text("now change it")));
    chat.items.push(ChatItem::notice("a tool ran"));
    assert_eq!(chat.answer_since(from), "");
    chat.items.push(ChatItem::Agent(Md::parse("changed")));
    assert_eq!(chat.answer_since(from), "changed");
    assert_eq!(chat.answer_since(from + 10), "");
}

/// A turn's answer is what the agent said last, after the work between: the
/// words it said on its way, before a tool ran, are not the answer.
#[test]
fn a_turn_s_answer_is_what_it_said_after_its_last_work() {
    let mut chat = Chat::default();
    chat.items.push(ChatItem::User(UserMsg::text("plan it")));
    let from = chat.items.len();
    chat.items
        .push(ChatItem::Agent(Md::parse("Reading the three tests first.")));
    chat.items.push(ChatItem::notice("a tool ran"));
    chat.items.push(ChatItem::Agent(Md::parse("The plan:")));
    chat.items
        .push(ChatItem::Agent(Md::parse("1. Wait for the event.")));
    assert_eq!(
        chat.answer_since(from),
        "The plan:\n\n1. Wait for the event."
    );
    // Work after the last words leaves them the answer.
    chat.items.push(ChatItem::notice("another tool ran"));
    assert_eq!(
        chat.answer_since(from),
        "The plan:\n\n1. Wait for the event."
    );
    assert_eq!(chat.answer_since(from + 10), "");
}

/// The moment an agent says which modes it offers is reported, so the app can
/// keep the list for starts that ask before the agent comes up again.
#[test]
fn the_modes_an_agent_offers_are_reported_when_it_says_them() {
    let (mut chat, _rx) = chat_with_tx();
    assert!(
        !chat
            .apply(AcpEvent::AgentChunk {
                text: "hi".into(),
                message: None,
            })
            .offer_changed
    );
    let offered = chat.apply(AcpEvent::Modes {
        current: Some("default".into()),
        available: vec![crate::acp::Mode {
            id: "default".into(),
            name: "Default".into(),
        }],
    });
    assert!(offered.offer_changed);
    assert_eq!(chat.modes[0].id, "default");
}

/// Config options are the other half of what an agent offers: a planner
/// waiting on `offer_changed` must see it for them too, not only for modes.
#[test]
fn config_options_change_the_offer() {
    let (mut chat, _rx) = chat_with_tx();
    let outcome = chat.apply(AcpEvent::ConfigOptions(vec![ConfigOption {
        id: "effort".into(),
        name: "Effort".into(),
        category: None,
        current: Some("default".into()),
        choices: vec![ConfigChoice {
            value: "default".into(),
            name: "Default".into(),
            description: None,
        }],
    }]));
    assert!(outcome.offer_changed);
}

/// A prompt answered with an error leaves the session failed until the next
/// prompt goes out; an error outside a turn says nothing about one.
#[test]
fn a_turn_that_ends_on_an_error_marks_the_chat_failed() {
    let (mut chat, _rx) = chat_with_tx();
    chat.apply(AcpEvent::Error {
        text: "not now".into(),
        detail: None,
    });
    assert!(!chat.failed(), "no turn was running");
    assert!(chat.submit("go", &[]));
    chat.apply(AcpEvent::Error {
        text: "rate limited".into(),
        detail: None,
    });
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    assert!(chat.failed());
    assert_eq!(chat.resend_text(), Some("go"));
    assert!(chat.submit("again", &[]));
    assert_eq!(
        chat.resend_text(),
        None,
        "nothing to resend while nothing failed"
    );
    assert!(!chat.failed(), "a new turn clears it");
}

/// **A turn the agent cut short is a failed turn**, said in words: a refusal
/// or a limit reached ended it without the work, and read as a normal end a
/// run went on to judge work that was never done.
#[test]
fn a_turn_cut_short_by_the_agent_is_failed() {
    for stop in ["refusal", "max_tokens", "max_turn_requests"] {
        let (mut chat, _rx) = chat_with_tx();
        assert!(chat.submit("go", &[]));
        chat.apply(AcpEvent::TurnEnded {
            stop_reason: stop.into(),
        });
        assert!(chat.failed(), "{stop}");
        assert!(
            chat.failure().is_some_and(|text| !text.contains(stop)),
            "{stop}"
        );
        let cut = match stop {
            "refusal" => CutShort::Refused,
            "max_tokens" => CutShort::OutputLimit,
            _ => CutShort::RequestLimit,
        };
        assert!(
            matches!(
                chat.items.last(),
                Some(ChatItem::Notice { level: NoticeLevel::CutShort(said), .. }) if *said == cut
            ),
            "{stop}"
        );
    }
    let (mut chat, _rx) = chat_with_tx();
    assert!(chat.submit("go", &[]));
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    assert!(!chat.failed());
}

/// A failed turn is the transcript's to say, not a flag the chat happens to
/// hold: a restart and a relaunch rebuild the chat from what was written, and
/// the session is still failed there, until a prompt goes out again. Only
/// trying again answers a failure; restarting the agent does not.
#[test]
fn a_failed_turn_outlives_a_restart_until_a_prompt_goes_out() {
    let (mut chat, _rx) = chat_with_tx();
    chat.session_id = Some("s-1".into());
    assert!(chat.submit("go", &[]));
    chat.apply(AcpEvent::Error {
        text: "The turn failed: rate limited".into(),
        detail: None,
    });
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    assert!(chat.failed());

    let snapshot = chat.take_snapshot().expect("there is a conversation");
    let mut next = Chat::new(
        2,
        PathBuf::from("/r"),
        "Claude".into(),
        Some(PathBuf::from("/store")),
        None,
    );
    next.resume_from(snapshot);
    assert!(next.failed(), "the restart did not answer it");
    assert_eq!(
        next.resend_text(),
        Some("go"),
        "and it can still be sent again"
    );

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    next.tx = Some(tx);
    assert!(next.submit("again", &[]));
    assert!(!next.failed(), "a prompt going out answers it");
}

/// An agent replaying the conversation on a resume replays what was said, never
/// what onehand said about it, so a replay that wins over the file must still
/// carry the failure the conversation ended on.
#[test]
fn a_failed_turn_survives_a_replay_that_replaces_the_file() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::new(
        1,
        PathBuf::from("/r"),
        "Claude".into(),
        Some(PathBuf::from("/store")),
        None,
    );
    chat.resume_from(ConversationSnapshot {
        session_id: "sid-1".into(),
        title: None,
        updated: 1,
        prefs: Prefs::default(),
        items: vec![
            ChatItem::User(UserMsg::text("go".to_string())),
            ChatItem::failure("The turn failed: rate limited", NoticeLevel::Failed, None),
        ],
        written: 2,
        complete: true,
        rewrite: false,
        ..Default::default()
    });
    assert!(chat.failed());
    chat.apply(AcpEvent::UserChunk("go".into()));
    chat.apply(AcpEvent::AgentChunk {
        text: "half an answer".into(),
        message: None,
    });
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: true,
        forkable: false,
    });

    assert!(chat.history.is_empty(), "the replay won");
    assert!(chat.failed(), "and the failure came with it");
}

/// Only a prompt the person sends answers a failure. A user message the agent
/// delivers itself (a replay re-reading the conversation, an adapter echoing
/// one mid-turn) went out long ago, so it leaves the failure standing, and so
/// does a replay still under way.
#[test]
fn a_message_the_agent_delivers_does_not_answer_a_failure() {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/r"),
        "Claude".into(),
        Some(PathBuf::from("/store")),
        None,
    );
    chat.resume_from(ConversationSnapshot {
        session_id: "sid-1".into(),
        title: None,
        updated: 1,
        prefs: Prefs::default(),
        items: vec![
            ChatItem::User(UserMsg::text("go".to_string())),
            ChatItem::failure("The turn failed: rate limited", NoticeLevel::Failed, None),
        ],
        written: 2,
        complete: true,
        rewrite: false,
        ..Default::default()
    });
    chat.apply(AcpEvent::UserChunk("go".into()));
    assert!(
        chat.failed(),
        "a replay under way still stands on the failure"
    );
}

/// Some adapters answer a cancel with an error; the turn was stopped, not
/// failed, so the rail must not offer to send it again.
#[test]
fn a_stopped_turn_answered_with_an_error_is_not_failed() {
    let (mut chat, _rx) = chat_with_tx();
    assert!(chat.submit("go", &[]));
    chat.cancel_turn();
    chat.apply(AcpEvent::Error {
        text: "cancelled by client".into(),
        detail: None,
    });
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    assert!(!chat.failed());
}

/// The adapter's interruption marker is a notice rather than a prompt the
/// person never typed.
#[test]
fn an_interruption_marker_is_a_notice_and_not_a_prompt() {
    let mut chat = Chat::default();
    chat.apply(AcpEvent::Interrupted);
    chat.apply(AcpEvent::UserChunk("read the whole project".into()));
    assert!(matches!(
        chat.items.as_slice(),
        [ChatItem::Notice { text, level: NoticeLevel::Stopped, .. }, ChatItem::User(u)]
            if text == "Stopped" && u.text == "read the whole project"
    ));
}

/// An adapter that says it was interrupted, before or after it ends the turn
/// as cancelled, leaves one *Stopped* in the turn, not two.
#[test]
fn a_stop_is_said_once() {
    for marker_first in [true, false] {
        let (mut chat, _rx) = chat_with_tx();
        assert!(chat.submit("go", &[]));
        if marker_first {
            chat.apply(AcpEvent::Interrupted);
        }
        chat.apply(AcpEvent::TurnEnded {
            stop_reason: "cancelled".into(),
        });
        if !marker_first {
            chat.apply(AcpEvent::Interrupted);
        }
        let said = chat
            .items
            .iter()
            .filter(|item| {
                matches!(
                    item,
                    ChatItem::Notice {
                        level: NoticeLevel::Stopped,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(said, 1, "marker first: {marker_first}");
    }
}

/// What a lead and a run are told a cut-short turn failed on names what
/// stopped it, not only what that means.
#[test]
fn a_cut_short_turn_is_told_by_what_stopped_it() {
    for (stop, cut) in [
        ("refusal", CutShort::Refused),
        ("max_tokens", CutShort::OutputLimit),
        ("max_turn_requests", CutShort::RequestLimit),
    ] {
        let (mut chat, _rx) = chat_with_tx();
        assert!(chat.submit("go", &[]));
        chat.apply(AcpEvent::TurnEnded {
            stop_reason: stop.into(),
        });
        assert_eq!(chat.failure(), Some(cut.title()), "{stop}");
    }
}

/// A cancelled subagent's running steps were stopped, as the turn's are; one
/// that failed fails them.
#[test]
fn a_cancelled_subagent_stops_its_steps() {
    use crate::acp::SubagentEnd;
    for (end, status) in [
        (SubagentEnd::Cancelled, ToolStatus::Stopped),
        (SubagentEnd::Failed, ToolStatus::Failed),
    ] {
        let (mut chat, _rx) = chat_with_tx();
        assert!(chat.submit("go", &[]));
        chat.apply(AcpEvent::SubagentSpawned {
            id: "c1".into(),
            name: "Explore".into(),
            task: "look around".into(),
        });
        chat.apply(AcpEvent::InChild {
            child: "c1".into(),
            event: Box::new(AcpEvent::ToolCall(ToolCall {
                id: "c1-1".into(),
                title: "cargo test".into(),
                description: None,
                kind: crate::acp::ToolKind::Execute,
                status: ToolStatus::InProgress,
                content: Vec::new(),
            })),
        });
        chat.apply(AcpEvent::SubagentEnded {
            id: "c1".into(),
            end,
        });
        let card = chat
            .items
            .iter()
            .find_map(|item| match item {
                ChatItem::Subagent(card) => Some(card),
                _ => None,
            })
            .expect("the card");
        assert!(
            matches!(&card.items[..], [ChatItem::Tool(t)] if t.call.status == status),
            "{status:?}"
        );
    }
}

/// A fence of the other kind inside a code block is code, not the block's end,
/// so the closing paragraph is still the whole block.
#[test]
fn the_closing_paragraph_keeps_a_block_whole_across_another_fence() {
    let md = "Intro.\n\n```\n~~~\n\nstill code\n```";
    assert_eq!(
        super::turn::last_paragraph(md),
        "```\n~~~\n\nstill code\n```"
    );
}

/// A thought live when the adapter dies is over, so it stops reading as
/// running and closes like any finished one.
#[test]
fn a_thought_cut_off_by_a_disconnect_is_finished() {
    let mut chat = Chat::default();
    chat.apply(AcpEvent::ThoughtChunk("weighing it".into()));
    chat.apply(AcpEvent::Disconnected("gone".into()));
    let Some(ChatItem::Thought(th)) = chat.items.first() else {
        panic!("the thought is gone");
    };
    assert!(!th.is_running());
}

#[test]
fn a_refused_pick_goes_back_to_what_the_agent_last_confirmed() {
    let mut chat = Chat::default();
    let effort = |current: &str| ConfigOption {
        id: "effort".into(),
        name: "Effort".into(),
        category: None,
        current: Some(current.into()),
        choices: ["low", "high"]
            .into_iter()
            .map(|value| ConfigChoice {
                value: value.into(),
                name: value.into(),
                description: None,
            })
            .collect(),
    };
    chat.apply(AcpEvent::ConfigOptions(vec![effort("low")]));
    chat.set_config_option("effort", "high");
    assert_eq!(chat.config_options[0].current.as_deref(), Some("high"));
    let outcome = chat.apply(AcpEvent::PickRefused {
        group: "effort".into(),
        why: "not on this plan".into(),
    });
    assert_eq!(chat.config_options[0].current.as_deref(), Some("low"));
    assert_eq!(outcome.pick_refused.as_deref(), Some("not on this plan"));

    chat.apply(AcpEvent::ModeChanged("default".into()));
    chat.set_mode("plan");
    chat.apply(AcpEvent::PickConfirmed {
        group: MODE_SELECTOR.into(),
        value: "plan".into(),
    });
    chat.set_mode("auto");
    chat.apply(AcpEvent::PickRefused {
        group: MODE_SELECTOR.into(),
        why: "no".into(),
    });
    assert_eq!(
        chat.current_mode.as_deref(),
        Some("plan"),
        "the last confirmed"
    );
}

/// Two picks in flight: the older one's refusal is superseded by the newer
/// one, so it neither puts back what is shown nor is said; the newest's is.
#[test]
fn an_older_refused_pick_leaves_a_newer_one_shown() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    chat.apply(AcpEvent::ModeChanged("default".into()));
    let refused = |chat: &mut Chat| {
        chat.apply(AcpEvent::PickRefused {
            group: MODE_SELECTOR.into(),
            why: "no".into(),
        })
        .pick_refused
    };

    chat.set_mode("plan");
    chat.set_mode("auto");
    assert_eq!(refused(&mut chat), None, "superseded, so not said");
    assert_eq!(chat.current_mode.as_deref(), Some("auto"));
    chat.apply(AcpEvent::PickConfirmed {
        group: MODE_SELECTOR.into(),
        value: "auto".into(),
    });
    assert_eq!(chat.current_mode.as_deref(), Some("auto"));

    chat.set_mode("plan");
    chat.set_mode("bypass");
    chat.apply(AcpEvent::PickConfirmed {
        group: MODE_SELECTOR.into(),
        value: "plan".into(),
    });
    assert_eq!(
        refused(&mut chat).as_deref(),
        Some("no"),
        "the newest is said"
    );
    assert_eq!(
        chat.current_mode.as_deref(),
        Some("plan"),
        "and goes back to what the agent last confirmed"
    );
}

/// `in_force` reads the mode and each config option straight off what the
/// session is holding now.
#[test]
fn in_force_reads_the_mode_and_each_option() {
    let (chat, _rx) = chat_with_tx();
    let in_force = chat.in_force();
    assert_eq!(in_force.mode.as_deref(), Some("default"));
    assert_eq!(
        in_force.options.get("effort").map(String::as_str),
        Some("default")
    );
}

/// A config option's `current` can be an alias the choices never listed
/// (`chat_with_tx`'s model is `opus[1m]` against the single choice `opus`):
/// left out rather than reported as a value nothing offers.
#[test]
fn in_force_skips_values_not_among_choices() {
    let (chat, _rx) = chat_with_tx();
    assert_eq!(chat.config_options[1].id, "model");
    assert_eq!(chat.config_options[1].current.as_deref(), Some("opus[1m]"));
    let in_force = chat.in_force();
    assert!(!in_force.options.contains_key("model"));
}

/// `held` keeps every option's value as the agent reports it, the alias
/// `in_force` leaves out included.
#[test]
fn held_keeps_aliases_in_force_leaves_out() {
    let (chat, _rx) = chat_with_tx();
    let held = chat.held();
    assert_eq!(held.mode.as_deref(), Some("default"));
    assert_eq!(
        held.options.get("model").map(String::as_str),
        Some("opus[1m]")
    );
    assert_eq!(
        held.options.get("effort").map(String::as_str),
        Some("default")
    );
}

/// Whether a pick is still unanswered: true once sent, false once the agent
/// confirms or refuses it.
#[test]
fn picks_waiting_until_the_agent_answers() {
    let (mut chat, _rx) = chat_with_tx();
    assert!(!chat.picks_waiting());

    chat.pick(&Pick::Mode("plan".into()));
    assert!(chat.picks_waiting());
    chat.apply(AcpEvent::PickConfirmed {
        group: MODE_SELECTOR.into(),
        value: "plan".into(),
    });
    assert!(!chat.picks_waiting());

    chat.pick(&Pick::Option {
        id: "effort".into(),
        value: "high".into(),
    });
    assert!(chat.picks_waiting());
    chat.apply(AcpEvent::PickRefused {
        group: "effort".into(),
        why: "no".into(),
    });
    assert!(!chat.picks_waiting());
}

#[test]
fn a_stream_that_ends_leaves_no_turn_running() {
    let mut chat = Chat::new(1, PathBuf::from("/tmp/p"), "a".into(), None, None);
    chat.busy = true;
    chat.link = Link::Connected;
    chat.stream_ended();
    assert!(!chat.busy);
    assert_eq!(chat.link, Link::Lost);
    chat.stream_ended();
    assert_eq!(chat.link, Link::Lost, "a second end changes nothing");
}

#[test]
fn a_stream_that_ends_after_disconnected_changes_nothing() {
    let mut chat = Chat::new(1, PathBuf::from("/tmp/p"), "a".into(), None, None);
    chat.apply(AcpEvent::Disconnected("gone".into()));
    let seen = |chat: &Chat| {
        (
            chat.items.len(),
            chat.busy,
            chat.link,
            chat.tx.is_none(),
            chat.revision(),
        )
    };
    let before = seen(&chat);
    chat.stream_ended();
    assert_eq!(seen(&chat), before);
}

/// Taking the host's line back from under what came after it moves those
/// items up, which renumbers the transcript; taken back from the end, it
/// moves nothing.
#[test]
fn a_host_line_taken_back_from_under_others_renumbers() {
    let mut chat = Chat::default();
    chat.say_host_wait("Sending the code".into());
    let before = chat.numbering();
    chat.unsay_host_wait();
    assert_eq!(chat.numbering(), before, "from the end, nothing moves");

    chat.say_host_wait("Sending the code".into());
    chat.items.push(ChatItem::notice("after it".to_string()));
    chat.unsay_host_wait();
    assert_ne!(chat.numbering(), before);
    assert_eq!(notices(&chat), ["after it"]);
}

fn notices(chat: &Chat) -> Vec<String> {
    chat.items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Notice { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// An agent that is not logged in is said so once, in the words that fix it,
/// not again as the turn's failure.
#[test]
fn a_login_required_turn_is_said_once_as_the_hint() {
    let mut chat = Chat::default();
    chat.login_hint = Some(
        "Codex is not logged in. Run codex login in a terminal, then restart the agent".into(),
    );
    chat.busy = true;
    chat.apply(AcpEvent::LoginRequired { advice: None });
    chat.apply(AcpEvent::Error {
        text: "The turn failed: Authentication required".into(),
        detail: None,
    });
    assert_eq!(notices(&chat), [chat.login_hint.clone().unwrap()]);
    // Still the turn's failure, said in other words: it can be sent again
    // once logged in, and the rail marks it as any failed turn.
    assert!(chat.failed(), "the turn failed");
}

#[test]
fn a_login_required_start_is_said_once_and_the_link_is_lost() {
    let mut chat = Chat::default();
    chat.login_hint = Some("hint".into());
    chat.apply(AcpEvent::LoginRequired { advice: None });
    chat.apply(AcpEvent::Disconnected(
        "Could not start a session: Authentication required".into(),
    ));
    assert_eq!(chat.link, Link::Lost);
    assert_eq!(notices(&chat), ["hint"]);
}

/// A chat whose spec set no hint still says what happened.
#[test]
fn a_login_without_a_hint_names_the_agent() {
    let mut chat = Chat::new(1, PathBuf::from("/tmp/p"), "Gemini".to_string(), None, None);
    chat.apply(AcpEvent::LoginRequired { advice: None });
    chat.apply(AcpEvent::Disconnected(
        "Could not start a session: Authentication required".into(),
    ));
    assert_eq!(notices(&chat), ["Gemini needs you to log in"]);
}

/// A declared agent that says how it is logged in is told so in its words.
#[test]
fn a_declared_agent_is_told_how_to_log_in_in_its_own_words() {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/tmp/p"),
        "OpenCode".to_string(),
        None,
        None,
    );
    chat.apply(AcpEvent::LoginRequired {
        advice: Some("Run opencode auth login in the terminal".into()),
    });
    chat.apply(AcpEvent::Disconnected(
        "Could not start a session: Authentication required".into(),
    ));
    assert_eq!(
        notices(&chat),
        ["OpenCode is not logged in. Run opencode auth login in the terminal"]
    );
}

/// A built-in agent's own words carry its account, which the agent's do not.
#[test]
fn a_built_in_agent_keeps_its_own_login_words() {
    let mut chat = Chat::default();
    chat.login_hint = Some("Codex is not logged in. Run codex login in a terminal".into());
    chat.apply(AcpEvent::LoginRequired {
        advice: Some("other".into()),
    });
    chat.apply(AcpEvent::Disconnected("gone".into()));
    assert_eq!(
        notices(&chat),
        ["Codex is not logged in. Run codex login in a terminal"]
    );
}

#[test]
fn a_call_announced_twice_is_one_card() {
    let mut chat = Chat::default();
    let call = |status, title: &str| {
        AcpEvent::ToolCall(ToolCall {
            id: "t1".into(),
            title: title.into(),
            description: None,
            kind: crate::acp::ToolKind::Other,
            status,
            content: vec![],
        })
    };
    chat.apply(call(ToolStatus::Pending, "ls"));
    chat.apply(call(ToolStatus::Completed, "ls -la"));
    let cards: Vec<_> = chat
        .items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Tool(t) => Some((t.call.title.as_str(), t.call.status)),
            _ => None,
        })
        .collect();
    assert_eq!(cards, [("ls -la", ToolStatus::Completed)]);
}

/// "Pick as many as you want, or none": moving on from an empty
/// multi-select answers it with an empty list, which a skip does not.
#[test]
fn an_empty_multi_select_moved_on_from_answers_none() {
    let mut a = ask_item();
    assert!(!a.may_advance(0), "a single-select still waits for a pick");
    assert!(a.may_advance(1), "a multi-select may move on with none");
    a.toggle(0, 0);
    assert!(!a.advance(0));
    assert!(!a.field_answered(1));
    assert!(a.advance(1), "the last question settles the form");
    assert!(a.field_answered(1));
    assert_eq!(
        a.answers()[1],
        ("question_1".to_string(), ElicitValue::List(Vec::new())),
    );
    assert_eq!(a.summary(), "A, None");

    // Skipping it takes the answer back.
    a.skip_field(1);
    assert!(!a.field_answered(1));
    assert_eq!(a.answers().len(), 1);
}

#[test]
fn a_form_answered_only_with_none_counts_one_answer() {
    let mut chat = Chat::default();
    chat.busy = true;
    chat.apply(AcpEvent::Elicitation(ask_item().req));
    let idx = chat.items.len() - 1;
    if let Some(ChatItem::Ask(a)) = chat.items.last_mut() {
        a.skip_field(0);
        assert!(!a.has_answer());
        assert!(a.advance(1));
        assert!(a.has_answer(), "none is an answer worth sending");
    }
    chat.answer_ask(idx, false);
    match chat.items.last() {
        Some(ChatItem::Ask(a)) => {
            assert_eq!(a.outcome_words().as_deref(), Some("1 answer"));
            assert_eq!(a.resolved.as_deref(), Some("None"));
        }
        _ => panic!("the form is gone"),
    }
}

/// Claude's adapter drops the spawning call but still sends bare updates for
/// its id: those draw nothing, while an update with a title still does.
#[test]
fn an_update_with_nothing_to_read_for_an_unknown_id_draws_no_card() {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/tmp/p"),
        "Claude Code".to_string(),
        None,
        None,
    );
    let update = |title: Option<&str>| {
        AcpEvent::ToolUpdate(crate::acp::ToolCallUpdate {
            id: "toolu_1".into(),
            title: title.map(String::from),
            description: None,
            status: Some(ToolStatus::InProgress),
            content: None,
        })
    };
    chat.apply(update(None));
    chat.apply(update(Some("")));
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: String::new(),
    });
    assert!(chat.items.is_empty());

    chat.apply(update(Some("Run it")));
    assert!(matches!(&chat.items[..], [ChatItem::Tool(t)] if t.call.title == "Run it"));
}

/// A fork names the agent message it cuts after, so a block merged from
/// several chunks answers for the latest of them, and a chunk that names
/// none takes nothing away.
#[test]
fn a_merged_answer_keeps_its_latest_id() {
    let mut chat = Chat::default();
    chat.push_user("go".into(), Vec::new(), crate::chat::store::now_secs());
    let chunk = |text: &str, message: Option<&str>| AcpEvent::AgentChunk {
        text: text.into(),
        message: message.map(String::from),
    };
    chat.apply(chunk("a", Some("m1")));
    chat.apply(chunk("b", Some("m2")));
    chat.apply(chunk("c", None));
    let [ChatItem::User(_), ChatItem::Agent(md)] = chat.items.as_slice() else {
        panic!("one prompt and one answer block");
    };
    assert_eq!(md.source, "abc");
    assert_eq!(md.message.as_deref(), Some("m2"));
}

/// One rule for "a person prompted since the lead's last": what was sent,
/// not what waits in the queue.
/// The oldest card is the one a worker's row says it waits on.
#[test]
fn the_waiting_line_names_the_oldest_card() {
    let (mut chat, _rx) = chat_with_tx();
    assert_eq!(chat.waiting_line(), None);
    chat.items.push(ChatItem::Ask(ask_item()));
    chat.items.push(ChatItem::Permission(PermItem {
        req: permission("rm -rf build"),
        resolved: None,
        asker: Some("Explorer".into()),
    }));
    assert_eq!(chat.waiting_line().as_deref(), Some("asks: pick"));
    chat.items.remove(0);
    assert_eq!(
        chat.waiting_line().as_deref(),
        Some("Explorer asks permission: rm -rf build")
    );
}

/// A chat that has taken `Connected`, with the receiving end of its channel:
/// whatever a test sees there was sent to the agent.
fn connected_chat() -> (Chat, tokio::sync::mpsc::UnboundedReceiver<AcpRequest>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    told(&mut chat);
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    (chat, rx)
}

#[test]
fn echoed_prompt_is_a_user_message_and_a_busy_turn() {
    let (mut chat, _rx) = connected_chat();
    chat.apply(AcpEvent::Echo(AcpRequest::Prompt {
        text: "build it".into(),
        attachments: vec![],
    }));
    assert!(matches!(chat.items.last(), Some(ChatItem::User(u)) if u.text == "build it"));
    assert!(chat.busy);
    assert_eq!(chat.prompts_sent, 1);
    assert!(!chat.cancelled);
    assert!(recv(&mut chat).is_err(), "an echo is never sent");
}

#[test]
fn echoed_permission_answer_resolves_the_card_by_rpc_id() {
    let (mut chat, _rx) = connected_chat();
    chat.apply(AcpEvent::Permission(permission("run it")));
    chat.apply(AcpEvent::Echo(AcpRequest::PermissionResponse {
        rpc_id: serde_json::json!(7),
        option_id: Some("allow-1".into()),
    }));
    assert!(matches!(
        chat.items.last(),
        Some(ChatItem::Permission(p)) if p.resolved.as_deref() == Some("Allow once")
    ));
    assert!(chat.pending_permissions().is_empty());
    assert!(recv(&mut chat).is_err());
}

#[test]
fn echoed_question_answer_settles_the_card() {
    let ask = || {
        let (mut chat, rx) = connected_chat();
        chat.apply(AcpEvent::Elicitation(ask_item().req));
        (chat, rx)
    };
    let (mut chat, _rx) = ask();
    chat.apply(AcpEvent::Echo(AcpRequest::ElicitationResponse {
        rpc_id: serde_json::json!(1),
        outcome: ElicitOutcome::Decline,
    }));
    assert!(matches!(
        chat.items.last(),
        Some(ChatItem::Ask(a)) if a.resolved.as_deref() == Some("Skipped") && !a.accepted
    ));
    assert!(recv(&mut chat).is_err());

    let (mut chat, _rx) = ask();
    chat.apply(AcpEvent::Echo(AcpRequest::ElicitationResponse {
        rpc_id: serde_json::json!(1),
        outcome: ElicitOutcome::Accept(vec![]),
    }));
    assert!(matches!(
        chat.items.last(),
        Some(ChatItem::Ask(a)) if a.resolved.as_deref() == Some("Answered") && a.accepted
    ));
    assert!(recv(&mut chat).is_err());
}

#[test]
fn echoed_cancel_settles_parked_cards_without_sending() {
    let (mut chat, _rx) = connected_chat();
    chat.apply(AcpEvent::Permission(permission("run it")));
    chat.apply(AcpEvent::Echo(AcpRequest::Cancel));
    assert!(chat.cancelled);
    assert!(matches!(
        chat.items.last(),
        Some(ChatItem::Permission(p)) if p.resolved.as_deref() == Some("Cancelled")
    ));
    assert!(chat.pending_permissions().is_empty());
    assert!(chat.tx.is_some(), "the channel is still there to use");
    assert!(recv(&mut chat).is_err());
}

#[test]
fn echoed_picks_move_the_picker_without_sending_and_stops_change_nothing() {
    let (mut chat, _rx) = connected_chat();
    chat.config_options = vec![ConfigOption {
        id: "model".into(),
        name: "Model".into(),
        category: None,
        current: Some("a".into()),
        choices: vec![],
    }];
    chat.apply(AcpEvent::Echo(AcpRequest::SetMode("plan".into())));
    chat.apply(AcpEvent::Echo(AcpRequest::SetConfigOption {
        config_id: "model".into(),
        value: "x".into(),
    }));
    chat.apply(AcpEvent::Echo(AcpRequest::StopBackground {
        id: "t1".into(),
    }));
    assert_eq!(chat.current_mode.as_deref(), Some("plan"));
    assert_eq!(chat.config_options[0].current.as_deref(), Some("x"));
    assert!(!chat.picks_waiting());
    assert!(chat.items.is_empty());
    assert!(!chat.busy && !chat.cancelled);
    assert!(recv(&mut chat).is_err());
}

#[test]
fn echoed_permission_answer_for_an_unknown_rpc_id_changes_nothing() {
    let (mut chat, _rx) = connected_chat();
    chat.apply(AcpEvent::Permission(permission("run it")));
    chat.apply(AcpEvent::Echo(AcpRequest::PermissionResponse {
        rpc_id: serde_json::json!(99),
        option_id: Some("allow-1".into()),
    }));
    assert_eq!(chat.pending_permissions().len(), 1);
    assert!(recv(&mut chat).is_err());
}

#[test]
fn a_host_replay_sends_the_plans_mode_once_on_the_live_channel() {
    let mut chat = Chat::default();
    chat.set_native(Some(&crate::config::Preset::ClaudeCode.info().native));
    chat.set_plan(true);
    // What a host watch yields: the replay with no `Connected`, then the one
    // live `Connected` last.
    chat.apply(AcpEvent::Modes {
        current: Some("default".into()),
        available: vec![
            Mode {
                id: "default".into(),
                name: "Default".into(),
            },
            Mode {
                id: "plan".into(),
                name: "Plan".into(),
            },
        ],
    });
    chat.apply(AcpEvent::Echo(AcpRequest::Prompt {
        text: "go".into(),
        attachments: vec![],
    }));
    chat.apply(AcpEvent::Permission(permission("run it")));
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: true,
        forkable: false,
    });
    let mut sent = Vec::new();
    while let Ok(request) = recv(&mut chat) {
        sent.push(request);
    }
    assert!(
        matches!(sent.as_slice(), [AcpRequest::SetMode(m)] if m == "plan"),
        "{sent:?}"
    );
}

#[test]
fn a_notice_mid_turn_leaves_the_turn_running_and_failed_nothing() {
    let (mut chat, _rx) = connected_chat();
    assert!(chat.submit("look", &[]));
    chat.apply(AcpEvent::Notice("the prompt went without them".into()));
    assert!(chat.busy);
    assert!(matches!(
        chat.items.last(),
        Some(ChatItem::Notice { text, level: NoticeLevel::Info, .. })
            if text == "the prompt went without them"
    ));
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    assert!(!chat
        .items
        .iter()
        .any(|item| matches!(item, ChatItem::Notice { level, .. } if level.is_failure())));
}

#[test]
fn an_echoed_answer_reads_as_the_live_one_did() {
    let fills: [fn(&mut AskItem); 2] = [
        |a| {
            a.toggle(0, 1);
            a.toggle(1, 0);
            a.toggle(1, 1);
        },
        |a| {
            a.set_custom(0, "my own".into());
            // A multi-select passed with nothing picked: none is the answer.
            a.none[1] = true;
        },
    ];
    for fill in fills {
        let (mut live, _rx) = connected_chat();
        live.apply(AcpEvent::Elicitation(ask_item().req));
        let at = live.items.len() - 1;
        let Some(ChatItem::Ask(a)) = live.items.last_mut() else {
            panic!("no card");
        };
        fill(a);
        live.answer_ask(at, false);
        let Ok(AcpRequest::ElicitationResponse { rpc_id, outcome }) = recv(&mut live) else {
            panic!("no answer sent");
        };
        let resolved = |chat: &Chat| match chat.items.last() {
            Some(ChatItem::Ask(a)) => a.resolved.clone(),
            _ => None,
        };

        let (mut echoed, _rx) = connected_chat();
        echoed.apply(AcpEvent::Elicitation(ask_item().req));
        echoed.apply(AcpEvent::Echo(AcpRequest::ElicitationResponse {
            rpc_id,
            outcome,
        }));
        assert_eq!(resolved(&echoed), resolved(&live));
        assert_ne!(resolved(&echoed).as_deref(), Some("Answered"));
    }
}

#[test]
fn a_replayed_prompt_and_turn_end_keep_the_journal_s_times() {
    let (mut chat, _rx) = connected_chat();
    chat.apply(AcpEvent::At(1000));
    chat.apply(AcpEvent::Echo(AcpRequest::Prompt {
        text: "build it".into(),
        attachments: vec![],
    }));
    chat.apply(AcpEvent::At(1060));
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    let Some(ChatItem::User(user)) = chat.items.iter().find(|i| matches!(i, ChatItem::User(_)))
    else {
        panic!("no user item");
    };
    assert_eq!(user.sent_at, Some(1000));
    assert_eq!(user.completed_at, Some(1060));
    assert_eq!(chat.last_activity, Some(1060));
}

#[test]
fn a_prompt_typed_after_a_replay_is_stamped_now() {
    let (mut chat, _rx) = connected_chat();
    chat.apply(AcpEvent::At(1000));
    assert!(chat.submit("go on", &[]));
    let Some(ChatItem::User(user)) = chat.items.last() else {
        panic!("no user item");
    };
    assert!(user.sent_at.is_some_and(|at| at > 1000));
}

/// A host session read again from its journal starts from an empty chat: the
/// journal is the whole transcript, prompts included, so each item lands
/// once and each prompt counts once.
#[test]
fn a_journal_replay_into_an_empty_chat_holds_each_item_once() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::new(1, PathBuf::from("/srv/app"), "Claude".into(), None, None);
    chat.apply(AcpEvent::Echo(AcpRequest::Prompt {
        text: "go".into(),
        attachments: vec![],
    }));
    chat.apply(AcpEvent::AgentChunk {
        text: "done".into(),
        message: None,
    });
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    let users = chat
        .history
        .iter()
        .chain(&chat.items)
        .filter(|it| matches!(it, ChatItem::User(u) if u.text == "go"))
        .count();
    let agents = chat
        .history
        .iter()
        .chain(&chat.items)
        .filter(|it| matches!(it, ChatItem::Agent(_)))
        .count();
    assert_eq!((users, agents), (1, 1));
    assert_eq!(chat.prompts_sent, 1);
}

/// A new host session resuming an ended conversation that failed: whichever
/// copy wins, its replay or the adopted one, the failure is said once.
#[test]
fn a_resume_onto_a_failed_conversation_says_its_failure_once() {
    let failed = "The turn failed: rate limited";
    let adopted = || ConversationSnapshot {
        session_id: "sid-1".into(),
        title: None,
        updated: 1,
        prefs: Prefs::default(),
        items: vec![
            ChatItem::User(UserMsg::text("go".to_string())),
            ChatItem::Agent(Md::parse("half")),
            ChatItem::failure(failed, NoticeLevel::Failed, None),
        ],
        written: 3,
        complete: true,
        rewrite: false,
        ..Default::default()
    };
    // A replay that delivers all of it, and one that comes up short; each
    // with and without the failure said again on the way.
    for (replay, again) in [
        (vec!["go", "half"], false),
        (vec!["go"], false),
        (vec!["go", "half"], true),
        (vec!["go"], true),
    ] {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut chat = Chat::new(1, PathBuf::from("/srv/app"), "Claude".into(), None, None);
        chat.resume_from(adopted());
        for (n, text) in replay.iter().enumerate() {
            chat.apply(if n == 0 {
                AcpEvent::UserChunk((*text).into())
            } else {
                AcpEvent::AgentChunk {
                    text: (*text).into(),
                    message: None,
                }
            });
        }
        if again {
            chat.apply(AcpEvent::Error {
                text: failed.into(),
                detail: None,
            });
        }
        chat.apply(AcpEvent::Notice("resumed on the host".into()));
        chat.apply(AcpEvent::Connected {
            tx,
            resumed: true,
            forkable: false,
        });
        let failures = chat
            .history
            .iter()
            .chain(&chat.items)
            .filter(|it| matches!(it, ChatItem::Notice { text, .. } if text == failed))
            .count();
        assert_eq!(failures, 1, "replay {replay:?}, said again: {again}");
        assert!(chat.failed(), "replay {replay:?}, said again: {again}");
    }
}

/// A resume that fails the way the last one did says so again: the copy put
/// back holds the old line, and this resume's own is news, not a repeat.
#[test]
fn a_resume_that_fails_again_keeps_its_own_notice() {
    let said = "Loading the session failed: gone; starting a fresh one";
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::new(1, PathBuf::from("/r"), "Claude".into(), None, None);
    chat.resume_from(ConversationSnapshot {
        session_id: "sid-1".into(),
        title: None,
        updated: 1,
        prefs: Prefs::default(),
        items: vec![
            ChatItem::User(UserMsg::text("go".to_string())),
            ChatItem::Agent(Md::parse("done")),
            ChatItem::failure(said, NoticeLevel::Error, None),
        ],
        written: 3,
        complete: true,
        rewrite: false,
        ..Default::default()
    });
    chat.apply(AcpEvent::UserChunk("go".into()));
    chat.apply(AcpEvent::Error {
        text: said.into(),
        detail: None,
    });
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    assert_eq!(chat.history.len(), 3, "the copy is put back");
    let again = chat
        .items
        .iter()
        .filter(|it| matches!(it, ChatItem::Notice { text, .. } if text == said))
        .count();
    assert_eq!(again, 1, "and this resume's own line stays beside it");
}

/// The line saying a session waits on its host is taken back alone: a
/// notice after it, or one of the same words said otherwise, stays.
#[test]
fn the_host_wait_line_is_taken_back_alone() {
    let mut chat = Chat::new(1, PathBuf::from("/w"), "a".into(), None, None);
    chat.items.push(ChatItem::notice("earlier"));
    chat.say_host_wait("Waiting for 1 session on vps".into());
    chat.items.push(ChatItem::notice("after"));
    chat.unsay_host_wait();
    let said = |chat: &Chat| -> Vec<String> {
        chat.items
            .iter()
            .filter_map(|item| match item {
                ChatItem::Notice { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    assert_eq!(said(&chat), ["earlier", "after"]);
    // Once only, and never a line it did not put.
    chat.items
        .insert(1, ChatItem::notice("Waiting for 1 session on vps"));
    chat.unsay_host_wait();
    assert_eq!(said(&chat).len(), 3);
    // Moved from where it was put: left alone.
    chat.say_host_wait("Waiting".into());
    chat.items.insert(0, ChatItem::notice("first"));
    chat.unsay_host_wait();
    assert!(said(&chat).contains(&"Waiting".to_string()));
}

/// A link cut without a disconnect's words settles what it left running as
/// a disconnect does, but says nothing failed: a session out of reach of its
/// host is not a lost agent.
#[test]
fn a_cut_link_settles_without_saying_it_failed() {
    let (mut chat, _rx) = chat_with_tx();
    chat.busy = true;
    chat.apply(AcpEvent::ThoughtChunk("weighing it".into()));
    let items = chat.items.len();
    chat.link_cut();
    assert_eq!(chat.link, Link::Lost);
    assert!(chat.tx.is_none(), "nothing can be answered over it");
    assert!(!chat.busy);
    assert!(!chat.failed());
    assert_eq!(chat.items.len(), items, "nothing said");
    let Some(ChatItem::Thought(th)) = chat.items.first() else {
        panic!("the thought is gone");
    };
    assert!(!th.is_running());
}

/// A card a host answered by itself arrives with its answer: once both are
/// in, nothing waits, though the card on its own said it asked.
#[test]
fn a_card_with_its_answer_waits_on_nobody() {
    let (mut chat, _rx) = chat_with_tx();
    let req = ask_item().req;
    let rpc_id = req.rpc_id.clone();
    assert_eq!(
        chat.apply(AcpEvent::Elicitation(req)).asked_user,
        Some(UserAsk::Question)
    );
    assert!(chat.awaiting_permission());
    chat.apply(AcpEvent::Echo(AcpRequest::ElicitationResponse {
        rpc_id,
        outcome: crate::acp::ElicitOutcome::Decline,
    }));
    assert!(!chat.awaiting_permission());
}

/// The next request the chat queued for its agent, read off as its front
/// end would send it on the channel.
fn recv(chat: &mut Chat) -> Result<AcpRequest, ()> {
    match chat.outbox.is_empty() {
        true => Err(()),
        false => Ok(chat.outbox.remove(0)),
    }
}

/// The time now, told to a chat as its drive would before what it folds.
fn told(chat: &mut Chat) {
    chat.tell_time(crate::Now {
        secs: crate::chat::now_secs(),
        at: std::time::Instant::now(),
    });
}

#[test]
fn a_thought_under_a_second_has_no_duration() {
    let thought = |elapsed_secs, running: bool| Thought {
        md: Md::parse(""),
        started: running.then(std::time::Instant::now),
        elapsed_secs,
    };
    assert_eq!(thought(None, true).label(), "Thinking…");
    assert_eq!(thought(Some(0), false).label(), "Thought");
    assert_eq!(thought(Some(42), false).label(), "Thought for 42s");
    assert_eq!(thought(None, false).label(), "Thought");
}

#[test]
fn only_a_step_still_going_has_a_clock() {
    let step = |status, started: bool| {
        let mut item = ToolItem::new(ToolCall {
            id: "1".into(),
            title: "cargo test".into(),
            description: None,
            kind: crate::acp::ToolKind::Execute,
            status,
            content: Vec::new(),
        });
        item.started = started.then(std::time::Instant::now);
        item
    };
    assert_eq!(step(ToolStatus::Pending, true).running_secs(), Some(0));
    assert_eq!(step(ToolStatus::Completed, true).running_secs(), None);
    assert_eq!(step(ToolStatus::InProgress, false).running_secs(), None);
    assert_eq!(step(ToolStatus::InProgress, true).running_secs(), Some(0));
}

/// A chat with one prompt sent and a subagent `id` spawned in its turn, with
/// one step of its own.
fn with_subagent(id: &str, task: &str) -> Chat {
    let (mut chat, rx) = chat_with_tx();
    std::mem::forget(rx);
    told(&mut chat);
    assert!(chat.submit("go", &[]));
    chat.apply(AcpEvent::SubagentSpawned {
        id: id.into(),
        name: format!("Explore {id}"),
        task: task.into(),
    });
    chat.apply(AcpEvent::InChild {
        child: id.into(),
        event: Box::new(AcpEvent::ToolCall(ToolCall {
            id: format!("{id}-1"),
            title: "cargo test".into(),
            description: None,
            kind: crate::acp::ToolKind::Execute,
            status: ToolStatus::Completed,
            content: Vec::new(),
        })),
    });
    chat
}

/// A card's items have an address of their own, which reaches them wherever
/// the card is, and reaches nothing once the card is gone.
#[test]
fn a_cards_items_are_addressed_inside_it() {
    let chat = with_subagent("c1", "look around");
    let card = chat
        .items
        .iter()
        .find_map(|item| match item {
            ChatItem::Subagent(card) => Some(card),
            _ => None,
        })
        .expect("the card");
    let at = TranscriptItemId::InCard {
        card: card.key(),
        index: 0,
    };
    assert!(matches!(chat.item_at(at), Some(ChatItem::Tool(t)) if t.call.title == "cargo test"));
    assert!(chat.card(card.key()).is_some());
    let gone = TranscriptItemId::InCard { card: 7, index: 0 };
    assert!(chat.item_at(gone).is_none());
}

/// A card keeps the whole of what it was asked, its clock, and counts only
/// its tool steps.
#[test]
fn a_card_keeps_its_task_its_clock_and_its_steps() {
    let mut chat = with_subagent("c1", "Find the config loader.\nThen read how it is called.");
    let card = |chat: &Chat| {
        chat.items
            .iter()
            .find_map(|item| match item {
                ChatItem::Subagent(card) => {
                    Some((card.task.clone(), card.started, card.secs, card.steps()))
                }
                _ => None,
            })
            .expect("the card")
    };
    let (task, started, secs, steps) = card(&chat);
    assert_eq!(
        task.as_deref(),
        Some("Find the config loader.\nThen read how it is called.")
    );
    assert!(started.is_some());
    assert_eq!(secs, None, "still working");
    assert_eq!(steps, 1);
    told(&mut chat);
    chat.apply(AcpEvent::SubagentEnded {
        id: "c1".into(),
        end: crate::acp::SubagentEnd::Completed,
    });
    assert!(card(&chat).2.is_some(), "timed once it ends");
}

/// The turn's subagents stand by what they are doing, a waiting one first.
#[test]
fn the_turns_subagents_say_how_they_stand() {
    use crate::chat::model::Standing;
    let mut chat = with_subagent("c1", "one");
    chat.apply(AcpEvent::SubagentSpawned {
        id: "c2".into(),
        name: "Explore c2".into(),
        task: "two".into(),
    });
    chat.apply(AcpEvent::SubagentEnded {
        id: "c1".into(),
        end: crate::acp::SubagentEnd::Failed,
    });
    let stood: Vec<Standing> = chat.turn_subagents().iter().map(|(_, s)| *s).collect();
    assert_eq!(stood, [Standing::Failed, Standing::Running]);
    let keys: Vec<u64> = chat.turn_subagents().iter().map(|(k, _)| *k).collect();
    assert_eq!(chat.subagents_beside(keys[1]), keys);
    // A new prompt starts a turn of its own: its strip counts none yet.
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    assert!(chat.submit("again", &[]));
    assert!(chat.turn_subagents().is_empty());
    assert_eq!(
        chat.subagents_beside(keys[0]),
        keys,
        "an older turn's are its own"
    );
}

/// A card says how it stands in one word set, the strip's counts come from
/// core, and a card holding a nested one is asked of the model.
#[test]
fn a_card_is_worded_and_counted_by_core() {
    use crate::chat::model::Standing;
    let mut chat = with_subagent("c1", "one");
    chat.apply(AcpEvent::SubagentSpawned {
        id: "c2".into(),
        name: "Explore c2".into(),
        task: "two".into(),
    });
    chat.apply(AcpEvent::InChild {
        child: "c2".into(),
        event: Box::new(AcpEvent::SubagentSpawned {
            id: "c3".into(),
            name: "Nested".into(),
            task: "three".into(),
        }),
    });
    chat.apply(AcpEvent::SubagentEnded {
        id: "c1".into(),
        end: crate::acp::SubagentEnd::Cancelled,
    });
    let key = |id: &str| {
        chat.items
            .iter()
            .find_map(|item| match item {
                ChatItem::Subagent(card) if card.id == id => Some(card.key()),
                _ => None,
            })
            .expect("a card")
    };
    let (c1, c2) = (key("c1"), key("c2"));
    let card = chat.card(c1).expect("c1");
    assert_eq!(card.state_word(chat.standing(card)), "cancelled");
    let nested = chat
        .card(c2)
        .and_then(|card| {
            card.items.iter().find_map(|item| match item {
                ChatItem::Subagent(inner) => Some(inner.key()),
                _ => None,
            })
        })
        .expect("c3");
    assert!(chat.card_holds(c2, nested));
    assert!(!chat.card_holds(c1, nested));
    assert_eq!(
        chat.turn_subagent_counts(),
        [(Standing::Running, 1), (Standing::Stopped, 1)]
    );
}

/// Picks armed for a fresh session are set as it connects, the model
/// included: a fresh session has no transcript to read one from.
#[test]
fn start_picks_are_set_when_a_fresh_session_connects() {
    let (mut chat, _rx) = chat_with_tx();
    chat.arm_start_picks(vec![("effort".into(), "high".into())]);
    chat.apply(AcpEvent::Connected {
        tx: chat.tx.clone().unwrap(),
        resumed: false,
        forkable: false,
    });
    let mut sent = Vec::new();
    while let Ok(req) = recv(&mut chat) {
        sent.push(req);
    }
    assert!(sent.iter().any(|r| matches!(
        r,
        AcpRequest::SetConfigOption { config_id, value } if config_id == "effort" && value == "high"
    )));
}

/// What a session is set to is what a new conversation in it starts on: the
/// picks in force, or those armed while its agent never came up.
#[test]
fn a_sessions_settings_are_kept_for_the_next_conversation() {
    let (mut chat, _rx) = chat_with_tx();
    let effort = |chat: &Chat| {
        (chat.settings_kept().picks.into_iter())
            .find(|(group, _)| group == "effort")
            .map(|(_, value)| value)
    };
    chat.set_config_option("effort", "high");
    chat.set_plan(true);
    chat.set_permissions(crate::chat::Permissions::Auto);
    assert_eq!(effort(&chat).as_deref(), Some("high"));
    let kept = chat.settings_kept();
    assert!(kept.plan);
    assert_eq!(kept.permissions, crate::chat::Permissions::Auto);

    // Neither is lost while the agent is not up, nor to what it comes up on;
    // a group with no role is never one of them.
    let armed = vec![("effort".to_string(), "high".to_string())];
    let mut waiting = Chat::default();
    waiting.arm_start_picks(armed.clone());
    assert_eq!(waiting.settings_kept().picks, armed);
    let mut resuming = Chat::default();
    let switch = ("allow_all".to_string(), "on".to_string());
    resuming.arm_prefs(vec![armed[0].clone(), switch.clone()]);
    assert_eq!(resuming.settings_kept().picks, armed);
    let (mut coming_up, _rx) = chat_with_tx();
    let mut group = coming_up.config_options[0].clone();
    (group.id, group.name) = (switch.0.clone(), "Allow all".into());
    coming_up.config_options.push(group);
    coming_up.arm_start_picks(armed);
    assert_eq!(effort(&coming_up).as_deref(), Some("high"));
    assert!(!coming_up
        .settings_kept()
        .picks
        .iter()
        .any(|(g, _)| *g == switch.0));
}

/// What only the picked model offers is set once its answer brings the offer,
/// and is not said to be gone before.
#[test]
fn start_picks_wait_for_the_models_own_offer() {
    let (mut chat, _rx) = chat_with_tx();
    let mut offer = chat.config_options.clone();
    chat.config_options.retain(|o| o.id == "model");
    chat.arm_start_picks(vec![
        ("effort".into(), "high".into()),
        ("model".into(), "opus".into()),
    ]);
    chat.apply(AcpEvent::Connected {
        tx: chat.tx.clone().unwrap(),
        resumed: false,
        forkable: false,
    });
    assert!(chat.start_picks_wait(), "a held prompt waits with them");
    offer[1].current = Some("opus".into());
    chat.apply(AcpEvent::ConfigOptions(offer));
    chat.apply(AcpEvent::PickConfirmed {
        group: "model".into(),
        value: "opus".into(),
    });
    assert!(!chat.start_picks_wait());
    assert!(notices(&chat).is_empty());
    let sent: Vec<String> = std::iter::from_fn(|| recv(&mut chat).ok())
        .filter_map(|r| match r {
            AcpRequest::SetConfigOption { config_id, .. } => Some(config_id),
            _ => None,
        })
        .collect();
    assert_eq!(sent, ["model", "effort"]);
}

/// A pick the agent no longer offers is not sent, and the session says so.
#[test]
fn a_start_pick_no_longer_offered_is_said_and_skipped() {
    let (mut chat, _rx) = chat_with_tx();
    chat.arm_start_picks(vec![("effort".into(), "gone".into())]);
    chat.apply(AcpEvent::Connected {
        tx: chat.tx.clone().unwrap(),
        resumed: false,
        forkable: false,
    });
    assert!(recv(&mut chat).is_err());
    assert_eq!(
        notices(&chat),
        ["Effort gone is no longer offered; the session runs on the agent's default"]
    );
}

/// A resumed session keeps its own settings; picks for a fresh one go unused.
#[test]
fn a_resumed_session_ignores_start_picks() {
    let (mut chat, _rx) = chat_with_tx();
    chat.arm_start_picks(vec![("effort".into(), "high".into())]);
    chat.apply(AcpEvent::Connected {
        tx: chat.tx.clone().unwrap(),
        resumed: true,
        forkable: false,
    });
    assert!(
        !std::iter::from_fn(|| recv(&mut chat).ok()).any(|r| matches!(
            r,
            AcpRequest::SetConfigOption { config_id, .. } if config_id == "effort"
        ))
    );
}

/// The model goes first: what else the agent offers may follow it.
#[test]
fn a_start_pick_of_the_model_goes_first() {
    let (mut chat, _rx) = chat_with_tx();
    chat.arm_start_picks(vec![
        ("effort".into(), "high".into()),
        ("model".into(), "opus".into()),
    ]);
    chat.apply(AcpEvent::Connected {
        tx: chat.tx.clone().unwrap(),
        resumed: false,
        forkable: false,
    });
    let first = std::iter::from_fn(|| recv(&mut chat).ok()).find_map(|r| match r {
        AcpRequest::SetConfigOption { config_id, .. } => Some(config_id),
        _ => None,
    });
    assert_eq!(first.as_deref(), Some("model"));
}

/// A page carrying an issue sends with nothing written, never past a file
/// that cannot be read.
#[test]
fn a_draft_carrying_a_prompt_of_its_own_needs_no_words() {
    assert_eq!(draft_blocker(" ", &[], false), Some(SubmitBlock::Empty));
    assert_eq!(draft_blocker(" ", &[], true), None);
    let bad = StagedAttachment::inspect(
        PathBuf::from("/tmp/onehand-no-such-file.png"),
        crate::attachment::AttachmentSource::Picker,
    );
    assert!(draft_blocker("go", &[bad], true).is_some());
}
