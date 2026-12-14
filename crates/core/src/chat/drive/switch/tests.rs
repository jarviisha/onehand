use super::*;
use crate::acp::{AcpEvent, ReqTx};
use crate::chat::drive::{Code, Effect, Input, Intake, Origin, Refusal, SessionDrive, Signal};
use crate::chat::model::{Chat, ChatItem, SubmitBlock, SwitchKind, UserMsg};
use crate::config::{AgentSpec, Preset};
use crate::Now;
use std::path::PathBuf;

fn now() -> Now {
    Now {
        secs: crate::chat::now_secs(),
        at: std::time::Instant::now(),
    }
}

fn claude(name: &str) -> AgentSpec {
    let mut spec = AgentSpec::of(Preset::ClaudeCode, &[]);
    spec.name = name.into();
    spec
}

fn codex() -> AgentSpec {
    AgentSpec::of(Preset::Codex, &[])
}

fn stores(from: &str, to: &str) -> Storage {
    Storage {
        from: Ok(PathBuf::from(from)),
        to: Ok(PathBuf::from(to)),
    }
}

fn ask(to: AgentSpec, storage: Storage) -> SwitchAsk {
    SwitchAsk {
        from: claude("Claude A"),
        to,
        run: false,
        on_host: false,
        starts: Ok(()),
        storage,
    }
}

fn compatible() -> SwitchAsk {
    ask(claude("Claude B"), stores("/s", "/s"))
}

fn to_codex() -> SwitchAsk {
    ask(codex(), stores("/s", "/c"))
}

fn connected_event(resumed: bool) -> AcpEvent {
    let (tx, _): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    AcpEvent::Connected {
        tx,
        resumed,
        forkable: false,
    }
}

/// A connected session, `s1`, of the entry "Claude A", holding a prompt not
/// saved yet. Its store is a path nothing is written to: saves are only built.
fn session() -> SessionDrive {
    let store = PathBuf::from("/nonexistent/onehand-switch-tests");
    let chat = Chat::new(
        1,
        PathBuf::from("/repo"),
        "Claude A".into(),
        Some(store),
        None,
    );
    let mut drive = SessionDrive::new(chat);
    drive.apply(connected_event(false), now());
    drive.apply(AcpEvent::SessionId("s1".into()), now());
    drive
        .chat
        .items
        .push(ChatItem::User(UserMsg::text("go".to_string())));
    drive
}

/// What each effect is, in words a test can compare.
fn labels(fx: &[Effect]) -> Vec<String> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Disconnect => Some("disconnect".to_string()),
            Effect::Save(_) => Some("save".to_string()),
            Effect::Connect { spec, opening } => Some(format!("connect {} {opening:?}", spec.name)),
            Effect::CommitSwitch(write) => Some(format!(
                "commit {:?} owed={}",
                write.meta.switched.as_ref().map(|note| note.kind),
                write.meta.handoff_owed
            )),
            Effect::Signal(Signal::Switched { to, kind }) => {
                Some(format!("switched {} {kind:?}", to.name))
            }
            Effect::Signal(Signal::SwitchFailed(_)) => Some("failed".to_string()),
            _ => None,
        })
        .collect()
}

/// The save among `fx`, answered as `result`.
fn answer_save(
    drive: &mut SessionDrive,
    fx: Vec<Effect>,
    result: Result<(), String>,
) -> Vec<Effect> {
    let write = fx
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Save(write) => Some(write),
            _ => None,
        })
        .expect("a save to answer");
    drive.handle(Input::Saved { write, result }, now())
}

fn apply(drive: &mut SessionDrive, event: AcpEvent) -> Vec<Effect> {
    drive.apply(event, now()).0
}

/// Up to the target's start: the switch asked, and its freeze save landed.
fn started(drive: &mut SessionDrive, ask: SwitchAsk) -> Vec<Effect> {
    let (_, fx) = drive.switch(ask, now());
    answer_save(drive, fx, Ok(()))
}

