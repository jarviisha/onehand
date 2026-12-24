use super::super::background::OwnCycle;
use super::*;
use crate::acp::{
    AcpEvent, AcpRequest, BackgroundEnd, BackgroundReport, Message, PermissionRequest, Phase,
    PlanEntry, PlanStatus, SubagentEnd, ToolCall, ToolCallUpdate, ToolKind, ToolStatus, Usage,
};
use crate::chat::model::{LastSaid, Link, TranscriptItemId, UserMsg};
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
        message: message.map(Message::from),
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
            secs: None,
            cut: false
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
                secs: Some(7),
                cut: false
            },
            Woke {
                at: 207,
                secs: None,
                cut: false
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
    assert_eq!(chat.reply(TranscriptItemId::Live(1)), "Built.");
    assert!(foot(&chat, 3).is_active, "still writing");

    at(&mut chat, 204);
    chat.apply(cycle_over());
    let own = foot(&chat, 3);
    assert!(own.is_last && !own.is_active);
    assert_eq!(own.elapsed_secs, Some(4), "its own length, not the turn's");
    assert_eq!(chat.reply(TranscriptItemId::Live(3)), "The build passed.");
}

/// What a run judges a step by: every answer since its prompt, and whether
/// there is one. Words said on the way are kept, and called no answer.
#[test]
fn a_run_reads_the_answers_since_its_prompt() {
    let build = || background("b1", false);
    let ended = || background("b1", true);
    let plan = || says("The plan.", None);
    for (events, own, text, unanswered) in [
        (vec![plan(), turn_over()], vec![], "The plan.", false),
        (vec![step("t1"), turn_over()], vec![], "", true),
        (
            vec![says("Looking.", None), step("t1"), turn_over()],
            vec![],
            "Looking.",
            true,
        ),
        // What the agent says of its background work does not take the plan's place.
        (
            vec![build(), plan(), turn_over()],
            vec![ended(), says("It passed.", None)],
            "The plan.\n\nIt passed.",
            false,
        ),
        (
            vec![build(), plan(), turn_over()],
            vec![ended(), says("Looking.", None), step("t1")],
            "The plan.",
            false,
        ),
        // And it can be the answer the turn did not give.
        (
            vec![build(), says("Waiting.", None), step("t1"), turn_over()],
            vec![ended(), plan()],
            "The plan.",
            false,
        ),
        (
            vec![
                told("m1", Phase::FinalAnswer, "The plan."),
                step("t1"),
                turn_over(),
            ],
            vec![],
            "The plan.",
            false,
        ),
        (
            vec![told("m1", Phase::Commentary, "Looking."), turn_over()],
            vec![],
            "Looking.",
            true,
        ),
        // A prompt the agent puts in its own turn does not end it: words before
        // it are said on the way.
        (
            vec![
                says("Looking.", None),
                AcpEvent::UserChunk("a task ended".into()),
                step("t1"),
                turn_over(),
            ],
            vec![],
            "Looking.",
            true,
        ),
    ] {
        let mut chat = asked(None);
        for event in events.into_iter().chain(own) {
            chat.apply(event);
        }
        let said = chat.came_to(0);
        assert_eq!(
            (said.text.as_str(), said.unanswered),
            (text, unanswered),
            "{}",
            shape(&chat.items).join(", ")
        );
    }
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
            secs: Some(3),
            cut: false
        }]
    );
    assert_eq!(back.reply(TranscriptItemId::History(1)), "Built.");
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
            secs: None,
            cut: false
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
            secs: Some(5),
            cut: false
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

// ── what a cycle left to read ───────────────────────────────────────────────

/// The agent's words as message `id`, called `phase` by it.
fn told(id: &str, phase: Phase, text: &str) -> AcpEvent {
    AcpEvent::AgentChunk {
        text: text.into(),
        message: Some(Message {
            id: id.into(),
            phase: Some(phase),
        }),
    }
}

fn stops(reason: &str) -> AcpEvent {
    AcpEvent::TurnEnded {
        stop_reason: reason.into(),
    }
}

