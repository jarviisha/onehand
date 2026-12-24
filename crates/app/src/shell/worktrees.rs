//! What Settings' *Worktrees* asks of the window: git's list of them read, a session in a
//! worktree, a checkout git lists taken in, a missing one forgotten, a
//! worktree removed, and the folder new worktrees go in.
//!
//! **Removing one is judged twice**, when its question opens and again when
//! it is answered, since anything can change between the two; the rule is
//! core's (`worktree::removal::judge_own`), the record's change the projects'
//! drive's, and what is gathered here is what only the app sees: everything of
//! onehand's using the folder, in every window.

use super::{Confirm, Shell};
use gpui::{Context, Window};
use onehand_core::git::worktree::removal::{self, Judged, OwnFacts};
use onehand_ui::Overlays as _;
use std::path::{Path, PathBuf};

/// What Settings' *Worktrees* asks of the window, each about a folder of the
/// project it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WorktreeAct {
    /// Start a session in this worktree.
    NewSession(PathBuf),
    /// Check a new branch out in this worktree.
    NewBranch(PathBuf),
    /// Ask whether to remove this worktree, and remove it.
    Remove(PathBuf),
    /// Take in this checkout git lists as the project's.
    Add(onehand_core::git::worktree::Listed),
    /// Forget this missing worktree.
    Forget(PathBuf),
}

/// git's worktrees of the project Settings shows, as last read.
pub(super) struct WorktreesRead {
    /// The project's own folder.
    root: PathBuf,
    /// The worktrees it recorded as git was asked: a change asks again.
    recorded: Vec<PathBuf>,
    /// The newest read asked, so an older answer landing late is dropped.
    asked: u64,
    /// What git answered; `None` until it has.
    found: Option<crate::settings::WorktreesFound>,
    /// What its new work may start from; `None` until git has answered.
    bases: Option<onehand_core::base::Choices>,
}

/// What a removal was judged on and came to, and whether its branch would go.
struct Judging {
    facts: OwnFacts,
    judged: Judged,
    merged: bool,
}

impl Shell {
    /// git's worktrees of the project at `root`, once read.
    pub(crate) fn worktrees_read(&self, root: &Path) -> Option<&crate::settings::WorktreesFound> {
        self.worktrees_read
            .as_ref()
            .filter(|read| read.root == root)?
            .found
            .as_ref()
    }

    /// What new work of the project at `root` may start from, once read.
    pub(crate) fn bases_read(&self, root: &Path) -> Option<&onehand_core::base::Choices> {
        self.worktrees_read
            .as_ref()
            .filter(|read| read.root == root)?
            .bases
            .as_ref()
    }

