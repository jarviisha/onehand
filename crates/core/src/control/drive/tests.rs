use super::*;
use crate::chat::model::Link;
use crate::chat::Permissions;
use crate::control::kept::{KeptClosed, KeptWorker};
use crate::control::turns::When;
use crate::control::workers::{Cut, Isolation, Target};
use crate::git::worktree::occupants::Occupants;

fn asked(prompt: &str) -> Open {
    Open {
        lead: 1,
        project: "repo".into(),
        agent: "agent".into(),
        prompt: Some(prompt.into()),
        dirs: Vec::new(),
        request: "r1".into(),
        turn: Some(1),
        model: None,
        name: None,
        isolation: Isolation::Folder,
        permissions: None,
        back: None,
    }
}

fn projects() -> Vec<crate::control::Named> {
    vec![crate::control::Named::new("repo", "/repo")]
}

fn resolved() -> Resolved {
    Resolved {
        folder: PathBuf::from("/repo"),
        root: PathBuf::from("/repo"),
        same: vec![PathBuf::from("/repo")],
        dirs: Vec::new(),
        occupants: Occupants::None,
        canonical: vec![(PathBuf::from("/repo"), PathBuf::from("/repo"))],
        cut: None,
    }
}

fn world() -> World {
    World {
        lead_here: true,
        counts: vec![(PathBuf::from("/repo"), 0)],
        live: vec![1],
        opened: Vec::new(),
    }
}

fn lead_on() -> ControlDrive {
    let mut drive = lead_kept();
    drive.switch(1, true);
    drive
}

/// A drive whose lead 1 said its conversation `c1`, kept in `/store/c1`:
/// what it keeps is written there.
fn lead_kept() -> ControlDrive {
    let mut drive = ControlDrive::default();
    said_conversation(&mut drive, 1, "c1", 0);
    drive
}

/// The open's key and effects, when it resolves; a panic when it does not.
fn resolves(begun: Result<Begun, String>) -> (Key, Vec<Effect>) {
    match begun {
        Ok(Begun::Resolve { key, fx, .. }) => (key, fx),
        Ok(Begun::Said(said)) => panic!("said: {said}"),
        Err(why) => panic!("refused: {why}"),
    }
}

/// Each effect by its name, with the fields the tests read.
fn shown(fx: &[Effect]) -> Vec<String> {
    fx.iter()
        .map(|effect| match effect {
            Effect::ToolsChanged(uid) => format!("ToolsChanged {uid}"),
            Effect::Start { folder, .. } => format!("Start {folder}"),
            Effect::Watch(uid) => format!("Watch {uid}"),
            Effect::Unwatch(uid) => format!("Unwatch {uid}"),
            Effect::Pick { uid, .. } => format!("Pick {uid}"),
            Effect::Begin { uid, prompt } => format!("Begin {uid} {prompt:?}"),
            Effect::Arm { token, wait } => format!("Arm {token} {wait:?}"),
            Effect::Drop { uid, added, .. } => format!("Drop {uid} {added}"),
            Effect::Answer { .. } => "Answer".into(),
            Effect::Changed => "Changed".into(),
            Effect::Send { uid, turn, text } => format!("Send {uid} {turn} {text}"),
            Effect::TurnAnswer { uid, outcome } => format!("TurnAnswer {uid} {outcome:?}"),
            Effect::Note { lead, text } => format!("Note {lead} {text}"),
            Effect::RemoveCut { cut } => format!("RemoveCut {}", cut.branch),
            Effect::Cancel { uid } => format!("Cancel {uid}"),
            Effect::WaitAnswer { uid, timed_out } => format!("WaitAnswer {uid} {timed_out:?}"),
            Effect::Keep { lead, kept, .. } => {
                format!("Keep {lead} {} {}", kept.workers.len(), kept.closed.len())
            }
        })
        .collect()
}

fn standing(standing: Standing) -> String {
    match standing {
        Standing::On => "On".into(),
        Standing::Off => "Off".into(),
        Standing::Only(tools) => format!("Only {tools:?}"),
        Standing::Refused(why) => format!("Refused {why}"),
    }
}

/// A drive whose lead 1's open of `r1` started worker 7: its key.
fn up(drive: &mut ControlDrive) -> Key {
    let (key, _) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    let fx = drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    assert_eq!(shown(&fx), ["Start repo"]);
    let fx = drive.handle(Input::Started {
        key: key.clone(),
        started: Ok(7),
    });
    assert!(shown(&fx).contains(&"Watch 7".to_string()), "{fx:?}");
    key
}

/// A worker's chat up, at the *Allow edits* its open puts it at.
fn connected() -> Chat {
    let mut chat = at_manual();
    chat.set_permissions(crate::chat::Permissions::AllowEdits);
    chat
}

fn at_manual() -> Chat {
    let mut chat = Chat::default();
    chat.link = Link::Connected;
    chat
}

fn answer(fx: &[Effect]) -> Option<&Result<String, String>> {
    fx.iter().find_map(|effect| match effect {
        Effect::Answer { outcome, .. } => Some(outcome),
        Effect::ToolsChanged(_)
        | Effect::Start { .. }
        | Effect::Watch(_)
        | Effect::Unwatch(_)
        | Effect::Pick { .. }
        | Effect::Begin { .. }
        | Effect::Arm { .. }
        | Effect::Drop { .. }
        | Effect::Changed
        | Effect::Keep { .. }
        | Effect::Send { .. }
        | Effect::TurnAnswer { .. }
        | Effect::Note { .. }
        | Effect::RemoveCut { .. }
        | Effect::Cancel { .. }
        | Effect::WaitAnswer { .. } => None,
    })
}

fn facts(intake: Option<Intake>) -> Facts {
    Facts {
        intake,
        sent: 1,
        permissions: "Allow edits".into(),
        model: "the agent's own".into(),
        name: "repo".into(),
    }
}

/// **A worker whose checkout onehand is changing is waited for**, not torn
/// down with the worktree cut for it: its prompt goes once that is over.
#[test]
fn a_worker_up_while_its_checkout_is_changed_waits() {
    let mut drive = lead_on();
    up(&mut drive);
    let mut chat = connected();
    chat.changing = Some("the branch is being renamed".into());
    let mut woke = |chat: &Chat| {
        shown(&drive.handle(Input::Woke {
            uid: 7,
            chat: Some(chat),
            lead_here: true,
        }))
    };
    assert!(woke(&chat).is_empty());
    chat.changing = None;
    assert_eq!(woke(&chat), [r#"Begin 7 Some("go")"#]);
}

/// A worker comes up: its first prompt goes, then the relation is written
/// and the open answered with what it runs with.
#[test]
fn a_worker_up_is_given_its_prompt_then_answered() {
    let mut drive = lead_on();
    up(&mut drive);
    assert_eq!(drive.lead_of(7), Some(1), "a worker from its start");
    assert!(
        drive
            .handle(Input::Woke {
                uid: 7,
                chat: Some(&Chat::default()),
                lead_here: true
            })
            .is_empty(),
        "still connecting"
    );
    let fx = drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&at_manual()),
        lead_here: true,
    });
    assert_eq!(shown(&fx), ["Pick 7"], "a worker opens at Allow edits");
    let fx = drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    assert_eq!(shown(&fx), [r#"Begin 7 Some("go")"#]);
    let fx = drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    });
    let said = answer(&fx).unwrap().as_ref().unwrap();
    assert!(
        said.contains("name: repo") && said.ends_with("turn: 1 accepted"),
        "{said}"
    );
    assert!(
        said.contains("project: repo\nfolder: /repo\n"),
        "names its project and its folder: {said}"
    );
    assert_eq!(
        drive.workers_of(1),
        [Worker {
            uid: 7,
            turn: Some(1),
            sent: Some(1),
            person: false,
        }]
    );
    // The same request again answers the same, opening nothing.
    let again = match drive.open_worker(asked("go"), &projects(), Permissions::Bypass) {
        Ok(Begun::Said(again)) => again,
        Ok(Begun::Resolve { key, .. }) => panic!("opened again: {key:?}"),
        Err(why) => panic!("refused: {why}"),
    };
    assert_eq!(&again, said);
}

/// A first prompt the agent does not take fails the open, closing its
/// session and freeing its request, folder and place.
#[test]
fn a_prompt_not_taken_leaves_nothing_behind() {
    let mut drive = lead_on();
    up(&mut drive);
    let fx = drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Queued)),
    });
    assert!(shown(&fx).contains(&"Drop 7 false".to_string()), "{fx:?}");
    assert_eq!(
        answer(&fx),
        Some(&Err("the prompt was not accepted".into()))
    );
    assert!(drive.workers_of(1).is_empty());
    resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
}

/// A lead switched off or closed abandons its opens at once.
#[test]
fn a_lead_that_goes_abandons_its_open() {
    let mut drive = lead_on();
    up(&mut drive);
    let fx = drive.switch(1, false);
    assert_eq!(
        answer(&fx),
        Some(&Err("the lead went before its worker was ready".into()))
    );
    assert!(
        shown(&fx).iter().any(|e| e.starts_with("Drop 7 ")),
        "{fx:?}"
    );

    let mut drive = lead_on();
    up(&mut drive);
    let fx = drive.forget(1);
    assert!(answer(&fx).is_some_and(Result::is_err));
    assert!(drive.lead_of(7).is_none());
}

/// A lead whose window closed is found gone at the next wake.
#[test]
fn a_wake_without_its_lead_fails() {
    let mut drive = lead_on();
    up(&mut drive);
    let fx = drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: false,
    });
    assert!(answer(&fx).is_some_and(Result::is_err));
}

/// Past its deadline an open fails; a deadline of an open already over
/// does nothing.
#[test]
fn an_open_past_its_deadline_fails_once() {
    let mut drive = lead_on();
    let (key, fx) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    let token = match fx[..] {
        [Effect::Arm { token, wait }] => {
            assert_eq!(wait, OPEN_DEADLINE);
            token
        }
        []
        | [_, _, ..]
        | [Effect::ToolsChanged(_)
        | Effect::Start { .. }
        | Effect::Watch(_)
        | Effect::Unwatch(_)
        | Effect::Pick { .. }
        | Effect::Begin { .. }
        | Effect::Drop { .. }
        | Effect::Answer { .. }
        | Effect::Changed
        | Effect::Keep { .. }
        | Effect::Send { .. }
        | Effect::TurnAnswer { .. }
        | Effect::Note { .. }
        | Effect::RemoveCut { .. }
        | Effect::Cancel { .. }
        | Effect::WaitAnswer { .. }] => panic!("the deadline is armed at the call: {fx:?}"),
    };
    drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    drive.handle(Input::Started {
        key: key.clone(),
        started: Ok(7),
    });
    let fx = drive.handle(Input::Elapsed { token });
    assert_eq!(
        answer(&fx),
        Some(&Err("the agent was not ready within 120 seconds".into()))
    );
    assert!(drive.handle(Input::Elapsed { token }).is_empty());
}

/// A session open on the folder, a process in it, or a lead at its cap
/// refuses the open before anything starts.
#[test]
fn a_folder_in_use_or_a_full_cap_refuses() {
    let mut drive = lead_on();
    let (key, _) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    let busy = World {
        counts: vec![(PathBuf::from("/repo"), 1)],
        ..world()
    };
    let fx = drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: busy,
    });
    assert!(answer(&fx).is_some_and(|o| o.as_ref().unwrap_err().contains("already has a session")));

    // A failed request opens afresh.
    let (key, _) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    let full = World {
        opened: (2..6).map(|uid| (uid, PathBuf::from("/x"))).collect(),
        ..world()
    };
    let fx = drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: full,
    });
    assert!(answer(&fx).is_some_and(|o| o.as_ref().unwrap_err().contains("4 sessions open")));
    // The folder was given back.
    let (key, _) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    let fx = drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    assert_eq!(shown(&fx), ["Start repo"]);
}

