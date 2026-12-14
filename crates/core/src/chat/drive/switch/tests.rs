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
    assert_eq!(labels(&fx), [r#"connect Claude B Resume("s1")"#]);
    let fx = apply(&mut drive, connected_event(true));
    assert_eq!(labels(&fx), ["commit Some(Resume) owed=false"]);
    let fx = drive.handle(Input::SwitchCommitted { result: Ok(()) }, now());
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
    assert_eq!(labels(&fx), [r#"connect Claude A Resume("s1")"#, "failed"]);
    assert!(notice_texts(&drive)
        .iter()
        .any(|text| text.starts_with("Couldn't switch to Codex: ")));
    assert_eq!(drive.agent, "Claude A");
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
        ["disconnect", r#"connect Claude A Resume("s1")"#, "failed"]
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
    assert!(labels.contains(&r#"connect Claude A Resume("s1")"#.to_string()));
}

#[test]
fn events_before_commit_never_reach_the_conversation() {
    let mut drive = session();
    started(&mut drive, to_codex());
    apply(&mut drive, AcpEvent::SessionId("t1".into()));
    apply(&mut drive, connected_event(false));
    assert_eq!(drive.session_id.as_deref(), Some("s1"));
    drive.handle(Input::SwitchCommitted { result: Ok(()) }, now());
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
