use super::*;
use crate::acp::{AcpEvent, ConfigChoice, ConfigOption, Mode, ReqTx};
use crate::chat::{Chat, Permissions, MODE_SELECTOR, PERMISSIONS_SELECTOR};
use crate::config::Preset;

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

/// A connected chat offering modes `default` (in force) and `acceptEdits`,
/// and a model option `weak` (in force) or `strong`.
fn offering() -> (Chat, Rx) {
    let (mut chat, rx) = connected();
    chat.apply(AcpEvent::Modes {
        current: Some("default".into()),
        available: ["default", "acceptEdits"]
            .iter()
            .map(|id| Mode {
                id: id.to_string(),
                name: id.to_string(),
            })
            .collect(),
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
        current: Some("weak".into()),
        choices: vec![choice("weak"), choice("strong")],
    }]));
    (chat, rx)
}

#[test]
fn waits_while_connecting() {
    assert_eq!(step(&Chat::default(), None, None, &[]), Step::Wait);
}

#[test]
fn a_lost_link_is_refused_with_its_words() {
    let (mut chat, _rx) = connected();
    chat.apply(AcpEvent::Disconnected("adapter exited".into()));
    let Step::Refused(why) = step(&chat, None, None, &[]) else {
        panic!("a lost link must refuse");
    };
    assert!(why.starts_with("the agent did not start"), "{why}");
    assert!(why.contains("adapter exited"), "{why}");
}

const ALLOW_EDITS: Pick = Pick::Level {
    permissions: Permissions::AllowEdits,
    plan: false,
};

#[test]
fn a_worker_opens_at_allow_edits_then_its_model() {
    let (mut chat, _rx) = offering();
    chat.set_native(Some(&Preset::ClaudeCode.info().native));
    let level = Some(Permissions::AllowEdits);
    let first = step(&chat, level, Some("strong"), &[]);
    assert_eq!(first, Step::Pick(ALLOW_EDITS));
    chat.pick(&ALLOW_EDITS);
    let sent = chat.take_requests();
    assert!(
        matches!(&sent[..], [crate::acp::AcpRequest::SetMode(id)] if id == "acceptEdits"),
        "{sent:?}"
    );
    let picked = [PERMISSIONS_SELECTOR.to_string()];
    assert_eq!(
        step(&chat, level, Some("strong"), &picked),
        Step::Wait,
        "a pick out is waited for"
    );
    chat.apply(AcpEvent::PickConfirmed {
        group: MODE_SELECTOR.into(),
        value: "acceptEdits".into(),
    });
    let second = step(&chat, level, Some("strong"), &picked);
    assert_eq!(
        second,
        Step::Pick(Pick::Option {
            id: "model".into(),
            value: "strong".into()
        })
    );
    chat.pick(&Pick::Option {
        id: "model".into(),
        value: "strong".into(),
    });
    chat.apply(AcpEvent::PickConfirmed {
        group: "model".into(),
        value: "strong".into(),
    });
    let picked = [PERMISSIONS_SELECTOR.to_string(), "model".to_string()];
    assert_eq!(step(&chat, level, Some("strong"), &picked), Step::Ready);
}

#[test]
fn a_worker_on_copilot_opens_at_allow_edits_by_fallback() {
    let (mut chat, _rx) = connected();
    let url = |name: &str| format!("https://agentclientprotocol.com/protocol/session-modes#{name}");
    chat.apply(AcpEvent::Modes {
        current: Some(url("agent")),
        available: ["agent", "autopilot", "plan"]
            .iter()
            .map(|name| Mode {
                id: url(name),
                name: name.to_string(),
            })
            .collect(),
    });
    chat.set_native(Some(&Preset::Copilot.info().native));
    let level = Some(Permissions::AllowEdits);
    assert_eq!(step(&chat, level, None, &[]), Step::Pick(ALLOW_EDITS));
    chat.pick(&ALLOW_EDITS);
    assert!(
        chat.take_requests().is_empty(),
        "Copilot stays in its Manual mode"
    );
    assert_eq!(chat.permissions(), Permissions::AllowEdits);
    assert_eq!(
        step(&chat, level, None, &[PERMISSIONS_SELECTOR.to_string()]),
        Step::Ready
    );
}

