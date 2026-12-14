//! A session switched to another agent entry, from the pane: the facts the
//! drive is asked with, read off the UI loop. Whether it switches, and how,
//! is the drive's.

use super::ChatPane;
use gpui::{Context, Task};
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
            let ask = SwitchAsk {
                from,
                to,
                run,
                on_host,
                starts,
                storage,
            };
            session
                .update(cx, |session, cx| {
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