fn fails() -> Vec<AcpEvent> {
    let error = AcpEvent::Error {
        text: "The turn failed: overloaded".into(),
        detail: None,
    };
    vec![error, turn_over()]
}

/// What the last words of a turn made of `events` offer Copy, and its text.
fn left(events: &[AcpEvent]) -> (Reply, String) {
    let mut chat = asked(None);
    for event in events {
        chat.apply(event.clone());
    }
    left_by(&chat)
}

fn left_by(chat: &Chat) -> (Reply, String) {
    let last = |items: &[ChatItem]| {
        items
            .iter()
            .rposition(|item| matches!(item, ChatItem::Agent(_)))
    };
    let target = match (last(&chat.items), last(&chat.history)) {
        (Some(at), _) => TranscriptItemId::Live(at),
        (None, Some(at)) => TranscriptItemId::History(at),
        (None, None) => panic!("the agent said nothing"),
    };
    (chat.turn_answer(target).unwrap().reply, chat.reply(target))
}

fn answer(text: &str) -> (Reply, String) {
    (Reply::Answer, text.into())
}

fn unfinished(text: &str) -> (Reply, String) {
    (Reply::Unfinished, text.into())
}

fn nothing() -> (Reply, String) {
    (Reply::None, String::new())
}

#[test]
fn the_words_a_finished_turn_closes_on_are_its_answer_whole() {
    let whole = "Built.\n\nTwo files changed.";
    assert_eq!(
        left(&[
            says("Looking.", None),
            step("t1"),
            says(whole, None),
            turn_over()
        ]),
        answer(whole),
        "all of it, and nothing said on the way"
    );
}

/// Finishing is not answering: words that work followed stay what they were.
#[test]
fn a_finished_turn_that_ends_on_work_has_no_answer() {
    for work in [
        step("t1"),
        plans("next"),
        AcpEvent::ThoughtChunk("hm".into()),
    ] {
        assert_eq!(
            left(&[says("Let me check.", None), work, turn_over()]),
            nothing()
        );
    }
    let mut chat = asked(None);
    chat.apply(says("Let me check.", None));
    chat.apply(step("t1"));
    at(&mut chat, 114);
    chat.apply(turn_over());
    let foot = chat.turn_answer(TranscriptItemId::Live(1)).unwrap();
    assert_eq!(
        foot.closing_line().as_deref(),
        Some("Processed in 14s · no final answer")
    );
}

/// Which of a cycle's words were said on the way, in order.
fn progress(chat: &Chat) -> Vec<bool> {
    (0..chat.items.len())
        .filter_map(|at| chat.turn_answer(TranscriptItemId::Live(at)))
        .map(|words| words.progress)
        .collect()
}

#[test]
fn words_are_the_latest_until_work_follows_them() {
    let mut chat = asked(None);
    chat.apply(says("Looking.", None));
    assert_eq!(progress(&chat), [false]);
    chat.items
        .push(ChatItem::failure("a remark", NoticeLevel::Info, None));
    assert_eq!(progress(&chat), [false], "onehand's own line is no work");
    chat.apply(AcpEvent::ThoughtChunk("hm".into()));
    assert_eq!(progress(&chat), [true], "a thought is");
    chat.apply(says("Built.", None));
    assert_eq!(progress(&chat), [true, false]);
    chat.apply(turn_over());
    assert_eq!(progress(&chat), [true, false], "nothing changes at the end");

    // A turn that ends on work has no answer, so nothing in it stands out.
    let mut chat = asked(None);
    chat.apply(says("Let me check.", None));
    chat.apply(step("t1"));
    chat.apply(turn_over());
    assert_eq!(progress(&chat), [true]);
}

#[test]
fn words_called_the_answer_leave_the_remark_before_them_behind() {
    let mut chat = asked(None);
    chat.apply(told("m1", Phase::Commentary, "Looking."));
    assert_eq!(
        progress(&chat),
        [false],
        "the latest, whatever it is called"
    );
    chat.apply(told("m2", Phase::FinalAnswer, "Built."));
    assert_eq!(progress(&chat), [true, false]);
    chat.apply(step("t1"));
    assert_eq!(progress(&chat), [true, false], "an answer stays one");
    chat.apply(turn_over());
    assert_eq!(progress(&chat), [true, false]);
}