/// A worker whose agent came up looser than its level, and will not go down,
/// never opens.
#[test]
fn an_agent_that_stays_looser_is_refused() {
    let (mut chat, _rx) = connected();
    chat.set_native(Some(&Preset::ClaudeCode.info().native));
    chat.apply(AcpEvent::Modes {
        current: Some("bypassPermissions".into()),
        available: ["default", "acceptEdits", "bypassPermissions"]
            .map(|id| Mode {
                id: id.into(),
                name: id.into(),
            })
            .to_vec(),
    });
    let refuse = |chat: &mut Chat| {
        chat.apply(AcpEvent::PickRefused {
            group: MODE_SELECTOR.into(),
            why: "no".into(),
        })
    };
    let level = Some(Permissions::AllowEdits);
    refuse(&mut chat);
    assert_eq!(step(&chat, level, None, &[]), Step::Pick(ALLOW_EDITS));
    chat.pick(&ALLOW_EDITS);
    let picked = [PERMISSIONS_SELECTOR.to_string()];
    refuse(&mut chat);
    assert_eq!(
        step(&chat, level, None, &picked),
        Step::Wait,
        "the asking mode is out"
    );
    refuse(&mut chat);
    assert_eq!(
        step(&chat, level, None, &picked),
        Step::Refused(
            "the agent did not take permissions Allow edits: it is still at Bypass".into()
        )
    );
}

#[test]
fn a_model_not_offered_is_refused_naming_the_offer() {
    let (chat, _rx) = offering();
    let Step::Refused(why) = step(&chat, None, Some("huge"), &[]) else {
        panic!("a model not offered must refuse");
    };
    assert!(why.contains("weak, strong"), "{why}");
}

#[test]
fn no_model_option_is_refused() {
    let (chat, _rx) = connected();
    assert_eq!(
        step(&chat, None, Some("strong"), &[]),
        Step::Refused("the agent offers no models".into())
    );
}

/// The chat puts the old value back on a refusal: that is not the model
/// asked for, so the open is refused rather than ready on the wrong model.
#[test]
fn a_refused_pick_is_not_ready() {
    let (mut chat, _rx) = offering();
    chat.pick(&Pick::Option {
        id: "model".into(),
        value: "strong".into(),
    });
    chat.apply(AcpEvent::PickRefused {
        group: "model".into(),
        why: "not on this plan".into(),
    });
    let Step::Refused(why) = step(&chat, None, Some("strong"), &["model".into()]) else {
        panic!("a refused pick must refuse");
    };
    assert!(why.contains("did not take"), "{why}");
}

#[test]
fn nothing_wanted_is_ready_at_once() {
    let (chat, _rx) = connected();
    assert_eq!(step(&chat, None, None, &[]), Step::Ready);
}

#[test]
fn what_is_in_force_already_is_not_picked_again() {
    let (chat, _rx) = offering();
    assert_eq!(
        step(&chat, Some(Permissions::Manual), Some("weak"), &[]),
        Step::Ready
    );
}

#[test]
fn a_minted_handle_parses() {
    let minted = mint_handle();
    assert!(minted.starts_with("w-"), "{minted}");
    assert_eq!(parse_handle(&minted), Ok(Handle::Stable(minted)));
}

/// Anything not minted is refused alike, a run and a uid included.
#[test]
fn parse_handle_refuses_what_is_not_minted() {
    for text in [
        "r0-7",
        "3f2a9c01-7",
        "7",
        "3f2a9c01-",
        "",
        "w-",
        "w-xyz",
        "foo-7",
    ] {
        let why = parse_handle(text).unwrap_err();
        assert!(why.contains("not a session's handle"), "{text}: {why}");
    }
}

#[test]
fn parse_handle_trims_spaces() {
    let minted = mint_handle();
    assert_eq!(
        parse_handle(&format!(" {minted} ")),
        Ok(Handle::Stable(minted))
    );
}

#[test]
fn a_workers_level_never_passes_its_leads() {
    use Permissions::{AllowEdits, Auto, Bypass, Manual};
    assert_eq!(worker_level(None, Bypass), Ok(AllowEdits));
    assert_eq!(
        worker_level(None, Manual),
        Ok(Manual),
        "lowered to the lead's"
    );
    assert_eq!(worker_level(Some(Auto), Auto), Ok(Auto));
    assert_eq!(worker_level(Some(Manual), AllowEdits), Ok(Manual));
    assert_eq!(
        worker_level(Some(Auto), AllowEdits),
        Err("permissions auto reach past your own: allow-edits".to_string())
    );
}
