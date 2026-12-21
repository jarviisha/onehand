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

/// The level is read under its own name only.
#[test]
fn a_level_is_read_under_its_own_name_only() {
    let read = |text: &str| serde_json::from_str::<crate::chat::store::Prefs>(text).unwrap();
    assert_eq!(
        read(r#"{"permissions":"bypass"}"#).permissions,
        Permissions::Bypass
    );
    assert_eq!(
        read(r#"{"cards":"bypass"}"#).permissions,
        Permissions::Manual
    );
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

/// A file that decides what runs, or what an agent may do, waits for the
/// person; its neighbours do not.
#[test]
fn allow_edits_leaves_what_decides_what_runs() {
    let allowed = |path: &str| {
        let (mut chat, _rx) = up();
        chat.set_permissions(Permissions::AllowEdits);
        chat.apply(asks_at(ToolKind::Edit, &[&format!("/work/app/{path}")]));
        granted(&mut chat).is_some()
    };
    for path in [
        ".mcp.json",
        "sub/.mcp.json",
        ".copilot/config.json",
        ".husky/pre-commit",
        ".vscode/tasks.json",
        ".github/hooks/x.json",
        ".GIT/hooks/pre-commit",
    ] {
        assert!(!allowed(path), "{path}");
    }
    for path in [
        "AGENTS.md",
        ".gitignore",
        ".github/workflows/ci.yml",
        "src/hooks/use_x.rs",
    ] {
        assert!(allowed(path), "{path}");
    }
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

fn confirmed_at(level: Permissions, mode: &str) -> Chat {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", level);
    confirm_modes(&mut chat, mode);
    chat.take_requests();
    chat
}

fn refuse_mode(chat: &mut Chat) {
    chat.apply(AcpEvent::PickRefused {
        group: crate::chat::MODE_SELECTOR.into(),
        why: "not now".into(),
    });
}

fn last_notice(chat: &Chat) -> String {
    let said = chat.items.iter().rev().find_map(|item| match item {
        ChatItem::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    said.unwrap_or_default()
}

/// Only a person raises a level: an agent in a looser mode by itself is
/// said, and its cards still wait.
#[test]
fn the_agent_loosening_its_own_mode_does_not_raise_the_level() {
    let mut chat = confirmed_at(Permissions::Manual, "default");
    chat.apply(AcpEvent::ModeChanged("bypassPermissions".into()));
    assert_eq!(chat.permissions(), Permissions::Manual);
    assert_eq!(chat.looser(), Some(Permissions::Bypass));
    assert_eq!(chat.level_said(), "Agent at Bypass");
    assert!(last_notice(&chat).contains("Bypass"));
    let items = chat.items.len();
    chat.apply(AcpEvent::ModeChanged("bypassPermissions".into()));
    assert_eq!(chat.items.len(), items, "said once");
    chat.apply(asks(ToolKind::Execute));
    assert_eq!(granted(&mut chat), None);
    // Picking the level again puts the agent back in its mode.
    chat.set_permissions(Permissions::Manual);
    assert_eq!(set_modes(&mut chat), vec!["default".to_string()]);
}

#[test]
fn the_agent_tightening_its_own_mode_lowers_the_level() {
    let mut chat = confirmed_at(Permissions::Bypass, "bypassPermissions");
    chat.apply(AcpEvent::ModeChanged("acceptEdits".into()));
    assert_eq!(chat.permissions(), Permissions::AllowEdits);
    assert_eq!(chat.looser(), None);
    assert!(set_modes(&mut chat).is_empty());
}

/// A lowering is not said to hold before the agent takes it, nor after it
/// refuses it, and can be asked for again.
#[test]
fn a_refused_lowering_says_the_agent_is_still_looser() {
    let mut chat = confirmed_at(Permissions::Bypass, "bypassPermissions");
    assert_eq!(chat.level_said(), "Bypass");
    chat.set_permissions(Permissions::Manual);
    assert_eq!(set_modes(&mut chat), vec!["default".to_string()]);
    assert_eq!(chat.level_said(), "Lowering…");
    refuse_mode(&mut chat);
    assert_eq!(chat.permissions(), Permissions::Manual);
    assert_eq!(chat.level_said(), "Agent at Bypass");
    assert!(chat.level_note().unwrap().contains("Bypass"));
    assert!(!last_notice(&chat).contains("mode that asks"));
    assert!(last_notice(&chat).contains("bypassPermissions"));
    chat.set_permissions(Permissions::Manual);
    assert_eq!(set_modes(&mut chat), vec!["default".to_string()]);
    confirm_modes(&mut chat, "default");
    assert_eq!(chat.level_said(), "Manual");
    assert_eq!(chat.level_note(), None);
}

/// A grant for always outlasts the folder check, so only a person gives it.
#[test]
fn allow_edits_never_grants_for_always() {
    let always = || {
        let AcpEvent::Permission(mut req) = asks(ToolKind::Edit) else {
            unreachable!()
        };
        req.options[0].kind = "allow_always".into();
        AcpEvent::Permission(req)
    };
    let (mut chat, _rx) = up();
    chat.set_permissions(Permissions::AllowEdits);
    chat.apply(always());
    assert_eq!(granted(&mut chat), None);
    chat.set_permissions(Permissions::Bypass);
    assert_eq!(granted(&mut chat).as_deref(), Some("allow-1"));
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
fn a_new_conversation_starts_at_the_projects_default_but_for_a_worker_or_a_host() {
    let of =
        |worker, on_host| Permissions::of_new_conversation(Permissions::Bypass, worker, on_host);
    assert_eq!(of(false, false), Permissions::Bypass);
    assert_eq!(of(true, false), Permissions::Manual);
    assert_eq!(of(false, true), Permissions::Manual);
}

/// The key never passes through Bypass, which would answer what waits; from
/// it, the key goes back to asking.
#[test]
fn cycle_permissions_never_steps_onto_bypass() {
    let (mut chat, _rx) = up();
    chat.apply(asks(ToolKind::Execute));
    let seen: Vec<_> = (0..3).map(|_| chat.cycle_permissions()).collect();
    assert_eq!(
        seen,
        [
            Permissions::AllowEdits,
            Permissions::Auto,
            Permissions::Manual
        ]
    );
    assert_eq!(granted(&mut chat), None);
    chat.set_permissions(Permissions::Bypass);
    assert_eq!(chat.cycle_permissions(), Permissions::Manual);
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

fn question() -> AcpEvent {
    AcpEvent::Elicitation(Elicitation {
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
    })
}

/// The agent answers every mode pick still waiting.
fn confirm_modes(chat: &mut Chat, value: &str) {
    while chat.pick_waiting(crate::chat::MODE_SELECTOR) {
        chat.apply(AcpEvent::PickConfirmed {
            group: crate::chat::MODE_SELECTOR.into(),
            value: value.into(),
        });
    }
}

fn answered_a_question(chat: &mut Chat) -> bool {
    chat.take_requests()
        .into_iter()
        .any(|r| matches!(r, AcpRequest::ElicitationResponse { .. }))
}

#[test]
fn a_board_session_never_rises_past_its_ceiling_by_any_path() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::Manual);
    chat.set_board(Some(Permissions::Auto), true);
    chat.take_requests();
    // A step, the chip or a remote pick asking for more is held at the cap.
    chat.set_permissions(Permissions::Bypass);
    assert_eq!(chat.permissions(), Permissions::Auto);
    assert_eq!(set_modes(&mut chat), vec!["auto".to_string()]);
    chat.cycle_permissions();
    assert_eq!(
        chat.permissions(),
        Permissions::Manual,
        "the chip wraps, never past the cap"
    );
    chat.set_permissions(Permissions::Auto);
    chat.take_requests();
    confirm_modes(&mut chat, "auto");
    // The agent switching itself past the cap is put back; the level stays.
    chat.apply(AcpEvent::ModeChanged("bypassPermissions".into()));
    assert_eq!(chat.permissions(), Permissions::Auto);
    assert_eq!(set_modes(&mut chat), vec!["auto".to_string()]);
    // A mode onehand cannot rank is put back under a cap below the top.
    confirm_modes(&mut chat, "auto");
    chat.apply(AcpEvent::ModeChanged("something-else".into()));
    assert_eq!(set_modes(&mut chat), vec!["auto".to_string()]);
    // Plan is not a level, and may be entered.
    confirm_modes(&mut chat, "auto");
    chat.apply(AcpEvent::ModeChanged("plan".into()));
    assert!(chat.plan());
    assert!(!chat.takes_raw_modes());
}

#[test]
fn lowering_the_board_lowers_the_session_at_once_and_answers_no_more() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::Auto);
    chat.set_board(Some(Permissions::Auto), true);
    chat.take_requests();
    // Auto answers no card itself: an edit waits.
    chat.apply(asks(ToolKind::Edit));
    assert_eq!(granted(&mut chat), None);
    let items = chat.items.len();
    chat.set_board(Some(Permissions::Manual), true);
    assert_eq!(chat.permissions(), Permissions::Manual);
    let sent = chat.take_requests();
    assert!(
        sent.iter()
            .any(|r| matches!(r, AcpRequest::SetMode(id) if id == "default")),
        "the asking mode is sent at once"
    );
    assert!(
        !sent
            .iter()
            .any(|r| matches!(r, AcpRequest::PermissionResponse { .. })),
        "the card that waited still waits"
    );
    assert!(chat.items.len() > items, "the lowering is said");
    // Until the agent answers, the mode is not known to be in force.
    assert!(chat.pick_waiting(crate::chat::MODE_SELECTOR));
}

/// A lowering is said until the agent answers the mode sent for it, and
/// no longer.
#[test]
fn a_lowering_is_said_until_the_agent_answers_its_mode() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "auto", Permissions::Auto);
    chat.set_board(Some(Permissions::Auto), true);
    assert_eq!(chat.lowering(), None, "nothing lowered");
    chat.set_board(Some(Permissions::AllowEdits), true);
    assert_eq!(chat.lowering(), Some(Permissions::AllowEdits));
    chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "acceptEdits".into(),
    });
    assert_eq!(chat.lowering(), None);
    // A person's own pick later is not a lowering.
    chat.set_permissions(Permissions::Manual);
    assert!(chat.pick_waiting(crate::chat::MODE_SELECTOR));
    assert_eq!(chat.lowering(), None);
}

