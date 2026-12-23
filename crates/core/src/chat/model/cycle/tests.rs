use super::super::background::OwnCycle;
use super::*;
use crate::acp::{
    AcpEvent, AcpRequest, BackgroundEnd, BackgroundReport, PermissionRequest, PlanEntry,
    PlanStatus, SubagentEnd, ToolCall, ToolCallUpdate, ToolKind, ToolStatus, Usage,
};
use crate::chat::model::{Link, TranscriptItemId, UserMsg};
use crate::chat::store::{self, ConversationSnapshot};
use crate::Now;
use std::path::{Path, PathBuf};

fn at(chat: &mut Chat, secs: u64) {
    chat.tell_time(Now {
        secs,
        at: std::time::Instant::now(),
    });
}

fn says(text: &str, message: Option<&str>) -> AcpEvent {
    AcpEvent::AgentChunk {
        text: text.into(),
        message: message.map(str::to_string),
    }
}

fn step(id: &str) -> AcpEvent {
    AcpEvent::ToolCall(ToolCall {
        id: id.into(),
        title: format!("cargo {id}"),
        description: None,
        kind: ToolKind::Execute,
        status: ToolStatus::Completed,
        content: Vec::new(),
    })
}

fn plans(text: &str) -> AcpEvent {
    AcpEvent::Plan(vec![PlanEntry {
        content: text.into(),
        status: PlanStatus::Pending,
    }])
}

fn cycle_over() -> AcpEvent {
    AcpEvent::Usage(Usage {
        used: 1,
        size: 10,
        limit: None,
        cycle_end: true,
        marks_cycles: true,
    })
}

fn prompt(text: &str) -> AcpEvent {
    AcpEvent::Echo(AcpRequest::Prompt {
        text: text.into(),
        attachments: Vec::new(),
    })
}

fn spawns(id: &str) -> AcpEvent {
    AcpEvent::SubagentSpawned {
        id: id.into(),
        name: "look".into(),
        task: String::new(),
    }
}

fn asks(child: Option<&str>) -> AcpEvent {
    AcpEvent::Permission(PermissionRequest {
        rpc_id: serde_json::json!(1),
        tool_call_id: None,
        kind: ToolKind::Execute,
        title: "cargo publish".into(),
        options: Vec::new(),
        child: child.map(str::to_string),
        locations: Vec::new(),
    })
}

fn background(id: &str, ended: bool) -> AcpEvent {
    AcpEvent::Background(match ended {
        false => BackgroundReport::Spawned {
            id: id.into(),
            name: "build".into(),
            kind: "bash".into(),
        },
        true => BackgroundReport::Ended {
            id: id.into(),
            end: BackgroundEnd::Completed,
        },
    })
}

fn turn_over() -> AcpEvent {
    AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    }
}

/// A live session at `store`, its first turn sent at 100 and still running.
fn asked(store: Option<&Path>) -> Chat {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/r"),
        "Claude".into(),
        store.map(Path::to_path_buf),
        None,
    );
    at(&mut chat, 100);
    chat.session_id = Some("sid-1".into());
    chat.link = Link::Connected;
    chat.push_user("build it".into(), Vec::new(), 100);
    chat.busy = true;
    chat
}

/// [`asked`], answered as message `m1` at 110.
fn answered(store: Option<&Path>) -> Chat {
    let mut chat = asked(store);
    chat.apply(says("Built.", Some("m1")));
    at(&mut chat, 110);
    chat.apply(turn_over());
    chat
}

/// What the live transcript holds, a word an item.
fn shape(items: &[ChatItem]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            ChatItem::User(_) => "prompt".into(),
            ChatItem::Agent(md) => md.source.clone(),
            ChatItem::Tool(tool) => tool.call.id.clone(),
            ChatItem::Thought(_) => "thought".into(),
            ChatItem::Plan(_) => "plan".into(),
            ChatItem::Woke(_) => "woke".into(),
            ChatItem::Notice { .. } => "notice".into(),
            ChatItem::Subagent(_) => "subagent".into(),
            ChatItem::Permission(_) => "card".into(),
            _ => "other".into(),
        })
        .collect()
}

