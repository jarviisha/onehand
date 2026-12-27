//! *Push…* on the branch chip: what would go and what came of sending it are
//! core's (`onehand_core::push`); what lives here is carrying its reads and
//! its push off the UI loop, and saying what landed.

use super::Shell;
use gpui::{Context, Window};
use onehand_core::push::drive::{Effect, Form, Input};
use onehand_core::push::{read_plan_blocking, send_blocking};
use onehand_ui::Overlays as _;

impl Shell {
    pub(crate) fn push_form(&self) -> Option<&Form> {
        self.push.form()
    }

    /// Ask to push the branch of the folder on screen; not in an offloaded
    /// one, whose git is its host's.
    pub(crate) fn begin_push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_screen = self.window.workspace.active_root();
        let Some(folder) = on_screen
            .filter(|row| row.runs_here_in(row.folder_on_screen()))
            .map(|row| row.folder_on_screen().to_path_buf())
        else {
            return;
        };
        self.remember_focus(window, cx);
        let base = crate::projects::start_from(&folder, cx);
        let effects = self.push.open(&folder, base);
        self.push_focus.focus(window, cx);
        self.carry_push(effects, window, cx);
    }

    pub(crate) fn push_focus(&self) -> &gpui::FocusHandle {
        &self.push_focus
    }

    /// The form's button.
    pub(crate) fn press_push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let effects = self.push.press();
        self.carry_push(effects, window, cx);
    }

    /// Put the form away, or stop what it sends.
    pub(crate) fn cancel_push(&mut self, cx: &mut Context<Self>) {
        self.push.cancel();
        cx.notify();
    }

    /// Carry out the drive's effects, in order, and report what each came to.
    fn carry_push(&mut self, effects: Vec<Effect>, window: &mut Window, cx: &mut Context<Self>) {
        for effect in effects {
            let work: Box<dyn FnOnce() -> Input + Send> = match effect {
                Effect::Read { folder, base, stop } => Box::new(move || Input::Read {
                    found: read_plan_blocking(&folder, &base, crate::features::connectors(), &stop),
                    stop,
                }),
                Effect::Send { folder, plan, stop } => Box::new(move || Input::Sent {
                    sent: send_blocking(&folder, &plan, crate::features::connectors(), &stop),
                    stop,
                }),
                Effect::Say(words) => {
                    window.toast(onehand_ui::toast::success(words), cx);
                    continue;
                }
            };
            cx.spawn_in(window, async move |shell, cx| {
                let input = cx.background_executor().spawn(async move { work() }).await;
                let _ = shell.update_in(cx, |shell: &mut Self, window, cx| {
                    let effects = shell.push.handle(input);
                    shell.carry_push(effects, window, cx);
                });
            })
            .detach();
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
