//! *Pull* on the branch chip: what `origin` added is asked for and taken by
//! core (`onehand_core::pull`), the checkout held by `crate::checkouts` while
//! it moves. What lives here is carrying both off the UI loop and saying how
//! it went, as it has no form.

use super::Shell;
use super::drafts::here::{neovims, top_off_loop, unsaved};
use crate::checkouts::change;
use gpui::{App, AsyncApp, BorrowAppContext as _, Context, Global, Window};
use onehand_core::base::Stop;
use onehand_core::pull::{Pulls, ask_blocking, take_blocking};
use onehand_ui::Overlays as _;
use onehand_ui::toast;
use std::path::Path;
use std::time::Duration;

/// What it does to its checkout, as whoever meets it is told.
const PULLING: &str = "commits are being pulled";

/// How long it goes on before it is said that it does.
const SAID_AFTER: Duration = Duration::from_secs(1);

/// Every pull under way, whichever window asked.
#[derive(Default)]
struct UnderWay(Pulls);

impl Global for UnderWay {}

/// Whether a pull in `folder` can be stopped now.
pub(crate) fn going(folder: &Path, cx: &App) -> bool {
    (cx.try_global::<UnderWay>()).is_some_and(|under_way| under_way.0.stoppable(folder))
}

fn pulls<R>(cx: &mut App, f: impl FnOnce(&mut Pulls) -> R) -> R {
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
        let Some(stop) = pulls(cx, |pulls| pulls.press(&folder)) else {
            return;
        };
        let asked = folder.clone();
        cx.spawn_in(window, async move |shell, cx| {
            let done = pull(&folder, &stop, cx).await;
            AsyncApp::update(cx, |cx| {
                pulls(cx, |pulls| pulls.over(&folder));
                // Whoever shows the folder: any file of it may be another.
                for (_, shell) in crate::windows::live(cx) {
                    shell.update(cx, |shell, cx| shell.refresh_worktree(cx));
                }
            });
            let said = match done {
                Ok(None) => return,
                Ok(Some(words)) => toast::success(words),
                Err(why) => toast::failed("Pulling", why),
            };
            let _ = shell.update_in(cx, |_, window, cx| window.toast(said, cx));
        })
        .detach();
        cx.spawn_in(window, async move |shell, cx| {
            cx.background_executor().timer(SAID_AFTER).await;
            let _ = shell.update_in(cx, |_, window, cx| {
                if going(&asked, cx) {
                    window.toast(toast::info("Pulling from origin"), cx);
                }
            });
        })
        .detach();
    }
}

/// Pull in `folder` until `stop`: what to say of it, nothing where the person
/// stopped it.
async fn pull(folder: &Path, stop: &Stop, cx: &mut AsyncApp) -> Result<Option<String>, String> {
    let top = top_off_loop(folder, cx).await;
    // Taken and let go at once, not to ask origin for nothing.
    change(
        folder,
        PULLING,
        unsaved(top.clone()),
        || Ok(()),
        |(), _| (),
        cx,
    )
    .await?;
    let asked = {
        let (folder, stop) = (folder.to_path_buf(), stop.clone());
        cx.background_executor()
            .spawn(async move { ask_blocking(&folder, crate::features::connectors(), &stop) })
            .await
    };
    if !cx.update(|cx| pulls(cx, |pulls| pulls.answered(folder))) {
        return Ok(None);
    }
    let Some(coming) = asked? else {
        return Ok(Some("Already up to date with origin".to_string()));
    };
    let said = coming.said();
    let neovims = cx.update(|cx| neovims(cx));
    let at = folder.to_path_buf();
    let take = move || take_blocking(&at, &coming, &neovims);
    change(folder, PULLING, unsaved(top), take, |(), _| (), cx).await?;
    Ok(Some(said))
}

#[cfg(test)]
mod tests;