/// A row says what the first card waiting is about: a question by its
/// first line, a permission by what it is for.
#[test]
fn the_card_waiting_is_said_by_what_it_is_about() {
    use crate::chat::CardAbout;
    let (mut chat, _rx) = up();
    assert_eq!(chat.card_waiting(), None);
    chat.apply(asks(ToolKind::Execute));
    assert_eq!(
        chat.card_waiting(),
        Some(CardAbout::WantsTo("do it".into()))
    );
    assert_eq!(chat.card_waiting().unwrap().said(), "Wants to: do it");
    let (mut asked, _rx) = up();
    asked.apply(question());
    assert_eq!(asked.card_waiting().unwrap().said(), "Asks: which?");
    assert_eq!(CardAbout::Asks(String::new()).said(), "Asks something");
}

#[test]
fn a_lowering_the_agent_refuses_falls_back_to_asking() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "auto", Permissions::Auto);
    chat.set_board(Some(Permissions::Auto), true);
    chat.take_requests();
    chat.set_board(Some(Permissions::AllowEdits), true);
    assert_eq!(set_modes(&mut chat), vec!["acceptEdits".to_string()]);
    chat.apply(AcpEvent::PickRefused {
        group: crate::chat::MODE_SELECTOR.into(),
        why: "not now".into(),
    });
    assert_eq!(set_modes(&mut chat), vec!["default".to_string()]);
    assert_eq!(chat.permissions(), Permissions::AllowEdits);
}