/// The end of a cycle quiets nothing: a remark it ended on, or fell silent
/// on, stays the last thing said, though it is no answer.
#[test]
fn words_keep_their_look_when_the_cycle_ends() {
    let remark = || told("m1", Phase::Commentary, "Checking.");
    for end in [
        turn_over(),
        stops("cancelled"),
        AcpEvent::Disconnected("adapter exited".into()),
    ] {
        let mut chat = asked(None);
        chat.apply(remark());
        chat.apply(end);
        assert_eq!(progress(&chat), [false]);
        assert_eq!(left_by(&chat), nothing());
    }

    // A second answer cut off half written stands beside the first.
    let mut chat = asked(None);
    chat.apply(told("m1", Phase::FinalAnswer, "It was the cache."));
    chat.apply(step("t1"));
    chat.apply(told("m2", Phase::FinalAnswer, "And the"));
    chat.apply(stops("cancelled"));
    assert_eq!(progress(&chat), [false, false]);
}

/// An adapter's warning is quiet from the start, and what it follows is not
/// left behind for it.
#[test]
fn an_adapters_warning_leaves_nothing_behind() {
    let mut chat = asked(None);
    chat.apply(told("m1", Phase::Commentary, "Checking."));
    chat.apply(says("Warning: slow.", None));
    assert_eq!(progress(&chat), [false, true]);
    chat.apply(turn_over());
    assert_eq!(progress(&chat), [false, true]);
}

#[test]
fn words_a_turn_broke_off_on_stand_where_its_answer_would() {
    let mut chat = asked(None);
    chat.apply(says("Looking.", None));
    chat.apply(step("t1"));
    chat.apply(says("The cause is", None));
    chat.apply(AcpEvent::Disconnected("adapter exited".into()));
    assert_eq!(progress(&chat), [true, false]);
}

#[test]
fn a_prompt_says_its_day_only_when_it_is_another() {
    let mut prompt = UserMsg::text("hi");
    let said = |prompt: &UserMsg, now| prompt.sent_said(now, &chrono::Utc);
    assert_eq!(said(&prompt, 0), None);
    let (day, sent) = (86_400, 9 * 3_600 + 24 * 60);
    prompt.sent_at = Some(sent);
    assert_eq!(said(&prompt, day - 1).as_deref(), Some("09:24"));
    assert_eq!(said(&prompt, day).as_deref(), Some("1970-01-01 09:24"));
}

#[test]
fn a_turn_that_breaks_off_leaves_unfinished_words_and_no_answer() {
    let said = says("The cause is", None);
    for reason in ["cancelled", "max_tokens", "max_turn_requests", "refusal"] {
        assert_eq!(
            left(&[said.clone(), stops(reason)]),
            unfinished("The cause is"),
            "{reason}"
        );
        assert_eq!(
            left(&[said.clone(), step("t1"), stops(reason)]),
            nothing(),
            "{reason}"
        );
    }
    let mut failed = vec![said.clone()];
    failed.extend(fails());
    assert_eq!(left(&failed), unfinished("The cause is"));

    let mut lost = asked(None);
    lost.apply(said);
    lost.apply(AcpEvent::Disconnected("adapter exited".into()));
    assert_eq!(left_by(&lost), unfinished("The cause is"));
}

/// An answer the agent called one, and had finished saying, is kept however
/// the turn ended; one it was still saying is not an answer yet.
#[test]
fn a_stated_answer_outlives_how_its_turn_ended_once_it_is_whole() {
    let stated = told("m1", Phase::FinalAnswer, "It was the cache.");
    let mut failed = vec![stated.clone(), step("t1")];
    failed.extend(fails());
    assert_eq!(left(&failed), answer("It was the cache."));
    for reason in ["cancelled", "max_tokens", "max_turn_requests", "refusal"] {
        assert_eq!(
            left(&[stated.clone(), step("t1"), stops(reason)]),
            answer("It was the cache."),
            "{reason}: the agent had gone on"
        );
        assert_eq!(
            left(&[stated.clone(), stops(reason)]),
            unfinished("It was the cache."),
            "{reason}: nothing says it was whole"
        );
    }
    let mut lost = asked(None);
    lost.apply(stated.clone());
    lost.apply(step("t1"));
    lost.apply(AcpEvent::Disconnected("adapter exited".into()));
    assert_eq!(left_by(&lost), answer("It was the cache."));
}