fn woke(chat: &Chat) -> Vec<Woke> {
    chat.history
        .iter()
        .chain(&chat.items)
        .filter_map(|item| match item {
            ChatItem::Woke(woke) => Some(*woke),
            _ => None,
        })
        .collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onehand-cycle-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn save(chat: &mut Chat) {
    if let Some(write) = chat.flush() {
        store::commit(&write).unwrap();
    }
}

fn read_back(store: &Path) -> ConversationSnapshot {
    store::load(&store::conv_dir(store, "sid-1")).unwrap()
}

/// A session reopened on `snapshot`, its replay not begun.
fn reopened(snapshot: ConversationSnapshot) -> Chat {
    let mut chat = Chat::new(1, PathBuf::from("/r"), "Claude".into(), None, None);
    at(&mut chat, 900);
    chat.resume_from(snapshot);
    chat
}

fn loaded(chat: &mut Chat) {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: true,
        forkable: false,
    });
}

// ── where a cycle starts ────────────────────────────────────────────────────

#[test]
fn an_agent_that_writes_after_its_turn_starts_a_cycle() {
    let mut chat = answered(None);
    at(&mut chat, 200);
    chat.apply(says("The build", Some("m2")));
    chat.apply(says(" passed.", Some("m2")));
    assert_eq!(
        shape(&chat.items),
        ["prompt", "Built.", "woke", "The build passed."],
        "one mark, and the answer already given is not added to"
    );
    assert_eq!(
        woke(&chat),
        [Woke {
            at: 200,
            secs: None
        }]
    );
}

#[test]
fn every_kind_of_work_can_start_a_cycle() {
    for (event, drawn) in [
        (AcpEvent::ThoughtChunk("hm".into()), "thought"),
        (step("t1"), "t1"),
        (plans("look"), "plan"),
    ] {
        let mut chat = answered(None);
        chat.apply(event);
        assert_eq!(shape(&chat.items), ["prompt", "Built.", "woke", drawn]);
    }
}

#[test]
fn news_of_a_step_already_drawn_starts_nothing() {
    let mut chat = asked(None);
    chat.apply(step("t1"));
    chat.apply(turn_over());
    chat.apply(step("t1"));
    assert_eq!(shape(&chat.items), ["prompt", "t1"]);
}

#[test]
fn what_is_written_inside_a_turn_or_before_any_starts_nothing() {
    let mut chat = asked(None);
    chat.apply(says("Working.", None));
    assert_eq!(shape(&chat.items), ["prompt", "Working."]);

    let mut fresh = Chat::default();
    fresh.link = Link::Connected;
    fresh.apply(says("Hello.", None));
    assert_eq!(shape(&fresh.items), ["Hello."], "no answer to keep apart");
}

#[test]
fn a_cycle_the_agent_ends_keeps_its_length_and_the_next_is_another() {
    let mut chat = answered(None);
    at(&mut chat, 200);
    chat.apply(step("t1"));
    at(&mut chat, 207);
    chat.apply(cycle_over());
    chat.apply(step("t2"));
    assert_eq!(
        shape(&chat.items),
        ["prompt", "Built.", "woke", "t1", "woke", "t2"],
        "two cycles of steps alone are two"
    );
    assert_eq!(
        woke(&chat),
        [
            Woke {
                at: 200,
                secs: Some(7)
            },
            Woke {
                at: 207,
                secs: None
            }
        ]
    );
}

/// Silence is a guess, so what follows it is the same cycle; a background
/// item that ends is a reason for the agent to wake again.
#[test]
fn silence_settles_nothing_and_background_work_ending_does() {
    let mut chat = answered(None);
    at(&mut chat, 200);
    chat.apply(background("b1", false));
    chat.apply(says("Still building.", None));
    assert!(chat.quiet_spell());
    at(&mut chat, 240);
    chat.apply(step("t1"));
    assert_eq!(
        shape(&chat.items),
        ["prompt", "Built.", "woke", "Still building.", "t1"]
    );
    assert!(chat.quiet_spell());
    at(&mut chat, 300);
    chat.apply(background("b1", true));
    chat.apply(says("It passed.", None));
    assert_eq!(
        shape(&chat.items)[4..],
        ["t1", "notice", "woke", "It passed."]
    );
}

