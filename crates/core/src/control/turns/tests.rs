use super::*;
use crate::acp::{AcpEvent, PermissionOption, PermissionRequest, ReqTx, ToolKind};
use crate::chat::Chat;

type Rx = tokio::sync::mpsc::UnboundedReceiver<crate::acp::AcpRequest>;

fn connected() -> (Chat, Rx) {
    let (tx, rx): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    (chat, rx)
}

/// A worker whose lead sent turn 1, `go`, now over.
fn after_turn_one() -> (Chat, Rx, Last) {
    let (mut chat, rx) = connected();
    assert!(chat.submit("go", &[]));
    ended(&mut chat);
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    (chat, rx, last)
}

fn ended(chat: &mut Chat) {
    chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
}

fn card(chat: &mut Chat) {
    chat.apply(AcpEvent::Permission(PermissionRequest {
        rpc_id: serde_json::Value::from(7),
        tool_call_id: None,
        kind: ToolKind::Execute,
        child: None,
        locations: Vec::new(),
        title: "cargo test".into(),
        options: vec![PermissionOption {
            id: "allow".into(),
            name: "Allow once".into(),
            kind: "allow_once".into(),
        }],
    }));
}

#[test]
fn a_next_turn_goes() {
    let (chat, _rx, last) = after_turn_one();
    assert_eq!(send(&chat, &last, 2, "next"), Ok(Send::Go));
}

#[test]
fn the_same_turn_and_text_is_already_sent() {
    let (chat, _rx, last) = after_turn_one();
    assert_eq!(send(&chat, &last, 1, "go"), Ok(Send::AlreadySent(1)));
}

/// A retry while the turn it started still runs is answered, not refused
/// as busy.
#[test]
fn the_same_turn_while_it_runs_is_already_sent() {
    let (mut chat, _rx) = connected();
    assert!(chat.submit("go", &[]));
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    assert_eq!(send(&chat, &last, 1, "go"), Ok(Send::AlreadySent(1)));
}

#[test]
fn the_same_turn_with_other_text_is_refused() {
    let (chat, _rx, last) = after_turn_one();
    let why = send(&chat, &last, 1, "other").unwrap_err();
    assert!(why.contains("turn 1"), "{why}");
}

#[test]
fn a_turn_below_the_last_is_refused() {
    let (chat, _rx, mut last) = after_turn_one();
    last.turn = Some(3);
    let why = send(&chat, &last, 2, "late").unwrap_err();
    assert!(why.contains("turn 2") && why.contains("turn 3"), "{why}");
}

#[test]
fn a_busy_worker_refuses_a_new_turn_without_queueing() {
    let (mut chat, _rx) = connected();
    assert!(chat.submit("go", &[]));
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    assert!(send(&chat, &last, 2, "next").is_err());
    assert!(chat.queued.is_none());
}

#[test]
fn a_lost_worker_refuses_in_its_words() {
    let (mut chat, _rx, last) = after_turn_one();
    chat.apply(AcpEvent::Disconnected("adapter exited".into()));
    assert!(send(&chat, &last, 2, "next").is_err());
}

#[test]
fn a_worker_the_person_holds_refuses_a_send() {
    let (mut chat, _rx, last) = after_turn_one();
    assert!(chat.submit("my own words", &[]));
    ended(&mut chat);
    let why = send(&chat, &last, 2, "next").unwrap_err();
    assert!(why.contains("person"), "{why}");
}

#[test]
fn a_running_turn_can_be_cancelled() {
    let (mut chat, _rx) = connected();
    assert!(chat.submit("go", &[]));
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    assert_eq!(cancel(&chat, &last), Ok(1));
}

#[test]
fn a_card_waiting_refuses_the_cancel() {
    let (mut chat, _rx) = connected();
    assert!(chat.submit("go", &[]));
    card(&mut chat);
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    let why = cancel(&chat, &last).unwrap_err();
    assert!(why.contains("card"), "{why}");
}

#[test]
fn no_turn_running_refuses_the_cancel() {
    let (chat, _rx, last) = after_turn_one();
    assert!(cancel(&chat, &last).is_err());
}

#[test]
fn the_person_holding_refuses_the_cancel() {
    let (mut chat, _rx, last) = after_turn_one();
    assert!(chat.submit("my own words", &[]));
    let why = cancel(&chat, &last).unwrap_err();
    assert!(why.contains("person"), "{why}");
}

/// A working subagent's card outlives the turn: the cancel is refused as a
/// card waiting, never as "no turn".
#[test]
fn a_subagent_s_card_after_the_turn_refuses_the_cancel() {
    let (mut chat, _rx) = connected();
    assert!(chat.submit("go", &[]));
    chat.apply(AcpEvent::SubagentSpawned {
        id: "c1".into(),
        name: "Explorer".into(),
        task: "read".into(),
    });
    chat.apply(AcpEvent::Permission(PermissionRequest {
        rpc_id: serde_json::Value::from(9),
        tool_call_id: None,
        kind: ToolKind::Execute,
        child: Some("c1".into()),
        locations: Vec::new(),
        title: "cargo test".into(),
        options: vec![],
    }));
    ended(&mut chat);
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    let why = cancel(&chat, &last).unwrap_err();
    assert!(why.contains("card"), "{why}");
}