/// A prompt needs a turn, and a turn a prompt.
#[test]
fn a_prompt_and_its_turn_go_together() {
    let mut drive = lead_on();
    let mut open = asked("go");
    open.turn = None;
    assert!(drive
        .open_worker(open, &projects(), Permissions::Bypass)
        .is_err());
}

/// Standing, read on every message.
#[test]
fn standing_follows_the_switches() {
    let mut drive = lead_kept();
    let first = standing(drive.standing(&Peer::Outside));
    assert!(
        first.starts_with("Refused ") && first.contains("Settings"),
        "{first}"
    );
    drive.set_outside(true);
    assert_eq!(standing(drive.standing(&Peer::Outside)), "On");
    let token = drive.mint();
    let peer = Peer::Session(token.clone());
    assert_eq!(standing(drive.standing(&peer)), "Off", "unclaimed");
    drive.claim(&token, 3);
    drive.grant(
        3,
        &Grant {
            tools: vec!["list_issues".into()],
            labels: Vec::new(),
        },
    );
    assert_eq!(standing(drive.standing(&peer)), r#"Only ["list_issues"]"#);
    assert_eq!(shown(&drive.switch(3, true)), ["ToolsChanged 3"]);
    assert_eq!(standing(drive.standing(&peer)), "On");
    drive.release(&token);
    assert!(standing(drive.standing(&peer)).starts_with("Refused "));
}

/// Give back: offered while the person holds a worker whose lead is open and
/// on; given back, the lead holds it.
#[test]
fn a_worker_given_back_is_the_leads_again() {
    let mut drive = lead_on();
    up(&mut drive);
    drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    });
    assert!(!drive.give_back_offered(7, 1, true), "the lead holds it");
    assert!(drive.give_back_offered(7, 2, true));
    assert!(!drive.give_back_offered(7, 2, false), "its lead is gone");
    assert!(drive.give_back(7, 2, true).is_some());
    assert!(!drive.give_back_offered(7, 2, true));
    assert_eq!(drive.last(7).map(|last| last.sent), Some(2));
}

/// A turn the worker's agent did not take is refused and moves nothing on.
#[test]
fn a_turn_not_taken_moves_nothing() {
    let mut drive = lead_on();
    up(&mut drive);
    drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    });
    let fx = turn_sent(&mut drive, 7, 2, Some((Intake::Queued, 2)));
    assert_eq!(
        shown(&fx),
        [r#"TurnAnswer 7 Err("the prompt was not accepted")"#]
    );
    assert_eq!(drive.last(7).map(|last| last.turn), Some(Some(1)));
    let fx = turn_sent(&mut drive, 7, 2, Some((Intake::Sent, 2)));
    assert_eq!(
        shown(&fx).last().map(String::as_str),
        Some(r#"TurnAnswer 7 Ok("turn 2 accepted")"#)
    );
    assert_eq!(drive.last(7).map(|last| last.turn), Some(Some(2)));
}

/// The open answers with a handle minted for the worker, which names its
/// session while it is open.
#[test]
fn the_open_answers_with_a_stable_handle() {
    let mut drive = lead_on();
    up(&mut drive);
    drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    let fx = drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    });
    let said = answer(&fx).unwrap().as_ref().unwrap();
    let handle = said
        .lines()
        .find_map(|line| line.strip_prefix("session: "))
        .unwrap();
    assert!(handle.starts_with("w-"), "{said}");
    assert_eq!(drive.uid_of(handle), Some(7));
    assert_eq!(drive.handle_of(7).as_deref(), Some(handle));
    assert!(matches!(
        drive.find(1, handle, |_| true),
        Ok(Found::Open { uid: 7 })
    ));
    assert!(drive.find(2, handle, |_| true).is_err(), "another lead's");
    drive.forget(7);
    assert_eq!(drive.uid_of(handle), None);
    assert!(matches!(
        drive.find(1, handle, |_| false),
        Ok(Found::Closed)
    ));
}

/// Worker `uid` was given turn `turn`, `next`, which came to `went`.
fn turn_sent(
    drive: &mut ControlDrive,
    uid: u64,
    turn: u64,
    went: Option<(Intake, usize)>,
) -> Vec<Effect> {
    drive.handle(Input::TurnSent {
        uid,
        turn,
        text: "next".into(),
        went,
    })
}

/// Lead 1's worker 7, open: its relation written.
fn begun(drive: &mut ControlDrive) -> Vec<Effect> {
    up(drive);
    drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    })
}

/// What the last `Keep` in `fx` keeps, for lead `lead`.
fn kept(fx: &[Effect], lead: u64) -> Option<&Kept> {
    fx.iter().rev().find_map(|effect| match effect {
        Effect::Keep { lead: of, kept, .. } if *of == lead => Some(kept),
        Effect::Keep { .. }
        | Effect::ToolsChanged(_)
        | Effect::Start { .. }
        | Effect::Watch(_)
        | Effect::Unwatch(_)
        | Effect::Pick { .. }
        | Effect::Begin { .. }
        | Effect::Arm { .. }
        | Effect::Drop { .. }
        | Effect::Answer { .. }
        | Effect::Changed
        | Effect::Send { .. }
        | Effect::TurnAnswer { .. }
        | Effect::Note { .. }
        | Effect::RemoveCut { .. }
        | Effect::Cancel { .. }
        | Effect::WaitAnswer { .. } => None,
    })
}

fn said_conversation(drive: &mut ControlDrive, uid: u64, id: &str, sent: usize) -> Vec<Effect> {
    said_over(drive, uid, id, sent, false)
}

/// Session `uid` said its conversation `id`, its prompts sent, and whether
/// its turn is over (`over`).
fn said_over(drive: &mut ControlDrive, uid: u64, id: &str, sent: usize, over: bool) -> Vec<Effect> {
    said_as(drive, uid, id, sent, over, false)
}

/// Session `uid` said its turn runs.
fn said_busy(drive: &mut ControlDrive, uid: u64, id: &str, sent: usize) -> Vec<Effect> {
    said_as(drive, uid, id, sent, false, true)
}

fn said_as(
    drive: &mut ControlDrive,
    uid: u64,
    id: &str,
    sent: usize,
    over: bool,
    busy: bool,
) -> Vec<Effect> {
    drive.handle(Input::Conversation {
        uid,
        session_id: id.into(),
        prompts_sent: sent,
        turn_over: over,
        busy,
        waiting: false,
        lost: false,
        asking: None,
        tail: None,
        dir: Some(PathBuf::from(format!("/store/{id}"))),
    })
}

#[test]
fn a_begun_worker_is_kept_once_its_conversation_is_known() {
    let mut drive = lead_on();
    let fx = begun(&mut drive);
    assert_eq!(kept(&fx, 1).map(|kept| kept.workers.len()), Some(0));
    let fx = said_conversation(&mut drive, 7, "c7", 1);
    let kept = kept(&fx, 1).expect("kept");
    assert_eq!(kept.workers.len(), 1);
    assert_eq!(kept.workers[0].conversation, "c7");
    assert_eq!(kept.workers[0].agent, "agent");
    assert_eq!(kept.workers[0].folder, PathBuf::from("/repo"));
    assert_eq!(kept.workers[0].turn, Some(1));
    assert!(!kept.workers[0].person);
    // Said again unchanged, nothing is written.
    assert!(said_conversation(&mut drive, 7, "c7", 1).is_empty());
}

#[test]
fn a_conversation_known_before_the_relation_is_kept_with_it() {
    let mut drive = lead_on();
    up(&mut drive);
    said_conversation(&mut drive, 7, "c7", 0);
    drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    let fx = drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    });
    assert_eq!(kept(&fx, 1).unwrap().workers[0].conversation, "c7");
}

#[test]
fn a_worker_the_person_took_is_kept_held() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    let fx = said_conversation(&mut drive, 7, "c7", 2);
    assert!(kept(&fx, 1).unwrap().workers[0].person);
    assert!(drive.last(7).unwrap().person);
    let fx = drive.give_back(7, 2, true).expect("offered");
    assert!(!kept(&fx, 1).unwrap().workers[0].person);
    assert!(!drive.last(7).unwrap().person);
}

/// A worker put on a fresh conversation counts its prompts from nothing, so
/// the person's first prompt there holds it, however many the lead had sent
/// in the one before.
#[test]
fn a_worker_on_a_new_conversation_is_held_by_the_persons_first_prompt() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 3);
    turn_sent(&mut drive, 7, 2, Some((Intake::Sent, 3)));
    said_conversation(&mut drive, 7, "c8", 0);
    assert!(!drive.last(7).unwrap().person, "moving is not a prompt");
    let fx = said_conversation(&mut drive, 7, "c8", 1);
    assert!(kept(&fx, 1).unwrap().workers[0].person);
    assert!(drive.last(7).unwrap().person);
}

/// A worker resumed on a past conversation counts from what that one had
/// sent, so moving there holds nothing and the person's next prompt does.
#[test]
fn a_worker_resumed_elsewhere_is_held_by_the_persons_next_prompt() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    said_conversation(&mut drive, 7, "past", 5);
    assert!(!drive.last(7).unwrap().person, "moving is not a prompt");
    said_conversation(&mut drive, 7, "past", 6);
    assert!(drive.last(7).unwrap().person);
}

#[test]
fn a_lead_turn_never_reads_as_the_persons() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    // The lead's own prompt is counted before its turn is.
    said_conversation(&mut drive, 7, "c7", 2);
    let fx = turn_sent(&mut drive, 7, 2, Some((Intake::Sent, 2)));
    assert!(
        shown(&fx).contains(&r#"TurnAnswer 7 Ok("turn 2 accepted")"#.to_string()),
        "{fx:?}"
    );
    assert!(!drive.last(7).unwrap().person);
    let kept = kept(&fx, 1).unwrap();
    assert!(!kept.workers[0].person);
    assert_eq!(kept.workers[0].turn, Some(2));
}

#[test]
fn closing_a_worker_keeps_a_closed_record() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    let handle = drive.handle_of(7).unwrap();
    let fx = drive.forget(7);
    let kept = kept(&fx, 1).expect("kept");
    assert!(kept.workers.is_empty());
    assert_eq!(kept.closed, [KeptClosed { handle, why: None }]);
}

#[test]
fn closing_the_lead_releases_its_workers() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    let handle = drive.handle_of(7).unwrap();
    let fx = drive.forget(1);
    assert!(shown(&fx).contains(&"Changed".to_string()), "{fx:?}");
    assert_eq!(keep_at(&fx, 1), Some((store("c1"), None, false)));
    let kept = kept(&fx, 1).expect("kept");
    assert_eq!(handles_kept(kept), [handle.as_str()]);
    assert!(kept.closed.is_empty());
    // Listed under its own project, the person's, until its lead is back.
    assert_eq!(drive.lead_of(7), None);
}

#[test]
fn a_released_worker_still_open_is_taken_back_by_its_lead() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    let handle = drive.handle_of(7).unwrap();
    let kept = kept(&drive.forget(1), 1).unwrap().clone();
    // Its conversation opened again, in session 3.
    said_conversation(&mut drive, 3, "c1", 0);
    let fx = drive.take_back(3, &kept);
    assert!(shown(&fx).contains(&"Changed".to_string()), "{fx:?}");
    assert_eq!(self::kept(&fx, 3), None, "the file holds it already");
    assert_eq!(drive.lead_of(7), Some(3));
    assert!(matches!(
        drive.find(3, &handle, |_| true),
        Ok(Found::Open { uid: 7 })
    ));
    assert_eq!(drive.opened_by(3), [7]);
    // Open already: nothing comes back a second time.
    assert!(drive.back(3, kept, &projects()).is_empty());
}

