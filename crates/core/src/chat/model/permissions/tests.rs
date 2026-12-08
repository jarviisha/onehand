use super::*;
use crate::acp::{AcpEvent, ElicitField, ElicitKind, Elicitation, PermissionOption};
use tokio::sync::mpsc::UnboundedReceiver;

fn up() -> (Chat, UnboundedReceiver<AcpRequest>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    chat.tx = Some(tx);
    chat.root = work();
    (chat, rx)
}

/// A real folder standing for a session's, so its links can be resolved.
fn work() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("onehand-cards-work-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    dir.canonicalize().unwrap()
}

fn asks(kind: ToolKind) -> AcpEvent {
    asks_at(kind, &["/work/app/src/main.rs"])
}

fn asks_at(kind: ToolKind, paths: &[&str]) -> AcpEvent {
    AcpEvent::Permission(PermissionRequest {
        rpc_id: serde_json::Value::from(7),
        tool_call_id: None,
        kind,
        child: None,
        // Written against `/work/app`, the session's folder in these tests.
        locations: paths
            .iter()
            .map(|path| match path.strip_prefix("/work/app") {
                Some(rest) => std::path::PathBuf::from(format!("{}{rest}", work().display())),
                None => std::path::PathBuf::from(path),
            })
            .collect(),
        title: "do it".into(),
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
    })
}

fn granted(chat: &mut Chat) -> Option<String> {
    chat.take_requests().into_iter().find_map(|r| match r {
        AcpRequest::PermissionResponse { option_id, .. } => option_id,
        _ => None,
    })
}

#[test]
fn allow_edits_allows_an_edit_and_leaves_a_command() {
    let (mut chat, _rx) = up();
    chat.set_permissions(Permissions::AllowEdits);
    let outcome = chat.apply(asks(ToolKind::Edit));
    assert_eq!(granted(&mut chat).as_deref(), Some("allow-1"));
    assert!(
        outcome.asked_user.is_none(),
        "nobody is told of a card answered"
    );
    let outcome = chat.apply(asks(ToolKind::Execute));
    assert_eq!(granted(&mut chat), None);
    assert!(outcome.asked_user.is_some());
}

#[test]
fn manual_answers_nothing() {
    let (mut chat, _rx) = up();
    chat.apply(asks(ToolKind::Edit));
    assert_eq!(granted(&mut chat), None);
}

#[test]
fn bypass_answers_a_question() {
    let (mut chat, _rx) = up();
    chat.set_permissions(Permissions::Bypass);
    chat.apply(AcpEvent::Elicitation(Elicitation {
        rpc_id: serde_json::json!(1),
        tool_call_id: None,
        child: None,
        message: "which?".into(),
        fields: vec![ElicitField {
            key: "q".into(),
            title: None,
            description: None,
            kind: ElicitKind::Text,
            custom_key: None,
        }],
    }));
    let answered = chat
        .take_requests()
        .into_iter()
        .any(|r| matches!(r, AcpRequest::ElicitationResponse { .. }));
    assert!(answered);
}

#[test]
fn raising_the_level_answers_what_waits() {
    let (mut chat, _rx) = up();
    chat.apply(asks(ToolKind::Execute));
    assert_eq!(granted(&mut chat), None);
    chat.set_permissions(Permissions::Bypass);
    assert_eq!(granted(&mut chat).as_deref(), Some("allow-1"));
}

#[test]
fn the_level_is_kept_with_the_conversation() {
    let (mut chat, _rx) = up();
    chat.set_permissions(Permissions::AllowEdits);
    let prefs = chat.prefs();
    assert_eq!(prefs.permissions, Permissions::AllowEdits);
    let mut back = Chat::default();
    back.take_prefs_permissions(&prefs);
    assert_eq!(back.permissions(), Permissions::AllowEdits);
}