#[test]
fn a_worker_held_across_a_restart_refuses_the_lead() {
    let (chat, _rx) = connected();
    assert_eq!(chat.prompts_sent, 0);
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: 0,
        person: true,
    };
    let why = send(&chat, &last, 2, "next").unwrap_err();
    assert!(why.contains("the person holds this worker"), "{why}");
}

/// A worker the person holds is theirs to close.
#[test]
fn close_refuses_a_held_worker() {
    let (chat, _rx, mut last) = after_turn_one();
    last.person = true;
    let why = close(&chat, &last).unwrap_err();
    assert!(why.contains("the person holds this worker"), "{why}");
}

#[test]
fn close_takes_an_idle_worker() {
    let (chat, _rx, last) = after_turn_one();
    assert_eq!(close(&chat, &last), Ok(()));
}

#[test]
fn close_refuses_while_a_card_waits() {
    let (mut chat, _rx) = connected();
    assert!(chat.submit("go", &[]));
    card(&mut chat);
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    assert_eq!(
        close(&chat, &last),
        Err("a card waits on a person; only they answer it".into())
    );
}

#[test]
fn close_refuses_while_a_turn_runs() {
    let (mut chat, _rx) = connected();
    assert!(chat.submit("go", &[]));
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    assert_eq!(
        close(&chat, &last),
        Err("a turn is running; cancel it first".into())
    );
}

fn a_cut() -> crate::control::workers::Cut {
    crate::control::workers::Cut {
        repo: "/repo".into(),
        folder: "/repo-w".into(),
        branch: "onehand/worker-0123abcd".into(),
    }
}

#[test]
fn closing_with_remove_takes_the_cut() {
    assert_eq!(removal(true, Some(a_cut())), Ok(Some(a_cut())));
    assert_eq!(removal(false, Some(a_cut())), Ok(None), "kept unless asked");
}

#[test]
fn removing_a_folder_worker_is_refused() {
    assert_eq!(
        removal(true, None),
        Err("this worker's folder was not cut for it: close it without remove_worktree".into())
    );
}

#[test]
fn a_removal_says_what_went() {
    use crate::git::worktree::removal::Removed;
    let gone = Ok(Removed { branch_kept: None });
    assert_eq!(removal_said(&gone), "worktree: removed\nbranch: removed");
    let kept = Ok(Removed {
        branch_kept: Some("not fully merged".into()),
    });
    assert_eq!(
        removal_said(&kept),
        "worktree: removed\nbranch: kept: not fully merged"
    );
    let refused = Err("contains modified or untracked files".to_string());
    assert_eq!(
        removal_said(&refused),
        "worktree: kept: contains modified or untracked files"
    );
}

/// A worker whose lead's turn 1 still runs.
fn running() -> (Chat, Rx, Last) {
    let (mut chat, rx) = connected();
    assert!(chat.submit("go", &[]));
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    (chat, rx, last)
}

#[test]
fn a_queued_send_while_a_turn_runs_queues() {
    let (chat, _rx, last) = running();
    assert_eq!(
        send_when(&chat, &last, 2, "next", When::Queue),
        Ok(Send::Queue)
    );
    assert_eq!(
        send_when(&chat, &last, 2, "next", When::Steer),
        Ok(Send::Queue)
    );
    assert!(
        send_when(&chat, &last, 2, "next", When::Now).is_err(),
        "now is refused"
    );
}

#[test]
fn a_queue_on_an_idle_worker_sends_at_once() {
    let (chat, _rx, last) = after_turn_one();
    assert_eq!(
        send_when(&chat, &last, 2, "next", When::Queue),
        Ok(Send::Go)
    );
}

#[test]
fn a_steer_is_refused_while_a_card_waits() {
    let (mut chat, _rx, last) = running();
    card(&mut chat);
    assert_eq!(
        send_when(&chat, &last, 2, "next", When::Steer),
        Err("a card waits on a person; only they answer it".into())
    );
}

#[test]
fn when_parses_its_three_words() {
    assert_eq!(When::parse(None), Ok(When::Now));
    assert_eq!(When::parse(Some("queue")), Ok(When::Queue));
    assert_eq!(When::parse(Some("steer")), Ok(When::Steer));
    assert_eq!(
        When::parse(Some("later")),
        Err("`when` is \"now\", \"queue\" or \"steer\"".into())
    );
}

#[test]
fn wait_worker_refused_while_the_person_holds_it() {
    let (chat, _rx, mut last) = after_turn_one();
    last.person = true;
    let why = wait(&chat, &last).unwrap_err();
    assert!(why.contains("the person holds this worker"), "{why}");
}

#[test]
fn a_wait_on_a_turn_over_answers_at_once() {
    let (mut chat, _rx) = connected();
    assert!(chat.submit("go", &[]));
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    assert_eq!(wait(&chat, &last), Ok(false), "turn 1 runs");
    ended(&mut chat);
    assert_eq!(wait(&chat, &last), Ok(true));
}

#[test]
fn a_wait_with_no_turn_sent_is_refused() {
    let (chat, _rx, mut last) = after_turn_one();
    last.turn = None;
    assert_eq!(
        wait(&chat, &last),
        Err("you have sent it no turn to wait for".into())
    );
}