fn notice_texts(drive: &SessionDrive) -> Vec<String> {
    drive
        .items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Notice { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_compatible_switch_resumes_and_commits() {
    let mut drive = session();
    let (switching, fx) = drive.switch(compatible(), now());
    assert_eq!(switching, Switching::Started(SwitchKind::Resume));
    assert_eq!(labels(&fx), ["disconnect", "save"]);
    let fx = answer_save(&mut drive, fx, Ok(()));
    assert_eq!(labels(&fx), [r#"connect Claude B Reload("s1")"#]);
    let fx = apply(&mut drive, connected_event(true));
    assert_eq!(labels(&fx), ["commit Some(Resume) owed=false"]);
    let fx = drive.handle(Input::SwitchCommitted { result: Ok(true) }, now());
    assert_eq!(labels(&fx), ["switched Claude B Resume"]);
    assert_eq!(drive.agent, "Claude B");
    assert!(matches!(drive.items.last(), Some(ChatItem::Switched(_))));
}

#[test]
fn an_incompatible_switch_hands_off() {
    let mut drive = session();
    let fx = started(&mut drive, to_codex());
    assert_eq!(labels(&fx), ["connect Codex Fresh"]);
    let fx = apply(&mut drive, connected_event(false));
    assert_eq!(labels(&fx), ["commit Some(Handoff) owed=true"]);
}

#[test]
fn a_native_load_that_fell_back_hands_off() {
    let mut drive = session();
    started(&mut drive, compatible());
    let fx = apply(&mut drive, connected_event(false));
    assert_eq!(labels(&fx), ["commit Some(Handoff) owed=true"]);
}

#[test]
fn a_login_required_before_connected_rolls_back() {
    let mut drive = session();
    started(&mut drive, to_codex());
    let fx = apply(&mut drive, AcpEvent::LoginRequired { advice: None });
    assert_eq!(labels(&fx), [r#"connect Claude A Reload("s1")"#, "failed"]);
    assert!(notice_texts(&drive)
        .iter()
        .any(|text| text.starts_with("Couldn't switch to Codex: ")));
    assert_eq!(drive.agent, "Claude A");
}

/// Back on the old agent, which opened a session of its own rather than
/// its earlier one: it is owed the conversation on screen.
#[test]
fn a_rollback_that_fell_back_owes_a_handoff() {
    let mut drive = session();
    started(&mut drive, to_codex());
    apply(&mut drive, AcpEvent::LoginRequired { advice: None });
    assert!(!drive.handoff_owed);
    apply(&mut drive, connected_event(false));
    assert!(drive.handoff_owed);
}

/// A first start owes nothing: there is no conversation yet to carry.
#[test]
fn a_first_fresh_start_owes_nothing() {
    let chat = Chat::new(1, PathBuf::from("/repo"), "Claude A".into(), None, None);
    let mut drive = SessionDrive::new(chat);
    apply(&mut drive, connected_event(false));
    assert!(!drive.handoff_owed);
}

/// A restart waits out a commit being written, which it would otherwise
/// overwrite; a target still starting it stops, as the way out of one that
/// never comes up.
#[test]
fn a_restart_waits_only_for_the_commit() {
    use crate::chat::drive::Restarting;
    let mut drive = session();
    started(&mut drive, to_codex());
    assert!(matches!(drive.restarting(false), Restarting::Now));
    apply(&mut drive, connected_event(false));
    assert!(matches!(drive.restarting(false), Restarting::Committing));
}

#[test]
fn a_failed_commit_write_rolls_back() {
    let mut drive = session();
    started(&mut drive, to_codex());
    apply(&mut drive, connected_event(false));
    let fx = drive.handle(
        Input::SwitchCommitted {
            result: Err("disk full".into()),
        },
        now(),
    );
    assert_eq!(
        labels(&fx),
        ["disconnect", r#"connect Claude A Reload("s1")"#, "failed"]
    );
    assert_eq!(drive.agent, "Claude A");
}

#[test]
fn a_failed_freeze_save_rolls_back_without_starting_the_target() {
    let mut drive = session();
    let (_, fx) = drive.switch(to_codex(), now());
    let fx = answer_save(&mut drive, fx, Err("disk full".into()));
    let labels = labels(&fx);
    assert!(!labels.iter().any(|l| l.starts_with("connect Codex")));
    assert!(labels.contains(&r#"connect Claude A Reload("s1")"#.to_string()));
}

#[test]
fn events_before_commit_never_reach_the_conversation() {
    let mut drive = session();
    started(&mut drive, to_codex());
    apply(&mut drive, AcpEvent::SessionId("t1".into()));
    apply(&mut drive, connected_event(false));
    assert_eq!(drive.session_id.as_deref(), Some("s1"));
    drive.handle(Input::SwitchCommitted { result: Ok(true) }, now());
    assert_eq!(drive.session_id.as_deref(), Some("t1"));
    assert_eq!(drive.conversation_dir().unwrap().file_name().unwrap(), "s1");
}

#[test]
fn the_commit_names_the_new_agent_and_its_id() {
    let mut drive = session();
    started(&mut drive, to_codex());
    apply(&mut drive, AcpEvent::SessionId("t1".into()));
    let fx = apply(&mut drive, connected_event(false));
    let write = fx
        .iter()
        .find_map(|effect| match effect {
            Effect::CommitSwitch(write) => Some(write),
            _ => None,
        })
        .unwrap();
    assert_eq!(write.meta.agent, codex().name);
    assert_eq!(write.meta.current_id.as_deref(), Some("t1"));
    assert_eq!(write.meta.session_id, "s1");
}

#[test]
fn a_save_on_its_way_is_awaited_before_the_freeze_save() {
    let mut drive = session();
    let on_its_way: Vec<Effect> = drive.save().into_iter().collect();
    assert_eq!(labels(&on_its_way), ["save"]);
    drive
        .chat
        .items
        .push(ChatItem::User(UserMsg::text("more".to_string())));
    let (_, fx) = drive.switch(to_codex(), now());
    assert_eq!(
        labels(&fx),
        ["disconnect"],
        "no freeze save while one is out"
    );
    let fx = answer_save(&mut drive, on_its_way, Ok(()));
    assert_eq!(labels(&fx), ["save"]);
    let fx = answer_save(&mut drive, fx, Ok(()));
    assert_eq!(labels(&fx), ["connect Codex Fresh"]);
}

#[test]
fn a_working_subagent_is_settled_and_saved_whole() {
    let mut drive = session();
    apply(
        &mut drive,
        AcpEvent::SubagentSpawned {
            id: "t1".into(),
            name: "Explore".into(),
            task: "look".into(),
        },
    );
    let (_, fx) = drive.switch(to_codex(), now());
    let write = fx
        .iter()
        .find_map(|effect| match effect {
            Effect::Save(write) => Some(write),
            _ => None,
        })
        .expect("the freeze save");
    assert!(write
        .lines
        .iter()
        .any(|line| line.contains(r#""t":"subagent""#)));
}

#[test]
fn prompts_and_switches_are_refused_while_switching() {
    let mut drive = session();
    started(&mut drive, to_codex());
    for origin in [
        Origin::Person,
        Origin::Remote,
        Origin::Tools,
        Origin::Run,
        Origin::Issue,
    ] {
        let (intake, _) = drive.prompt("hi", &[], origin, Code::Here, now());
        assert_eq!(
            intake,
            Intake::Refused(Refusal::Blocked(SubmitBlock::Switching)),
            "{origin:?}"
        );
    }
    let (switching, fx) = drive.switch(compatible(), now());
    assert_eq!(switching, Switching::Refused(SwitchRefusal::UnderWay));
    assert!(fx.is_empty());
}

#[test]
fn refusals_stop_nothing() {
    let refused = |ask: SwitchAsk, why: SwitchRefusal| {
        let mut drive = session();
        let (switching, fx) = drive.switch(ask, now());
        assert_eq!(switching, Switching::Refused(why));
        assert!(fx.is_empty());
        assert_eq!(drive.agent, "Claude A");
    };
    refused(
        SwitchAsk {
            run: true,
            ..to_codex()
        },
        SwitchRefusal::RunWorks,
    );
    refused(
        SwitchAsk {
            on_host: true,
            ..to_codex()
        },
        SwitchRefusal::OnHost,
    );
    refused(
        SwitchAsk {
            starts: Err("codex is not on this machine".into()),
            ..to_codex()
        },
        SwitchRefusal::WontStart("codex is not on this machine".into()),
    );
    refused(
        ask(claude("Claude A"), stores("/s", "/s")),
        SwitchRefusal::SameEntry,
    );
}

#[test]
fn two_accounts_sharing_projects_continue_natively() {
    let shared = stores("/home/me/.claude/projects", "/home/me/.claude/projects");
    assert!(continues_natively(&claude("A"), &claude("B"), &shared));
    let apart = stores("/home/me/.claude/projects", "/home/me/.claude-b/projects");
    assert!(!continues_natively(&claude("A"), &claude("B"), &apart));
}

#[test]
fn an_unreadable_store_never_continues() {
    let unread = Storage {
        from: Ok(PathBuf::from("/s")),
        to: Err("no such folder".into()),
    };
    assert!(!continues_natively(&claude("A"), &claude("B"), &unread));
    let unread = Storage {
        from: Err("no such folder".into()),
        to: Ok(PathBuf::from("/s")),
    };
    assert!(!continues_natively(&claude("A"), &claude("B"), &unread));
}

#[test]
fn claude_to_codex_never_continues() {
    assert!(!continues_natively(
        &claude("A"),
        &codex(),
        &stores("/s", "/s")
    ));
    let declared = AgentSpec {
        name: "Gemini".into(),
        command: "gemini".into(),
        ..Default::default()
    };
    assert!(!continues_natively(
        &declared,
        &declared,
        &stores("/s", "/s")
    ));
}

// The hand-off a session owes its agent.

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onehand-debt-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A conversation of the entry "Claude A", kept in `store`: one prompt.
fn kept(store: &std::path::Path) -> crate::chat::store::ConversationSnapshot {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/repo"),
        "Claude A".into(),
        Some(store.to_path_buf()),
        None,
    );
    chat.session_id = Some("s1".into());
    chat.items
        .push(ChatItem::User(UserMsg::text("earlier".to_string())));
    crate::chat::store::commit(&chat.flush().unwrap()).unwrap();
    crate::chat::store::load(&chat.conversation_dir().unwrap()).unwrap()
}

/// `snapshot` reopened by an agent that could not reopen its session, and
/// what its connect said.
fn reopened(
    store: &std::path::Path,
    snapshot: crate::chat::store::ConversationSnapshot,
    resumed: bool,
) -> (SessionDrive, Vec<Effect>) {
    let mut chat = Chat::new(
        1,
        PathBuf::from("/repo"),
        "Claude A".into(),
        Some(store.to_path_buf()),
        None,
    );
    chat.resume_from(snapshot);
    let mut drive = SessionDrive::new(chat);
    let fx = apply(&mut drive, connected_event(resumed));
    (drive, fx)
}

fn fell_back(name: &str) -> (SessionDrive, PathBuf) {
    let store = temp(name);
    let (mut drive, fx) = reopened(&store, kept(&store), false);
    answer_save(&mut drive, fx, Ok(()));
    (drive, store)
}

fn person(drive: &mut SessionDrive, text: &str) -> (Intake, Vec<Effect>) {
    drive.prompt(text, &[], Origin::Person, Code::Here, now())
}

fn handoff_token(fx: &[Effect]) -> u64 {
    fx.iter()
        .find_map(|effect| match effect {
            Effect::WriteHandoff { token } => Some(*token),
            _ => None,
        })
        .expect("a hand-off to write")
}

fn written(drive: &mut SessionDrive, token: u64, result: Result<PathBuf, String>) -> Vec<Effect> {
    drive.handle(Input::HandoffWritten { token, result }, now())
}

fn prompt_text(fx: &[Effect]) -> Option<String> {
    fx.iter().find_map(|effect| match effect {
        Effect::Request(crate::acp::AcpRequest::Prompt { text, .. }) => Some(text.clone()),
        _ => None,
    })
}

/// The debt's prompt sent: the hand-off written and the person's words gone.
fn handed_off(drive: &mut SessionDrive) {
    let (_, fx) = person(drive, "fix it");
    let token = handoff_token(&fx);
    written(
        drive,
        token,
        Ok(PathBuf::from("/repo/.onehand/continued/s1.md")),
    );
    assert_eq!(person(drive, "fix it").0, Intake::Sent);
}

fn save_of(fx: Vec<Effect>) -> Box<crate::chat::store::PendingWrite> {
    fx.into_iter()
        .find_map(|effect| match effect {
            Effect::Save(write) => Some(write),
            _ => None,
        })
        .expect("a save")
}

#[test]
fn the_first_person_prompt_after_a_handoff_writes_first() {
    let (mut drive, store) = fell_back("first");
    let (intake, fx) = person(&mut drive, "fix it");
    assert_eq!(intake, Intake::HandoffFirst);
    assert!(prompt_text(&fx).is_none());
    let token = handoff_token(&fx);
    let fx = written(
        &mut drive,
        token,
        Ok(PathBuf::from("/repo/.onehand/continued/s1.md")),
    );
    assert!(fx
        .iter()
        .any(|effect| matches!(effect, Effect::PromptAgain)));
    let (intake, fx) = person(&mut drive, "fix it");
    assert_eq!(intake, Intake::Sent);
    let text = prompt_text(&fx).expect("the prompt");
    assert!(text.starts_with("fix it"));
    assert!(text.contains("This continues an earlier conversation"));
    let _ = std::fs::remove_dir_all(store);
}

#[test]
fn a_failed_handoff_write_keeps_the_words_and_the_debt() {
    let (mut drive, store) = fell_back("write-failed");
    let (_, fx) = person(&mut drive, "fix it");
    let fx = written(&mut drive, handoff_token(&fx), Err("disk full".into()));
    assert!(fx.iter().any(
        |effect| matches!(effect, Effect::Signal(Signal::HandoffFailed(why)) if why == "disk full")
    ));
    assert!(!fx
        .iter()
        .any(|effect| matches!(effect, Effect::PromptAgain)));
    assert!(drive.handoff_owed);
    assert_eq!(person(&mut drive, "fix it").0, Intake::HandoffFirst);
    let _ = std::fs::remove_dir_all(store);
}

#[test]
fn a_late_handoff_write_is_dropped() {
    let (mut drive, store) = fell_back("late");
    let (_, fx) = person(&mut drive, "fix it");
    let first = handoff_token(&fx);
    let (_, fx) = person(&mut drive, "fix it now");
    let second = handoff_token(&fx);
    assert!(written(&mut drive, first, Ok(PathBuf::from("/a.md"))).is_empty());
    let fx = written(&mut drive, second, Ok(PathBuf::from("/b.md")));
    assert!(fx
        .iter()
        .any(|effect| matches!(effect, Effect::PromptAgain)));
    let _ = std::fs::remove_dir_all(store);
}

#[test]
fn a_failed_turn_keeps_the_debt() {
    let (mut drive, store) = fell_back("turn-failed");
    handed_off(&mut drive);
    apply(
        &mut drive,
        AcpEvent::Error {
            text: "overloaded".into(),
            detail: None,
        },
    );
    apply(
        &mut drive,
        AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        },
    );
    assert!(drive.handoff_owed);
    assert_eq!(person(&mut drive, "again").0, Intake::HandoffFirst);
    let _ = std::fs::remove_dir_all(store);
}

#[test]
fn a_finished_turn_clears_the_debt_and_saves_it() {
    let (mut drive, store) = fell_back("turn-finished");
    handed_off(&mut drive);
    let fx = apply(
        &mut drive,
        AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        },
    );
    assert!(!drive.handoff_owed);
    let write = save_of(fx);
    crate::chat::store::commit(&write).unwrap();
    let snapshot = crate::chat::store::load(&drive.conversation_dir().unwrap()).unwrap();
    assert!(!snapshot.handoff_owed);
    let (intake, fx) = person(&mut drive, "next");
    assert_eq!(intake, Intake::Sent);
    assert_eq!(prompt_text(&fx).as_deref(), Some("next"));
    let _ = std::fs::remove_dir_all(store);
}

#[test]
fn a_tools_prompt_is_refused_while_a_handoff_is_owed() {
    let (mut drive, store) = fell_back("origins");
    for origin in [Origin::Tools, Origin::Run, Origin::Issue, Origin::Remote] {
        let (intake, fx) = drive.prompt("work", &[], origin, Code::Here, now());
        assert_eq!(
            intake,
            Intake::Refused(Refusal::Blocked(SubmitBlock::HandoffOwed)),
            "{origin:?}"
        );
        assert!(prompt_text(&fx).is_none());
    }
    let _ = std::fs::remove_dir_all(store);
}

#[test]
fn a_restart_that_fell_back_owes_a_handoff() {
    let store = temp("restart");
    let (drive, fx) = reopened(&store, kept(&store), false);
    assert!(drive.handoff_owed);
    match drive.items.last() {
        Some(ChatItem::Switched(note)) => {
            assert_eq!(note.kind, SwitchKind::Handoff);
            assert_eq!(
                (note.from.as_str(), note.to.as_str()),
                ("Claude A", "Claude A")
            );
            assert_eq!(note.n, 1);
        }
        _ => panic!("no divider"),
    }
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Save(_))));
    let _ = std::fs::remove_dir_all(store);
}

#[test]
fn a_fork_opening_owes_nothing() {
    let mut chat = Chat::new(1, PathBuf::from("/repo"), "Claude A".into(), None, None);
    chat.adopt_fork(crate::chat::model::ForkSeed::named("Fork"));
    chat.history
        .push(ChatItem::User(UserMsg::text("earlier".to_string())));
    let mut drive = SessionDrive::new(chat);
    apply(&mut drive, connected_event(false));
    assert!(!drive.handoff_owed);
    assert!(!drive
        .items
        .iter()
        .any(|item| matches!(item, ChatItem::Switched(_))));
}

#[test]
fn the_debt_survives_close_and_reopen() {
    let store = temp("reopen");
    let (drive, fx) = reopened(&store, kept(&store), false);
    crate::chat::store::commit(&save_of(fx)).unwrap();
    let dir = drive.conversation_dir().unwrap();
    drop(drive);
    let snapshot = crate::chat::store::load(&dir).unwrap();
    assert!(snapshot.handoff_owed);
    let (mut drive, _) = reopened(&store, snapshot, true);
    assert_eq!(person(&mut drive, "go on").0, Intake::HandoffFirst);
    let _ = std::fs::remove_dir_all(store);
}

#[test]
fn a_compatible_switch_keeps_an_owed_debt() {
    let mut drive = session();
    drive.chat.handoff_owed = true;
    started(&mut drive, compatible());
    let fx = apply(&mut drive, connected_event(true));
    assert_eq!(labels(&fx), ["commit Some(Resume) owed=true"]);
    drive.handle(Input::SwitchCommitted { result: Ok(true) }, now());
    assert!(drive.handoff_owed);
}

/// A limit stops the turn, the session hands off to another agent: carrying
/// on, or sending the failed prompt again, would reach it without the
/// conversation, so both wait for a prompt of the person's.
#[test]
fn carrying_on_waits_for_the_handoff() {
    let mut drive = session();
    let _ = person(&mut drive, "go");
    let fx = apply(
        &mut drive,
        AcpEvent::TurnEnded {
            stop_reason: "max_tokens".into(),
        },
    );
    answer_save(&mut drive, fx, Ok(()));
    assert!(drive.stopped_at_limit());
    // Everything is saved already: the target starts at once.
    let (_, fx) = drive.switch(to_codex(), now());
    assert!(labels(&fx)
        .iter()
        .any(|label| label.starts_with("connect Codex")));
    apply(&mut drive, connected_event(false));
    drive.handle(Input::SwitchCommitted { result: Ok(true) }, now());
    assert!(drive.handoff_owed);
    let owed = Intake::Refused(Refusal::Blocked(SubmitBlock::HandoffOwed));
    let (intake, fx) = drive.continue_after_limit(now());
    assert_eq!(intake, owed);
    assert!(prompt_text(&fx).is_none());
}

#[test]
fn a_failed_prompt_waits_for_the_handoff() {
    let (mut drive, store) = fell_back("resend-owed");
    handed_off(&mut drive);
    apply(
        &mut drive,
        AcpEvent::Error {
            text: "overloaded".into(),
            detail: None,
        },
    );
    apply(
        &mut drive,
        AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        },
    );
    assert!(drive.resend_text().is_some());
    let (intake, fx) = drive.resend(now());
    assert_eq!(
        intake,
        Intake::Refused(Refusal::Blocked(SubmitBlock::HandoffOwed))
    );
    assert!(prompt_text(&fx).is_none());
    let _ = std::fs::remove_dir_all(store);
}

/// What a rename writes during the commit, it writes once the commit is in,
/// so the name never lands over the switch with the agent before.
#[test]
fn a_rename_during_the_commit_is_written_after_it() {
    let mut drive = session();
    started(&mut drive, to_codex());
    apply(&mut drive, connected_event(false));
    let (renamed, fx) = drive.rename("Named");
    assert!(renamed);
    assert!(
        !fx.iter()
            .any(|effect| matches!(effect, Effect::SaveTitle { .. })),
        "nothing written over the commit"
    );
    let fx = drive.handle(Input::SwitchCommitted { result: Ok(true) }, now());
    let agent = fx.iter().find_map(|effect| match effect {
        Effect::SaveTitle { write, .. } => Some(write.meta.agent.clone()),
        _ => None,
    });
    assert_eq!(agent.as_deref(), Some(codex().name.as_str()));
}

/// The hand-off is read off the disk only once the save carrying its
/// divider is in: read before, it would stop at the hand-off before. The
/// words wait in the meantime, refused for a moment.
#[test]
fn the_handoff_waits_for_its_dividers_save() {
    let store = temp("handoff-after-save");
    let (mut drive, fx) = reopened(&store, kept(&store), false);
    assert!(drive.handoff_owed);
    let (intake, early) = person(&mut drive, "go");
    assert!(
        matches!(
            intake,
            Intake::Refused(Refusal::Blocked(SubmitBlock::Waiting(_)))
        ),
        "{intake:?}"
    );
    assert!(
        !early
            .iter()
            .any(|effect| matches!(effect, Effect::WriteHandoff { .. })),
        "read before its divider is saved"
    );
    answer_save(&mut drive, fx, Ok(()));
    assert_eq!(person(&mut drive, "go").0, Intake::HandoffFirst);
    let _ = std::fs::remove_dir_all(store);
}

/// A switch asked from an agent the session no longer runs (an earlier
/// switch landed while this one's facts were read) is refused: its facts
/// are about another agent.
#[test]
fn a_switch_asked_of_an_agent_gone_is_refused() {
    let mut drive = session();
    let mut stale = ask(claude("Claude B"), stores("/s", "/s"));
    stale.from = codex();
    let (switching, fx) = drive.switch(stale, now());
    assert_eq!(switching, Switching::Refused(SwitchRefusal::Stale));
    assert!(fx.is_empty());
}

/// A commit whose divider line did not follow its metadata leaves the line
/// to the save the target's opening asks, so it stands in order on disk.
#[test]
fn a_divider_the_commit_could_not_write_goes_with_the_next_save() {
    let mut drive = session();
    started(&mut drive, to_codex());
    apply(&mut drive, connected_event(false));
    let fx = drive.handle(Input::SwitchCommitted { result: Ok(false) }, now());
    let saved = fx.iter().find_map(|effect| match effect {
        Effect::Save(write) => Some(write.lines.clone()),
        _ => None,
    });
    let lines = saved.unwrap_or_default();
    assert!(
        lines.iter().any(|line| line.contains(r#""t":"switched""#)),
        "{lines:?}"
    );
}

/// Settings written during the commit (a level, the plan switch) wait for
/// it, so the agent before never lands over the switch.
#[test]
fn a_meta_write_during_the_commit_waits_for_it() {
    let mut drive = session();
    started(&mut drive, to_codex());
    apply(&mut drive, connected_event(false));
    assert!(
        drive.save_meta().is_empty(),
        "nothing written over the commit"
    );
    let fx = drive.handle(Input::SwitchCommitted { result: Ok(true) }, now());
    let agent = fx.iter().find_map(|effect| match effect {
        Effect::Save(write) => Some(write.meta.agent.clone()),
        _ => None,
    });
    assert_eq!(agent.as_deref(), Some(codex().name.as_str()));
}

/// A rename held for the commit is the newest: an earlier one failing
/// meanwhile does not put the name before it back.
#[test]
fn a_held_rename_outlives_an_earlier_ones_failure() {
    let (mut drive, store) = fell_back("held-rename");
    let (_, fx) = drive.rename("First");
    let (change, title) = fx
        .iter()
        .find_map(|effect| match effect {
            Effect::SaveTitle { change, title, .. } => Some((*change, title.clone())),
            _ => None,
        })
        .expect("the first name written");
    let (_, fx) = drive.switch(to_codex(), now());
    if fx.iter().any(|effect| matches!(effect, Effect::Save(_))) {
        answer_save(&mut drive, fx, Ok(()));
    }
    apply(&mut drive, connected_event(false));
    drive.rename("Second");
    drive.handle(
        Input::TitleSaved {
            change,
            title,
            result: Err("disk full".into()),
        },
        now(),
    );
    assert_eq!(drive.custom_title.as_deref(), Some("Second"));
    let fx = drive.handle(Input::SwitchCommitted { result: Ok(true) }, now());
    let written = fx.iter().find_map(|effect| match effect {
        Effect::SaveTitle { title, .. } => Some(title.clone()),
        _ => None,
    });
    assert_eq!(written, Some(Some("Second".to_string())));
    let _ = std::fs::remove_dir_all(store);
}

/// A fallback's divider that failed to save still holds the hand-off back:
/// the prompt asks the save again, and goes once it is in.
#[test]
fn a_failed_dividers_save_is_asked_again_before_the_handoff() {
    let store = temp("divider-failed");
    let (mut drive, fx) = reopened(&store, kept(&store), false);
    answer_save(&mut drive, fx, Err("disk full".into()));
    let (intake, again) = person(&mut drive, "go");
    assert!(
        matches!(
            intake,
            Intake::Refused(Refusal::Blocked(SubmitBlock::Waiting(_)))
        ),
        "{intake:?}"
    );
    answer_save(&mut drive, again, Ok(()));
    assert_eq!(person(&mut drive, "go").0, Intake::HandoffFirst);
    let _ = std::fs::remove_dir_all(store);
}

/// A settings write failing after the divider landed leaves nothing to wait
/// for: the hand-off goes, rather than the prompt waiting on no save.
#[test]
fn a_failed_meta_write_after_the_divider_lets_the_handoff_go() {
    let store = temp("divider-then-meta");
    let (mut drive, divider) = reopened(&store, kept(&store), false);
    let meta = drive.save_meta();
    answer_save(&mut drive, divider, Ok(()));
    answer_save(&mut drive, meta, Err("disk full".into()));
    assert_eq!(person(&mut drive, "go").0, Intake::HandoffFirst);
    let _ = std::fs::remove_dir_all(store);
}

/// A restart after the divider's save failed still saves it before the
/// hand-off is read off the disk.
#[test]
fn a_restart_keeps_the_wait_for_a_failed_divider() {
    let store = temp("divider-restart");
    let (mut drive, fx) = reopened(&store, kept(&store), false);
    answer_save(&mut drive, fx, Err("disk full".into()));
    let snapshot = drive.take_snapshot(now()).expect("a conversation");
    drop(drive);
    let (mut next, fx) = reopened(&store, snapshot, false);
    let (intake, _) = person(&mut next, "go");
    assert!(
        matches!(
            intake,
            Intake::Refused(Refusal::Blocked(SubmitBlock::Waiting(_)))
        ),
        "{intake:?}"
    );
    answer_save(&mut next, fx, Ok(()));
    assert_eq!(person(&mut next, "go").0, Intake::HandoffFirst);
    let _ = std::fs::remove_dir_all(store);
}
