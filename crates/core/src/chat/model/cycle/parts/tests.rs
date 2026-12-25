use super::*;
use crate::acp::{AcpEvent, Message, ToolCall, ToolContent, ToolKind};
use crate::chat::model::{Link, UserMsg};

fn says(text: &str) -> AcpEvent {
    AcpEvent::AgentChunk {
        text: text.into(),
        message: Some(Message::from(text)),
    }
}

fn call(title: &str, kind: ToolKind, status: ToolStatus) -> ToolCall {
    ToolCall {
        id: String::new(),
        title: title.into(),
        description: None,
        kind,
        status,
        content: Vec::new(),
    }
}

/// A turn under way, `events` told into it.
fn working(events: Vec<AcpEvent>) -> Chat {
    let mut chat = Chat::new(1, "/r".into(), "Codex".into(), None, None);
    chat.link = Link::Connected;
    let mut prompt = UserMsg::text("go");
    prompt.sent_at = Some(100);
    chat.items.push(ChatItem::User(prompt));
    chat.busy = true;
    for event in events {
        chat.apply(event);
    }
    chat
}

fn end(chat: &mut Chat) {
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    if let Some(ChatItem::User(prompt)) = chat.items.first_mut() {
        prompt.completed_at = Some(292);
    }
}

fn step(id: &str) -> AcpEvent {
    AcpEvent::ToolCall(ToolCall {
        id: id.into(),
        ..call(
            &format!("ls {id}"),
            ToolKind::Execute,
            ToolStatus::Completed,
        )
    })
}

fn places(ids: &[TranscriptItemId]) -> Vec<usize> {
    ids.iter().map(|id| id.index()).collect()
}

fn cycles(chat: &Chat) -> Vec<CycleParts> {
    let live = TranscriptItemId::Live;
    chat.cycles(live(0), live(chat.items.len() - 1))
}

/// The latest words stand under the work until the agent goes on, and what it
/// ends on is the answer; what it said on the way is work.
#[test]
fn words_stand_to_be_read_until_work_follows_them() {
    let mut chat = working(vec![step("a"), says("Looking.")]);
    let parts = |chat: &Chat| cycles(chat).pop().expect("a cycle");
    let now = parts(&chat);
    assert_eq!(now.state, CycleState::Running);
    assert_eq!((places(&now.work), places(&now.rest)), (vec![1], vec![2]));
    chat.apply(step("b"));
    let now = parts(&chat);
    assert_eq!(
        (places(&now.work), places(&now.rest)),
        (vec![1, 2, 3], vec![])
    );
    chat.apply(says("Done."));
    end(&mut chat);
    let over = parts(&chat);
    assert_eq!(over.state, CycleState::Over);
    assert_eq!(over.reply, Reply::Answer);
    assert_eq!(
        (places(&over.work), places(&over.rest)),
        (vec![1, 2, 3], vec![4])
    );
    assert_eq!(over.summary.line(), "Worked for 3m 12s · 2 steps");
}

/// A turn that ends on work has nothing to read under it, and says so.
#[test]
fn a_cycle_with_no_answer_says_so() {
    let mut chat = working(vec![says("Looking."), step("a")]);
    end(&mut chat);
    let over = cycles(&chat).pop().unwrap();
    assert_eq!(over.reply, Reply::None);
    assert!(over.rest.is_empty());
    assert_eq!(over.summary.line(), "Worked for 3m 12s · no final answer");
}

/// Each prompt begins a cycle, and every item is in exactly one.
#[test]
fn every_item_is_in_one_cycle_and_one_part_of_it() {
    let mut chat = working(vec![step("a"), says("Done.")]);
    end(&mut chat);
    chat.items.push(ChatItem::User(UserMsg::text("more")));
    chat.busy = true;
    chat.apply(step("b"));
    let all = cycles(&chat);
    assert_eq!(all.len(), 2);
    let mut seen: Vec<usize> = all
        .iter()
        .flat_map(|cycle| cycle.began.iter().chain(&cycle.work).chain(&cycle.rest))
        .map(|id| id.index())
        .collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..chat.items.len()).collect::<Vec<_>>());
}

fn tested(steps: &[(&str, ToolKind, Option<i32>)]) -> Option<LastTest> {
    let items: Vec<ChatItem> = steps
        .iter()
        .map(|(title, kind, exit)| {
            let mut tool = ToolItem::new(call(title, *kind, ToolStatus::Completed));
            tool.exit_code = *exit;
            ChatItem::Tool(tool)
        })
        .collect();
    last_test(&items)
}