/// A conversation an earlier build kept reads its level under the old name.
#[test]
fn a_level_kept_as_cards_is_read() {
    let prefs: crate::chat::store::Prefs = serde_json::from_str(r#"{"cards":"bypass"}"#).unwrap();
    assert_eq!(prefs.permissions, Permissions::Bypass);
}

/// Allow edits allows only work inside the session's folder that it can
/// name, and never what would let the agent give itself more: git's own
/// folder, an agent's settings, or anything outside.
#[test]
fn allow_edits_stays_inside_the_folder() {
    for paths in [
        &[][..],
        &["/home/me/.bashrc"][..],
        &["/work/app/.git/hooks/pre-commit"][..],
        &["/work/app/.claude/settings.local.json"][..],
        &["/work/app/../other/x"][..],
        &["src/relative.rs"][..],
        &["/work/app/src/a.rs", "/etc/passwd"][..],
    ] {
        let (mut chat, _rx) = up();
        chat.set_permissions(Permissions::AllowEdits);
        chat.apply(asks_at(ToolKind::Edit, paths));
        assert_eq!(granted(&mut chat), None, "{paths:?}");
    }
    let (mut chat, _rx) = up();
    chat.set_permissions(Permissions::AllowEdits);
    chat.apply(asks_at(
        ToolKind::Read,
        &["/work/app/README.md", "/work/app/src"],
    ));
    assert_eq!(granted(&mut chat).as_deref(), Some("allow-1"));
}

/// A link inside the folder that leads out of it is out of it: what counts
/// is where the work lands, not how its path is spelled.
#[test]
fn allow_edits_follows_links_out_of_the_folder() {
    let base = std::env::temp_dir().join(format!("onehand-cards-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, elsewhere) = (base.join("work"), base.join("elsewhere"));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, root.join("out")).unwrap();
    std::os::unix::fs::symlink(root.join(".git-real"), root.join("hooks-link")).ok();
    let ask = |path: std::path::PathBuf| {
        let (mut chat, _rx) = up();
        chat.root = root.clone();
        chat.set_permissions(Permissions::AllowEdits);
        chat.apply(asks_at(ToolKind::Edit, &[path.to_str().unwrap()]));
        granted(&mut chat)
    };
    assert_eq!(ask(root.join("out/x.rs")), None, "a link out of the folder");
    assert_eq!(
        ask(root.join("src/new.rs")).as_deref(),
        Some("allow-1"),
        "a new file in it"
    );
    assert_eq!(
        ask(root.join("a/b/c.rs")).as_deref(),
        Some("allow-1"),
        "folders yet to be made"
    );
    let _ = std::fs::remove_dir_all(base);
}

/// A link to something not made yet is a link all the same: writing through
/// it lands wherever it points, so it is never allowed.
#[test]
fn allow_edits_refuses_a_link_to_nothing_yet() {
    let base = std::env::temp_dir().join(format!("onehand-cards-dangling-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("work");
    std::fs::create_dir_all(&root).unwrap();
    std::os::unix::fs::symlink(base.join("not-yet/new.sh"), root.join("out")).unwrap();
    let (mut chat, _rx) = up();
    chat.root = root.clone();
    chat.set_permissions(Permissions::AllowEdits);
    chat.apply(asks_at(
        ToolKind::Edit,
        &[root.join("out").to_str().unwrap()],
    ));
    assert_eq!(granted(&mut chat), None);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn auto_answers_no_card_by_itself() {
    let (mut chat, _rx) = up();
    chat.set_permissions(Permissions::Auto);
    chat.apply(asks(ToolKind::Edit));
    assert_eq!(granted(&mut chat), None);
}

// ── a level drives the agent's own mode ──

use crate::acp::{ConfigChoice, ConfigOption, Mode};
use crate::config::{Native, Preset};

fn claude() -> &'static Native {
    &Preset::ClaudeCode.info().native
}

fn codex() -> &'static Native {
    &Preset::Codex.info().native
}

fn modes(ids: &[&str], current: &str) -> AcpEvent {
    AcpEvent::Modes {
        current: Some(current.to_string()),
        available: ids
            .iter()
            .map(|id| Mode {
                id: id.to_string(),
                name: id.to_string(),
            })
            .collect(),
    }
}

const CLAUDE_MODES: [&str; 5] = [
    "default",
    "acceptEdits",
    "plan",
    "auto",
    "bypassPermissions",
];

/// A session of `native`'s agent offering `ids`, in `current`, connected
/// fresh, with what it sent so far taken.
fn connected(native: &'static Native, ids: &[&str], current: &str, level: Permissions) -> Chat {
    let (mut chat, _rx) = up();
    chat.agent = "Codex".into();
    chat.set_native(Some(native));
    chat.set_permissions(level);
    chat.apply(modes(ids, current));
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    std::mem::forget(rx);
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    chat
}

fn set_modes(chat: &mut Chat) -> Vec<String> {
    chat.take_requests()
        .into_iter()
        .filter_map(|r| match r {
            AcpRequest::SetMode(id) => Some(id),
            _ => None,
        })
        .collect()
}

#[test]
fn a_fresh_session_takes_its_levels_mode_over_the_agents_own() {
    let mut chat = connected(
        claude(),
        &CLAUDE_MODES,
        "bypassPermissions",
        Permissions::AllowEdits,
    );
    assert_eq!(set_modes(&mut chat), vec!["acceptEdits".to_string()]);
    assert_eq!(chat.permissions(), Permissions::AllowEdits);
}

/// Modes the agent advertises only after it connected still get the level's
/// mode.
#[test]
fn modes_advertised_after_connecting_take_the_levels_mode() {
    let mut chat = Chat::default();
    chat.set_native(Some(claude()));
    chat.set_permissions(Permissions::Bypass);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    std::mem::forget(rx);
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    chat.apply(modes(&CLAUDE_MODES, "default"));
    assert_eq!(set_modes(&mut chat), vec!["bypassPermissions".to_string()]);
    // Advertised again while that pick waits: not sent twice.
    chat.apply(modes(&CLAUDE_MODES, "default"));
    assert_eq!(set_modes(&mut chat), Vec::<String>::new());
}

#[test]
fn a_level_sets_its_mode_and_still_answers_cards() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::Manual);
    chat.take_requests();
    chat.set_permissions(Permissions::Bypass);
    assert_eq!(set_modes(&mut chat), vec!["bypassPermissions".to_string()]);
    chat.apply(asks(ToolKind::Execute));
    assert_eq!(granted(&mut chat).as_deref(), Some("allow-1"));
}

#[test]
fn allow_edits_keeps_the_git_guard_over_accept_edits() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::AllowEdits);
    chat.take_requests();
    chat.apply(asks_at(
        ToolKind::Edit,
        &["/work/app/.git/hooks/pre-commit"],
    ));
    assert_eq!(granted(&mut chat), None);
}