#[test]
fn marked_and_unmarked_messages_in_one_turn() {
    let on_the_way = || told("m1", Phase::Commentary, "Checking.");
    let stated = || told("m2", Phase::FinalAnswer, "It was the cache.");
    let plain = |text: &str| says(text, Some("m3"));
    for (events, left_over, why) in [
        (
            vec![on_the_way(), stated()],
            answer("It was the cache."),
            "two kinds in a row",
        ),
        (
            vec![stated(), plain("By the way.")],
            answer("It was the cache."),
            "unmarked after",
        ),
        (
            vec![plain("Hm."), stated()],
            answer("It was the cache."),
            "unmarked before",
        ),
        (
            vec![stated(), step("t1")],
            answer("It was the cache."),
            "work after",
        ),
        (
            vec![
                stated(),
                step("t1"),
                told("m4", Phase::FinalAnswer, "And the lock."),
            ],
            answer("It was the cache.\n\nAnd the lock."),
            "two stated",
        ),
        (vec![on_the_way()], nothing(), "commentary alone"),
        (
            vec![plain("Done."), on_the_way()],
            nothing(),
            "ends on commentary",
        ),
        (
            vec![on_the_way(), plain("Done.")],
            answer("Done."),
            "commentary says nothing of the rest",
        ),
        (
            vec![on_the_way(), step("t1"), plain("Done.")],
            answer("Done."),
            "the same past work",
        ),
    ] {
        let mut events = events;
        events.push(turn_over());
        assert_eq!(left(&events), left_over, "{why}");
    }
}

#[test]
fn a_turn_still_running_has_nothing_to_copy() {
    assert_eq!(left(&[told("m1", Phase::FinalAnswer, "It was")]), nothing());
}

#[test]
fn what_the_agent_called_its_words_is_kept_on_disk() {
    let store = scratch("phase");
    let mut chat = asked(Some(&store));
    chat.apply(told("m1", Phase::FinalAnswer, "It was the cache."));
    chat.apply(step("t1"));
    chat.apply(stops("cancelled"));
    save(&mut chat);
    let back = reopened(read_back(&store));
    assert_eq!(left_by(&back), answer("It was the cache."));
    std::fs::remove_dir_all(&store).unwrap();
}

/// What was shown as unfinished, or as no answer, is not an answer after a
/// resume whose replay says nothing of how its turns ended.
#[test]
fn a_replay_keeps_how_each_turn_ended() {
    let store = scratch("ends");
    let mut chat = asked(Some(&store));
    chat.apply(says("The cause is", Some("m1")));
    at(&mut chat, 107);
    chat.apply(stops("cancelled"));
    save(&mut chat);
    chat.apply(prompt("go on"));
    chat.apply(says("It was the cache.", Some("m2")));
    at(&mut chat, 120);
    chat.apply(turn_over());
    save(&mut chat);
    chat.store = None;

    // The replay that says no more than the file gives way to it; one that
    // holds a turn the file never saw becomes it, and is told the ends.
    let told_again = [
        AcpEvent::UserChunk("build it".into()),
        says("The cause is", Some("m1")),
        AcpEvent::UserChunk("go on".into()),
        says("It was the cache.", Some("m2")),
    ];
    let unseen = [
        AcpEvent::UserChunk("and now?".into()),
        says("Fixed.", Some("m3")),
    ];
    for more in [false, true] {
        let mut back = reopened(read_back(&store));
        for event in told_again.iter().chain(unseen.iter().filter(|_| more)) {
            back.apply(event.clone());
        }
        loaded(&mut back);
        let held = match more {
            true => &back.items,
            false => &back.history,
        };
        assert_eq!(
            shape(held)[..5],
            [
                "prompt",
                "The cause is",
                "notice",
                "prompt",
                "It was the cache."
            ],
            "more: {more}"
        );
        let foot = |at| {
            back.turn_answer(match more {
                true => TranscriptItemId::Live(at),
                false => TranscriptItemId::History(at),
            })
            .unwrap()
        };
        assert_eq!(foot(1).reply, Reply::Unfinished);
        assert_eq!(foot(1).closing_line().as_deref(), Some("Stopped after 7s"));
        assert_eq!(foot(4).reply, Reply::Answer);
        assert_eq!(foot(4).elapsed_secs, Some(13));
    }
    std::fs::remove_dir_all(&store).unwrap();
}