#[test]
fn a_released_worker_comes_back_with_its_lead_in_a_later_run() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    let kept = kept(&drive.forget(1), 1).unwrap().clone();
    let mut later = ControlDrive::default();
    later.switch(3, true);
    assert!(later.take_back(3, &kept).is_empty());
    assert_eq!(later.back(3, kept, &projects()).len(), 1);
}

#[test]
fn a_released_worker_the_person_closes_ends_for_good() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    let handle = drive.handle_of(7).unwrap();
    let _ = drive.forget(1);
    let fx = drive.forget(7);
    // The released lead's last write: nothing held, the worker ended.
    assert_eq!(keep_at(&fx, 1), Some((store("c1"), None, true)));
    let kept = kept(&fx, 1).unwrap().clone();
    assert!(kept.workers.is_empty());
    assert_eq!(
        kept.closed,
        [KeptClosed {
            handle: handle.clone(),
            why: None
        }]
    );
    // Its lead back finds it closed.
    let mut later = ControlDrive::default();
    later.switch(3, true);
    assert!(later.back(3, kept, &projects()).is_empty());
    assert!(matches!(
        later.find(3, &handle, |_| false),
        Ok(Found::Closed)
    ));
    assert!(later.find(4, &handle, |_| false).is_err(), "not another's");
}

#[test]
fn a_lead_with_no_conversation_kept_ends_its_workers() {
    let mut drive = lead_on();
    begun(&mut drive);
    let handle = drive.handle_of(7).unwrap();
    drive.handle(Input::WindowClosed { uids: vec![1] });
    let fx = drive.forget(1);
    assert_eq!(kept(&fx, 1), None, "nowhere to write: {fx:?}");
    assert_eq!(drive.lead_of(7), None);
    assert_eq!(drive.handle_of(7), None);
    assert!(matches!(
        drive.find(1, &handle, |_| true),
        Ok(Found::Closed)
    ));
}

/// A connected chat whose model option offers `weak` and `strong`, with
/// `current` in force.
fn on_model(current: &str) -> Chat {
    use crate::acp::{AcpEvent, ConfigChoice, ConfigOption};
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    // The agent's end stays open for the picks sent to it.
    std::mem::forget(rx);
    let mut chat = Chat::default();
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    let choice = |value: &str| ConfigChoice {
        value: value.into(),
        name: value.into(),
        description: None,
    };
    chat.apply(AcpEvent::ConfigOptions(vec![ConfigOption {
        id: "model".into(),
        name: "Model".into(),
        category: Some("model".into()),
        current: Some(current.into()),
        choices: vec![choice("weak"), choice("strong")],
    }]));
    chat
}

fn woke_on(drive: &mut ControlDrive, chat: &Chat) -> Vec<String> {
    shown(&drive.handle(Input::Woke {
        uid: 7,
        chat: Some(chat),
        lead_here: true,
    }))
}

#[test]
fn a_turn_with_a_model_picks_before_sending() {
    let mut drive = lead_on();
    begun(&mut drive);
    let fx = drive.turn_with_picks(7, 2, "next".into(), Some("strong".into()));
    let shown = shown(&fx);
    assert_eq!(shown[0], "Watch 7");
    assert!(shown[1].starts_with("Arm "), "{shown:?}");
    assert_eq!(woke_on(&mut drive, &on_model("weak")), ["Pick 7"]);
}

#[test]
fn a_turn_with_a_model_sends_once_in_force() {
    let mut drive = lead_on();
    begun(&mut drive);
    let _ = drive.turn_with_picks(7, 2, "next".into(), Some("strong".into()));
    assert_eq!(
        woke_on(&mut drive, &on_model("strong")),
        ["Unwatch 7", "Send 7 2 next"]
    );
    // Over: a later wake is no turn's.
    assert_eq!(woke_on(&mut drive, &on_model("strong")), ["Unwatch 7"]);
}

/// A Claude worker at *Manual* whose agent went to `mode` by itself.
fn gone_to(mode: &str) -> Chat {
    use crate::acp::{AcpEvent, Mode};
    let mut chat = on_model("weak");
    chat.set_native(Some(&crate::config::Preset::ClaudeCode.info().native));
    chat.apply(AcpEvent::Modes {
        current: Some("default".into()),
        available: ["default", "bypassPermissions"]
            .map(|id| Mode {
                id: id.into(),
                name: id.into(),
            })
            .to_vec(),
    });
    chat.apply(AcpEvent::ModeChanged(mode.into()));
    chat
}

/// A worker's agent looser than its level is put back before its next turn,
/// and the turn is refused where it will not go back.
#[test]
fn a_turn_puts_back_an_agent_looser_than_its_level() {
    use crate::acp::AcpEvent;
    use crate::chat::MODE_SELECTOR;
    use crate::workflow::Pick;
    let sent_on = |answer: AcpEvent| {
        let mut drive = lead_on();
        begun(&mut drive);
        let mut chat = gone_to("bypassPermissions");
        let (sending, fx) = drive.send_prompt(7, "w", (2, When::Now), "next", None, Some(&chat));
        assert_eq!(sending, Sending::Later);
        assert_eq!(shown(&fx)[0], "Watch 7", "not sent yet");
        assert_eq!(woke_on(&mut drive, &chat), ["Pick 7"]);
        chat.pick(&Pick::Level {
            permissions: Permissions::Manual,
            plan: false,
        });
        assert!(woke_on(&mut drive, &chat).is_empty(), "the pick is out");
        chat.apply(answer);
        woke_on(&mut drive, &chat)
    };
    let group = || MODE_SELECTOR.to_string();
    let taken = sent_on(AcpEvent::PickConfirmed {
        group: group(),
        value: "default".into(),
    });
    assert_eq!(taken, ["Unwatch 7", "Send 7 2 next"]);
    let refused = sent_on(AcpEvent::PickRefused {
        group: group(),
        why: "no".into(),
    });
    assert_eq!(refused[0], "Unwatch 7");
    assert!(
        refused[1].starts_with("TurnAnswer 7 Err") && refused[1].contains("still at Bypass"),
        "{refused:?}"
    );
}

#[test]
fn a_model_not_offered_refuses_the_turn() {
    let mut drive = lead_on();
    begun(&mut drive);
    let _ = drive.turn_with_picks(7, 2, "next".into(), Some("huge".into()));
    let fx = woke_on(&mut drive, &on_model("weak"));
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], "Unwatch 7");
    assert!(
        fx[1].starts_with("TurnAnswer 7 Err") && fx[1].contains("strong"),
        "{fx:?}"
    );
}

#[test]
fn a_model_pick_that_never_answers_runs_out() {
    let mut drive = lead_on();
    begun(&mut drive);
    let fx = drive.turn_with_picks(7, 2, "next".into(), Some("strong".into()));
    let token = match fx[1] {
        Effect::Arm { token, .. } => token,
        Effect::ToolsChanged(_)
        | Effect::Start { .. }
        | Effect::Watch(_)
        | Effect::Unwatch(_)
        | Effect::Pick { .. }
        | Effect::Begin { .. }
        | Effect::Drop { .. }
        | Effect::Answer { .. }
        | Effect::Changed
        | Effect::Keep { .. }
        | Effect::Send { .. }
        | Effect::TurnAnswer { .. }
        | Effect::Note { .. }
        | Effect::RemoveCut { .. }
        | Effect::Cancel { .. }
        | Effect::WaitAnswer { .. } => panic!("{fx:?}"),
    };
    woke_on(&mut drive, &on_model("weak"));
    assert_eq!(
        shown(&drive.handle(Input::Elapsed { token })),
        [
            "Unwatch 7",
            r#"TurnAnswer 7 Err("the agent did not answer the model pick in time")"#
        ]
    );
    assert!(drive.handle(Input::Elapsed { token }).is_empty());
}

/// What lead 1 kept of one worker on `/repo`, held by the person when
/// `person` says so.
fn kept_one(person: bool) -> Kept {
    Kept {
        workers: vec![KeptWorker {
            handle: "w-00000000000000000000000000000001".into(),
            conversation: "c7".into(),
            agent: "agent".into(),
            folder: PathBuf::from("/repo"),
            dirs: vec![PathBuf::from("/x")],
            name: Some("fix".into()),
            turn: Some(3),
            text: Some("go on".into()),
            person,
            unended: false,
            cut: None,
        }],
        closed: vec![KeptClosed {
            handle: "w-00000000000000000000000000000002".into(),
            why: None,
        }],
    }
}

const BACK: &str = "w-00000000000000000000000000000001";

/// Lead 1, its conversation opened again keeping `kept`: the key its one
/// worker comes back by.
fn coming_back(drive: &mut ControlDrive, kept: Kept) -> Key {
    let begun = drive.back(1, kept, &projects());
    assert_eq!(begun.len(), 1);
    match begun.into_iter().next() {
        Some(Begun::Resolve { key, target, fx }) => {
            assert!(fx.is_empty(), "{fx:?}");
            assert!(matches!(target, Target::Project(dir) if dir == std::path::Path::new("/repo")));
            key
        }
        Some(Begun::Said(said)) => panic!("said: {said}"),
        None => panic!("nothing comes back"),
    }
}

/// Worker 9 came back for lead 1 from `kept`.
fn came_back(drive: &mut ControlDrive, kept: Kept) -> Vec<Effect> {
    let key = coming_back(drive, kept);
    let fx = drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    let resume = fx.iter().find_map(|effect| match effect {
        Effect::Start { resume, dirs, .. } => Some((resume.clone(), dirs.clone())),
        Effect::ToolsChanged(_)
        | Effect::Watch(_)
        | Effect::Unwatch(_)
        | Effect::Pick { .. }
        | Effect::Begin { .. }
        | Effect::Arm { .. }
        | Effect::Drop { .. }
        | Effect::Answer { .. }
        | Effect::Changed
        | Effect::Keep { .. }
        | Effect::Send { .. }
        | Effect::TurnAnswer { .. }
        | Effect::Note { .. }
        | Effect::RemoveCut { .. }
        | Effect::Cancel { .. }
        | Effect::WaitAnswer { .. } => None,
    });
    assert_eq!(
        resume,
        Some((Some("c7".to_string()), vec![PathBuf::from("/x")]))
    );
    drive.handle(Input::Started {
        key,
        started: Ok(9),
    })
}

#[test]
fn a_kept_worker_comes_back_under_its_lead() {
    // A new run: the lead's tools are off until the person switches them on.
    let mut drive = lead_kept();
    let fx = came_back(&mut drive, kept_one(false));
    assert_eq!(
        shown(&fx),
        ["Changed", "Keep 1 1 1"],
        "no pick, prompt or answer"
    );
    assert_eq!(drive.lead_of(9), Some(1));
    assert_eq!(drive.uid_of(BACK), Some(9));
    let last = drive.last(9).unwrap();
    assert_eq!((last.turn, last.text.as_deref()), (Some(3), Some("go on")));
    assert_eq!(drive.held(9).unwrap().dirs, [PathBuf::from("/x")]);
    // It counts under its lead and holds its folder again.
    assert_eq!(drive.opened_by(1), [9]);
    let (key, _) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    drive.switch(1, true);
    let live = World {
        live: vec![1, 9],
        ..world()
    };
    let fx = drive.handle(Input::Resolved {
        key,
        resolved: Ok(resolved()),
        world: live,
    });
    assert!(answer(&fx).is_some_and(|o| o.as_ref().unwrap_err().contains("already has a worker")));
}

