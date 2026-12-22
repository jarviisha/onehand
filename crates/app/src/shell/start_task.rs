//! *Start task…* on an issue: the dialog that picks its workflow, and the
//! start it makes, the one the `start_issue` tool makes, by a person. That
//! start takes the issue first, so what refuses it is the issue's hold.

use super::Shell;
use gpui::{Context, FocusHandle, Window};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

/// The dialog's fields, for issue `number` of the project at `root`.
pub(crate) struct StartTaskDraft {
    pub(crate) root: PathBuf,
    pub(crate) number: u64,
    /// The issue's title, which the dialog names it by.
    pub(crate) title: String,
    /// A forge closes the issue when its pull request merges, so a run
    /// that succeeds leaves it in review, ticked or not.
    pub(crate) closes_itself: bool,
    /// What the dialog's body tracks, given the keyboard as it opens, so its
    /// keys (Esc, Tab to its controls) are the dialog's until its first
    /// control is drawn to take them.
    pub(crate) focus: FocusHandle,
    /// The keyboard is still to move from the body to its first control,
    /// the workflow's picker, once the dialog is first drawn: before that,
    /// no control of it is there to take it.
    pub(crate) seat: Rc<Cell<bool>>,
    /// The workflow to run, by id, while one is on offer.
    pub(crate) workflow: Option<String>,
    /// *Mark done when the run succeeds* is ticked: off until a person
    /// ticks it.
    pub(crate) finishes: bool,
    /// Its start is on its way.
    pub(crate) starting: bool,
    /// What refused the last start, until the next one.
    pub(crate) error: Option<String>,
}

/// The workflows a task on an issue may run, of those on offer.
pub(crate) fn offers(cx: &gpui::App) -> Vec<&onehand_core::workflow::Template> {
    let entries = crate::workflow::library(cx);
    onehand_core::issues::work::start_offers(
        entries
            .iter()
            .filter_map(|entry| entry.template.as_ref().ok()),
    )
}

impl Shell {
    pub(crate) fn start_task_draft(&self) -> Option<&StartTaskDraft> {
        self.start_task_draft.as_ref()
    }

    /// Open the dialog on issue `number` of the project at `root`, called
    /// `title`, the first workflow on offer picked; `closes_itself` when a
    /// forge closes it.
    pub(crate) fn open_start_task(
        &mut self,
        root: PathBuf,
        number: u64,
        title: String,
        closes_itself: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.start_task_draft.is_some() {
            return;
        }
        let workflow = offers(cx).first().map(|template| template.id.clone());
        self.remember_focus(window, cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.start_task_draft = Some(StartTaskDraft {
            root,
            number,
            title,
            closes_itself,
            focus,
            seat: Rc::new(Cell::new(true)),
            workflow,
            finishes: false,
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

    /// The dialog's *Mark done when the run succeeds* is ticked when `on`.
    pub(crate) fn tick_start_finishes(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(draft) = self.start_task_draft.as_mut().filter(|d| !d.starting) {
            draft.finishes = on;
            cx.notify();
        }
    }

    /// Close the dialog, refused while its start is on its way: the
    /// answer is said on it, so it stays until that answer lands.
    pub(crate) fn cancel_start_task(&mut self, cx: &mut Context<Self>) {
        if self.start_task_draft.as_ref().is_some_and(|d| d.starting) {
            return;
        }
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
        // Only one still on offer: the library may have changed under it.
        let template = (draft.workflow.as_deref())
            .and_then(|id| offers(cx).into_iter().find(|t| t.id == id).cloned())
            .ok_or_else(|| "Pick a workflow".to_string());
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
        let (root, number, finishes) = (draft.root.clone(), draft.number, draft.finishes);
        let handle = window.window_handle();
        let shell = cx.entity();
        cx.spawn(async move |this, cx| {
            let started = crate::control::start_issue(
                handle, shell, root, template, number, None, finishes, cx,
            )
            .await;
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
