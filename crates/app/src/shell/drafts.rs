use super::Shell;
use super::storage::pick_folder;
use gpui::{App, BorrowAppContext as _, Context, Window};
use onehand_core::base::{self, StartFrom};
use onehand_core::git::worktree::removal::top_blocking;
use onehand_core::git::{branch, repo, worktree};
use onehand_core::project::Worktree;
use onehand_core::project::split;
use onehand_core::project::split::drive::{Effect as SplitEffect, Form};
use onehand_core::workspace::{self};
use onehand_ui::Overlays as _;
use std::path::{Path, PathBuf};

pub(in crate::shell) mod here;

/// What *Rename branch* does to its checkout, as whoever meets it is told.
const RENAMING: &str = "the branch is being renamed";

/// A `git branch -m` waiting on a name.
pub struct BranchDraft {
    /// The project the form is about, held by path rather than by index: a
    /// draft outlives its own frames, and a project removed underneath it must
    /// not hand its index — and with it an operation on the wrong repository —
    /// to whichever project slides into that slot.
    pub root: PathBuf,
    /// The folder it is checked out in: the project's own, or the worktree
    /// the session on screen is in.
    pub folder: PathBuf,
    /// What the branch is called now, which is what the form is about and what
    /// its field opens on.
    pub from: String,
    /// What is wrong: the name rule that refused, or git's own words. Cleared
    /// by the next keystroke, because the reader has started answering it.
    pub error: Option<String>,
    /// Git in flight. Even a short one needs this: a button with no answer at
    /// all reads as a press that missed.
    pub busy: bool,
}

impl BranchDraft {
    /// The complaint, and the form left up to carry it — which is the whole
    /// reason the form does not close on the press: this is the one place it
    /// can be shown against the name that caused it.
    fn refuse(&mut self, why: impl Into<String>) {
        self.busy = false;
        self.error = Some(why.into());
    }

    /// Handed to git. The last complaint goes with it, or a failed attempt's
    /// words sit over the attempt now running.
    fn start(&mut self) {
        self.error = None;
        self.busy = true;
    }
}

impl Shell {
    /// Open the split-onto-a-branch form on a project.
    ///
    /// Offered on git repositories only, which the rail decides from the status
    /// it already holds -- so this is reached with a repository in hand and has
    /// no check of its own to make beyond the root still being there.
    pub fn begin_worktree(&mut self, root_idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Not on an offloaded project, whose git is its host's to write.
        if !self
            .window
            .workspace
            .roots
            .get(root_idx)
            .is_some_and(|r| r.runs_here())
        {
            return;
        }
        let Some(root) = self.local_root(root_idx).map(Path::to_path_buf) else {
            return;
        };
        let label = self.window.workspace.roots[root_idx].label.clone();
        // Where the project puts its worktrees, set on its page; beside the
        // repository with none.
        let parent = crate::projects::of(&root, cx).and_then(|project| project.worktree_parent);
        self.open_worktree_form(root, label, parent, None, window, cx);
    }