#[test]
fn a_kept_worker_whose_folder_is_gone_is_closed_with_why() {
    let mut drive = lead_kept();
    let key = coming_back(&mut drive, kept_one(false));
    let why = "/repo: No such file or directory (os error 2)".to_string();
    let fx = drive.handle(Input::Resolved {
        key,
        resolved: Err(why.clone()),
        world: world(),
    });
    assert_eq!(shown(&fx), ["Keep 1 0 2"]);
    let kept = kept(&fx, 1).unwrap();
    assert!(kept.closed.contains(&KeptClosed {
        handle: BACK.into(),
        why: Some(why.clone()),
    }));
    assert!(matches!(drive.find(1, BACK, |_| false), Ok(Found::Closed)));
    assert_eq!(drive.why_closed(BACK), Some(why));
}

#[test]
fn a_kept_worker_on_a_held_folder_does_not_come_back() {
    let mut drive = lead_kept();
    let key = coming_back(&mut drive, kept_one(false));
    // Its conversation is open as an ordinary session on that folder.
    let busy = World {
        counts: vec![(PathBuf::from("/repo"), 1)],
        ..world()
    };
    let fx = drive.handle(Input::Resolved {
        key,
        resolved: Ok(resolved()),
        world: busy,
    });
    assert_eq!(shown(&fx), ["Keep 1 0 2"]);
    assert!(drive
        .why_closed(BACK)
        .is_some_and(|why| why.contains("already has a session")));
    assert_eq!(drive.uid_of(BACK), None);
}

#[test]
fn a_kept_worker_whose_lead_went_does_not_come_back() {
    let mut drive = lead_kept();
    let key = coming_back(&mut drive, kept_one(false));
    let gone = World {
        lead_here: false,
        ..world()
    };
    let fx = drive.handle(Input::Resolved {
        key,
        resolved: Ok(resolved()),
        world: gone,
    });
    assert_eq!(shown(&fx), ["Keep 1 0 2"]);
}

#[test]
fn a_held_kept_worker_comes_back_held() {
    let mut drive = lead_kept();
    came_back(&mut drive, kept_one(true));
    let last = drive.last(9).unwrap();
    assert!(last.person);
    assert_eq!(last.sent, 0);
    assert!(drive.held(9).unwrap().person);
}

#[test]
fn a_returned_worker_prompted_by_the_person_is_held() {
    let mut drive = lead_kept();
    came_back(&mut drive, kept_one(false));
    assert!(!drive.last(9).unwrap().person);
    let fx = said_conversation(&mut drive, 9, "c7", 1);
    assert!(kept(&fx, 1).unwrap().workers[0].person);
    assert!(drive.last(9).unwrap().person);
}

#[test]
fn closed_records_read_closed_after_back() {
    let mut drive = lead_kept();
    let _ = drive.back(1, kept_one(false), &projects());
    let closed = "w-00000000000000000000000000000002";
    assert!(matches!(
        drive.find(1, closed, |_| false),
        Ok(Found::Closed)
    ));
    assert_eq!(drive.why_closed(closed), None);
    assert!(drive.find(2, closed, |_| false).is_err());
}

#[test]
fn a_lead_with_workers_leads_workers() {
    let mut drive = lead_on();
    assert!(!drive.leads_workers(1));
    let (key, _) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    assert!(drive.leads_workers(1), "opening one");
    drive.handle(Input::Resolved {
        key,
        resolved: Ok(resolved()),
        world: world(),
    });
    let mut drive = lead_on();
    begun(&mut drive);
    assert!(drive.leads_workers(1));
    assert!(!drive.leads_workers(7), "a worker with none leads none");
    let _ = drive.forget(7);
    assert!(!drive.leads_workers(1), "its one worker closed");
}

/// What lead 1 kept of two workers, `A` on `/repo` and `B` on `/other`.
fn kept_two() -> Kept {
    let mut kept = kept_one(false);
    let mut b = kept.workers[0].clone();
    b.handle = "w-0000000000000000000000000000000b".into();
    b.conversation = "c8".into();
    b.folder = PathBuf::from("/other");
    kept.workers.push(b);
    kept
}

fn handles_kept(kept: &Kept) -> Vec<String> {
    kept.workers
        .iter()
        .map(|worker| worker.handle.clone())
        .collect()
}