    /// Read git's worktrees of the project Settings' Projects page shows, off
    /// the UI loop. What was read of it before stays until the answer lands.
    pub(super) fn read_worktrees(&mut self, cx: &mut Context<Self>) {
        let Some(project) =
            (self.settings_project(cx)).and_then(|root| crate::projects::of(&root, cx))
        else {
            return;
        };
        let root = project.path.clone();
        let before = self.worktrees_read.take();
        let asked = before.as_ref().map_or(0, |read| read.asked) + 1;
        let (found, bases) = before
            .filter(|read| read.root == root)
            .map_or((None, None), |read| (read.found, read.bases));
        self.worktrees_read = Some(WorktreesRead {
            recorded: recorded(&project),
            asked,
            found,
            bases,
            root: root.clone(),
        });
        let others = (*crate::state::Shared::global(cx).projects).clone();
        let reading = cx.background_executor().spawn(async move {
            let bases = onehand_core::base::choices_blocking(&root);
            let found = onehand_core::git::worktree::list_blocking(&root).map(|listed| {
                onehand_core::project::worktrees::rows(
                    &project,
                    Some(&listed),
                    &others,
                    Path::is_dir,
                )
            });
            (found, bases)
        });
        cx.spawn(async move |shell, cx| {
            let (found, bases) = reading.await;
            let _ = shell.update(cx, |shell: &mut Self, cx| {
                if let Some(read) = shell.worktrees_read.as_mut().filter(|r| r.asked == asked) {
                    read.found = Some(found);
                    read.bases = Some(bases);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Read them again while Settings shows and the project's record is no
    /// longer the one git was read for.
    pub(super) fn follow_worktrees(&mut self, cx: &mut Context<Self>) {
        if !self.settings_shown(cx) {
            return;
        }
        let Some(project) =
            (self.settings_project(cx)).and_then(|root| crate::projects::of(&root, cx))
        else {
            return;
        };
        let current = self
            .worktrees_read
            .as_ref()
            .is_some_and(|read| read.root == project.path && read.recorded == recorded(&project));
        if !current {
            self.read_worktrees(cx);
        }
    }

    /// Open the form for a new worktree of the project at `root`.
    pub(crate) fn begin_worktree_of(
        &mut self,
        root: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(idx) = self.window.workspace.local_index(root) {
            self.begin_worktree(idx, window, cx);
        }
    }

    /// Carry out what Settings' *Worktrees* asked, about the project at
    /// `root`.
    pub(crate) fn worktree_act(
        &mut self,
        root: &Path,
        act: WorktreeAct,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match act {
            WorktreeAct::NewSession(folder) => {
                if let Some(idx) = self.window.workspace.local_index(root) {
                    self.page_to_start(idx, Some(folder), None, window, cx);
                }
            }
            WorktreeAct::NewBranch(folder) => self.begin_branch_here(&folder, window, cx),
            WorktreeAct::Remove(folder) => self.ask_remove_worktree(root, folder, window, cx),
            WorktreeAct::Add(listed) => {
                crate::projects::adopt_worktree(root, listed, cx);
            }
            WorktreeAct::Forget(folder) => {
                crate::projects::forget_worktree(root, &folder, cx);
            }
        }
    }

    /// Begin a removal of `folder`, the projects' drive saying whether one is
    /// under way already; the page draws its *Remove…* from it.
    fn start_removing(&mut self, folder: &Path, cx: &mut Context<Self>) -> bool {
        crate::projects::begin_removal(folder, cx)
    }

    /// The removal of `folder` waits on the person's answer, or was let go.
    fn done_removing(&mut self, folder: &Path, cx: &mut Context<Self>) {
        crate::projects::removal_asked(folder, cx);
    }

    /// Choose the folder the new worktrees of the project at `root` go in.
    pub(crate) fn pick_worktree_folder(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |_, cx| {
            let Some(dir) = super::storage::pick_folder(cx).await else {
                return;
            };
            cx.update(|cx| crate::projects::set_worktree_parent(&root, Some(dir), cx));
        })
        .detach();
    }

    /// Put the new worktrees of the project at `root` beside its repository.
    pub(crate) fn clear_worktree_folder(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        crate::projects::set_worktree_parent(&root, None, cx);
    }

    /// Judge removing the worktree at `folder` of the project at `root`, off
    /// the UI loop, then hand what it came to to `then`.
    fn judge_worktree(
        &mut self,
        root: PathBuf,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, Judging, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let own = crate::projects::of(&root, cx).map(|project| project.id);
        // Ended at the app's level should the window go meanwhile, so a
        // removal under way never outlives what asked for it.
        let app = cx.to_async();
        cx.spawn_in(window, async move |shell, cx| {
            let top = cx
                .background_executor()
                .spawn({
                    let folder = folder.clone();
                    async move { removal::top_blocking(&folder) }
                })
                .await;
            let Ok((users, processes, shared_with, tasks)) = shell.update(cx, |shell, cx| {
                let (users, processes) = shell.folder_users(&top, cx);
                // Another project with a folder inside this checkout, and the
                // tasks whose worktree it is.
                let shared_with =
                    (crate::state::Shared::global(cx).projects).sharing(&top, own.as_ref());
                let tasks = crate::task::each(cx, |task, _| {
                    task.setup()
                        .dir
                        .starts_with(&top)
                        .then(|| task.brief().title.clone())
                });
                (users, processes, shared_with, tasks)
            }) else {
                app.update(|cx| crate::projects::removal_asked(&folder, cx));
                return;
            };
            let judging = cx
                .background_executor()
                .spawn({
                    let (top, root) = (top.clone(), root.clone());
                    async move {
                        let mut users = users;
                        users.extend(removal::working_in_blocking(&top, &processes));
                        let facts = removal::own_facts_blocking(&top, users, shared_with, tasks);
                        let judged = removal::judge_own(&facts);
                        let merged = facts
                            .branch
                            .as_deref()
                            .is_some_and(|branch| removal::branch_merged_blocking(&root, branch));
                        Judging {
                            facts,
                            judged,
                            merged,
                        }
                    }
                })
                .await;
            let shown = folder.clone();
            if shell
                .update_in(cx, |shell, window, cx| {
                    then(shell, folder, judging, window, cx)
                })
                .is_err()
            {
                app.update(|cx| crate::projects::removal_asked(&shown, cx));
            }
        })
        .detach();
    }

    /// Ask whether to remove the worktree at `folder` of the project at
    /// `root`, as it is judged now; remove it on the answer.
    fn ask_remove_worktree(
        &mut self,
        root: &Path,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.start_removing(&folder, cx) {
            return;
        }
        let root = root.to_path_buf();
        self.judge_worktree(
            root.clone(),
            folder,
            window,
            cx,
            move |shell, folder, judging, window, cx| {
                shell.done_removing(&folder, cx);
                let (facts, judged, merged) = (judging.facts, judging.judged, judging.merged);
                let at = facts.folder.display().to_string();
                let named = facts.branch.clone().unwrap_or_else(|| at.clone());
                let branch = match (&facts.branch, merged) {
                    (Some(branch), true) => {
                        format!(" Its branch {branch} goes with it, unless git keeps it.")
                    }
                    (Some(branch), false) => {
                        format!(" Its branch {branch} is kept: it is not merged.")
                    }
                    (None, _) => " It is on no branch.".to_string(),
                };
                let (lines, refused) = match judged {
                    Judged::Remove { .. } => (Vec::new(), false),
                    Judged::Refused(why) => (why, true),
                };
                let ask = Confirm {
                    id: "remove-own-worktree",
                    title: format!("Remove worktree {named}?").into(),
                    description: format!("The worktree {at} is deleted from disk.{branch}").into(),
                    act: "Remove",
                    lines,
                    refused,
                    ..Default::default()
                };
                shell.confirm(ask, window, cx, move |shell, window, cx| {
                    shell.remove_worktree_now(root.clone(), folder.clone(), window, cx)
                });
            },
        );
    }

    /// Remove the worktree at `folder` of the project at `root`, judged
    /// again first, and forget it in the project; how it went is said.
    pub(super) fn remove_worktree_now(
        &mut self,
        root: PathBuf,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.start_removing(&folder, cx) {
            return;
        }
        self.judge_worktree(
            root.clone(),
            folder,
            window,
            cx,
            move |_, folder, judging, window, cx| {
                use onehand_core::project::drive::Removal;
                let branch = match judging.judged {
                    Judged::Remove { branch, .. } => branch,
                    // The drive ends the removal under way with its answer.
                    Judged::Refused(why) => {
                        let refused = Removal::Refused(why);
                        for toast in crate::projects::worktree_removal(&root, &folder, refused, cx)
                        {
                            window.toast(toast, cx);
                        }
                        return;
                    }
                };
                let top = judging.facts.folder;
                // At the app's level: the checkout git removes is forgotten,
                // and the removal ended, whatever became of the window.
                let handle = window.window_handle();
                cx.spawn(async move |_, cx| {
                    let result =
                        cx.background_executor()
                            .spawn({
                                let (root, top, branch) =
                                    (root.clone(), top.clone(), branch.clone());
                                async move {
                                    removal::remove_own_blocking(&root, &top, branch.as_deref())
                                }
                            })
                            .await;
                    cx.update(|cx| {
                        let done = Removal::Done {
                            top,
                            branch,
                            result,
                        };
                        let toasts = crate::projects::worktree_removal(&root, &folder, done, cx);
                        let _ = handle.update(cx, |_, window, cx| {
                            for toast in toasts {
                                window.toast(toast, cx);
                            }
                        });
                    });
                })
                .detach();
            },
        );
    }
}

/// The folders of the worktrees `project` records.
fn recorded(project: &onehand_core::project::Project) -> Vec<PathBuf> {
    project.worktrees.iter().map(|w| w.path.clone()).collect()
}

#[cfg(test)]
mod tests;
