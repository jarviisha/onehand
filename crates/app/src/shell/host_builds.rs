//! How a declared host builds, as the shell changes it: the form that sets
//! how many builds it runs at once, what its disk keeps free and whether it
//! is unprotected.

use super::Shell;
use crate::state::Shared;
use gpui::{BorrowAppContext as _, Context, Window};
use onehand_core::config::DEFAULT_RESERVE_GIB;
use onehand_core::workspace::HostName;

/// The form's fields, for `host`.
pub(crate) struct HostBuildsDraft {
    pub(crate) host: HostName,
    pub(crate) max: onehand_ui::TextBox,
    pub(crate) keep_free: onehand_ui::TextBox,
    pub(crate) unprotected: bool,
    /// The count is kept on the host, so it is read from there as the form
    /// opens; *Save* waits for it.
    pub(crate) reading: bool,
    /// What the last *Save* ran into, or why the count could not be read.
    pub(crate) error: Option<String>,
    _read: gpui::Task<()>,
}

impl Shell {
    pub(crate) fn host_builds_draft(&self) -> Option<&HostBuildsDraft> {
        self.host_builds_draft.as_ref()
    }

    /// Open the form on declared `host`, its count read from the host.
    pub(crate) fn open_host_builds(
        &mut self,
        host: HostName,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.host_builds_draft.is_some() {
            return;
        }
        let Some(spec) = Shared::global(cx)
            .settings
            .hosts
            .iter()
            .find(|spec| spec.name == host)
            .cloned()
        else {
            return;
        };
        self.remember_focus(window, cx);
        let keep = spec.reserve_gib.unwrap_or(DEFAULT_RESERVE_GIB).to_string();
        let max = onehand_ui::TextBox::new(window, cx, |b| b);
        let keep_free = onehand_ui::TextBox::new(window, cx, |b| b.default_value(keep));
        max.focus_handle(cx).focus(window, cx);
        let ask = host.clone();
        let reading = cx
            .background_executor()
            .spawn(async move { onehand_core::host::build::slots::max_blocking(&ask) });
        let read = cx.spawn_in(window, async move |shell, cx| {
            let read = reading.await;
            let _ = shell.update_in(cx, |shell: &mut Shell, window, cx| {
                let Some(draft) = shell.host_builds_draft.as_mut() else {
                    return;
                };
                draft.reading = false;
                match read {
                    // What the person typed meanwhile stands.
                    Ok(max) if draft.max.value(cx).trim().is_empty() => {
                        draft.max.set_value(max.to_string(), window, cx)
                    }
                    Ok(_) => {}
                    Err(why) => draft.error = Some(why),
                }
                cx.notify();
            });
        });
        self.host_builds_draft = Some(HostBuildsDraft {
            host,
            max,
            keep_free,
            unprotected: spec.unprotected,
            reading: true,
            error: None,
            _read: read,
        });
        cx.notify();
    }

    pub(crate) fn set_host_unprotected(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(draft) = self.host_builds_draft.as_mut() {
            draft.unprotected = on;
            cx.notify();
        }
    }

    pub(crate) fn cancel_host_builds(&mut self, cx: &mut Context<Self>) {
        if self.host_builds_draft.take().is_some() {
            cx.notify();
        }
    }

    /// *Save*: hand the form to the drive, which writes the file and sets
    /// the count on the host; what it refuses is said in the form, which
    /// stays.
    pub(crate) fn save_host_builds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.host_builds_draft.as_ref() else {
            return;
        };
        if draft.reading {
            return;
        }
        let (host, unprotected) = (draft.host.clone(), draft.unprotected);
        let (max, keep_free) = (draft.max.value(cx), draft.keep_free.value(cx));
        let set = cx.update_global::<Shared, _>(|shared, _| {
            shared
                .settings
                .set_host_builds(&host, &max, &keep_free, unprotected)
        });
        match set {
            Ok(fx) => {
                self.host_builds_draft = None;
                crate::saves::carry_settings(fx, window, cx);
                cx.notify();
            }
            Err(why) => {
                if let Some(draft) = self.host_builds_draft.as_mut() {
                    draft.error = Some(why);
                }
                cx.notify();
            }
        }
    }
}
