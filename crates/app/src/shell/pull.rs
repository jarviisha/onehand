//! *Pull* on the branch chip: what is done next is core's
//! (`onehand_core::pull::drive`), and who may be at work in the checkout
//! `crate::checkouts`'s. What lives here is carrying each step off the UI
//! loop and saying what the drive says.

use super::Shell;
use super::drafts::here::{neovims, top_off_loop, unsaved};
use crate::checkouts::change;
use gpui::{App, AsyncApp, BorrowAppContext as _, Context, Global, WeakEntity, Window};
use onehand_core::pull::drive::{Effect, Input, PullDrive, Say};
use onehand_core::pull::{ask_blocking, ready_blocking, take_blocking};
use onehand_ui::Overlays as _;
use onehand_ui::toast;
use std::path::Path;
use std::time::Duration;

/// What it does to its checkout, as whoever meets it is told.
const PULLING: &str = "commits are being pulled";

/// How long it goes on before it is said that it does.
const SAID_AFTER: Duration = Duration::from_secs(1);

/// Every pull under way, whichever window asked: one outlives its window.
#[derive(Default)]
struct UnderWay(PullDrive);

impl Global for UnderWay {}

/// Whether a press of *Pull* in `folder` stops one now.
pub(crate) fn stops(folder: &Path, cx: &App) -> bool {
    (cx.try_global::<UnderWay>()).is_some_and(|under_way| under_way.0.stoppable(folder))
}

fn drive<R>(cx: &mut App, f: impl FnOnce(&mut PullDrive) -> R) -> R {
    cx.default_global::<UnderWay>();
    cx.update_global::<UnderWay, _>(|under_way, _| f(&mut under_way.0))
}

impl Shell {
    /// Bring what `origin` added to the branch of the folder on screen here,
    /// or stop the pull under way there; not in an offloaded one, whose git
    /// is its host's.
    pub(crate) fn pull(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_screen = self.window.workspace.active_root();
        let Some(folder) = on_screen
            .filter(|row| row.runs_here_in(row.folder_on_screen()))
            .map(|row| row.folder_on_screen().to_path_buf())
        else {
            return;
        };
        let effects = drive(cx, |drive| drive.press(&folder));
        let shell = cx.weak_entity();
        let window = window.window_handle();
        // Once this update is over, as carrying reads every window's shell.
        cx.defer(move |cx| carry(effects, &shell, window, cx));
    }
}

/// Carry out the drive's effects, in order, saying what it says in `window`.
fn carry(
    effects: Vec<Effect>,
    shell: &WeakEntity<Shell>,
    window: gpui::AnyWindowHandle,
    cx: &mut App,
) {
    for effect in effects {
        let (folder, stop) = match &effect {
            Effect::Say(say) => {
                let toast = match say {
                    Say::Going(words) => toast::info(words),
                    Say::Done(words) => toast::success(words),
                    Say::Failed(why) => toast::failed("Pulling", why),
                };
                let _ = window.update(cx, |_, window, cx| window.toast(toast, cx));
                continue;
            }
            Effect::Look { folder, stop }
            | Effect::Ask { folder, stop }
            | Effect::Wait { folder, stop }
            | Effect::Take { folder, stop, .. } => (folder.clone(), stop.clone()),
        };
        let shell = shell.clone();
        cx.spawn(async move |cx| {
            let input = step(effect, cx).await;
            cx.update(|cx| {
                let moved = matches!(input, Some(Input::Taken(_)));
                let effects = match input {
                    Some(input) => drive(cx, |drive| drive.handle(&folder, &stop, input)),
                    None => Vec::new(),
                };
                if moved {
                    // Whoever shows the folder: any file of it may be another.
                    for (_, shell) in crate::windows::live(cx) {
                        shell.update(cx, |shell, cx| shell.refresh_worktree(cx));
                    }
                }
                carry(effects, &shell, window, cx);
                // The branch chip's menu says what a press does now.
                let _ = shell.update(cx, |_, cx| cx.notify());
            });
        })
        .detach();
    }
}

/// Do what `effect` asks, and what came of it.
async fn step(effect: Effect, cx: &mut AsyncApp) -> Option<Input> {
    match effect {
        Effect::Say(_) => None,
        Effect::Wait { .. } => {
            cx.background_executor().timer(SAID_AFTER).await;
            Some(Input::Slow)
        }
        Effect::Ask { folder, stop } => {
            let ask = move || ask_blocking(&folder, crate::features::connectors(), &stop);
            Some(Input::Asked(
                cx.background_executor().spawn(async move { ask() }).await,
            ))
        }
        // Taken and let go at once, not to ask origin for nothing.
        Effect::Look { folder, .. } => {
            let top = top_off_loop(&folder, cx).await;
            let neovims = cx.update(|cx| neovims(cx));
            let at = folder.clone();
            let look = move || ready_blocking(&at, &neovims);
            Some(Input::Free(
                change(&folder, PULLING, unsaved(top), look, |(), _| (), cx).await,
            ))
        }
        Effect::Take { folder, coming, .. } => {
            let top = top_off_loop(&folder, cx).await;
            let neovims = cx.update(|cx| neovims(cx));
            let at = folder.clone();
            let take = move || take_blocking(&at, &coming, &neovims);
            Some(Input::Taken(
                change(&folder, PULLING, unsaved(top), take, |(), _| (), cx).await,
            ))
        }
    }
}

#[cfg(test)]
mod tests;