/// A prompt the replay words another way is not matched to the file's, and
/// nothing is claimed of its turn.
#[test]
fn a_prompt_replayed_in_other_words_leaves_its_end_unknown() {
    let (store, file) = filed("reworded", &[]);
    let mut chat = reopened(file);
    chat.apply(AcpEvent::UserChunk("<context/> build it".into()));
    chat.apply(says("Built.", Some("m1")));
    loaded(&mut chat);
    let foot = chat.turn_answer(TranscriptItemId::Live(1)).unwrap();
    assert_eq!((foot.reply, foot.elapsed_secs), (Reply::Answer, None));
    std::fs::remove_dir_all(&store).unwrap();
}

// ── what an answer is not ───────────────────────────────────────────────────

/// A background subagent's card lands wherever the transcript has got to, and
/// is no act of the agent whose words it lands after.
#[test]
fn a_background_subagents_card_takes_no_answer_away() {
    let mut chat = answered(None);
    chat.apply(asks(Some("c1")));
    assert_eq!(shape(&chat.items), ["prompt", "Built.", "card"]);
    let foot = TranscriptItemId::Live(1);
    assert_eq!(chat.turn_answer(foot).unwrap().reply, Reply::Answer);
    assert_eq!(chat.reply(foot), "Built.");
    // Nor does it show that a message was over.
    assert_eq!(
        left(&[
            told("m1", Phase::FinalAnswer, "It was"),
            asks(Some("c1")),
            stops("cancelled")
        ]),
        unfinished("It was")
    );
}

/// An adapter can write its own error as words of no message, and one message
/// can come in two blocks: neither shows that the answer had been finished.
#[test]
fn an_answer_cut_off_is_not_whole_for_what_came_after_it() {
    let stated = |text: &str| told("m1", Phase::FinalAnswer, text);
    let mut failed = vec![stated("It was"), says("stream error", None)];
    failed.extend(fails());
    assert_eq!(left(&failed).0, Reply::Unfinished);

    let line = AcpEvent::Error {
        text: "a line of onehand's own".into(),
        detail: None,
    };
    let mut chat = asked(None);
    for (event, reason) in [
        (stated("It was the ca"), None),
        (line, None),
        (stated("che, and"), Some("cancelled")),
    ] {
        chat.apply(event);
        if let Some(reason) = reason {
            chat.apply(stops(reason));
        }
    }
    let (reply, text) = left_by(&chat);
    assert_eq!(reply, Reply::Unfinished);
    assert!(text.ends_with("che, and"), "got {text:?}");
    // Another message does.
    assert_eq!(
        left(&[
            stated("It was the cache."),
            told("m2", Phase::Commentary, "Next"),
            stops("cancelled")
        ]),
        answer("It was the cache.")
    );
}

/// Where the agent names its messages, words with no name are its adapter's
/// own: they are no answer, and take none away.
#[test]
fn an_adapters_warning_is_no_answer() {
    let warns = || says("**Warning:** a hook stopped it", None);
    assert_eq!(
        left(&[
            says("Looking.", Some("m1")),
            step("t1"),
            warns(),
            turn_over()
        ]),
        nothing()
    );
    assert_eq!(
        left(&[told("m1", Phase::Commentary, "Hm."), warns(), turn_over()]),
        nothing()
    );
    // An agent that names none has only these.
    assert_eq!(
        left(&[
            says("Looking.", None),
            step("t1"),
            says("Done.", None),
            turn_over()
        ]),
        answer("Done.")
    );
}

