//! *New branch here…*: the worktree form asked of a worktree at hand, its new
//! branch checked out in the same folder.
//!
//! What git may do there is core's (`project::in_place`), and who may be at
//! work there `crate::checkouts`'s. What is here is what only a window sees,
//! files edited and not saved, and what is done once git has switched.

use super::{Shell, WorktreeDraft};
use crate::checkouts::change;
use crate::state::Shared;
use gpui::{App, Context, Window};
use onehand_core::base::{StartFrom, UnderWay};
use onehand_core::git::worktree::removal::{OpenIn, top_blocking};
use onehand_core::project::in_place::{self, Made, Place};
use onehand_ui::Overlays as _;
use std::path::{Path, PathBuf};

/// What it does to its checkout, as whoever meets it is told.
const MAKING: &str = "a new branch is being checked out";

/// The worktree at `folder`, as core is asked about it, with the folders and
/// the issues of every project kept here, and the Neovims of every window.
/// From inside no shell's own update, as it reads them all.
fn place(folder: &Path, cx: &App) -> Place {
    Place {
        folder: folder.to_path_buf(),
        folders: Shared::global(cx)
            .projects
            .folders_here()
            .cloned()
            .collect(),
        neovims: (crate::windows::live(cx).iter())
            .flat_map(|(_, shell)| shell.read(cx).workbench.read(cx).neovims(cx))
            .collect(),
        issues: (Shared::global(cx).projects.iter())
            .filter_map(|project| Some(onehand_core::board::local(project).ok()?.1))
            .collect(),
        conversations: onehand_core::chat::conversations_dir(),
    }
}

impl Shell {
    /// Open the form for a new branch in the worktree at `folder`; nothing
    /// for one that takes none.
    pub(crate) fn begin_branch_here(
        &mut self,
        folder: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = crate::projects::of(folder, cx) else {
            return;
        };
        let Some(worktree) = project.takes_new_branch(folder) else {
            return;
        };
        let here = Some((folder.to_path_buf(), worktree.branch.clone()));
        self.open_worktree_form(project.path, project.name, None, here, window, cx);
    }

    /// What every window has open in the checkout `folder` of the form is in.
    pub(crate) fn open_here(&self, folder: &Path, cx: &Context<Self>) -> OpenIn {
        let top = (self.worktree_draft.as_ref()).and_then(|draft| draft.top.as_deref());
        self.open_there(top.unwrap_or(folder), cx)
    }

    /// Cut the form's `branch` where `from` says, once that is fetched, and
    /// check it out in the worktree at `folder`.
    ///
    /// Agents go on there while it is fetched, so who is at work and what is
    /// not saved is asked before, not to fetch for nothing, and again in the
    /// update that takes the checkout.
    pub(super) fn branch_here(
        &mut self,
        folder: PathBuf,
        branch: String,
        from: StartFrom,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self.worktree_draft.as_mut() else {
            return;
        };
        draft.start();
        let going = UnderWay::default();
        let flag = going.flag();
        draft.fetching = Some(going);
        cx.notify();

        cx.spawn(async move |shell, cx| {
            let top = cx
                .background_executor()
                .spawn({
                    let folder = folder.clone();
                    async move { top_blocking(&folder) }
                })
                .await;
            // What is edited and not saved, in any window: a Neovim's is asked
            // of it by core.
            let unsaved = |cx: &App| {
                in_place::edited_refuses(crate::shell::cleanup::open_anywhere(&top, cx).unsaved)
            };
            // Taken and let go at once: whether it could be taken now.
            let free = change(&folder, MAKING, unsaved, || Ok(()), |(), _| (), cx).await;
            let settled = match free {
                Err(why) => Err(why.into()),
                Ok(()) => {
                    let place = cx.update(|cx| place(&folder, cx));
                    let (branch, flag) = (branch.clone(), flag.clone());
                    cx.background_executor()
                        .spawn(async move {
                            let forges = crate::features::connectors();
                            in_place::settle_blocking(&place, &branch, &from, forges, &flag)
                        })
                        .await
                }
            };
            let start = shell.update(cx, |shell: &mut Self, cx| shell.settled(&flag, settled, cx));
            let Ok(Some(start)) = start else {
                return;
            };
            // Read again: a project may have taken in a folder meanwhile, or
            // a Neovim been started.
            let place = cx.update(|cx| place(&folder, cx));
            // Once git is asked it runs to its end, and what it made is
            // recorded whatever became of the window it was asked in.
            let work = move || in_place::switch_blocking(&place, branch, start);
            let keep = |made: &Made, cx: &mut App| crate::projects::branch_made(made, cx);
            let done = change(&folder, MAKING, unsaved, work, keep, cx).await;
            // Whoever shows the folder: any file of it may be another now, one
            // git stopped partway through included.
            cx.update(|cx| {
                for (_, shell) in crate::windows::live(cx) {
                    shell.update(cx, |shell, cx| shell.refresh_worktree(cx));
                }
            });
            shell
                .update_in(cx, |shell: &mut Self, window, cx| {
                    shell.branched_here(&folder, done, window, cx)
                })
                .ok();
        })
        .detach();
    }

    /// Say how the new branch asked for in `folder` went: the form closes on
    /// one made, and says what refused it otherwise.
    fn branched_here(
        &mut self,
        folder: &Path,
        done: Result<Made, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Only the form this was started from.
        let mine = |draft: &mut WorktreeDraft| {
            draft.busy && draft.here.as_ref().is_some_and(|(at, _)| at == folder)
        };
        match done {
            Ok(Made {
                branch,
                start,
                failed,
                folders: _,
            }) => {
                self.worktree_draft.take_if(mine);
                let toast = match failed {
                    None => crate::toast::info(format!("Now on {branch}, from {}", start.name)),
                    Some(why) => crate::toast::warning(format!(
                        "Now on {branch}, but git then failed: {why}"
                    )),
                };
                window.toast(toast, cx);
            }
            Err(why) => {
                if let Some(draft) = self.worktree_draft.as_mut()
                    && mine(draft)
                {
                    draft.refuse(why);
                }
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
