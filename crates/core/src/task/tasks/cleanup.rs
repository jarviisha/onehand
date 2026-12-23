//! What a person presses on a task that is judged before it is asked of
//! them, its button waiting meanwhile. *Remove worktree…* on a task
//! whose pull request merged is judged when it is pressed, asked of the
//! person, judged again as things stand once they say yes, then removed,
//! and kept with the task, whatever became of the window it was pressed in.
//! Never automatic.

use super::{Effect, Signal, TasksDrive};
use crate::git::worktree::removal::{
    facts_blocking, judge, working_in_blocking, Facts, Judged, Merged, Process, Removed,
};
use crate::task::work::Act;
use std::path::PathBuf;

/// A removal being judged: of task `task`'s worktree at `dir`, of `repo`,
/// on `branch`, the forge named `forge` serving it, pressed in `window`,
/// `confirmed` once the person said yes.
#[derive(Debug, Clone, PartialEq)]
pub struct Judging<W> {
    pub task: String,
    pub dir: PathBuf,
    pub repo: PathBuf,
    pub branch: Option<String>,
    pub forge: Option<String>,
    pub confirmed: bool,
    pub window: W,
}

/// What a removal reads, gathered before the git and forge reads go off
/// the UI thread: the task's repository, the worktree's top, the task's
/// branch, the forge serving it, what of onehand's uses the folder, and
/// every shell and Neovim, to be asked where each works now.
pub struct Asked {
    pub repo: PathBuf,
    pub folder: PathBuf,
    pub branch: Option<String>,
    pub forge: Option<&'static dyn crate::connector::Connector>,
    pub users: Vec<String>,
    pub processes: Vec<Process>,
}

impl Asked {
    /// The forge's word on the pull request, then git's on the folder, and
    /// the judgement. Blocking.
    pub fn judge_blocking(&self) -> (Facts, Judged) {
        let merged = match (self.forge, &self.branch) {
            (Some(forge), Some(branch)) => {
                forge
                    .pull_request_for_blocking(&self.repo, branch)
                    .map(|pr| {
                        pr.filter(|pr| pr.state == crate::connector::PrState::Merged)
                            .map(|pr| Merged {
                                number: pr.number,
                                head: pr.head,
                            })
                    })
            }
            (None, _) => Err("no forge serves the project".to_string()),
            (_, None) => Err("the task has no branch to look its pull request up by".to_string()),
        };
        let mut users = self.users.clone();
        users.extend(working_in_blocking(&self.folder, &self.processes));
        let facts = facts_blocking(&self.folder, self.branch.clone(), merged, users);
        let judged = judge(&facts);
        (facts, judged)
    }
}

impl<W: Copy> TasksDrive<W> {
    /// What a person pressed on task `id` that is still being done.
    pub fn acting(&self, id: &str) -> Option<Act> {
        self.acting.get(id).copied()
    }

    /// Remove task `id`'s worktree and branch, pressed in `window`: judged
    /// first, then asked of the person; `confirmed` once they said yes, when
    /// it is judged again and removed if nothing came up meanwhile.
    #[must_use]
    pub fn remove_worktree(&mut self, id: &str, confirmed: bool, window: W) -> Vec<Effect<W>> {
        let Some(task) = self.task(id) else {
            return Vec::new();
        };
        let judge = Effect::JudgeRemoval(Judging {
            task: id.to_string(),
            dir: task.setup.dir.clone(),
            repo: task.setup.repo.clone(),
            branch: task.setup.branch.clone(),
            forge: task.setup.forge.clone(),
            confirmed,
            window,
        });
        self.acting.insert(id.to_string(), Act::RemoveWorktree);
        vec![judge, Effect::Refresh]
    }

    pub(super) fn judged(
        &mut self,
        asked: Judging<W>,
        judged: Option<(Box<Facts>, Judged)>,
        fx: &mut Vec<Effect<W>>,
    ) {
        let Judging {
            task: id,
            repo,
            confirmed,
            window,
            ..
        } = asked;
        self.acting.remove(&id);
        fx.push(Effect::Refresh);
        let Some((facts, judged)) = judged else {
            return;
        };
        if !confirmed {
            return fx.push(Effect::ConfirmRemoval {
                task: id,
                facts,
                judged,
                window,
            });
        }
        match judged {
            Judged::Remove { branch, .. } => {
                self.acting.insert(id.clone(), Act::RemoveWorktree);
                fx.push(Effect::RemoveWorktree {
                    task: id,
                    repo,
                    folder: facts.folder,
                    branch,
                    window,
                });
            }
            Judged::Refused(why) => fx.push(Effect::Signal(Signal::NotRemoved { window, why })),
        }
    }

    pub(super) fn worktree_gone(
        &mut self,
        id: String,
        window: W,
        folder: PathBuf,
        branch: Option<String>,
        removed: Result<Removed, String>,
        fx: &mut Vec<Effect<W>>,
    ) {
        self.acting.remove(&id);
        match removed {
            Ok(removed) => {
                // Kept with the task, so nothing offers to remove them again.
                if let Some(task) = self.task_mut(&id) {
                    task.worktree_removed = true;
                    fx.push(Effect::Save(Box::new(task.clone())));
                }
                fx.push(Effect::Signal(Signal::Removed {
                    window,
                    folder,
                    branch,
                    kept: removed.branch_kept,
                }));
            }
            Err(why) => fx.push(Effect::Signal(Signal::RemoveFailed { window, why })),
        }
        fx.push(Effect::Refresh);
    }
}
