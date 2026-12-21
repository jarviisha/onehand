//! The open sessions, kept in the workspace file and listed again at the
//! next launch.
//!
//! **Listed, not started.** A session opened again starts as any added one
//! does, once it is first shown, so a launch starts one agent at most: the
//! one on screen.
//!
//! **Only what something is left of is kept.** A session nothing was asked in
//! has no conversation to go on with; one a run works in, or a lead holds, is
//! brought back by its task or its lead, or not at all.

use super::{Effect, StartsOn, WorkspaceDrive};
use crate::agent::Session;
use crate::chat::{conv_dir, conversations_dir};
use crate::config::{AgentSpec, KeptOn, KeptSession, WorkspaceConfig};
use std::collections::HashSet;

/// What a launch comes back to: the active project, as the file names it, and
/// each project's sessions, in the file's order.
#[derive(PartialEq)]
pub(super) struct LeftAt {
    active: Option<String>,
    sessions: Vec<Vec<KeptSession>>,
}

impl LeftAt {
    pub(super) fn of(config: WorkspaceConfig) -> Self {
        Self {
            active: config.active,
            sessions: config.projects.into_iter().map(|p| p.sessions).collect(),
        }
    }
}

/// What a session on screen or in the rail says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub uid: u64,
    /// The id its conversation is kept under; none until its agent is up.
    pub conversation: Option<String>,
    /// What it is called; none while nothing was asked in it.
    pub title: Option<String>,
    /// A run works in it, or a lead holds it as its worker.
    pub held: bool,
}

/// What a session to be kept goes on with, as last told.
pub(super) struct Known {
    conversation: String,
    title: Option<String>,
}

impl WorkspaceDrive {
    /// List again the sessions the file held, each on `uid`'s next, on its
    /// agent among `agents`, starting once first shown. One whose
    /// conversation is among `open`, another window's, is left to it; one
    /// whose agent is not set up stays in the file, unlisted. Answers each
    /// conversation now open here, by its session.
    #[must_use = "the conversations are open from now on"]
    pub fn reopen(
        &mut self,
        agents: &[AgentSpec],
        open: Vec<String>,
        mut uid: impl FnMut() -> u64,
    ) -> Vec<(u64, String)> {
        let mut open: HashSet<String> = open.into_iter().collect();
        let mut starts = Vec::new();
        let mut resuming = Vec::new();
        for root in &mut self.workspace.roots {
            for kept in std::mem::take(&mut root.kept) {
                let Some(spec) = agents.iter().find(|spec| spec.name == kept.agent) else {
                    root.kept.push(kept);
                    continue;
                };
                // A folder offloaded, or back from its host, since: what was
                // open there cannot go on here.
                let on_host = root.host_of(&kept.folder).is_some();
                let start = match kept.on {
                    KeptOn::Conversation(id) if !on_host && open.insert(id.clone()) => {
                        let archive = conv_dir(&conversations_dir(), &id);
                        let uid = uid();
                        resuming.push((uid, id.clone()));
                        let known = Known {
                            conversation: id,
                            title: kept.title,
                        };
                        self.known.insert(uid, known);
                        (uid, StartsOn::Resume(archive))
                    }
                    KeptOn::HostSession(id) if on_host => {
                        let uid = uid();
                        let known = Known {
                            conversation: id.0.clone(),
                            title: kept.title,
                        };
                        self.known.insert(uid, known);
                        (uid, StartsOn::Watch(id))
                    }
                    KeptOn::Conversation(_) | KeptOn::HostSession(_) => continue,
                };
                if kept.shown {
                    root.active_session = Some(root.sessions.len());
                }
                root.sessions
                    .push(Session::new(spec.clone(), start.0, kept.folder));
                starts.push(start);
            }
        }
        for (uid, start) in starts {
            self.starts_on(uid, start);
        }
        resuming
    }

    /// What the window's sessions say of themselves: the file is written,
    /// after the burst, when what it is to hold of them, or which project is
    /// active, changed. One not up
    /// yet says nothing, and stays as it was known.
    #[must_use = "its effects are to be carried"]
    pub fn sessions_told(&mut self, told: Vec<Told>) -> Vec<Effect> {
        for told in told {
            match (told.held, told.conversation, told.title) {
                (false, Some(conversation), Some(title)) => {
                    let known = Known {
                        conversation,
                        title: Some(title),
                    };
                    self.known.insert(told.uid, known);
                }
                (true, _, _) | (false, Some(_), None) => {
                    self.known.remove(&told.uid);
                }
                (false, None, _) => {}
            }
        }
        let now = LeftAt::of(self.config());
        if now == self.kept {
            return Vec::new();
        }
        self.kept = now;
        self.save_soon()
    }

    /// What session `uid` was last called, for a row whose conversation is
    /// not read yet.
    pub fn known_title(&self, uid: u64) -> Option<&str> {
        self.known.get(&uid)?.title.as_deref()
    }

    /// The file as it now stands, its open sessions with it.
    pub(super) fn config(&self) -> WorkspaceConfig {
        let mut config = self.workspace.to_config();
        let rows = (self.workspace.roots.iter()).filter(|root| !root.transient);
        for (project, root) in config.projects.iter_mut().zip(rows) {
            let unlisted = std::mem::take(&mut project.sessions);
            let shown = root.active_session().map(|session| session.uid);
            project.sessions = (root.sessions.iter())
                .filter_map(|session| {
                    let known = self.known.get(&session.uid);
                    let on = match root.host_of(&session.folder) {
                        // Its agent runs on there whatever was asked in it.
                        Some(_) => KeptOn::HostSession(self.watches.get(&session.uid)?.clone()),
                        None => KeptOn::Conversation(known?.conversation.clone()),
                    };
                    Some(KeptSession {
                        on,
                        agent: session.spec.name.clone(),
                        folder: session.folder.clone(),
                        title: known.and_then(|known| known.title.clone()),
                        shown: shown == Some(session.uid),
                    })
                })
                .collect();
            for kept in unlisted {
                if !project.sessions.iter().any(|open| open.on == kept.on) {
                    project.sessions.push(kept);
                }
            }
        }
        config
    }
}

#[cfg(test)]
mod tests;