#[test]
fn a_sibling_failing_to_come_back_keeps_the_others() {
    let b = "w-0000000000000000000000000000000b";
    let mut drive = lead_kept();
    let begun = drive.back(1, kept_two(), &projects());
    let keys: Vec<Key> = begun
        .into_iter()
        .map(|begun| match begun {
            Begun::Resolve { key, .. } => key,
            Begun::Said(said) => panic!("said: {said}"),
        })
        .collect();
    let fx = drive.handle(Input::Resolved {
        key: keys[0].clone(),
        resolved: Err("/repo: No such file or directory".into()),
        world: world(),
    });
    assert_eq!(handles_kept(kept(&fx, 1).unwrap()), [b]);
    drive.handle(Input::Resolved {
        key: keys[1].clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    let fx = drive.handle(Input::Started {
        key: keys[1].clone(),
        started: Ok(9),
    });
    assert_eq!(handles_kept(kept(&fx, 1).expect("kept once back")), [b]);
}

#[test]
fn closing_the_lead_mid_coming_back_writes_one_final_keep() {
    let (a, b) = (BACK, "w-0000000000000000000000000000000b");
    let mut drive = lead_kept();
    let keys: Vec<Key> = drive
        .back(1, kept_two(), &projects())
        .into_iter()
        .map(|begun| match begun {
            Begun::Resolve { key, .. } => key,
            Begun::Said(said) => panic!("said: {said}"),
        })
        .collect();
    drive.handle(Input::Resolved {
        key: keys[0].clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    drive.handle(Input::Started {
        key: keys[0].clone(),
        started: Ok(9),
    });
    // B is still coming back as the lead closes.
    let fx = drive.forget(1);
    let keeps: Vec<&Kept> = fx
        .iter()
        .filter_map(|effect| match effect {
            Effect::Keep { lead: 1, kept, .. } => Some(kept),
            Effect::Keep { .. }
            | Effect::ToolsChanged(_)
            | Effect::Start { .. }
            | Effect::Watch(_)
            | Effect::Unwatch(_)
            | Effect::Pick { .. }
            | Effect::Begin { .. }
            | Effect::Arm { .. }
            | Effect::Drop { .. }
            | Effect::Answer { .. }
            | Effect::Changed
            | Effect::Send { .. }
            | Effect::TurnAnswer { .. }
            | Effect::Note { .. }
            | Effect::RemoveCut { .. }
            | Effect::Cancel { .. }
            | Effect::WaitAnswer { .. } => None,
        })
        .collect();
    assert_eq!(keeps.len(), 1, "{fx:?}");
    // Both wait for the lead: the one back is released, the other parked.
    assert_eq!(handles_kept(keeps[0]), [a, b]);
    // The one kept closed stays so, and nothing else ended.
    assert_eq!(keeps[0].closed, kept_two().closed);
    assert_eq!(drive.lead_of(9), None);
    // Opened again: the one open is taken back, the parked one comes back.
    let kept = keeps[0].clone();
    let _ = drive.take_back(3, &kept);
    assert_eq!(drive.lead_of(9), Some(3));
    let begun = drive.back(3, kept, &projects());
    let coming: Vec<String> = begun
        .into_iter()
        .map(|begun| match begun {
            Begun::Resolve { key, .. } => key.1,
            Begun::Said(said) => panic!("said: {said}"),
        })
        .collect();
    assert_eq!(coming, [b]);
}

#[test]
fn a_lead_closed_or_switched_off_ends_its_turns_waiting_on_a_model() {
    let mut drive = lead_on();
    begun(&mut drive);
    let _ = drive.turn_with_picks(7, 2, "next".into(), Some("strong".into()));
    let fx = shown(&drive.switch(1, false));
    assert!(
        fx.contains(&r#"TurnAnswer 7 Err("the lead's tools were switched off")"#.to_string()),
        "{fx:?}"
    );
    assert!(
        woke_on(&mut drive, &on_model("strong")) == ["Unwatch 7"],
        "nothing sent"
    );

    let mut drive = lead_on();
    begun(&mut drive);
    let _ = drive.turn_with_picks(7, 2, "next".into(), Some("strong".into()));
    let fx = shown(&drive.forget(1));
    assert!(
        fx.contains(&r#"TurnAnswer 7 Err("the lead was closed")"#.to_string()),
        "{fx:?}"
    );
}

#[test]
fn a_turn_waiting_on_its_model_refuses_another() {
    let mut drive = lead_on();
    begun(&mut drive);
    assert_eq!(drive.turn_waiting(7, 2, "next"), None);
    let _ = drive.turn_with_picks(7, 2, "next".into(), Some("strong".into()));
    let waiting = "turn 2 is waiting on its model pick".to_string();
    assert_eq!(drive.turn_waiting(7, 2, "next"), Some(Ok(waiting.clone())));
    assert_eq!(drive.turn_waiting(7, 3, "other"), Some(Err(waiting)));
}

#[test]
fn a_worker_coming_back_counts_under_its_leads_cap() {
    let mut drive = lead_on();
    let _back = coming_back(&mut drive, kept_one(false));
    let (key, _) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    let three = World {
        opened: (2..5).map(|uid| (uid, PathBuf::from("/x"))).collect(),
        ..world()
    };
    let fx = drive.handle(Input::Resolved {
        key,
        resolved: Ok(resolved()),
        world: three,
    });
    let why = answer(&fx).unwrap().as_ref().unwrap_err();
    assert!(
        why.contains("4 sessions open") && why.contains("coming back"),
        "{why}"
    );
}

#[test]
fn a_late_start_of_a_coming_back_that_failed_drops_its_project() {
    let mut drive = lead_kept();
    let key = coming_back(&mut drive, kept_one(false));
    // A worktree no project of the window holds: its project is added.
    let added = Resolved {
        same: Vec::new(),
        ..resolved()
    };
    drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(added),
        world: world(),
    });
    let _ = drive.forget(1);
    let fx = drive.handle(Input::Started {
        key,
        started: Ok(9),
    });
    assert_eq!(shown(&fx), ["Drop 9 true"]);
    let root = fx.iter().find_map(|effect| match effect {
        Effect::Drop { root, .. } => Some(root.clone()),
        Effect::ToolsChanged(_)
        | Effect::Start { .. }
        | Effect::Watch(_)
        | Effect::Unwatch(_)
        | Effect::Pick { .. }
        | Effect::Begin { .. }
        | Effect::Arm { .. }
        | Effect::Answer { .. }
        | Effect::Changed
        | Effect::Keep { .. }
        | Effect::Send { .. }
        | Effect::TurnAnswer { .. }
        | Effect::Note { .. }
        | Effect::RemoveCut { .. }
        | Effect::Cancel { .. }
        | Effect::WaitAnswer { .. } => None,
    });
    assert_eq!(root, Some(PathBuf::from("/repo")));
}

#[test]
fn a_lead_keeps_only_its_newest_ended_workers() {
    let mut drive = ControlDrive::default();
    let closed: Vec<KeptClosed> = (0..70)
        .map(|n| KeptClosed {
            handle: format!("w-{n:032x}"),
            why: None,
        })
        .collect();
    let seventy = Kept {
        workers: Vec::new(),
        closed,
    };
    let _ = drive.back(1, seventy, &projects());
    let fx = said_conversation(&mut drive, 1, "c1", 0);
    let written = kept(&fx, 1).expect("kept");
    assert_eq!(written.closed.len(), 64);
    assert_eq!(
        written.closed[0].handle,
        format!("w-{:032x}", 6),
        "the oldest went"
    );
    assert_eq!(written.closed[63].handle, format!("w-{:032x}", 69));
    let oldest = format!("w-{:032x}", 0);
    assert!(drive.find(1, &oldest, |_| false).is_err());
}

#[test]
fn ended_workers_stay_with_the_conversation_they_ended_in() {
    let mut drive = lead_kept();
    said_conversation(&mut drive, 1, "c1", 0);
    let _ = drive.back(1, kept_one(false), &projects());
    let closed = "w-00000000000000000000000000000002";
    // Resume in this session: the lead's session goes on another
    // conversation, leading no worker.
    let fx = drive.handle(Input::Resolved {
        key: (1, BACK.to_string()),
        resolved: Err("gone".into()),
        world: world(),
    });
    assert!(kept(&fx, 1).is_some());
    let fx = said_conversation(&mut drive, 1, "c2", 0);
    assert!(kept(&fx, 1).is_none(), "nothing moves: {fx:?}");
    assert!(drive.find(1, closed, |_| false).is_err());
    // A worker opened on the new conversation writes there, and leaves the
    // file of the one before alone.
    drive.switch(1, true);
    let fx = begun(&mut drive);
    assert_eq!(keep_at(&fx, 1), Some((store("c2"), None, false)));
}

#[test]
fn a_lead_turn_is_kept_unended_until_it_ends() {
    let mut drive = lead_on();
    begun(&mut drive);
    let fx = said_busy(&mut drive, 7, "c7", 1);
    assert!(
        kept(&fx, 1).unwrap().workers[0].unended,
        "its first turn runs"
    );
    let fx = said_over(&mut drive, 7, "c7", 1, true);
    assert!(!kept(&fx, 1).unwrap().workers[0].unended, "and ended");
    assert!(said_over(&mut drive, 7, "c7", 1, true).is_empty());
}

#[test]
fn a_worker_coming_back_keeps_its_turn_unended_until_a_new_one() {
    let mut drive = lead_kept();
    let mut kept_unended = kept_one(false);
    kept_unended.workers[0].unended = true;
    came_back(&mut drive, kept_unended);
    assert!(drive.held(9).unwrap().unended);
    // Idle and connected, it has run nothing in this run.
    let fx = said_over(&mut drive, 9, "c7", 0, true);
    assert!(
        kept(&fx, 1).is_none_or(|kept| kept.workers[0].unended),
        "{fx:?}"
    );
    assert!(drive.held(9).unwrap().unended);
    let _ = turn_sent(&mut drive, 9, 4, Some((Intake::Sent, 1)));
    said_busy(&mut drive, 9, "c7", 1);
    let fx = said_over(&mut drive, 9, "c7", 1, true);
    assert!(!kept(&fx, 1).unwrap().workers[0].unended);
}

#[test]
fn a_link_lost_mid_turn_keeps_it_unended() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_over(&mut drive, 7, "c7", 1, false);
    assert!(drive.held(7).unwrap().unended);
}

#[test]
fn workers_come_back_in_the_order_kept() {
    let mut drive = lead_kept();
    let keys: Vec<Key> = drive
        .back(1, kept_two(), &projects())
        .into_iter()
        .map(|begun| match begun {
            Begun::Resolve { key, .. } => key,
            Begun::Said(said) => panic!("said: {said}"),
        })
        .collect();
    for (key, folder) in keys.iter().zip(["/repo", "/other"]) {
        let at = Resolved {
            folder: PathBuf::from(folder),
            ..resolved()
        };
        drive.handle(Input::Resolved {
            key: key.clone(),
            resolved: Ok(at),
            world: world(),
        });
    }
    // The second kept starts first, so it has the lower uid.
    drive.handle(Input::Started {
        key: keys[1].clone(),
        started: Ok(11),
    });
    drive.handle(Input::Started {
        key: keys[0].clone(),
        started: Ok(12),
    });
    let uids: Vec<u64> = drive.workers_of(1).iter().map(|w| w.uid).collect();
    assert_eq!(uids, [12, 11]);
}

#[test]
fn an_opening_worker_lists_after_the_older_ones() {
    let mut drive = lead_on();
    begun(&mut drive);
    let mut second = asked("more");
    second.request = "r2".into();
    second.project = "repo".into();
    let (key, _) = resolves(drive.open_worker(second, &projects(), Permissions::Bypass));
    let other = Resolved {
        folder: PathBuf::from("/other"),
        ..resolved()
    };
    drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(other),
        world: world(),
    });
    drive.handle(Input::Started {
        key,
        started: Ok(3),
    });
    let uids: Vec<u64> = drive.workers_of(1).iter().map(|w| w.uid).collect();
    assert_eq!(uids, [7, 3]);
}

#[test]
fn a_lead_may_not_leave_its_conversation() {
    let mut drive = lead_on();
    assert_eq!(drive.may_leave_conversation(1, false, false), Ok(()));
    let (key, _) = resolves(drive.open_worker(asked("go"), &projects(), Permissions::Bypass));
    assert_eq!(
        drive.may_leave_conversation(1, false, false),
        Err(ResumeRefused::LeadsWorkers),
        "one opening"
    );
    let _ = drive.handle(Input::Resolved {
        key,
        resolved: Err("gone".into()),
        world: world(),
    });
    begun(&mut drive);
    assert_eq!(
        drive.may_leave_conversation(1, false, false),
        Err(ResumeRefused::LeadsWorkers)
    );
    assert_eq!(
        drive.may_leave_conversation(7, false, false),
        Ok(()),
        "a worker"
    );
    let _ = drive.forget(7);
    assert_eq!(drive.may_leave_conversation(1, false, false), Ok(()));
}

/// No session leaves its conversation while a turn runs there, which leaving
/// would throw away; a lead is refused for its workers first.
#[test]
fn no_session_leaves_its_conversation_mid_turn() {
    let mut drive = lead_on();
    assert_eq!(
        drive.may_leave_conversation(1, true, false),
        Err(ResumeRefused::TurnRunning)
    );
    begun(&mut drive);
    assert_eq!(
        drive.may_leave_conversation(1, true, false),
        Err(ResumeRefused::LeadsWorkers)
    );
}

/// No session leaves its conversation while a workflow run works in it:
/// the run would read its session as closed.
#[test]
fn no_session_leaves_its_conversation_while_a_run_works_there() {
    let mut drive = lead_on();
    assert_eq!(
        drive.may_leave_conversation(1, false, true),
        Err(ResumeRefused::RunWorks)
    );
    assert_eq!(
        drive.may_leave_conversation(1, true, true),
        Err(ResumeRefused::RunWorks),
        "the run, not its turn, is what to stop"
    );
    begun(&mut drive);
    assert_eq!(
        drive.may_leave_conversation(1, false, true),
        Err(ResumeRefused::LeadsWorkers)
    );
}

#[test]
fn a_conversation_open_anywhere_is_not_resumed_again() {
    let drive = ControlDrive::default();
    assert_eq!(
        drive.may_resume("c1", &["c1".into()]),
        Err(ResumeRefused::AlreadyOpen)
    );
    assert_eq!(drive.may_resume("c2", &["c1".into()]), Ok(()));
    assert_eq!(drive.may_resume("c1", &[]), Ok(()));
}

#[test]
fn a_turn_goes_as_a_send_and_is_answered_once_it_went() {
    let mut drive = lead_on();
    begun(&mut drive);
    let (sending, fx) = drive.send_prompt(
        7,
        "w",
        (2, When::Now),
        "next",
        None,
        Some(&on_model("weak")),
    );
    assert_eq!(sending, Sending::Later);
    assert_eq!(shown(&fx), ["Send 7 2 next"]);
    let fx = turn_sent(&mut drive, 7, 2, Some((Intake::Sent, 2)));
    let shown = shown(&fx);
    assert!(shown[0].starts_with("Keep 1 "), "{shown:?}");
    assert_eq!(shown[1], r#"TurnAnswer 7 Ok("turn 2 accepted")"#);
    assert_eq!(drive.last(7).unwrap().turn, Some(2));
}

#[test]
fn a_turn_sent_again_is_said_and_sends_nothing() {
    let mut drive = lead_on();
    begun(&mut drive);
    let _ = drive.send_prompt(
        7,
        "w",
        (2, When::Now),
        "next",
        None,
        Some(&on_model("weak")),
    );
    let _ = turn_sent(&mut drive, 7, 2, Some((Intake::Sent, 2)));
    let mut chat = connected();
    chat.prompts_sent = 2;
    let (sending, fx) = drive.send_prompt(7, "w", (2, When::Now), "next", None, Some(&chat));
    assert_eq!(sending, Sending::Said(Ok("turn 2 already sent".into())));
    assert!(fx.is_empty());
}

#[test]
fn a_turn_to_a_worker_still_connecting_is_refused() {
    let mut drive = lead_on();
    begun(&mut drive);
    let (sending, fx) = drive.send_prompt(7, "w", (2, When::Now), "next", None, None);
    assert!(matches!(sending, Sending::Said(Err(_))), "{sending:?}");
    assert!(fx.is_empty());
    let (sending, fx) = drive.send_prompt(7, "w", (1, When::Now), "go", None, None);
    assert_eq!(sending, Sending::Said(Err("w is still connecting".into())));
    assert!(fx.is_empty());
}

#[test]
fn a_turn_with_a_model_waits_on_it() {
    let mut drive = lead_on();
    begun(&mut drive);
    let (sending, fx) = drive.send_prompt(
        7,
        "w",
        (2, When::Now),
        "next",
        Some("strong".into()),
        Some(&on_model("weak")),
    );
    assert_eq!(sending, Sending::Later);
    let shown = shown(&fx);
    assert_eq!(shown[0], "Watch 7");
    assert!(shown[1].starts_with("Arm "), "{shown:?}");
    let (sending, _) = drive.send_prompt(
        7,
        "w",
        (3, When::Now),
        "other",
        None,
        Some(&on_model("weak")),
    );
    assert_eq!(
        sending,
        Sending::Said(Err("turn 2 is waiting on its model pick".into()))
    );
}

#[test]
fn a_turn_waiting_on_its_model_is_checked_again_before_it_goes() {
    let mut drive = lead_on();
    begun(&mut drive);
    let _ = drive.send_prompt(
        7,
        "w",
        (2, When::Now),
        "next",
        Some("strong".into()),
        Some(&on_model("weak")),
    );
    // The person prompted the worker while the model was picked.
    let mut chat = on_model("strong");
    chat.prompts_sent = 3;
    let fx = woke_on(&mut drive, &chat);
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], "Unwatch 7");
    assert!(
        fx[1].starts_with("TurnAnswer 7 Err(\"the person holds this worker"),
        "{fx:?}"
    );
}