#[test]
fn a_prompt_ends_the_agents_own_cycle() {
    let mut chat = answered(None);
    chat.apply(says("By the way.", None));
    chat.apply(prompt("and test it"));
    chat.apply(says("Tested.", None));
    chat.apply(turn_over());
    chat.apply(says("Also this.", None));
    assert_eq!(
        shape(&chat.items),
        [
            "prompt",
            "Built.",
            "woke",
            "By the way.",
            "prompt",
            "Tested.",
            "woke",
            "Also this."
        ]
    );
}

/// What the agent does first by itself may be no words and no step of its own.
#[test]
fn a_subagent_a_late_step_or_a_card_starts_a_cycle_too() {
    let update = AcpEvent::ToolUpdate(ToolCallUpdate {
        id: "t9".into(),
        status: None,
        title: Some("cargo doc".into()),
        description: None,
        content: None,
    });
    for (event, drawn) in [
        (spawns("c1"), "subagent"),
        (update, "t9"),
        (asks(None), "card"),
    ] {
        let mut chat = answered(None);
        chat.apply(event);
        assert_eq!(shape(&chat.items), ["prompt", "Built.", "woke", drawn]);
    }
    let mut chat = answered(None);
    chat.apply(asks(Some("c1")));
    assert_eq!(
        shape(&chat.items),
        ["prompt", "Built.", "card"],
        "a background subagent asking is not the agent waking"
    );
}

#[test]
fn a_subagent_that_ends_in_a_silence_rouses_the_agent_again() {
    let mut chat = asked(None);
    chat.apply(spawns("c1"));
    chat.apply(turn_over());
    at(&mut chat, 200);
    chat.apply(says("Waiting on it.", None));
    at(&mut chat, 260);
    chat.apply(AcpEvent::SubagentEnded {
        id: "c1".into(),
        end: SubagentEnd::Completed,
    });
    chat.apply(says("It is done.", None));
    assert_eq!(
        shape(&chat.items)[2..],
        ["woke", "Waiting on it.", "woke", "It is done."]
    );
}