#[test]
fn one_message_in_two_blocks_is_copied_as_one() {
    let mut chat = asked(None);
    chat.apply(says("It was the ca", Some("m1")));
    chat.items
        .push(ChatItem::failure("a line", NoticeLevel::Info, None));
    chat.apply(says("che.", Some("m1")));
    chat.apply(turn_over());
    assert_eq!(left_by(&chat), answer("It was the cache."));
}

/// The agent's own cycle, cut off as it wrote, answered nothing; one that had
/// fallen silent before the link went did, and both say so once reopened.
#[test]
fn an_own_cycle_that_loses_its_link_is_unfinished() {
    for (silent, left_over) in [
        (false, unfinished("The build fai")),
        (true, answer("The build fai")),
    ] {
        let store = scratch(&format!("cut-{silent}"));
        let mut chat = answered(Some(&store));
        at(&mut chat, 200);
        chat.apply(says("The build fai", Some("m2")));
        if silent {
            chat.quiet_spell();
        }
        chat.apply(AcpEvent::Disconnected("adapter exited".into()));
        assert_eq!(left_by(&chat), left_over, "silent: {silent}");
        save(&mut chat);
        let back = reopened(read_back(&store));
        assert_eq!(left_by(&back), left_over, "silent: {silent}, reopened");
        std::fs::remove_dir_all(&store).unwrap();
    }
}

/// An adapter can put a prompt of its own inside a turn. The turn still ends,
/// and what follows that prompt ends as the turn does.
#[test]
fn a_prompt_the_agent_puts_in_its_own_turn_ends_with_it() {
    let events = [
        says("Looking.", Some("m1")),
        AcpEvent::UserChunk("a task ended".into()),
        says("It was the ca", Some("m2")),
    ];
    let mut done = asked(None);
    let mut lost = asked(None);
    for event in &events {
        done.apply(event.clone());
        lost.apply(event.clone());
    }
    done.apply(turn_over());
    assert_eq!(left_by(&done).0, Reply::Answer);
    let first = done.turn_answer(TranscriptItemId::Live(1)).unwrap();
    assert_eq!(first.reply, Reply::Answer);
    lost.apply(AcpEvent::Disconnected("adapter exited".into()));
    assert_eq!(left_by(&lost).0, Reply::Unfinished);
}

// ── a replay against its file ───────────────────────────────────────────────

/// A conversation that failed and was gone on from, saved, then replayed with
/// `prompts` as its user messages, each answered, and one turn more.
fn replayed_past_a_failure(name: &str, prompts: &[&str]) -> Chat {
    let store = scratch(name);
    let mut chat = asked(Some(&store));
    chat.apply(says("The cause is", Some("m1")));
    for event in fails() {
        chat.apply(event);
    }
    chat.push_user("go on".into(), Vec::new(), 120);
    chat.busy = true;
    chat.apply(says("Fixed.", Some("m2")));
    chat.apply(turn_over());
    save(&mut chat);
    let mut back = reopened(read_back(&store));
    assert!(!back.failed(), "gone on from");
    for (at, text) in prompts.iter().enumerate() {
        back.apply(AcpEvent::UserChunk((*text).into()));
        back.apply(says("said", Some(&format!("r{at}"))));
        back.apply(step(&format!("s{at}")));
    }
    loaded(&mut back);
    std::fs::remove_dir_all(&store).unwrap();
    back
}

#[test]
fn a_replay_never_brings_back_a_failure_gone_on_from() {
    for prompts in [
        ["build it", "go on"],
        ["build it", "<context/> go on"],
        ["<context/> build it", "go on"],
    ] {
        let back = replayed_past_a_failure("failure", &prompts);
        assert!(back.history.is_empty(), "the replay is the longer");
        assert!(!back.failed(), "{prompts:?}");
    }
}