#[test]
fn a_turn_whose_session_went_before_it_was_sent_says_so() {
    let mut drive = lead_on();
    begun(&mut drive);
    let fx = turn_sent(&mut drive, 7, 2, None);
    assert_eq!(
        shown(&fx),
        [r#"TurnAnswer 7 Err("the session was closed before the turn went")"#]
    );
}

fn store(id: &str) -> PathBuf {
    PathBuf::from(format!("/store/{id}"))
}

/// Where the last `Keep` in `fx` for lead `lead` writes, the folder it
/// empties first, and whether it is the lead's last.
fn keep_at(fx: &[Effect], lead: u64) -> Option<(PathBuf, Option<PathBuf>, bool)> {
    fx.iter().rev().find_map(|effect| match effect {
        Effect::Keep {
            lead: of,
            dir,
            moved_from,
            last,
            ..
        } if *of == lead => Some((dir.clone(), moved_from.clone(), *last)),
        Effect::Keep { .. }
        | Effect::ToolsChanged(_)
        | Effect::Start { .. }
        | Effect::Watch(_)
        | Effect::Unwatch(_)
        | Effect::Pick { .. }
        | Effect::Begin { .. }
        | Effect::Arm { .. }
        | Effect::Drop { .. }
        | Effect::Answer { .. }
        | Effect::Changed
        | Effect::Send { .. }
        | Effect::TurnAnswer { .. }
        | Effect::Note { .. }
        | Effect::RemoveCut { .. }
        | Effect::Cancel { .. }
        | Effect::WaitAnswer { .. } => None,
    })
}

#[test]
fn a_lead_with_no_folder_yet_writes_nothing() {
    let mut drive = ControlDrive::default();
    drive.switch(1, true);
    let fx = begun(&mut drive);
    assert_eq!(keep_at(&fx, 1), None, "{fx:?}");
    let fx = said_conversation(&mut drive, 1, "c1", 0);
    assert_eq!(keep_at(&fx, 1), Some((store("c1"), None, false)));
}

#[test]
fn a_lead_whose_conversation_moved_removes_its_old_file() {
    let mut drive = lead_on();
    begun(&mut drive);
    let fx = said_conversation(&mut drive, 1, "c2", 0);
    assert_eq!(
        keep_at(&fx, 1),
        Some((store("c2"), Some(store("c1")), false))
    );
    let fx = said_conversation(&mut drive, 7, "c7", 1);
    assert_eq!(keep_at(&fx, 1), Some((store("c2"), None, false)));
}

#[test]
fn a_closed_lead_writes_its_last_keep_where_its_conversation_was() {
    let mut drive = lead_on();
    begun(&mut drive);
    let _ = drive.forget(7);
    let fx = drive.forget(1);
    let keeps: Vec<_> = fx
        .iter()
        .filter(|effect| keep_at(std::slice::from_ref(*effect), 1).is_some())
        .collect();
    assert_eq!(keeps.len(), 1, "{fx:?}");
    assert_eq!(keep_at(&fx, 1), Some((store("c1"), None, true)));
    // Where it wrote is forgotten with it.
    let fx = said_conversation(&mut drive, 1, "c9", 0);
    assert_eq!(keep_at(&fx, 1), Some((store("c9"), None, false)));
}

#[test]
fn a_closed_window_rewrites_no_kept_file() {
    let mut drive = lead_kept();
    let key = coming_back(&mut drive, kept_one(false));
    drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    assert!(drive
        .handle(Input::WindowClosed { uids: vec![1] })
        .is_empty());
    let fx = drive.handle(Input::Started {
        key,
        started: Err("the window closed".into()),
    });
    assert_eq!(keep_at(&fx, 1), None, "{fx:?}");
}

#[test]
fn a_dead_leads_late_failure_does_not_overwrite_a_new_lead() {
    let mut drive = lead_kept();
    let key = coming_back(&mut drive, kept_one(false));
    let _ = drive.handle(Input::WindowClosed { uids: vec![1] });
    // Its conversation opened again in another window, by lead 2.
    said_conversation(&mut drive, 2, "c1", 0);
    // The old lead's worker, still coming back, fails late.
    let fx = drive.handle(Input::Resolved {
        key,
        resolved: Err("/repo: No such file or directory".into()),
        world: world(),
    });
    assert_eq!(keep_at(&fx, 1), None, "{fx:?}");
}

#[test]
fn a_restart_after_a_lost_turn_keeps_it_unended() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_busy(&mut drive, 7, "c7", 1);
    // The link is lost mid-turn.
    said_over(&mut drive, 7, "c7", 1, false);
    // The agent restarted: a new chat with the count carried, idle.
    let fx = said_over(&mut drive, 7, "c7", 1, true);
    assert!(
        kept(&fx, 1).is_none_or(|kept| kept.workers[0].unended),
        "{fx:?}"
    );
    assert!(drive.held(7).unwrap().unended);
}

#[test]
fn a_turn_seen_running_then_over_clears_unended() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    // Over with no running seen since the turn went: a count alone.
    said_over(&mut drive, 7, "c7", 1, true);
    assert!(drive.held(7).unwrap().unended);
    said_busy(&mut drive, 7, "c7", 1);
    let fx = said_over(&mut drive, 7, "c7", 1, true);
    assert!(!kept(&fx, 1).unwrap().workers[0].unended);
    assert!(!drive.held(7).unwrap().unended);
}

#[test]
fn closing_a_lead_asks_about_its_workers_whatever_runs() {
    use crate::chat::drive::Closing;
    let mut drive = lead_on();
    assert_eq!(drive.close_asks(1, Closing::Now), CloseAsks::Now);
    assert_eq!(drive.close_asks(1, Closing::Ask), CloseAsks::Turn);
    begun(&mut drive);
    assert_eq!(
        drive.close_asks(1, Closing::Now),
        CloseAsks::Workers(vec![7])
    );
    assert_eq!(
        drive.close_asks(1, Closing::Ask),
        CloseAsks::Workers(vec![7])
    );
    // A worker leading none asks only about its own turn.
    assert_eq!(drive.close_asks(7, Closing::Now), CloseAsks::Now);
    // Its workers close first, then the lead.
    assert_eq!(drive.close_all(1), [7, 1]);
}

#[test]
fn a_worker_whose_window_closed_comes_back_with_its_lead() {
    let mut drive = lead_on();
    begun(&mut drive);
    let fx = said_conversation(&mut drive, 7, "c7", 1);
    let kept = kept(&fx, 1).unwrap().clone();
    drive.handle(Input::WindowClosed { uids: vec![1, 7] });
    // Its lead's conversation opened again in this run, in session 3.
    assert!(drive.take_back(3, &kept).is_empty());
    assert_eq!(drive.back(3, kept, &projects()).len(), 1);
}

#[test]
fn a_released_worker_whose_window_closed_comes_back_rather_than_taken() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_conversation(&mut drive, 7, "c7", 1);
    let kept = kept(&drive.forget(1), 1).unwrap().clone();
    let fx = drive.handle(Input::WindowClosed { uids: vec![7] });
    assert!(fx.is_empty(), "the file holds it already: {fx:?}");
    let _ = drive.take_back(3, &kept);
    assert_eq!(drive.lead_of(7), None, "a session that is gone");
    assert_eq!(drive.back(3, kept, &projects()).len(), 1);
}

/// A worker opened on a worktree the window's project does not record yet:
/// the project its folder is placed in is the one its answer names.
#[test]
fn a_worker_on_an_unrecorded_worktree_names_the_project_it_was_placed_in() {
    let mut drive = lead_on();
    let open = Open {
        project: "/repo".into(),
        ..asked("go")
    };
    let (key, _) = resolves(drive.open_worker(open, &[], Permissions::Bypass));
    drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    drive.handle(Input::Placed {
        key: key.clone(),
        project: "Repo".into(),
    });
    drive.handle(Input::Started {
        key: key.clone(),
        started: Ok(7),
    });
    drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    let fx = drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    });
    let said = answer(&fx).unwrap().as_ref().unwrap();
    assert!(said.contains("project: Repo\nfolder: /repo\n"), "{said}");
}

/// The notes in `fx`, each with the lead it is for.
fn notes(fx: &[Effect]) -> Vec<(u64, String)> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Note { lead, text } => Some((*lead, text.clone())),
            Effect::ToolsChanged(_)
            | Effect::Start { .. }
            | Effect::Watch(_)
            | Effect::Unwatch(_)
            | Effect::Pick { .. }
            | Effect::Begin { .. }
            | Effect::Arm { .. }
            | Effect::Drop { .. }
            | Effect::Answer { .. }
            | Effect::Changed
            | Effect::Keep { .. }
            | Effect::Send { .. }
            | Effect::TurnAnswer { .. }
            | Effect::RemoveCut { .. }
            | Effect::Cancel { .. }
            | Effect::WaitAnswer { .. } => None,
        })
        .collect()
}

/// Worker 7 said its turn over, with `waiting` and `lost` as given.
fn said_card(drive: &mut ControlDrive, waiting: bool, lost: bool) -> Vec<Effect> {
    drive.handle(Input::Conversation {
        uid: 7,
        session_id: "c7".into(),
        prompts_sent: 1,
        turn_over: !lost,
        busy: false,
        waiting,
        lost,
        asking: None,
        tail: None,
        dir: Some(PathBuf::from("/store/c7")),
    })
}

/// **A lead is told when its worker's turn ends**, once, so it can end its
/// own turn after a send rather than ask again and again.
#[test]
fn the_lead_is_told_once_its_workers_turn_ends() {
    let mut drive = lead_on();
    begun(&mut drive);
    assert!(notes(&said_busy(&mut drive, 7, "c7", 1)).is_empty());
    let told = notes(&said_over(&mut drive, 7, "c7", 1, true));
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, 1);
    assert!(told[0].1.starts_with("onehand: worker "), "{told:?}");
    assert!(told[0].1.contains("ended turn"), "{told:?}");
    assert!(told[0].1.ends_with("with no reply."), "{told:?}");
    assert!(notes(&said_over(&mut drive, 7, "c7", 1, true)).is_empty());
}

/// A card starting to wait, and the link lost, are each told once, when
/// they start.
#[test]
fn a_card_waiting_and_a_lost_agent_are_told_as_they_start() {
    let mut drive = lead_on();
    begun(&mut drive);
    let told = notes(&said_card(&mut drive, true, false));
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].1.contains("waits on a person"), "{told:?}");
    assert!(notes(&said_card(&mut drive, true, false)).is_empty());
    let told = notes(&said_card(&mut drive, false, true));
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].1.contains("lost its agent"), "{told:?}");
    assert!(notes(&said_card(&mut drive, false, true)).is_empty());
}

/// Nothing is told to a lead whose tools are off, nor of a worker the
/// person holds: it is theirs to follow.
#[test]
fn a_lead_switched_off_or_a_worker_the_person_holds_is_not_told() {
    let mut drive = lead_on();
    begun(&mut drive);
    drive.switch(1, false);
    assert!(notes(&said_card(&mut drive, true, false)).is_empty());

    let mut drive = lead_on();
    begun(&mut drive);
    // A second prompt the lead did not send: the person's.
    said_busy(&mut drive, 7, "c7", 2);
    assert!(notes(&said_over(&mut drive, 7, "c7", 2, true)).is_empty());
    assert!(notes(&said_card(&mut drive, true, false)).is_empty());
}

/// Worker 7 said its turn over, its last message ending as `tail` says.
fn said_tail(drive: &mut ControlDrive, tail: Option<&str>) -> Vec<(u64, String)> {
    assert!(notes(&said_busy(drive, 7, "c7", 1)).is_empty());
    notes(&drive.handle(Input::Conversation {
        uid: 7,
        session_id: "c7".into(),
        prompts_sent: 1,
        turn_over: true,
        busy: false,
        waiting: false,
        lost: false,
        asking: None,
        tail: tail.map(str::to_string),
        dir: Some(PathBuf::from("/store/c7")),
    }))
}

/// **The turn-end note says what the worker answered**, its last lines
/// quoted, so a lead often needs no `read_worker` at all.
#[test]
fn a_turn_end_note_carries_the_replys_tail() {
    let mut drive = lead_on();
    begun(&mut drive);
    let told = said_tail(&mut drive, Some("done: 3 files\nall tests pass"));
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].1.ends_with(
            "ended turn 1:\n> done: 3 files\n> all tests pass\nRead all of it with read_worker."
        ),
        "{told:?}"
    );
}