#[test]
fn a_plan_written_in_a_later_cycle_leaves_the_earlier_one_alone() {
    let mut chat = asked(None);
    chat.apply(plans("first"));
    chat.apply(turn_over());
    chat.apply(plans("second"));
    let plans: Vec<&str> = chat
        .items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Plan(plan) => Some(plan.entries[0].content.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(plans, ["first", "second"]);
}

// ── what a cycle's foot says ────────────────────────────────────────────────

#[test]
fn an_answer_keeps_its_foot_when_the_agent_works_on() {
    let mut chat = answered(None);
    at(&mut chat, 200);
    chat.apply(says("The build passed.", None));
    let foot = |chat: &Chat, at| chat.turn_answer(TranscriptItemId::Live(at)).unwrap();

    let first = foot(&chat, 1);
    assert!(first.is_last && !first.is_active);
    assert_eq!(first.elapsed_secs, Some(10));
    assert_eq!(chat.turn_closing(TranscriptItemId::Live(1)), "Built.");
    assert!(foot(&chat, 3).is_active, "still writing");

    at(&mut chat, 204);
    chat.apply(cycle_over());
    let own = foot(&chat, 3);
    assert!(own.is_last && !own.is_active);
    assert_eq!(own.elapsed_secs, Some(4), "its own length, not the turn's");
    assert_eq!(
        chat.turn_closing(TranscriptItemId::Live(3)),
        "The build passed."
    );
}

/// What a run reads, for sequences the marks and the later plan touch. Each
/// expected answer is what the build before cycles returned for the same
/// events, down to the gap between blocks.
#[test]
fn a_run_reads_its_answer_as_before() {
    let saved = scratch("run");
    for (store, own, answer) in [
        (
            Some(&saved),
            vec![says("Passed.", None)],
            "Built.\n\nPassed.",
        ),
        (None, vec![says("Passed.", None)], "Built.Passed."),
        (
            Some(&saved),
            vec![says("Passed.", None), step("t1")],
            "Built.\n\nPassed.",
        ),
        (
            Some(&saved),
            vec![step("t1"), says("Passed.", None)],
            "Passed.",
        ),
        // The turn had a plan, which used to change where it stood.
        (
            Some(&saved),
            vec![
                background("b1", true),
                says("Report.", None),
                plans("b"),
                says("Done.", None),
            ],
            "Report.Done.",
        ),
        (
            Some(&saved),
            vec![plans("b"), says("Done.", None)],
            "Built.\n\nDone.",
        ),
    ] {
        let mut chat = asked(store.map(PathBuf::as_path));
        chat.apply(background("b1", false));
        chat.apply(plans("a"));
        chat.apply(says("Built.", None));
        chat.apply(turn_over());
        let _ = chat.flush();
        for event in own {
            chat.apply(event);
        }
        assert_eq!(chat.answer_since(0), answer, "{:?}", shape(&chat.items));
        chat.store = None;
    }

    // The first plan of a turn is work, whenever it is written.
    let mut chat = answered(None);
    chat.apply(plans("a"));
    chat.apply(says("Done.", None));
    assert_eq!(chat.answer_since(0), "Done.");
    std::fs::remove_dir_all(&saved).unwrap();
}

// ── kept on disk ────────────────────────────────────────────────────────────

#[test]
fn a_reopened_conversation_has_the_cycles_it_had() {
    let store = scratch("reopen");
    let mut chat = answered(Some(&store));
    save(&mut chat);
    at(&mut chat, 200);
    chat.apply(says("The build passed.", Some("m2")));
    at(&mut chat, 203);
    chat.apply(cycle_over());
    save(&mut chat);

    let back = reopened(read_back(&store));
    assert_eq!(shape(&back.history), shape(&chat.items));
    assert_eq!(
        woke(&back),
        [Woke {
            at: 200,
            secs: Some(3)
        }]
    );
    assert_eq!(back.turn_closing(TranscriptItemId::History(1)), "Built.");
    std::fs::remove_dir_all(&store).unwrap();
}

/// The app closed on an agent at work: the mark is there, and says it was
/// never seen to end.
#[test]
fn a_cycle_cut_off_by_a_shutdown_has_no_length() {
    let store = scratch("shutdown");
    let mut chat = answered(Some(&store));
    save(&mut chat);
    at(&mut chat, 200);
    chat.apply(step("t1"));
    drop(chat);

    let back = reopened(read_back(&store));
    assert_eq!(shape(&back.history), ["prompt", "Built.", "woke", "t1"]);
    assert_eq!(
        woke(&back),
        [Woke {
            at: 200,
            secs: None
        }]
    );
    std::fs::remove_dir_all(&store).unwrap();
}

/// A build from before cycles skips the line and must not rewrite the file.
#[test]
fn a_line_a_build_does_not_know_keeps_the_file_whole() {
    let store = scratch("older");
    let mut chat = answered(Some(&store));
    save(&mut chat);
    let file = store::conv_dir(&store, "sid-1").join("items.jsonl");
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str("{\"t\":\"a_later_kind\",\"at\":1}\n");
    std::fs::write(&file, text).unwrap();
    let back = read_back(&store);
    assert_eq!(back.items.len(), 2);
    assert!(!back.complete);
    std::fs::remove_dir_all(&store).unwrap();
}

/// A working card holds the save back, and the mark before it waits too.
#[test]
fn a_mark_is_saved_with_what_it_stands_before() {
    let store = scratch("held");
    let mut chat = answered(Some(&store));
    save(&mut chat);
    chat.apply(spawns("c1"));
    chat.apply(says("Looking.", None));
    assert!(!chat.unsaved_between_turns());
    save(&mut chat);
    assert_eq!(read_back(&store).items.len(), 2, "the turn alone");
    chat.apply(AcpEvent::SubagentEnded {
        id: "c1".into(),
        end: SubagentEnd::Completed,
    });
    save(&mut chat);
    assert_eq!(
        shape(&read_back(&store).items),
        ["prompt", "Built.", "woke", "subagent", "Looking."]
    );
    chat.store = None;
    std::fs::remove_dir_all(&store).unwrap();
}

#[test]
fn a_file_from_before_cycles_reads_as_it_did() {
    let store = scratch("legacy");
    let mut chat = answered(Some(&store));
    save(&mut chat);
    let file = store::conv_dir(&store, "sid-1").join("items.jsonl");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("woke"), "a prompted cycle writes no mark");
    std::fs::write(&file, text + "{\"t\":\"agent\",\"text\":\"Later.\"}\n").unwrap();
    let back = reopened(read_back(&store));
    assert_eq!(shape(&back.history), ["prompt", "Built.", "Later."]);
    assert!(woke(&back).is_empty(), "nothing is made up");
    std::fs::remove_dir_all(&store).unwrap();
}

