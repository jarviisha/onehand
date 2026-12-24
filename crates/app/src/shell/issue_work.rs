//! An issue worked by a person's own session: put on its project's page, then
//! taken for the session that page sends, and given back when none comes.

use super::Shell;
use crate::chat::pane::StartIn;
use crate::chat::session::{ChatEvent, ChatSession};
use gpui::{App, AsyncApp, Context, Entity, Window};
use onehand_core::issues::LocalIssue;
use onehand_core::issues::link::TakenUp;
use onehand_core::workbench::KeptIssues;
use onehand_ui::Overlays as _;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// Why an issue cannot be worked where its project keeps none.
pub(super) const NO_ISSUES: &str =
    "That folder's project keeps no issues here, so that issue cannot be noted";

/// An issue taken for a session, until that session's end gives it back.
#[derive(Clone)]
pub(super) struct Owed {
    kept: KeptIssues,
    number: u64,
    start: Rc<RefCell<TakenUp>>,
}

impl Owed {
    /// Issue `number` of `kept`, for a start with an id of its own; nothing
    /// is taken yet.
    pub(super) fn new(kept: KeptIssues, number: u64) -> Self {
        let start = TakenUp::new(kept.file.clone(), number, onehand_core::task::new_id());
        Self {
            kept,
            number,
            start: Rc::new(RefCell::new(start)),
        }
    }

    /// Its number in that file.
    pub(super) fn number(&self) -> u64 {
        self.number
    }

    /// The issues file it is kept in.
    pub(super) fn file(&self) -> &Path {
        &self.kept.file
    }

    /// Take the issue, refused with why while other work holds it or it is
    /// closed, then read it as it says now that it is held.
    pub(super) async fn take(&self, cx: &mut AsyncApp) -> Result<LocalIssue, String> {
        let by = self.start.borrow().take();
        let (home, file) = (&self.kept.home, self.kept.file.clone());
        let taken = crate::holds::take_in(home, file.clone(), self.number, by, cx).await;
        let number = self.number;
        let read = cx
            .background_executor()
            .spawn(async move {
                let issues = onehand_core::issues::load_blocking(&file)?;
                (issues.get(number).cloned())
                    .ok_or_else(|| "That issue is no longer here".to_string())
            })
            .await;
        match (taken, read) {
            (Ok(()), Err(why)) => {
                // Taken and then not read: nothing will hold it.
                cx.update(|cx| self.give_back(cx));
                Err(why)
            }
            (Ok(()), Ok(issue)) => Ok(issue),
            // Gone is said as the page says it, before why it was refused.
            (Err(_), Err(why)) => Err(why),
            (Err(why), Ok(_)) => Err(why),
        }
    }

    /// Give the issue back, if this start holds it still, a failure said in a
    /// window holding its project.
    pub(super) fn give_back(&self, cx: &mut App) {
        let (file, back) = self.start.borrow().gone();
        crate::holds::write_in(&self.kept.home, file, back, "Giving the issue back", cx);
    }

    /// `session` works the issue: named on it once its agent has named the
    /// conversation, which is what lets the issue open it again after a
    /// restart, and given back if it closes before that is written.
    pub(super) fn follow(self, session: &Entity<ChatSession>, cx: &mut Context<Shell>) {
        let heard = self.clone();
        cx.subscribe(session, move |_, session, _: &ChatEvent, cx| {
            let told = heard.start.borrow_mut().heard(session.read(cx).chat());
            let Some((file, named, note)) = told else {
                return;
            };
            // Through the file's drive, which every view of it shares, in
            // order: the naming, then the note, which lands only if the
            // naming did. An issue handed on meanwhile makes both stale: the
            // session works on, holding nothing.
            for change in [named, note] {
                let what = "Noting the session on the issue";
                crate::holds::write_in(&heard.kept.home, file.clone(), change, what, cx);
            }
        })
        .detach();
        // Observed by the app, not the shell: a closing window lets its shell
        // go before its sessions.
        App::observe_release(cx, session, move |_, cx| self.give_back(cx)).detach();
    }
}

impl Shell {
    /// Show the page of the project holding `root` with `issue` on it, for a
    /// session the person starts from there: in `root` when that is one of
    /// the project's other folders, else where the page was to start.
    /// Nothing is taken before they send.
    pub(super) fn work_on_issue(
        &mut self,
        root: &Path,
        issue: LocalIssue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(idx) = self.root_index(root) else {
            let said = super::carry::PROJECT_GONE;
            #[cfg(test)]
            self.refused.push(said.into());
            window.toast(crate::toast::warning(said), cx);
            return;
        };
        let other = self.window.workspace.roots[idx].path != root;
        let start = other.then(|| StartIn::Folder(root.to_path_buf()));
        self.show_project_page(idx, window, cx);
        self.chat
            .update(cx, |pane, cx| pane.work_on_page(issue, start, window, cx));
    }

    /// Tell the pages that list projects which projects this window has:
    /// asked when the git sweep lands, which is also when the projects have
    /// changed.
    pub(super) fn tell_pages_projects(&mut self, cx: &mut Context<Self>) {
        self.tell_issues_page_projects(cx);
        self.tell_workflows_page_projects(cx);
    }
}

#[cfg(test)]
mod tests;