#[test]
fn raising_the_board_leaves_a_running_session_where_it_is() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::Manual);
    chat.set_board(Some(Permissions::Manual), true);
    chat.take_requests();
    chat.set_board(Some(Permissions::Bypass), true);
    assert_eq!(chat.permissions(), Permissions::Manual);
    assert!(set_modes(&mut chat).is_empty());
}

#[test]
fn a_board_session_leaves_questions_for_the_person_even_at_bypass() {
    let (mut chat, _rx) = up();
    chat.set_board(Some(Permissions::Bypass), true);
    chat.set_permissions(Permissions::Bypass);
    chat.apply(question());
    assert!(!answered_a_question(&mut chat));
    // Its permission cards are still answered at the level.
    chat.apply(asks(ToolKind::Execute));
    assert_eq!(granted(&mut chat).as_deref(), Some("allow-1"));
    // A person's own session at Bypass answers as before.
    let (mut own, _rx) = up();
    own.set_permissions(Permissions::Bypass);
    own.apply(question());
    assert!(answered_a_question(&mut own));
}

/// A conversation saved at a level past the board's ceiling comes back at
/// the ceiling.
#[test]
fn a_saved_level_past_the_ceiling_comes_back_at_it() {
    let (mut saved, _rx) = up();
    saved.set_permissions(Permissions::Bypass);
    let prefs = saved.prefs();
    let mut back = Chat::default();
    back.set_board(Some(Permissions::AllowEdits), true);
    back.take_prefs_permissions(&prefs);
    assert_eq!(back.permissions(), Permissions::AllowEdits);
}

