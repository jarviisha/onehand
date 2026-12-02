//! *Start task…* on an issue: the dialog that picks its workflow, and the
//! start it makes, the one the `start_issue` tool makes, by a person. That
//! start takes the issue first, so what refuses it is the issue's hold.

use super::Shell;
use gpui::{Context, Window};
use std::path::PathBuf;

/// The dialog's fields, for issue `number` of the project at `root`.
pub(crate) struct StartTaskDraft {
    pub(crate) root: PathBuf,
    pub(crate) number: u64,
    /// The workflow to run, by id, while one is on offer.
    pub(crate) workflow: Option<String>,
    /// Its start is on its way.
    pub(crate) starting: bool,
    /// What refused the last start, until the next one.
    pub(crate) error: Option<String>,
}

impl Shell {
    pub(crate) fn start_task_draft(&self) -> Option<&StartTaskDraft> {
        self.start_task_draft.as_ref()
    }

    /// Open the dialog on issue `number` of the project at `root`, the
    /// first workflow on offer picked.
    pub(crate) fn open_start_task(
        &mut self,
        root: PathBuf,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.start_task_draft.is_some() {
            return;
        }
        let workflow = crate::dialogs::start_offers(crate::workflow::library(cx))
            .first()
            .map(|template| template.id.clone());
        self.remember_focus(window, cx);
        self.start_task_draft = Some(StartTaskDraft {
            root,
            number,
            workflow,
            starting: false,
            error: None,
        });
        cx.notify();
    }

    /// The dialog runs the workflow with id `id`.
    pub(crate) fn pick_start_workflow(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(draft) = self.start_task_draft.as_mut() {
            draft.workflow = Some(id);
            draft.error = None;
            cx.notify();
        }
    }

    pub(crate) fn cancel_start_task(&mut self, cx: &mut Context<Self>) {
        if self.start_task_draft.take().is_some() {
            cx.notify();
        }
    }

    /// *Start*: start the picked workflow on the issue, off screen, as the
    /// `start_issue` tool does with no tool behind it. Once it is kept the
    /// dialog goes; what refuses it is said on the dialog, which stays.
    pub(crate) fn commit_start_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.start_task_draft.as_mut().filter(|d| !d.starting) else {
            return;
        };
        let template = draft
            .workflow
            .as_deref()
            .ok_or_else(|| "Pick a workflow".to_string())
            .and_then(|id| crate::control::template(id, cx));
        let template = match template {
            Ok(template) => template,
            Err(why) => {
                draft.error = Some(why);
                cx.notify();
                return;
            }
        };
        draft.starting = true;
        draft.error = None;
        let (root, number) = (draft.root.clone(), draft.number);
        let handle = window.window_handle();
        let shell = cx.entity();
        cx.spawn(async move |this, cx| {
            let started =
                crate::control::start_issue(handle, shell, root, template, number, None, cx).await;
            let _ = this.update(cx, |this: &mut Self, cx| {
                match started {
                    Ok(_) => this.start_task_draft = None,
                    Err(why) => {
                        if let Some(draft) = this.start_task_draft.as_mut() {
                            draft.starting = false;
                            draft.error = Some(why);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
