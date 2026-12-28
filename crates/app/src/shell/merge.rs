//! *Merge…* on a pull request: what the forge says of it and what came of
//! merging it are core's (`onehand_core::merge`); what lives here is carrying
//! both off the UI loop, and saying how it went.

use super::Shell;
use gpui::{Context, Window};
use onehand_core::merge::drive::{Effect, Form, Input, Say};
use onehand_core::merge::{Way, merge_blocking, read_blocking};
use onehand_ui::Overlays as _;
use std::path::Path;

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
