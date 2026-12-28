//! *Merge…* and *Close pull request…*: what the forge says of one and what came
//! of either are core's (`onehand_core::merge`); what lives here is carrying
//! both off the UI loop, and saying how it went.

use super::Shell;
use super::confirm::Confirm;
use gpui::{Context, Window};
use onehand_core::merge::drive::{Effect, Form, Input, Say};
use onehand_core::merge::{Way, close_blocking, merge_blocking, read_blocking};
use onehand_ui::Overlays as _;
use std::path::{Path, PathBuf};

impl Shell {
    pub(crate) fn merge_form(&self) -> Option<&Form> {
        self.merge.form()
    }

    pub(crate) fn merge_focus(&self) -> &gpui::FocusHandle {
        &self.merge_focus
    }

    /// Ask to merge the pull request at `url`, of the project at `root`.
    pub(crate) fn begin_merge(
        &mut self,
        root: &Path,
        url: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remember_focus(window, cx);
        let effects = self.merge.open(root, url);
        self.merge_focus.focus(window, cx);
        self.carry_merge(effects, window, cx);
    }

    /// Merge the pull request the push form names, in place of that form.
    pub(crate) fn merge_pushed(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.push_form().map(|form| form.folder().to_path_buf()) else {
            return;
        };
        self.cancel_push(cx);
        self.begin_merge(&folder, url, window, cx);
    }

    /// Close the pull request at `url`, of the project at `root`, without
    /// merging it, once asked about.
    pub(crate) fn ask_close_pull(
        &mut self,
        root: PathBuf,
        url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known = crate::state::Shared::global(cx).pulls.known(&url);
        // As its row names it, or by the number its address ends in.
        let named = match known.and_then(|known| known.last.as_ref()) {
            Some((pull, _)) => format!("#{} {}", pull.number, pull.title),
            None => format!("#{}", url.rsplit('/').next().unwrap_or_default()),
        };
        let ask = Confirm {
            id: "close-pull-request",
            title: format!("Close pull request {}?", named.trim()).into(),
            description: "It is closed without merging. Its branch stays, and it can be \
                          opened again on the forge."
                .into(),
            act: "Close",
            ..Default::default()
        };
        self.confirm(ask, window, cx, move |shell, window, cx| {
            shell.close_pull(root.clone(), url.clone(), window, cx)
        });
    }

    fn close_pull(
        &mut self,
        root: PathBuf,
        url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let forges = self.merge_forges;
        cx.spawn_in(window, async move |shell, cx| {
            let at = url.clone();
            let closed = cx
                .background_executor()
                .spawn(async move { close_blocking(&root, &at, forges) })
                .await;
            // Read again whatever came of it, and of the window.
            gpui::AsyncApp::update(cx, |cx| crate::pulls::refresh(&url, cx));
            let _ = shell.update_in(cx, |_, window, cx| {
                let toast = match closed {
                    Ok(()) => onehand_ui::toast::success("Pull request closed"),
                    Err(why) => onehand_ui::toast::failed("Closing the pull request", why),
                };
                window.toast(toast, cx);
            });
        })
        .detach();
    }

    pub(crate) fn pick_merge(&mut self, way: Way, cx: &mut Context<Self>) {
        self.merge.pick(way);
        cx.notify();
    }

    /// The form's button.
    pub(crate) fn press_merge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let effects = self.merge.press();
        self.carry_merge(effects, window, cx);
    }

    /// Put the form away; nothing while it merges.
    pub(crate) fn cancel_merge(&mut self, cx: &mut Context<Self>) {
        self.merge.cancel();
        cx.notify();
    }

    /// Carry out the drive's effects, in order, and report what each came to.
    fn carry_merge(&mut self, effects: Vec<Effect>, window: &mut Window, cx: &mut Context<Self>) {
        let forges = self.merge_forges;
        for effect in effects {
            let work: Box<dyn FnOnce() -> Input + Send> = match effect {
                Effect::Read { root, url, stop } => {
                    // What held the keys refuses or leaves while it is read.
                    self.merge_focus.focus(window, cx);
                    Box::new(move || Input::Read {
                        found: read_blocking(&root, &url, forges),
                        stop,
                    })
                }
                Effect::Merge {
                    root,
                    shown,
                    way,
                    stop,
                } => Box::new(move || Input::Came {
                    came: merge_blocking(&root, &shown, way, forges),
                    stop,
                }),
                Effect::Refresh(url) => {
                    // Once this update is over, as it redraws every window.
                    cx.defer(move |cx| crate::pulls::refresh(&url, cx));
                    continue;
                }
                Effect::Say(say) => {
                    let toast = match say {
                        Say::Merged(words) => onehand_ui::toast::success(words),
                        Say::Waits(words) => onehand_ui::toast::info(words),
                    };
                    window.toast(toast, cx);
                    continue;
                }
            };
            cx.spawn_in(window, async move |shell, cx| {
                let input = cx.background_executor().spawn(async move { work() }).await;
                let _ = shell.update_in(cx, |shell: &mut Self, window, cx| {
                    let effects = shell.merge.handle(input);
                    shell.carry_merge(effects, window, cx);
                });
            })
            .detach();
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