#[test]
fn a_prompt_more_in_the_replay_moves_no_turns_end() {
    let back = replayed_past_a_failure("shifted", &["hello", "build it", "aside", "go on"]);
    let sent: Vec<_> = back
        .items
        .iter()
        .filter_map(|item| match item {
            ChatItem::User(user) => Some((user.text.as_str(), user.sent_at)),
            _ => None,
        })
        .collect();
    assert_eq!(
        sent,
        [
            ("hello", None),
            ("build it", Some(100)),
            ("aside", None),
            ("go on", Some(120))
        ]
    );
    let at = back
        .items
        .iter()
        .position(|item| matches!(item, ChatItem::Notice { level, .. } if level.fails_turn()));
    assert_eq!(shape(&back.items[..at.unwrap()]).last().unwrap(), "s1");
}

/// A file from before messages were told apart by kind holds as one block what
/// a replay now brings as two: that alone must not make the replay the longer
/// and cost the file its plan.
#[test]
fn telling_messages_apart_makes_no_replay_longer() {
    let store = scratch("kinds");
    let mut chat = asked(Some(&store));
    chat.apply(plans("first"));
    chat.apply(says("Checking.Done.", Some("m2")));
    chat.apply(turn_over());
    save(&mut chat);
    let mut back = reopened(read_back(&store));
    back.apply(AcpEvent::UserChunk("build it".into()));
    back.apply(told("m1", Phase::Commentary, "Checking."));
    back.apply(told("m2", Phase::FinalAnswer, "Done."));
    loaded(&mut back);
    assert_eq!(shape(&back.history), ["prompt", "plan", "Checking.Done."]);
    std::fs::remove_dir_all(&store).unwrap();
}

// ── what a reader elsewhere is told ─────────────────────────────────────────

/// What a notification, a lead or a chat elsewhere is given of `chat`.
fn told_elsewhere(chat: &Chat) -> Option<String> {
    chat.last_said(500).map(LastSaid::labelled)
}

fn called_none(text: &str) -> Option<String> {
    Some(format!("no final answer; last said:\n{text}"))
}

/// The answer whatever came after it; words that are none are called that.
#[test]
fn a_reader_elsewhere_gets_the_answer_or_is_told_there_is_none() {
    let stated = || told("m1", Phase::FinalAnswer, "Done.");
    for (events, said) in [
        (
            vec![stated(), says("Warning: slow.", None), turn_over()],
            Some("Done.".into()),
        ),
        (
            vec![stated(), step("t1"), turn_over()],
            Some("Done.".into()),
        ),
        (
            vec![says("Checking.", None), step("t1"), turn_over()],
            called_none("Checking."),
        ),
        (
            vec![says("It was", None), stops("cancelled")],
            called_none("It was"),
        ),
        (
            vec![told("m1", Phase::Commentary, "Hm."), turn_over()],
            called_none("Hm."),
        ),
        (vec![step("t1"), turn_over()], None),
        // Still running: neither an answer nor the lack of one.
        (
            vec![says("Checking.", None), step("t1")],
            Some("Checking.".into()),
        ),
    ] {
        let mut chat = asked(None);
        for event in &events {
            chat.apply(event.clone());
        }
        assert_eq!(
            told_elsewhere(&chat),
            said,
            "{}",
            shape(&chat.items).join(", ")
        );
    }
}

/// The answer stands while the agent works on by itself, and what that came to
/// is told once it is over; work of its own without a word changes nothing.
#[test]
fn an_answer_stands_elsewhere_until_the_next_is_in() {
    let mut chat = answered(None);
    at(&mut chat, 200);
    chat.apply(says("The build", Some("m2")));
    assert_eq!(told_elsewhere(&chat).as_deref(), Some("Built."));
    chat.apply(says(" passed.", Some("m2")));
    chat.quiet_spell();
    assert_eq!(told_elsewhere(&chat).as_deref(), Some("The build passed."));

    for on_the_way in [vec![step("t9")], vec![says("Looking.", None), step("t9")]] {
        let mut chat = answered(None);
        at(&mut chat, 200);
        for event in on_the_way {
            chat.apply(event);
        }
        chat.quiet_spell();
        assert_eq!(told_elsewhere(&chat).as_deref(), Some("Built."));
    }
}
