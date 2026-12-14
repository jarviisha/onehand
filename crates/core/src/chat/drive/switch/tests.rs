use super::*;
use crate::config::{AgentSpec, Preset};
use std::path::PathBuf;

fn claude(name: &str) -> AgentSpec {
    let mut spec = AgentSpec::of(Preset::ClaudeCode, &[]);
    spec.name = name.into();
    spec
}

fn stores(from: &str, to: &str) -> Storage {
    Storage {
        from: Ok(PathBuf::from(from)),
        to: Ok(PathBuf::from(to)),
    }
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
    let codex = AgentSpec::of(Preset::Codex, &[]);
    assert!(!continues_natively(
        &claude("A"),
        &codex,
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