// ── after a replay ──────────────────────────────────────────────────────────

/// A file holding a turn and then the cycles `own` makes, each one ended.
fn filed(name: &str, own: &[&[AcpEvent]]) -> (PathBuf, ConversationSnapshot) {
    let store = scratch(name);
    let mut chat = answered(Some(&store));
    save(&mut chat);
    for (n, events) in own.iter().enumerate() {
        at(&mut chat, 200 + 10 * n as u64);
        for event in *events {
            chat.apply(event.clone());
        }
        at(&mut chat, 205 + 10 * n as u64);
        chat.apply(cycle_over());
        save(&mut chat);
    }
    chat.store = None;
    let snapshot = read_back(&store);
    (store, snapshot)
}

/// Replay `events` after the prompt into a session reopened on `snapshot`.
fn replayed(snapshot: ConversationSnapshot, events: &[AcpEvent]) -> Chat {
    let mut chat = reopened(snapshot);
    chat.apply(AcpEvent::UserChunk("build it".into()));
    for event in events {
        chat.apply(event.clone());
    }
    loaded(&mut chat);
    chat
}

#[test]
fn a_replay_that_runs_two_answers_together_is_parted_again() {
    let (store, file) = filed("joined", &[&[says("It passed.", Some("m2"))]]);
    let chat = replayed(
        file,
        &[says("Built.", Some("m1")), says("It passed.", Some("m2"))],
    );
    assert_eq!(
        shape(&chat.items),
        ["prompt", "Built.", "woke", "It passed."]
    );
    assert_eq!(
        woke(&chat),
        [Woke {
            at: 200,
            secs: Some(5)
        }]
    );
    std::fs::remove_dir_all(&store).unwrap();
}

#[test]
fn consecutive_cycles_of_steps_alone_are_placed_by_their_steps() {
    let (store, file) = filed("steps", &[&[step("t1")], &[step("t2")]]);
    let chat = replayed(file, &[says("Built.", None), step("t1"), step("t2")]);
    assert_eq!(
        shape(&chat.items),
        ["prompt", "Built.", "woke", "t1", "woke", "t2"]
    );
    std::fs::remove_dir_all(&store).unwrap();
}

/// A thought carries no name, so a mark before one goes by what follows it.
#[test]
fn a_cycle_that_opens_on_a_thought_keeps_the_thought() {
    let (store, file) = filed(
        "thought",
        &[&[AcpEvent::ThoughtChunk("hm".into()), step("t1")]],
    );
    let chat = replayed(
        file,
        &[
            says("Built.", None),
            AcpEvent::ThoughtChunk("hm".into()),
            step("t1"),
        ],
    );
    assert_eq!(
        shape(&chat.items),
        ["prompt", "Built.", "woke", "thought", "t1"]
    );
    std::fs::remove_dir_all(&store).unwrap();
}