#[test]
fn a_turn_end_with_no_reply_says_so() {
    let mut drive = lead_on();
    begun(&mut drive);
    let told = said_tail(&mut drive, None);
    assert!(
        told[0].1.ends_with("ended turn 1 with no reply."),
        "{told:?}"
    );
}

#[test]
fn a_tail_cut_says_where() {
    let mut drive = lead_on();
    begun(&mut drive);
    let told = said_tail(&mut drive, Some("…the end"));
    assert!(told[0].1.contains(":\n> …the end\n"), "{told:?}");
}

const BRANCH: &str = "onehand/worker-0123abcd";

fn asked_cut() -> Open {
    Open {
        isolation: Isolation::Worktree,
        ..asked("go")
    }
}

/// What reading a cut open's folder found: the worktree cut for it.
fn resolved_cut() -> Resolved {
    Resolved {
        folder: PathBuf::from("/repo-w"),
        root: PathBuf::from("/repo-w"),
        same: Vec::new(),
        cut: Some(Box::new(Cut {
            repo: PathBuf::from("/repo"),
            folder: PathBuf::from("/repo-w"),
            branch: BRANCH.into(),
        })),
        ..resolved()
    }
}

/// A drive whose lead 1's cut open of `r1` started worker 7: its key.
fn up_cut(drive: &mut ControlDrive) -> Key {
    let (key, _) = resolves(drive.open_worker(asked_cut(), &projects(), Permissions::Bypass));
    let fx = drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved_cut()),
        world: world(),
    });
    assert_eq!(shown(&fx), ["Start repo-w"]);
    drive.handle(Input::Started {
        key: key.clone(),
        started: Ok(7),
    });
    key
}

/// **A worktree open cuts from a project of the window**, on a branch of
/// onehand's naming, minted fresh for each open.
#[test]
fn a_worktree_open_cuts_from_its_project() {
    let mut drive = lead_on();
    let target = match drive.open_worker(asked_cut(), &projects(), Permissions::Bypass) {
        Ok(Begun::Resolve { target, .. }) => target,
        Ok(Begun::Said(said)) => panic!("said: {said}"),
        Err(why) => panic!("refused: {why}"),
    };
    let Target::Cut { project, branch } = target else {
        panic!("not cut");
    };
    assert_eq!(project, PathBuf::from("/repo"));
    assert!(branch.starts_with("onehand/worker-"), "{branch}");
    assert_eq!(branch.len(), "onehand/worker-".len() + 8, "{branch}");
}

#[test]
fn a_worktree_open_names_a_project_of_the_window() {
    let mut drive = lead_on();
    let open = Open {
        project: "/elsewhere".into(),
        ..asked_cut()
    };
    let Err(why) = drive.open_worker(open, &projects(), Permissions::Bypass) else {
        panic!("opened");
    };
    assert_eq!(why, "a worktree is cut from a project of the window");
}

#[test]
fn a_worktree_open_answers_its_branch() {
    let mut drive = lead_on();
    up_cut(&mut drive);
    drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    let fx = drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    });
    let said = answer(&fx).unwrap().as_ref().unwrap();
    assert!(said.contains(&format!("\nbranch: {BRANCH}\n")), "{said}");
    assert_eq!(drive.cut_of(7).map(|cut| cut.branch.as_str()), Some(BRANCH));
}

/// **A failed open leaves no worktree behind**: what it cut goes after its
/// session, whatever step it failed at.
#[test]
fn a_failed_worktree_open_removes_its_cut() {
    let mut drive = lead_on();
    up_cut(&mut drive);
    let fx = drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Queued)),
    });
    let shown = shown(&fx);
    let drop = shown.iter().position(|e| e == "Drop 7 true");
    let removed = shown
        .iter()
        .position(|e| *e == format!("RemoveCut {BRANCH}"));
    assert!(drop.is_some() && removed > drop, "{shown:?}");
    assert_eq!(drive.cut_of(7), None);
}

#[test]
fn a_worktree_open_refused_once_cut_removes_it() {
    let mut drive = lead_on();
    let (key, _) = resolves(drive.open_worker(asked_cut(), &projects(), Permissions::Bypass));
    let full = World {
        lead_here: false,
        ..world()
    };
    let fx = drive.handle(Input::Resolved {
        key,
        resolved: Ok(resolved_cut()),
        world: full,
    });
    assert!(
        shown(&fx).contains(&format!("RemoveCut {BRANCH}")),
        "{fx:?}"
    );
}

#[test]
fn a_cut_landing_after_its_open_failed_is_removed() {
    let mut drive = lead_on();
    let (key, fx) = resolves(drive.open_worker(asked_cut(), &projects(), Permissions::Bypass));
    let Some(Effect::Arm { token, .. }) = fx.first() else {
        panic!("{fx:?}");
    };
    drive.handle(Input::Elapsed { token: *token });
    let fx = drive.handle(Input::Resolved {
        key,
        resolved: Ok(resolved_cut()),
        world: world(),
    });
    assert_eq!(shown(&fx), [format!("RemoveCut {BRANCH}")]);
}

#[test]
fn a_cut_whose_start_lands_late_is_removed_after_its_session() {
    let mut drive = lead_on();
    let (key, _) = resolves(drive.open_worker(asked_cut(), &projects(), Permissions::Bypass));
    drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved_cut()),
        world: world(),
    });
    drive.switch(1, false);
    let fx = drive.handle(Input::Started {
        key,
        started: Ok(7),
    });
    assert_eq!(
        shown(&fx),
        ["Drop 7 true".to_string(), format!("RemoveCut {BRANCH}")]
    );
}

#[test]
fn a_folder_open_cuts_nothing() {
    let mut drive = lead_on();
    up(&mut drive);
    let fx = drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Queued)),
    });
    assert!(
        !shown(&fx).iter().any(|e| e.starts_with("RemoveCut")),
        "{fx:?}"
    );
    assert_eq!(drive.cut_of(7), None);
}

/// **What was cut outlives a restart**: kept with its worker, it comes back
/// with it, so `close_worker` can still remove it.
#[test]
fn a_cut_survives_a_restart() {
    let mut drive = lead_on();
    up_cut(&mut drive);
    drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    });
    drive.handle(Input::Begun {
        uid: 7,
        facts: facts(Some(Intake::Sent)),
    });
    let fx = said_conversation(&mut drive, 7, "c7", 1);
    let kept = kept(&fx, 1).expect("kept").clone();
    assert_eq!(
        kept.workers[0].cut.as_ref().map(|cut| cut.branch.as_str()),
        Some(BRANCH)
    );
    let mut later = lead_kept();
    let key = match later.back(1, kept, &projects()).into_iter().next() {
        Some(Begun::Resolve { key, .. }) => key,
        Some(Begun::Said(said)) => panic!("said: {said}"),
        None => panic!("nothing comes back"),
    };
    // Read again as the worktree it is: nothing is cut for a worker coming
    // back.
    later.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(Resolved {
            cut: None,
            ..resolved_cut()
        }),
        world: world(),
    });
    later.handle(Input::Started {
        key,
        started: Ok(9),
    });
    assert_eq!(later.cut_of(9).map(|cut| cut.branch.as_str()), Some(BRANCH));
}

/// Lead 1's worker 7, its turn 1 running: the chat it runs on.
fn busy_worker(drive: &mut ControlDrive) -> Chat {
    begun(drive);
    said_busy(drive, 7, "c7", 1);
    let mut chat = connected();
    chat.busy = true;
    chat.prompts_sent = 1;
    chat
}

fn queue(drive: &mut ControlDrive, chat: &Chat, turn: u64, when: When) -> (Sending, Vec<String>) {
    let (sending, fx) = drive.send_prompt(7, "w", (turn, when), "next", None, Some(chat));
    (sending, shown(&fx))
}

/// **A turn queued goes once the running one ends**, answered at once.
#[test]
fn a_queued_turn_goes_when_the_turn_ends() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    let (sending, fx) = queue(&mut drive, &chat, 2, When::Queue);
    assert_eq!(sending, Sending::Said(Ok("turn 2 queued".into())));
    assert!(fx.is_empty(), "{fx:?}");
    let (again, _) = queue(&mut drive, &chat, 2, When::Queue);
    assert_eq!(again, Sending::Said(Ok("turn 2 queued".into())), "a retry");
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(fx.contains(&"Send 7 2 next".to_string()), "{fx:?}");
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(
        !fx.iter().any(|e| e.starts_with("Send")),
        "sent once: {fx:?}"
    );
}

#[test]
fn a_queue_on_an_idle_worker_sends_at_once() {
    let mut drive = lead_on();
    begun(&mut drive);
    let (sending, fx) = drive.send_prompt(
        7,
        "w",
        (2, When::Queue),
        "next",
        None,
        Some(&on_model("weak")),
    );
    assert_eq!(sending, Sending::Later);
    assert_eq!(shown(&fx), ["Send 7 2 next"]);
}

#[test]
fn a_second_queued_turn_is_refused() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    let (sending, _) = queue(&mut drive, &chat, 3, When::Queue);
    assert_eq!(
        sending,
        Sending::Said(Err("turn 2 is queued already".into()))
    );
}

/// **A steer stops the running turn**, and its turn goes once it has.
#[test]
fn a_steer_cancels_then_sends() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    let (sending, fx) = queue(&mut drive, &chat, 2, When::Steer);
    assert_eq!(
        sending,
        Sending::Said(Ok("turn 2 queued; turn 1 is being stopped".into()))
    );
    assert_eq!(fx, ["Cancel 7"]);
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(fx.contains(&"Send 7 2 next".to_string()), "{fx:?}");
}

#[test]
fn a_queued_turn_with_a_model_is_refused() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    let (sending, _) = drive.send_prompt(
        7,
        "w",
        (2, When::Queue),
        "next",
        Some("strong".into()),
        Some(&chat),
    );
    assert_eq!(
        sending,
        Sending::Said(Err(
            "a queued turn names no model: send it once the turn ends".into()
        ))
    );
}

/// **A queued turn that cannot go is told once**: the person took the
/// worker, and the turn is dropped.
#[test]
fn a_queued_turn_dropped_is_told_once() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    // The person prompted it: theirs now.
    let told = notes(&said_busy(&mut drive, 7, "c7", 2));
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0]
            .1
            .ends_with("queued turn 2 was not sent: the person holds it now."),
        "{told:?}"
    );
    let fx = shown(&said_over(&mut drive, 7, "c7", 2, true));
    assert!(
        !fx.iter()
            .any(|e| e.starts_with("Send") || e.starts_with("Note")),
        "{fx:?}"
    );
}

#[test]
fn a_queued_turn_refused_as_it_goes_is_told() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    said_over(&mut drive, 7, "c7", 1, true);
    let fx = turn_sent(&mut drive, 7, 2, Some((Intake::Queued, 1)));
    let told = notes(&fx);
    assert!(
        told[0]
            .1
            .ends_with("queued turn 2 was not sent: the prompt was not accepted."),
        "{told:?}"
    );
}

#[test]
fn send_prompt_queue_refused_while_the_person_holds_it() {
    let mut drive = lead_on();
    let mut chat = busy_worker(&mut drive);
    chat.prompts_sent = 2;
    let (sending, _) = queue(&mut drive, &chat, 2, When::Queue);
    assert!(matches!(sending, Sending::Said(Err(_))), "{sending:?}");
}

