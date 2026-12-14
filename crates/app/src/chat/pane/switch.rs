//! A session switched to another agent entry, from the pane: the facts the
//! drive is asked with, read off the UI loop. Whether it switches, and how,
//! is the drive's.

use super::ChatPane;
use crate::chat::session::{ChatEvent, ChatSession};
use crate::state::Shared;
use gpui::{App, Context, Entity, Task};
use onehand_core::chat::drive::{Storage, SwitchAsk, Switching};
use onehand_core::config::AgentSpec;
use std::path::PathBuf;

impl ChatPane {
    /// Switch session `uid` to the entry `to`, `run` when a workflow run
    /// works in it: what the drive answered, or why it was never asked.
    pub fn switch_agent(
        &mut self,
        uid: u64,
        to: AgentSpec,
        run: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<Switching, String>> {
        let Some(session) = self.session_of(uid).cloned() else {
            return Task::ready(Err("The session is no longer open".to_string()));
        };
        let (from, on_host) = {
            let session = session.read(cx);
            (session.agent().clone(), session.on_host)
        };
        // Not kept alive by the question: closed meanwhile, it is not asked.
        let session = session.downgrade();
        cx.spawn(async move |_, cx| {
            let (target, read_from) = (to.clone(), from.clone());
            let (storage, starts) = cx
                .background_executor()
                .spawn(async move {
                    let storage = Storage {
                        from: kept_at(&read_from),
                        to: kept_at(&target),
                    };
                    let path = std::env::var_os("PATH");
                    let starts = target.launch(path.as_deref()).map(|_| ());
                    (storage, starts)
                })
                .await;
            session
                .update(cx, |session, cx| {
                    // Read again now: a run may have started meanwhile.
                    let run = run || crate::task::works_in(uid, cx);
                    let ask = SwitchAsk {
                        from,
                        to,
                        run,
                        on_host,
                        starts,
                        storage,
                    };
                    session.drive(cx, |chat, now| chat.switch(ask, now))
                })
                .map_err(|_| "The session is no longer open".to_string())
        })
    }
}

/// Where `spec` keeps its sessions on this machine, as a real path.
fn kept_at(spec: &AgentSpec) -> Result<PathBuf, String> {
    let home = std::env::home_dir().ok_or("no home folder")?;
    let store = spec
        .session_store(&home)
        .ok_or_else(|| format!("{} keeps no sessions onehand can find", spec.name))?;
    std::fs::canonicalize(&store).map_err(|e| format!("{}: {e}", store.display()))
}

/// How many agent entries a switch menu lists before it says how many it
/// left out. Settings holds a few; this bounds a long list.
const SWITCH_MENU_CAP: usize = 12;

/// The entries a session on `current` may switch to, by name, in Settings'
/// order, at most [`SWITCH_MENU_CAP`], and how many past it.
fn others(agents: &[AgentSpec], current: &str) -> (Vec<String>, usize) {
    let all: Vec<String> = (agents.iter())
        .filter(|spec| spec.name != current)
        .map(|spec| spec.name.clone())
        .collect();
    let left_out = all.len().saturating_sub(SWITCH_MENU_CAP);
    (all.into_iter().take(SWITCH_MENU_CAP).collect(), left_out)
}

/// The entry `to` names: its own name exactly, else ignoring case.
pub(crate) fn entry_named<'a>(agents: &'a [AgentSpec], to: &str) -> Option<&'a AgentSpec> {
    (agents.iter().find(|spec| spec.name == to)).or_else(|| {
        agents
            .iter()
            .find(|spec| spec.name.eq_ignore_ascii_case(to))
    })
}

/// Whether Settings holds an entry `session` could switch to.
pub(in crate::chat) fn can_switch(session: &Entity<ChatSession>, cx: &App) -> bool {
    let current = &session.read(cx).agent().name;
    (Shared::global(cx).settings.agents.iter()).any(|spec| &spec.name != current)
}

/// `menu` with a row for each agent entry `session` may switch to, read as
/// the menu opens; a pick asks for the switch through the session. A name
/// cut at the menu's width is said whole in its tooltip.
pub(in crate::chat) fn agent_rows(
    menu: onehand_ui::Menu,
    session: &Entity<ChatSession>,
    cx: &App,
) -> onehand_ui::Menu {
    let current = session.read(cx).agent().name.clone();
    let (names, left_out) = others(&Shared::global(cx).settings.agents, &current);
    if names.is_empty() {
        return menu.item(crate::controls::menu_label(
            "No other agent: add one in Settings ▸ Agents",
        ));
    }
    let menu = names.into_iter().enumerate().fold(menu, |menu, (i, name)| {
        let session = session.clone();
        menu.item(
            onehand_ui::menu_entry(("switch-to", i), name.clone())
                .acts()
                .on_click(move |_, _, cx: &mut App| {
                    let name = name.clone();
                    session.update(cx, |_, cx| cx.emit(ChatEvent::SwitchAgent(name)));
                }),
        )
    });
    match left_out {
        0 => menu,
        n => menu.separator().cut(&onehand_ui::Cut::more(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> AgentSpec {
        AgentSpec {
            name: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_switch_menu_lists_the_others_up_to_its_cap() {
        let long = "A".repeat(60);
        let mut agents = vec![named("Claude"), named(&long)];
        agents.extend((0..SWITCH_MENU_CAP).map(|n| named(&format!("Agent {n}"))));
        let (names, left_out) = others(&agents, "Claude");
        assert_eq!(names.len(), SWITCH_MENU_CAP);
        assert_eq!(names[0], long, "a long name is listed whole");
        assert!(
            !names.contains(&"Claude".to_string()),
            "not the current one"
        );
        assert_eq!(left_out, 1);
        assert_eq!(others(&agents[..1], "Claude"), (Vec::new(), 0));
    }

    #[test]
    fn a_name_picks_its_own_entry_before_one_differing_in_case() {
        let agents = [named("Claude"), named("claude")];
        assert_eq!(
            entry_named(&agents, "claude").map(|s| &*s.name),
            Some("claude")
        );
        assert_eq!(
            entry_named(&agents, "CLAUDE").map(|s| &*s.name),
            Some("Claude")
        );
        assert!(entry_named(&agents, "Codex").is_none());
        assert!(entry_named(&agents, "").is_none());
    }
}