/// A remote pick past the board's policy says the level in force, not the
/// one asked for.
#[test]
fn a_remote_pick_past_the_ceiling_says_what_it_runs_at() {
    let (mut chat, _rx) = up();
    chat.set_board(Some(Permissions::AllowEdits), true);
    let bypass = Permissions::ALL
        .iter()
        .position(|l| *l == Permissions::Bypass)
        .unwrap();
    let said = chat
        .choose(crate::chat::PERMISSIONS_SELECTOR, bypass)
        .unwrap();
    assert!(
        said.ends_with("Allow edits: this board allows no more"),
        "{said}"
    );
    assert_eq!(chat.permissions(), Permissions::AllowEdits);
}

fn allow_all(current: &str) -> ConfigOption {
    let choice = |value: &str, name: &str| ConfigChoice {
        value: value.into(),
        name: name.into(),
        description: None,
    };
    ConfigOption {
        id: "allow_all".into(),
        name: "Allow All".into(),
        category: Some("permissions".into()),
        current: Some(current.into()),
        choices: vec![choice("on", "On"), choice("off", "Off")],
    }
}

fn sets_allow_all(chat: &mut Chat, to: &str) -> bool {
    chat.take_requests().iter().any(|r| {
        matches!(r, AcpRequest::SetConfigOption { config_id, value }
            if config_id == "allow_all" && value == to)
    })
}

#[test]
fn a_board_below_everything_holds_a_permissions_switch_off() {
    let mut chat = connected(claude(), &CLAUDE_MODES, "default", Permissions::Manual);
    chat.apply(AcpEvent::ConfigOptions(vec![allow_all("on")]));
    chat.take_requests();
    chat.set_board(Some(Permissions::Auto), true);
    assert!(sets_allow_all(&mut chat, "off"), "the board turns it off");
    chat.apply(AcpEvent::PickConfirmed {
        group: "allow_all".into(),
        value: "off".into(),
    });
    // On is refused, whichever way it is asked for.
    chat.set_config_option("allow_all", "on");
    assert!(chat.take_requests().is_empty(), "a step's pick is not sent");
    assert_eq!(
        chat.choose("allow_all", 0).as_deref(),
        Some("Allow All stays off: this board allows no more")
    );
    assert!(
        chat.take_requests().is_empty(),
        "a person's pick is not sent"
    );
    // The agent turning it on by itself is turned back off.
    chat.apply(AcpEvent::ConfigOptions(vec![allow_all("on")]));
    assert!(sets_allow_all(&mut chat, "off"));
    chat.apply(AcpEvent::PickConfirmed {
        group: "allow_all".into(),
        value: "off".into(),
    });
    // At Everything it may go on.
    chat.set_board(Some(Permissions::Bypass), true);
    chat.set_config_option("allow_all", "on");
    assert!(sets_allow_all(&mut chat, "on"));
}

/// A level is said as the session's agent takes it; one whose mode the agent
/// does not offer is said as onehand answers it, and an agent no preset
/// describes is promised nothing of its own.
#[test]
fn a_level_is_said_as_its_agent_takes_it() {
    let (mut chat, _rx) = up();
    for level in Permissions::ALL {
        assert_eq!(chat.level_means(level), level.about());
    }
    chat.set_native(Some(claude()));
    // Not known yet: what the preset says.
    for level in Permissions::ALL {
        assert_eq!(chat.level_means(level), claude().meaning(level));
    }
    chat.set_permissions(Permissions::Auto);
    assert_eq!(chat.level_note(), None);
    chat.set_permissions(Permissions::Manual);
    chat.apply(modes(&["default", "bypassPermissions"], "default"));
    let said = Permissions::ALL.map(|level| chat.level_means(level));
    assert_eq!(
        said,
        [
            claude().meaning(Permissions::Manual),
            Permissions::AllowEdits.about(),
            "Not offered: works as Manual",
            claude().meaning(Permissions::Bypass),
        ]
    );
}