#[test]
fn a_level_the_agent_does_not_offer_falls_back_to_manual_and_says_so() {
    let mut chat = connected(
        codex(),
        &["read-only", "workspace-write"],
        "workspace-write",
        Permissions::Auto,
    );
    assert_eq!(set_modes(&mut chat), vec!["read-only".to_string()]);
    assert_eq!(
        chat.level_note().as_deref(),
        Some("Auto is not offered by Codex: Manual")
    );
}

#[test]
fn a_refused_levels_mode_falls_back_to_manual_and_says_so() {
    // The agent came up looser than Manual, as a person's own settings can
    // leave it, and is put in Manual first.
    let mut chat = connected(claude(), &CLAUDE_MODES, "acceptEdits", Permissions::Manual);
    assert_eq!(set_modes(&mut chat), vec!["default".to_string()]);
    chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "default".into(),
    });
    // Its own settings move it again before the refusal lands.
    chat.apply(AcpEvent::ModeChanged("acceptEdits".into()));
    chat.take_requests();
    chat.set_permissions(Permissions::Bypass);
    assert_eq!(set_modes(&mut chat), vec!["bypassPermissions".to_string()]);
    let items = chat.items.len();
    chat.apply(AcpEvent::PickRefused {
        group: crate::chat::MODE_SELECTOR.into(),
        why: "not allowed here".into(),
    });
    assert_eq!(set_modes(&mut chat), vec!["default".to_string()]);
    assert!(chat.items.len() > items, "the fallback is said");
}

#[test]
fn plan_on_a_mode_switch_and_back() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::AllowEdits);
    chat.take_requests();
    chat.set_plan(true);
    assert_eq!(set_modes(&mut chat), vec!["plan".to_string()]);
    assert!(chat.plan());
    chat.set_plan(false);
    assert_eq!(set_modes(&mut chat), vec!["acceptEdits".to_string()]);
}

#[test]
fn plan_on_an_option_switch() {
    let mut chat = connected(
        codex(),
        &["read-only", "workspace-write"],
        "read-only",
        Permissions::Manual,
    );
    chat.apply(AcpEvent::ConfigOptions(vec![ConfigOption {
        id: "collaboration_mode".into(),
        name: "Collaboration mode".into(),
        category: None,
        current: Some("default".into()),
        choices: ["default", "plan"]
            .map(|v| ConfigChoice {
                value: v.into(),
                name: v.into(),
                description: None,
            })
            .to_vec(),
    }]));
    chat.take_requests();
    chat.set_plan(true);
    let sent = chat.take_requests();
    assert!(sent.iter().any(|r| matches!(r,
        AcpRequest::SetConfigOption { config_id, value } if config_id == "collaboration_mode" && value == "plan")));
    assert!(!sent.iter().any(|r| matches!(r, AcpRequest::SetMode(_))));
}

#[test]
fn the_agent_leaving_plan_turns_plan_off_and_puts_the_level_back() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::Bypass);
    chat.set_plan(true);
    for value in ["bypassPermissions", "plan"] {
        chat.apply(AcpEvent::PickConfirmed {
            group: crate::chat::MODE_SELECTOR.into(),
            value: value.into(),
        });
    }
    chat.take_requests();
    chat.apply(AcpEvent::ModeChanged("acceptEdits".into()));
    assert!(!chat.plan());
    assert_eq!(chat.permissions(), Permissions::Bypass);
    assert_eq!(set_modes(&mut chat), vec!["bypassPermissions".to_string()]);
}

