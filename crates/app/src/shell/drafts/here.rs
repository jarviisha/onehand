//! *New branch here…*: the worktree form asked of a worktree at hand, its new
//! branch checked out in the same folder.
//!
//! What git may do there is core's (`project::in_place`), and who may be at
//! work there `crate::checkouts`'s. What is here is what only a window sees,
//! files edited and not saved, and what is done once git has switched.

use super::{Shell, WorktreeDraft};
use gpui::{App, Context, Window};
use onehand_core::base::{StartFrom, UnderWay};
use onehand_core::git::worktree::removal::OpenIn;
use onehand_core::project::in_place::{self, Made, Place};
use onehand_ui::Overlays as _;
use std::path::{Path, PathBuf};

/// What it does to its checkout, as whoever meets it is told.
const MAKING: &str = "a new branch is being checked out";

/// The worktree at `folder`, as core is asked about it; none when no project
/// here holds it any more.
fn place(folder: &Path, cx: &App) -> Option<Place> {
    let project = crate::projects::of(folder, cx)?;
    let (_, issues) = onehand_core::board::local(&project).ok()?;
    Some(Place {
        folder: folder.to_path_buf(),
        issues,
        conversations: onehand_core::chat::conversations_dir(),
    })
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

    /// Why a new branch is not checked out in `folder` over what is edited
    /// there and not saved, in any window: git knows nothing of it.
    fn unsaved_there(&self, folder: &Path, cx: &Context<Self>) -> Option<String> {
        let unsaved = OpenIn {
            unsaved: self.open_here(folder, cx).unsaved,
            ..OpenIn::default()
        };
        let said = unsaved.said()?;
        Some(format!(
            "The editor holds {said} from here: save or close first"
        ))
    }

    /// What every window has open in the checkout `folder` of the form is in.
    pub(crate) fn open_here(&self, folder: &Path, cx: &Context<Self>) -> OpenIn {
        let top = (self.worktree_draft.as_ref()).and_then(|draft| draft.top.as_deref());
        self.open_there(top.unwrap_or(folder), cx)
    }

    /// Cut the form's `branch` where `from` says, once that is fetched, and
    /// check it out in the worktree at `folder`.
    ///
    /// Agents go on there while it is fetched, so what refuses it is asked
    /// before, not to fetch for nothing, and again as the checkout is taken.
    pub(super) fn branch_here(
        &mut self,
        folder: PathBuf,
        branch: String,
        from: StartFrom,
        cx: &mut Context<Self>,
    ) {
        let unsaved = self.unsaved_there(&folder, cx);
        let place = place(&folder, cx).ok_or("Its project is not kept here any more");
        let Some(draft) = self.worktree_draft.as_mut() else {
            return;
        };
        cx.notify();
        let place = match (unsaved, place) {
            (None, Ok(place)) => place,
            (Some(why), _) => return draft.refuse(why),
            (None, Err(why)) => return draft.refuse(why),
        };
        draft.start();
        let going = UnderWay::default();
        let flag = going.flag();
        draft.fetching = Some(going);

        cx.spawn(async move |shell, cx| {
            // Taken and let go at once: whether somebody is at work there.
            let free = crate::checkouts::change(&folder, MAKING, || Ok(()), |(), _| (), cx).await;
            let settled = match free {
                Err(why) => Err(why.into()),
                Ok(()) => {
                    let (place, branch, flag) = (place.clone(), branch.clone(), flag.clone());
                    cx.background_executor()
                        .spawn(async move {
                            let forges = crate::features::connectors();
                            in_place::settle_blocking(&place, &branch, &from, forges, &flag)
                        })
                        .await
                }
            };
            let start = shell.update(cx, |shell: &mut Self, cx| {
                let settled = settled.and_then(|start| match shell.unsaved_there(&folder, cx) {
                    Some(why) => Err(why.into()),
                    None => Ok(start),
                });
                shell.settled(&flag, settled, cx)
            });
            let Ok(Some(start)) = start else {
                return;
            };
            // Once git is asked it runs to its end, and what it made is
            // recorded whatever became of the window it was asked in.
            let work = move || in_place::switch_blocking(&place, branch, start);
            let keep = |made: &Made, cx: &mut App| {
                crate::projects::branch_made(&folder, made, cx);
                // Every file there may be another now, whoever shows it.
                for (_, shell) in crate::windows::holding_root(&folder, cx) {
                    shell.update(cx, |shell, cx| shell.refresh_worktree(cx));
                }
            };
            let done = crate::checkouts::change(&folder, MAKING, work, keep, cx).await;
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