/// A queued turn kept from a looser agent is told with where the agent is.
#[test]
fn a_queued_turn_kept_from_a_looser_agent_says_why() {
    use crate::chat::drive::Refusal;
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    said_over(&mut drive, 7, "c7", 1, true);
    let why = Refusal::Looser {
        at: Permissions::Bypass,
        level: Permissions::Manual,
    };
    let fx = shown(&turn_sent(
        &mut drive,
        7,
        2,
        Some((Intake::Refused(why), 1)),
    ));
    assert!(
        fx.iter()
            .any(|e| e.contains("Bypass") && e.starts_with("Note")),
        "{fx:?}"
    );
}

/// So is one that came as onehand was changing the worker's checkout, so its
/// lead knows to send it again.
#[test]
fn a_turn_met_by_a_change_of_the_checkout_says_why() {
    use crate::chat::drive::Refusal;
    use crate::chat::SubmitBlock;
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    said_over(&mut drive, 7, "c7", 1, true);
    let why = Refusal::Blocked(SubmitBlock::Waiting("Wait a moment: renaming".into()));
    let went = Some((Intake::Refused(why), 1));
    let fx = shown(&turn_sent(&mut drive, 7, 2, went));
    assert!(
        fx.iter().any(|e| e.contains("Wait a moment: renaming")),
        "{fx:?}"
    );
}

#[test]
fn a_queued_turn_of_a_lost_agent_is_dropped_and_told() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    let told = notes(&said_card(&mut drive, false, true));
    assert!(
        told.iter()
            .any(|(_, text)| text.ends_with("queued turn 2 was not sent: its agent was lost.")),
        "{told:?}"
    );
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(!fx.iter().any(|e| e.starts_with("Send")), "{fx:?}");
}

/// **A question is told as a question**: what it asks and how to answer it,
/// rather than the card only a person answers.
#[test]
fn a_question_note_names_its_options() {
    let mut drive = lead_on();
    begun(&mut drive);
    let asks = "asks, card 5: Which? Db: A | B. Answer it with answer_question, or leave it to the person.";
    let told = notes(&drive.handle(Input::Conversation {
        uid: 7,
        session_id: "c7".into(),
        prompts_sent: 1,
        turn_over: false,
        busy: true,
        waiting: true,
        lost: false,
        asking: Some(asks.into()),
        tail: None,
        dir: Some(PathBuf::from("/store/c7")),
    }));
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].1.ends_with(&format!(" {asks}")), "{told:?}");
}

/// Lead 1, at `lead`, opening `open` as `r1`: its worker 7 up, or the
/// refusal at the call.
fn up_under(drive: &mut ControlDrive, open: Open, lead: Permissions) -> Result<(), String> {
    let (key, _) = resolves(Ok(drive.open_worker(open, &projects(), lead)?));
    drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(resolved()),
        world: world(),
    });
    drive.handle(Input::Started {
        key,
        started: Ok(7),
    });
    Ok(())
}

#[test]
fn a_named_level_past_the_leads_is_refused() {
    let mut drive = lead_on();
    let open = Open {
        permissions: Some(Permissions::Bypass),
        ..asked("go")
    };
    assert_eq!(
        up_under(&mut drive, open, Permissions::AllowEdits),
        Err("permissions bypass reach past your own: allow-edits".to_string())
    );
}

#[test]
fn a_lead_at_manual_opens_its_worker_at_manual() {
    let mut drive = lead_on();
    up_under(&mut drive, asked("go"), Permissions::Manual).unwrap();
    let fx = shown(&drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&at_manual()),
        lead_here: true,
    }));
    assert!(
        fx.iter().any(|e| e.starts_with("Begin 7")),
        "ready at manual: {fx:?}"
    );
}

#[test]
fn a_lead_names_a_level_within_its_own() {
    let mut drive = lead_on();
    let open = Open {
        permissions: Some(Permissions::Manual),
        ..asked("go")
    };
    up_under(&mut drive, open, Permissions::Bypass).unwrap();
    let fx = shown(&drive.handle(Input::Woke {
        uid: 7,
        chat: Some(&connected()),
        lead_here: true,
    }));
    assert_eq!(fx, ["Pick 7"], "allow edits lowered to manual");
}

/// **The person stopping a lead stops the turns it handed out**, and the
/// turn it queued goes nowhere.
#[test]
fn a_lead_stopped_stops_its_workers() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    assert_eq!(
        shown(&drive.handle(Input::LeadStopped { lead: 1 })),
        ["Cancel 7"]
    );
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(!fx.iter().any(|e| e.starts_with("Send")), "dropped: {fx:?}");
    assert!(
        !fx.iter().any(|e| e.contains("queued turn")),
        "unsaid: {fx:?}"
    );
}

#[test]
fn a_lead_stopped_stops_no_idle_worker_nor_anothers() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_over(&mut drive, 7, "c7", 1, true);
    assert!(drive.handle(Input::LeadStopped { lead: 1 }).is_empty());
    said_busy(&mut drive, 7, "c7", 1);
    assert!(drive.handle(Input::LeadStopped { lead: 2 }).is_empty());
}

#[test]
fn a_worker_the_person_holds_is_not_stopped() {
    let mut drive = lead_on();
    begun(&mut drive);
    said_busy(&mut drive, 7, "c7", 2);
    assert!(drive.handle(Input::LeadStopped { lead: 1 }).is_empty());
}

#[test]
fn a_worker_waiting_on_a_card_is_not_stopped() {
    let mut drive = lead_on();
    begun(&mut drive);
    drive.handle(Input::Conversation {
        uid: 7,
        session_id: "c7".into(),
        prompts_sent: 1,
        turn_over: false,
        busy: true,
        waiting: true,
        lost: false,
        asking: None,
        tail: None,
        dir: None,
    });
    assert!(drive.handle(Input::LeadStopped { lead: 1 }).is_empty());
}

/// Lead 1's worker 7, switched on by the person, with worker 9 of its own
/// on `/other`, up and running its first turn.
fn nested(drive: &mut ControlDrive) {
    begun(drive);
    said_over(drive, 7, "c7", 1, true);
    drive.switch(7, true);
    let open = Open {
        lead: 7,
        project: "other".into(),
        request: "r9".into(),
        ..asked("go")
    };
    let projects = [
        crate::control::Named::new("repo", "/repo"),
        crate::control::Named::new("other", "/other"),
    ];
    let (key, _) = resolves(drive.open_worker(open, &projects, Permissions::Bypass));
    let other = PathBuf::from("/other");
    drive.handle(Input::Resolved {
        key: key.clone(),
        resolved: Ok(Resolved {
            folder: other.clone(),
            root: other.clone(),
            same: vec![other.clone()],
            canonical: vec![(other.clone(), other.clone())],
            ..resolved()
        }),
        world: World {
            counts: vec![(other, 0)],
            live: vec![1, 7],
            ..world()
        },
    });
    drive.handle(Input::Started {
        key,
        started: Ok(9),
    });
    drive.handle(Input::Woke {
        uid: 9,
        chat: Some(&connected()),
        lead_here: true,
    });
    drive.handle(Input::Begun {
        uid: 9,
        facts: facts(Some(Intake::Sent)),
    });
    said_busy(drive, 9, "c9", 1);
}

#[test]
fn a_worker_leads_one_level_down() {
    let mut drive = lead_on();
    nested(&mut drive);
    assert_eq!(drive.lead_of(9), Some(7));
    assert!(drive.leads_workers(7));
}

#[test]
fn a_second_level_worker_leads_nothing() {
    let mut drive = lead_on();
    nested(&mut drive);
    drive.switch(9, true);
    let open = Open {
        lead: 9,
        request: "r11".into(),
        ..asked("go")
    };
    let Err(why) = drive.open_worker(open, &projects(), Permissions::Bypass) else {
        panic!("a worker two deep must not lead");
    };
    assert_eq!(
        why,
        "you are a worker's worker: you open no workers of your own"
    );
}

#[test]
fn a_worker_leading_others_closes_after_them() {
    let mut drive = lead_on();
    nested(&mut drive);
    assert_eq!(
        drive.closes_alone(7),
        Err("it leads workers still open; close them first".to_string())
    );
    assert_eq!(drive.closes_alone(9), Ok(()));
    assert_eq!(drive.close_all(1), [9, 7, 1], "the deepest first");
}

#[test]
fn a_stop_reaches_two_levels() {
    let mut drive = lead_on();
    nested(&mut drive);
    assert_eq!(
        shown(&drive.handle(Input::LeadStopped { lead: 1 })),
        ["Cancel 9"]
    );
}

/// **A wait answers once the worker's turn ends**, and only once.
#[test]
fn a_wait_answers_when_the_turn_ends() {
    let mut drive = lead_on();
    busy_worker(&mut drive);
    let fx = shown(&drive.wait(7, 30).unwrap());
    assert!(
        fx[0].starts_with("Arm ") && fx[0].ends_with(" 30s"),
        "{fx:?}"
    );
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(fx.contains(&"WaitAnswer 7 None".to_string()), "{fx:?}");
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(!fx.iter().any(|e| e.starts_with("WaitAnswer")), "{fx:?}");
}

/// Lead 1's worker 7 running, waited on for 30 seconds: the wait's token.
fn waited(drive: &mut ControlDrive) -> u64 {
    busy_worker(drive);
    match drive.wait(7, 30).unwrap()[..] {
        [Effect::Arm { token, .. }] => token,
        ref fx => panic!("{:?}", shown(fx)),
    }
}

#[test]
fn a_wait_answers_still_running_at_its_time() {
    let mut drive = lead_on();
    let token = waited(&mut drive);
    assert_eq!(
        shown(&drive.handle(Input::Elapsed { token })),
        ["WaitAnswer 7 Some(30)"]
    );
    assert!(drive.handle(Input::Elapsed { token }).is_empty(), "once");
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(!fx.iter().any(|e| e.starts_with("WaitAnswer")), "{fx:?}");
}

#[test]
fn a_second_wait_is_refused() {
    let mut drive = lead_on();
    waited(&mut drive);
    assert_eq!(
        drive.wait(7, 10).unwrap_err(),
        "a wait for it is running already"
    );
}

#[test]
fn a_wait_answers_when_its_agent_is_lost() {
    let mut drive = lead_on();
    waited(&mut drive);
    let fx = drive.handle(Input::Conversation {
        uid: 7,
        session_id: "c7".into(),
        prompts_sent: 1,
        turn_over: false,
        busy: false,
        waiting: false,
        lost: true,
        asking: None,
        tail: None,
        dir: None,
    });
    assert!(
        shown(&fx).contains(&"WaitAnswer 7 None".to_string()),
        "{:?}",
        shown(&fx)
    );
}

/// **A wait on a worker that closes is answered then**, not at its time.
#[test]
fn a_wait_answers_when_its_worker_closes() {
    let mut drive = lead_on();
    let token = waited(&mut drive);
    let fx = shown(&drive.forget(7));
    assert!(fx.contains(&"WaitAnswer 7 None".to_string()), "{fx:?}");
    assert!(drive.handle(Input::Elapsed { token }).is_empty(), "once");
}

/// **A turn queued goes nowhere once its lead stops listening**: its tools
/// switched off, or the lead closed alone.
#[test]
fn a_queued_turn_is_dropped_when_its_lead_is_switched_off() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    drive.switch(1, false);
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(!fx.iter().any(|e| e.starts_with("Send")), "{fx:?}");
}

#[test]
fn a_queued_turn_is_dropped_when_its_lead_is_closed_alone() {
    let mut drive = lead_on();
    let chat = busy_worker(&mut drive);
    queue(&mut drive, &chat, 2, When::Queue);
    let _ = drive.forget(1);
    let fx = shown(&said_over(&mut drive, 7, "c7", 1, true));
    assert!(!fx.iter().any(|e| e.starts_with("Send")), "{fx:?}");
}