/// Tests are spoken of only where what was run says it.
#[test]
fn a_test_run_is_said_only_where_it_is_safe() {
    use ToolKind::{Edit, Execute};
    let all = "cargo test";
    let one = "cargo test one";
    for (steps, said) in [
        (vec![(all, Execute, Some(0))], Some(LastTest::ExitedZero)),
        (vec![(all, Execute, Some(101))], Some(LastTest::Failed)),
        // No exit code: nothing is known of it.
        (vec![(all, Execute, None)], None),
        // Failed, and run again word for word.
        (
            vec![(all, Execute, Some(101)), (all, Execute, Some(0))],
            Some(LastTest::ExitedZero),
        ),
        // Failed, and only part of it run again.
        (
            vec![(all, Execute, Some(101)), (one, Execute, Some(0))],
            None,
        ),
        // Edited since.
        (
            vec![(all, Execute, Some(0)), ("Edit a.rs", Edit, None)],
            None,
        ),
        (vec![("ls", Execute, Some(0))], None),
    ] {
        assert_eq!(tested(&steps), said, "{steps:?}");
    }
    let mut failed = ToolItem::new(call(all, Execute, ToolStatus::Failed));
    failed.exit_code = None;
    assert_eq!(last_test(&[ChatItem::Tool(failed)]), Some(LastTest::Failed));
}

/// Two facts at most, in one order, and how it ended in place of the last.
#[test]
fn the_line_says_two_facts_at_most() {
    let all = CycleSummary {
        secs: Some(280),
        ended: None,
        steps: 21,
        files: 2,
        tests: Some(LastTest::ExitedZero),
        subagents: 3,
        failed_subagents: 1,
    };
    let said = |summary: &CycleSummary| summary.line();
    assert_eq!(
        said(&all),
        "Worked for 4m 40s · last test run exited 0 · edited 2 files"
    );
    let ended = CycleSummary {
        ended: Some("failed"),
        ..all.clone()
    };
    assert_eq!(
        said(&ended),
        "Worked for 4m 40s · last test run exited 0 · failed"
    );
    let cards = CycleSummary {
        files: 0,
        tests: None,
        ..all
    };
    assert_eq!(said(&cards), "Worked for 4m 40s · 3 subagents, 1 failed");
    let bare = CycleSummary {
        steps: 1,
        ..CycleSummary::default()
    };
    assert_eq!(said(&bare), "Worked · 1 step");
}

/// The files counted are those the row under the answer counts.
#[test]
fn files_are_counted_as_the_changes_row_counts_them() {
    let edit = |id: &str, path: &str, status| {
        AcpEvent::ToolCall(ToolCall {
            id: id.into(),
            content: vec![ToolContent::Diff {
                path: path.into(),
                old: Some("a\n".into()),
                new: "b\n".into(),
            }],
            ..call("Edit", ToolKind::Edit, status)
        })
    };
    let mut chat = working(vec![
        edit("1", "/r/a.rs", ToolStatus::Completed),
        edit("2", "/r/a.rs", ToolStatus::Completed),
        edit("3", "/r/b.rs", ToolStatus::Failed),
        says("Done."),
    ]);
    end(&mut chat);
    let over = cycles(&chat).pop().unwrap();
    assert_eq!(over.summary.files, 1);
    assert_eq!(over.summary.line(), "Worked for 3m 12s · edited 1 file");
}

/// A prompt the agent puts inside its own turn ends nothing: until the turn
/// does, what stands before it is at work too.
#[test]
fn a_turn_with_a_prompt_inside_it_runs_whole() {
    let mut chat = working(vec![
        step("1"),
        AcpEvent::UserChunk("a task ended".into()),
        step("2"),
        AcpEvent::UserChunk("another did".into()),
        step("3"),
    ]);
    let states = |chat: &Chat| {
        cycles(chat)
            .iter()
            .map(|cycle| cycle.state)
            .collect::<Vec<_>>()
    };
    assert_eq!(states(&chat), [CycleState::Running; 3]);
    assert!(cycles(&chat)
        .iter()
        .all(|cycle| cycle.summary.ended.is_none()));
    chat.busy = false;
    chat.apply(AcpEvent::Disconnected("gone".into()));
    assert!(!states(&chat).contains(&CycleState::Running));
}

/// What a subagent ran after them is not seen, so nothing is said of them.
#[test]
fn a_subagent_after_the_last_test_takes_back_its_failure() {
    let mut test = call("cargo test", ToolKind::Execute, ToolStatus::Failed);
    test.id = "t".into();
    let failed = vec![AcpEvent::ToolCall(test)];
    let said = |events: Vec<AcpEvent>| {
        let mut chat = working(events);
        end(&mut chat);
        cycles(&chat)[0].summary.tests
    };
    assert_eq!(said(failed.clone()), Some(LastTest::Failed));
    let mut then = failed;
    then.push(AcpEvent::SubagentSpawned {
        id: "a".into(),
        name: "Fixer".into(),
        task: String::new(),
    });
    assert_eq!(said(then), None);
}