#[test]
fn the_agent_changing_mode_by_itself_shows_the_level_in_force() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::Manual);
    chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "default".into(),
    });
    chat.take_requests();
    chat.apply(AcpEvent::ModeChanged("acceptEdits".into()));
    assert_eq!(chat.permissions(), Permissions::AllowEdits);
    assert!(set_modes(&mut chat).is_empty());
}

#[test]
fn an_unknown_agent_is_left_in_its_mode_and_says_it() {
    let (mut chat, _rx) = up();
    chat.agent = "Gemini".into();
    chat.apply(AcpEvent::Modes {
        current: Some("yolo".into()),
        available: vec![Mode {
            id: "yolo".into(),
            name: "Yolo".into(),
        }],
    });
    chat.set_permissions(Permissions::Bypass);
    assert!(set_modes(&mut chat).is_empty());
    assert_eq!(
        chat.level_note().as_deref(),
        Some("Gemini runs in its own mode: Yolo")
    );
}

#[test]
fn an_old_conversations_mode_resumes_as_its_level() {
    let prefs: crate::chat::store::Prefs =
        serde_json::from_str(r#"{"mode":"bypassPermissions"}"#).unwrap();
    let mut chat = Chat::default();
    chat.set_native(Some(claude()));
    chat.take_prefs_permissions(&prefs);
    assert_eq!(chat.permissions(), Permissions::Bypass);
    let prefs: crate::chat::store::Prefs = serde_json::from_str(r#"{"mode":"plan"}"#).unwrap();
    let mut chat = Chat::default();
    chat.take_prefs_permissions(&prefs);
    assert!(chat.plan());
}

/// An earlier build kept the agent's mode beside the level a person set:
/// the level wins, the mode read only where none was set.
#[test]
fn an_old_conversations_set_level_wins_over_its_mode() {
    let prefs: crate::chat::store::Prefs =
        serde_json::from_str(r#"{"mode":"default","permissions":"bypass"}"#).unwrap();
    let mut chat = Chat::default();
    chat.set_native(Some(claude()));
    chat.take_prefs_permissions(&prefs);
    assert_eq!(chat.permissions(), Permissions::Bypass);
}

#[test]
fn cycle_permissions_steps_through_the_four_levels() {
    let (mut chat, _rx) = up();
    let seen: Vec<_> = (0..4).map(|_| chat.cycle_permissions()).collect();
    assert_eq!(
        seen,
        [
            Permissions::AllowEdits,
            Permissions::Auto,
            Permissions::Bypass,
            Permissions::Manual
        ]
    );
}

#[test]
fn the_level_and_plan_are_kept_with_the_conversation() {
    let (mut chat, _rx) = up();
    chat.current_mode = Some("bypassPermissions".into());
    chat.set_permissions(Permissions::Auto);
    chat.set_plan(true);
    let prefs = chat.prefs();
    let json = serde_json::to_string(&prefs).unwrap();
    assert!(!json.contains("\"mode\""), "{json}");
    let mut back = Chat::default();
    back.take_prefs_permissions(&prefs);
    assert_eq!(back.permissions(), Permissions::Auto);
    assert!(back.plan());
}

#[test]
fn a_host_session_answers_no_card_itself() {
    let (mut chat, _rx) = up();
    chat.set_answers_cards(false);
    chat.set_permissions(Permissions::Bypass);
    chat.apply(asks(ToolKind::Execute));
    assert_eq!(granted(&mut chat), None);
}

fn collaboration(current: &str) -> ConfigOption {
    ConfigOption {
        id: "collaboration_mode".into(),
        name: "Collaboration mode".into(),
        category: None,
        current: Some(current.into()),
        choices: ["default", "plan"]
            .map(|v| ConfigChoice {
                value: v.into(),
                name: v.into(),
                description: None,
            })
            .to_vec(),
    }
}

/// The agent moving its plan option by itself moves *Plan* with it.
#[test]
fn the_agent_moving_its_plan_option_moves_plan() {
    let mut chat = connected(codex(), &["read-only"], "read-only", Permissions::Manual);
    chat.apply(AcpEvent::ConfigOptions(vec![collaboration("plan")]));
    assert!(chat.plan());
    chat.apply(AcpEvent::ConfigOptions(vec![collaboration("default")]));
    assert!(!chat.plan());
}

/// The plan option is offered as *Plan* alone, never a second time as the
/// agent's own option.
#[test]
fn the_plan_option_is_offered_as_plan_alone() {
    let mut chat = connected(codex(), &["read-only"], "read-only", Permissions::Manual);
    chat.apply(AcpEvent::ConfigOptions(vec![collaboration("default")]));
    let ids: Vec<String> = chat.selectors().into_iter().map(|s| s.id).collect();
    assert!(!ids.iter().any(|id| id == "collaboration_mode"), "{ids:?}");
    assert_eq!(chat.plan_option(), Some("collaboration_mode"));
}
