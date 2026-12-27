//! *New branch here…*: the worktree form asked of a worktree at hand, its new
//! branch checked out in the same folder.
//!
//! What git may do there is core's (`project::in_place`), and who may be at
//! work there `crate::checkouts`'s. What is here is what only a window sees,
//! files edited and not saved, and what is done once git has switched.

use super::Shell;
use crate::checkouts::change;
use crate::state::Shared;
use gpui::{App, Context, Window};
use onehand_core::base::{Point, StartFrom, Stop};
use onehand_core::git::worktree::removal::{OpenIn, top_blocking};
use onehand_core::project::in_place::{self, Made, Place};
use std::path::{Path, PathBuf};

/// What it does to its checkout, as whoever meets it is told.
const MAKING: &str = "a new branch is being checked out";

/// Every Neovim running here, in any window. From inside no shell's own
/// update, as it reads them all.
pub(in crate::shell) fn neovims(cx: &App) -> Vec<onehand_core::editor::neovim::Neovim> {
    (crate::windows::live(cx).iter())
        .flat_map(|(_, shell)| shell.read(cx).workbench.read(cx).neovims(cx))
        .collect()
}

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
        neovims: neovims(cx),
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
        let top = (self.split.form()).and_then(|form| form.top.as_deref());
        self.open_there(top.unwrap_or(folder), cx)
    }

    /// Settle where a new `branch` of the worktree at `folder` starts, asked
    /// to start `from`, once the worktree can be taken.
    ///
    /// Agents go on there while it is fetched, so who is at work and what is
    /// not saved is asked before, not to fetch for nothing, and again in the
    /// update that takes the checkout.
    pub(super) fn settle_here(
        &mut self,
        folder: PathBuf,
        branch: String,
        from: StartFrom,
        stop: Stop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |shell, cx| {
            let top = top_off_loop(&folder, cx).await;
            // Taken and let go at once: whether it could be taken now.
            let free = change(&folder, MAKING, unsaved(top), || Ok(()), |(), _| (), cx).await;
            let settled = match free {
                Err(why) => Err(why.into()),
                Ok(()) => {
                    let place = gpui::AsyncApp::update(cx, |cx| place(&folder, cx));
                    let asked = stop.clone();
                    cx.background_executor()
                        .spawn(async move {
                            let forges = crate::features::connectors();
                            in_place::settle_blocking(&place, &branch, &from, forges, &asked)
                        })
                        .await
                }
            };
            let _ = shell.update_in(cx, |shell: &mut Self, window, cx| {
                let effect = shell.split.settled(&stop, settled);
                shell.carry_split(effect, window, cx);
            });
        })
        .detach();
    }

    /// Cut `branch` at `start` and check it out in the worktree at `folder`.
    pub(super) fn switch_here(
        &mut self,
        folder: PathBuf,
        branch: String,
        start: Point,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |shell, cx| {
            let top = top_off_loop(&folder, cx).await;
            // Read again: a project may have taken in a folder meanwhile, or
            // a Neovim been started.
            let place = gpui::AsyncApp::update(cx, |cx| place(&folder, cx));
            // Once git is asked it runs to its end, and what it made is
            // recorded whatever became of the window it was asked in.
            let work = move || in_place::switch_blocking(&place, branch, start);
            let keep = |made: &Made, cx: &mut App| crate::projects::branch_made(made, cx);
            let done = change(&folder, MAKING, unsaved(top), work, keep, cx).await;
            // Whoever shows the folder: any file of it may be another now, one
            // git stopped partway through included.
            gpui::AsyncApp::update(cx, |cx| {
                for (_, shell) in crate::windows::live(cx) {
                    shell.update(cx, |shell, cx| shell.refresh_worktree(cx));
                }
            });
            let _ = shell.update_in(cx, |shell: &mut Self, window, cx| {
                let effect = shell.split.switched(&folder, done);
                shell.carry_split(effect, window, cx);
            });
        })
        .detach();
    }
}

/// The top of the checkout `folder` is in, read off the UI loop.
pub(in crate::shell) async fn top_off_loop(folder: &Path, cx: &gpui::AsyncApp) -> PathBuf {
    let folder = folder.to_path_buf();
    cx.background_executor()
        .spawn(async move { top_blocking(&folder) })
        .await
}

/// Why the checkout at `top` cannot be taken over what is edited there and not
/// saved, in any window: a Neovim's is asked of it by core.
pub(in crate::shell) fn unsaved(top: PathBuf) -> impl Fn(&App) -> Option<String> {
    move |cx| in_place::edited_refuses(crate::shell::cleanup::open_anywhere(&top, cx).unsaved)
}

#[cfg(test)]
mod tests;