/// Nothing in the replay says where the cycle began. The file does, and is kept
/// over a replay that adds nothing to it; one that holds more is worth more
/// than the mark.
#[test]
fn a_mark_that_cannot_be_placed_keeps_the_file_unless_the_replay_holds_more() {
    for (extra, kept) in [(vec!["t8"], false), (vec!["t8", "t9"], true)] {
        let (store, file) = filed("nameless", &[&[says("It passed.", None)]]);
        let mut events = vec![says("Built.", None), says("It passed.", None)];
        events.extend(extra.iter().map(|id| step(id)));
        let chat = replayed(file, &events);
        match kept {
            false => {
                assert_eq!(
                    shape(&chat.history),
                    ["prompt", "Built.", "woke", "It passed."]
                );
                assert!(chat.items.is_empty());
            }
            true => assert_eq!(
                shape(&chat.items),
                ["prompt", "Built.It passed.", "t8", "t9"],
                "one cycle again, and nothing the agent said is lost"
            ),
        }
        std::fs::remove_dir_all(&store).unwrap();
    }
}

// ── a host's journal ────────────────────────────────────────────────────────

/// A host session keeps no file here: its journal is told again from the start,
/// before the link is up, and has to come out as it did live.
#[test]
fn a_host_journal_told_again_has_the_cycles_it_had() {
    let journal = [
        AcpEvent::At(100),
        prompt("build it"),
        background("b1", false),
        background("b2", false),
        says("Building.", None),
        AcpEvent::At(110),
        turn_over(),
        AcpEvent::At(200),
        background("b1", true),
        says("One passed.", None),
        AcpEvent::At(260),
        background("b2", true),
        says("Both pas", None),
    ];
    let mut chat = Chat::default();
    at(&mut chat, 9_000);
    for event in &journal {
        chat.apply(event.clone());
    }
    loaded(&mut chat);
    chat.apply(says("sed.", None));
    assert_eq!(
        shape(&chat.items),
        [
            "prompt",
            "Building.",
            "notice",
            "woke",
            "One passed.",
            "notice",
            "woke",
            "Both passed."
        ],
        "and what was being written goes on where it was"
    );
    assert_eq!(
        woke(&chat).iter().map(|woke| woke.at).collect::<Vec<_>>(),
        [200, 260]
    );
}

#[test]
fn a_chat_whose_link_is_lost_wakes_nobody() {
    let mut chat = answered(None);
    chat.link = Link::Lost;
    chat.apply(says("Late.", None));
    assert!(woke(&chat).is_empty());
}

/// Ids the adapter did not send again: the words before the mark had one, the
/// replay has none, and the step after it still places it.
#[test]
fn a_replay_without_ids_is_placed_by_the_step_after_the_mark() {
    let (store, file) = filed("lost-ids", &[&[step("t1"), says("It passed.", Some("m2"))]]);
    let chat = replayed(
        file,
        &[says("Built.", None), step("t1"), says("It passed.", None)],
    );
    assert_eq!(
        shape(&chat.items),
        ["prompt", "Built.", "woke", "t1", "It passed."]
    );
    std::fs::remove_dir_all(&store).unwrap();
}

#[test]
fn a_replay_is_never_an_agent_waking() {
    let (store, file) = filed("quiet", &[]);
    let chat = replayed(file, &[says("Built.", Some("m1")), step("t1")]);
    assert!(woke(&chat).is_empty());
    assert_eq!(chat.own_cycle, OwnCycle::None);
    std::fs::remove_dir_all(&store).unwrap();
}

#[test]
fn a_prompt_holds_no_mark_of_its_own() {
    let chat = answered(None);
    assert!(matches!(
        &chat.items[0],
        ChatItem::User(UserMsg {
            completed_at: Some(110),
            ..
        })
    ));
    assert!(woke(&chat).is_empty());
}

#[test]
fn work_on_either_side_of_a_mark_is_two_stretches() {
    use crate::chat::steps::cluster::{clusters, Cluster};
    let mut chat = asked(None);
    chat.apply(step("t1"));
    chat.apply(turn_over());
    chat.apply(step("t2"));
    let addressed: Vec<_> = chat
        .items
        .iter()
        .enumerate()
        .map(|(at, item)| (TranscriptItemId::Live(at), item))
        .collect();
    let sizes: Vec<usize> = clusters(&addressed)
        .iter()
        .map(|cluster| match cluster {
            Cluster::Single(_) => 0,
            Cluster::Activity { members } => members.len(),
        })
        .collect();
    assert_eq!(sizes, [0, 1, 1], "the prompt, its step, the later one");
}