    /// Put the form up for a branch of the project at `root`: in a worktree
    /// of its own, or in the one of `here`.
    fn open_worktree_form(
        &mut self,
        root: PathBuf,
        label: String,
        parent: Option<PathBuf>,
        here: Option<(PathBuf, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remember_focus(window, cx);
        self.worktree_branch.set_value("", window, cx);
        // What it starts from is read where it will be checked out.
        let folder = here.as_ref().map(|(folder, _)| folder.clone());
        self.split.open(root.clone(), label, parent, here);
        self.worktree_branch.focus_handle(cx).focus(window, cx);
        cx.notify();

        // Asked off the UI loop, like every other thing this app learns from a
        // process. Nothing is showing that depends on the answer yet -- the
        // folder line stays blank until a branch is named -- so it lands well
        // before it is read.
        cx.spawn(async move |shell, cx| {
            let (found, bases) = cx
                .background_executor()
                .spawn({
                    let (root, folder) = (root.clone(), folder.clone());
                    async move {
                        match folder {
                            Some(at) => (Some(top_blocking(&at)), base::choices_blocking(&at)),
                            None => (
                                repo::repo_top_blocking(&root),
                                base::choices_blocking(&root),
                            ),
                        }
                    }
                })
                .await;
            shell
                .update(cx, |shell: &mut Self, cx| {
                    shell.split.read(&root, folder.as_deref(), found, bases);
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    /// Open the rename-this-branch form on a project.
    ///
    /// Offered on repositories only, like the worktree form and decided the
    /// same way -- by whether the last sweep found a status for this root, which
    /// is also where the current name comes from. So it is reached with both
    /// facts in hand and has no question of its own to ask git.
    ///
    /// The field opens on the **name as it is**, unlike the worktree form's,
    /// which opens empty. That one is naming something that does not exist yet;
    /// this one is editing something that does, and a blank field would make the
    /// user retype the part they are keeping to change the part they are not.
    pub fn begin_branch_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = &self.window.workspace;
        // The branch the chip names, that of the folder on screen; not in an
        // offloaded one, whose git is its host's to write, nor one that is a
        // task's to name.
        let Some(row) = (workspace.active_root()).filter(|r| {
            let folder = r.folder_on_screen();
            r.runs_here_in(folder) && crate::projects::branch_acts(folder, cx).0
        }) else {
            return;
        };
        let Some(from) = (workspace.git_on_screen(row)).map(|status| status.branch.clone()) else {
            return;
        };
        let (root, folder) = (row.path.clone(), row.folder_on_screen().to_path_buf());
        self.remember_focus(window, cx);
        self.branch_input.set_value(&from, window, cx);
        self.branch_draft = Some(BranchDraft {
            root,
            folder,
            from,
            error: None,
            busy: false,
        });
        self.branch_input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub fn branch_draft(&self) -> Option<&BranchDraft> {
        self.branch_draft.as_ref()
    }

    pub fn branch_input(&self) -> &onehand_ui::TextBox {
        &self.branch_input
    }

    /// Put the form away, unless git is mid-rename: a form that vanished then
    /// would take with it the only thing that can report how it went. `true`
    /// where there was one and it went.
    pub fn cancel_branch_rename(&mut self, cx: &mut Context<Self>) -> bool {
        let went = self.branch_draft.take_if(|draft| !draft.busy).is_some();
        if went {
            cx.notify();
        }
        went
    }

    /// Rename the branch, and leave the form up until git answers.
    ///
    /// Up, for the reason the worktree form stays up: this is the one place the
    /// complaint can be shown against the name that caused it, and a dialog that
    /// closed on the press would have to report the failure as a toast about a
    /// name the reader can no longer see.
    ///
    /// **A name that has not changed closes the form and does nothing.** git
    /// accepts renaming a branch to what it is already called, so the check is
    /// not about correctness -- it is that a sweep, a notification and a line in
    /// the strip flashing for a no-op reads as something having happened.
    pub fn commit_branch_rename(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.branch_draft.as_ref() else {
            return;
        };
        if draft.busy {
            return;
        }
        let (root, folder) = (draft.root.clone(), draft.folder.clone());
        let name = self.branch_input.value(cx).trim().to_string();
        if name == draft.from {
            self.branch_draft = None;
            cx.notify();
            return;
        }
        if let Err(why) = branch::validate_branch(&name) {
            if let Some(draft) = self.branch_draft.as_mut() {
                draft.refuse(why.to_string());
            }
            cx.notify();
            return;
        }
        if let Some(draft) = self.branch_draft.as_mut() {
            draft.start();
        }
        cx.notify();

        cx.spawn(async move |shell, cx| {
            let rename = {
                let (folder, name) = (folder.clone(), name.clone());
                move || branch::rename_branch_blocking(&folder, &name)
            };
            // Kept whatever became of the window it was asked in.
            let keep = {
                let (folder, name) = (folder.clone(), name.clone());
                move |was: &String, cx: &mut App| {
                    crate::projects::branch_renamed(&folder, was, &name, cx)
                }
            };
            let done =
                crate::checkouts::change(&folder, RENAMING, |_| None, rename, keep, cx).await;
            shell
                .update_in(cx, |shell: &mut Self, window, cx| {
                    match done {
                        Ok(from) => {
                            // Only the form this was started from, for the
                            // reason the worktree commit says: the form refuses
                            // to close while it is working, so in every ordinary
                            // case this is the one on screen -- and clearing
                            // whatever happens to be there instead would throw
                            // away a form somebody had since opened.
                            shell
                                .branch_draft
                                .take_if(|draft| draft.root == root && draft.busy);
                            // The strip, the rail and the file tree all read the
                            // branch off the last sweep, so the rename is not on
                            // screen anywhere until one runs.
                            shell.refresh_git(cx);
                            window
                                .toast(crate::toast::info(format!("Renamed {from} to {name}")), cx);
                        }
                        Err(why) => {
                            if let Some(draft) = shell.branch_draft.as_mut() {
                                draft.refuse(why);
                            }
                        }
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    pub fn split_form(&self) -> Option<&Form> {
        self.split.form()
    }

    pub fn worktree_branch(&self) -> &onehand_ui::TextBox {
        &self.worktree_branch
    }

    /// Where the worktree would land, given the name typed so far. `None` while
    /// there is no name to derive a folder from.
    ///
    /// Derived on every read rather than mirrored into a second field: the
    /// folder is a *reading* of the branch name, and a copy of it would be one
    /// more thing to keep in step with a field being typed into.
    pub fn worktree_target(&self, cx: &App) -> Option<PathBuf> {
        let draft = self.split.form()?;
        let branch = self.worktree_branch.value(cx);
        let branch = branch.trim();
        if branch.is_empty() {
            return None;
        }
        // The repository, not the project, wherever the two differ: git checks
        // out repositories, so a project that is a folder inside one has its
        // second checkout placed and named after the repository -- next to it
        // rather than into its own file tree.
        let repo = draft.top.as_deref().unwrap_or(&draft.root);
        Some(match draft.parent.as_deref() {
            Some(parent) => worktree::worktree_dir_in(parent, repo, branch),
            None => worktree::worktree_dir(repo, branch),
        })
    }

    /// Choose a folder to put the worktree under, instead of the one beside the
    /// project.
    ///
    /// The *parent* is picked, not the worktree itself: the native picker only
    /// offers folders that already exist, and `git worktree add` wants one that
    /// does not. So the choice is where to put it, and the name stays derived
    /// from the branch -- which also means changing the branch after choosing
    /// still moves the folder with it.
    pub fn pick_worktree_parent(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |shell, cx| {
            let Some(dir) = pick_folder(cx).await else {
                return;
            };
            shell
                .update(cx, |shell: &mut Self, cx| {
                    shell.split.pick_parent(dir);
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    /// Start the form's new branch from `from`.
    pub fn pick_worktree_base(&mut self, from: StartFrom, cx: &mut Context<Self>) {
        self.split.pick_base(from);
        cx.notify();
    }

    /// Close the form without creating anything, or call its fetch off, the
    /// form staying as it was written.
    ///
    /// The one way in for the button, Esc and the dialog's own ✕, so whether
    /// it may close is asked in one place.
    pub fn cancel_worktree(&mut self, cx: &mut Context<Self>) {
        self.split.cancel();
        cx.notify();
    }

    /// Make the form's new branch where it says, then open what was made.
    ///
    /// A worktree of its own is a root, not a mode of the project it came
    /// from: it is a whole second checkout, so its file tree, its terminal,
    /// its git status and its sessions are all different from the original's
    /// -- and every one of those is already keyed by path, so the workspace
    /// tree holds it correctly with nothing added.
    ///
    /// The form stays on screen until git answers. It is the one place the
    /// error can be shown against the name that caused it, and a dialog that
    /// closed on the press would have to report a failure as a toast about a
    /// folder the user can no longer see the name of.
    pub fn commit_worktree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.split.form().map(|form| form.root.clone()) else {
            return;
        };
        let branch = self.worktree_branch.value(cx).trim().to_string();
        let effect = (self.split).commit(branch, crate::projects::start_from(&root, cx));
        self.carry_split(effect, window, cx);
    }

    /// Take the way on the form offers past what it was refused.
    pub fn take_worktree_way(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let branch = self.worktree_branch.value(cx).trim().to_string();
        let effect = self.split.take_way(branch);
        self.carry_split(effect, window, cx);
    }

    /// Carry out what the form's drive answered.
    fn carry_split(
        &mut self,
        effect: Option<SplitEffect>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        let Some(effect) = effect else {
            return;
        };
        match effect {
            SplitEffect::Settle {
                root,
                branch,
                parent,
                from,
                stop,
            } => cx
                .spawn_in(window, async move |shell, cx| {
                    let asked = stop.clone();
                    let settled = cx
                        .background_executor()
                        .spawn(async move {
                            let forges = crate::features::connectors();
                            let parent = parent.as_deref();
                            split::settle_blocking(&root, &branch, &from, parent, forges, &asked)
                        })
                        .await;
                    let _ = shell.update_in(cx, |shell: &mut Self, window, cx| {
                        let effect = shell.split.settled(&stop, settled);
                        shell.carry_split(effect, window, cx);
                    });
                })
                .detach(),
            SplitEffect::Cut {
                root,
                branch,
                parent,
                start,
            } => cx
                .spawn_in(window, async move |shell, cx| {
                    let at = root.clone();
                    let made =
                        cx.background_executor()
                            .spawn(async move {
                                split::cut_blocking(&at, branch, parent.as_deref(), start)
                            })
                            .await;
                    let _ = shell.update_in(cx, |shell: &mut Self, window, cx| {
                        let open = shell.holds_root(&root);
                        let effect = shell.split.cut(&root, made, open);
                        shell.carry_split(effect, window, cx);
                    });
                })
                .detach(),
            SplitEffect::SettleHere {
                folder,
                branch,
                from,
                stop,
            } => self.settle_here(folder, branch, from, stop, window, cx),
            SplitEffect::Switch {
                folder,
                branch,
                start,
            } => self.switch_here(folder, branch, start, window, cx),
            SplitEffect::Keep { root, worktree } => {
                crate::projects::record(&root, worktree, cx);
            }
            SplitEffect::Open { root, worktree } => {
                let label = workspace::label_for(&worktree.path);
                let said = format!("Added {label}, on {}", worktree.branch);
                self.open_split(&root, worktree, window, cx);
                window.toast(crate::toast::info(said), cx);
            }
            SplitEffect::Switched(made) => {
                let (branch, from) = (made.branch, made.start.name);
                let toast = match made.failed {
                    None => crate::toast::info(format!("Now on {branch}, from {from}")),
                    Some(why) => crate::toast::warning(format!(
                        "Now on {branch}, but git then failed: {why}"
                    )),
                };
                window.toast(toast, cx);
            }
        }
    }

    /// Open `made`, a worktree just split off the row at `root`, as a
    /// worktree of that row's project, recorded there, and show that
    /// project's page ready to start a session in it; one split off a row of
    /// no project comes in to be placed, as any folder does.
    pub(super) fn open_split(
        &mut self,
        root: &std::path::Path,
        made: Worktree,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Split to work in it: its project's page, ready to write there.
        let dir = made.path.clone();
        if let Some(idx) = self.record_split(root, made, window, cx) {
            self.page_to_start(idx, Some(dir), None, window, cx);
        }
    }

    /// Record `worktree`, just split off the row at `root`, in that row's
    /// project and open it there: the row it is a folder of, if one holds it.
    pub(super) fn record_split(
        &mut self,
        root: &std::path::Path,
        worktree: Worktree,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let dir = worktree.path.clone();
        let project = crate::projects::record(root, worktree, cx);
        let fx = self
            .window
            .workspace
            .open_project(dir.clone(), project.as_ref());
        self.carry_workspace(fx, window, cx);
        self.window.workspace.local_index(&dir)
    }

    /// Open the rename field on a conversation.
    ///
    /// Prefilled with the name the user set, **not** with the title derived
    /// from the first prompt: accepting a prefilled guess would freeze that
    /// guess in place as an explicit choice, and the derived title is supposed
    /// to keep tracking the conversation.
    ///
    /// One not up yet is shown first: its name is its conversation's, which
    /// is read as it is shown.
    pub fn begin_rename(&mut self, uid: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.session_entity(uid, cx).is_none() {
            self.show_session(uid, window, cx);
            return self.once_up(uid, window, cx, move |shell, window, cx| {
                shell.begin_rename(uid, window, cx)
            });
        }
        self.remember_focus(window, cx);
        let current = self.chat.read(cx).custom_title(uid, cx).unwrap_or_default();
        self.rename_input.set_value(current, window, cx);
        self.renaming = Some(uid);
        self.rename_input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Commit whatever is in the rename field, if it is a name at all.
    pub fn commit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(uid) = self.renaming.take() else {
            return;
        };
        let title = self.rename_input.value(cx).to_string();
        self.chat.update(cx, |pane, cx| {
            pane.rename(uid, &title, cx);
        });
        cx.notify();
    }

    /// Close the rename field without changing anything.
    pub fn cancel_rename(&mut self, cx: &mut Context<Self>) {
        if self.renaming.take().is_some() {
            cx.notify();
        }
    }

    /// Open the rename dialog on the project of row `idx`, its own folder,
    /// on the name it has.
    pub(crate) fn begin_project_rename(
        &mut self,
        idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self
            .window
            .workspace
            .roots
            .get(idx)
            .and_then(|root| root.project.clone())
        else {
            return;
        };
        let Some(name) = crate::state::Shared::global(cx)
            .projects
            .get(&id)
            .map(|project| project.name.clone())
        else {
            return;
        };
        self.remember_focus(window, cx);
        let input = onehand_ui::TextBox::new(window, cx, |b| b.default_value(name));
        input.focus_handle(cx).focus(window, cx);
        self.project_rename = Some((id, input));
        cx.notify();
    }

    /// The field of the project rename dialog, while it is up.
    pub(crate) fn project_rename_input(&self) -> Option<&onehand_ui::TextBox> {
        self.project_rename.as_ref().map(|(_, input)| input)
    }

    /// Name the project what the field says; a name blank or unchanged
    /// changes nothing.
    pub(crate) fn commit_project_rename(&mut self, cx: &mut Context<Self>) {
        let Some((id, input)) = self.project_rename.take() else {
            return;
        };
        let name = input.value(cx).to_string();
        let fx = cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared.projects.rename(&id, &name)
        });
        crate::projects::carry(fx, cx);
        cx.notify();
    }

    /// Close the project rename dialog without changing anything.
    pub(crate) fn cancel_project_rename(&mut self, cx: &mut Context<Self>) {
        if self.project_rename.take().is_some() {
            cx.notify();
        }
    }

    /// Give a conversation its automatic title back (a worker's folder, else
    /// the first prompt's).
    pub fn reset_conversation_title(&mut self, cx: &mut Context<Self>) {
        let Some(uid) = self.renaming.take() else {
            return;
        };
        self.chat.update(cx, |pane, cx| pane.reset_title(uid, cx));
        cx.notify();
    }
}

#[cfg(test)]
pub(in crate::shell) mod tests;
