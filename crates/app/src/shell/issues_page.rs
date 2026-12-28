//! The Issues page as the window holds it: made once per window, so its
//! filters, its selection and its scroll are still there whenever it is
//! picked again, and told what the Workbench's Issues mode is told. What an
//! Issues view tells the shell, the tab's and the page's alike, is answered
//! here; so are the Workbench's own events, since both are the shell's
//! answers.

use super::Shell;
use crate::workbench::WorkbenchEvent;
use gpui::{Context, Focusable as _, SharedString, Window};
use onehand_core::task::work::Act;
use onehand_issues::{IssuesEvent, Page, Tell};
use onehand_workbench::{Ask, Asker, Request};
use std::path::Path;
use std::rc::Rc;

impl Shell {
    /// How an Issues view, the tab's or the page's, reaches this window's
    /// shell.
    pub(super) fn issues_tell(cx: &mut Context<Self>) -> Tell {
        let shell = cx.weak_entity();
        Rc::new(move |event, window, cx| {
            let _ = shell.update(cx, |shell: &mut Self, cx| {
                shell.on_issues_event(event, window, cx)
            });
        })
    }

    /// The page, with what it asks routed to this window's shell: a file it
    /// names to the Workbench, everything else to [`Self::on_issues_event`].
    pub(super) fn new_issues_page(tell: Tell, cx: &mut Context<Self>) -> Page {
        let shell = cx.weak_entity();
        let ask: Asker = Rc::new(move |request, window, cx| {
            let _ = shell.update(cx, |shell: &mut Self, cx| {
                match request {
                    Ask::OpenFile(path) => shell.open_page_file(path, window, cx),
                    // The page raises nothing else.
                    Ask::RestartAgent | Ask::SendToHost(_) | Ask::Reap => {}
                }
            });
        });
        Page::new(
            crate::features::connectors(),
            ask,
            tell,
            crate::features::work_of(),
            crate::features::board_of(),
            cx,
        )
    }

    /// Answer what the Workbench asked for.
    pub(super) fn on_workbench_event(
        &mut self,
        event: &WorkbenchEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use WorkbenchEvent as E;
        match event {
            E::Hide => self.hide_workbench(window, cx),
            E::StepAside => self.step_aside(window, cx),
            E::RestartAgent => self.restart_session(window, cx),
            E::TryAgain => self.try_host_again(cx),
            E::SendToHost(path) => self.send_to_host(path.clone(), window, cx),
            E::ToggleMaximize => {
                self.toggle_maximize_panel(super::FocusedPanel::Workbench, window, cx);
            }
        }
    }

    /// Answer what an Issues view asked for.
    pub(super) fn on_issues_event(
        &mut self,
        event: IssuesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use IssuesEvent as E;
        match event {
            E::WorkOnIssue { root, issue } => self.work_on_issue(&root, *issue, window, cx),
            E::OpenConversation(session) => self.open_conversation(&session, window, cx),
            E::OpenInIssues { root, number } => self.open_issue_on_page(&root, number, window, cx),
            E::Task { id, act } => self.on_issue_task(id, act, window, cx),
            E::StartTask {
                root,
                number,
                title,
                closes_itself,
            } => self.open_start_task(root, number, title, closes_itself, window, cx),
            E::AddToBoard { root, number } => {
                // Found by its issues file, as the view that offered it did,
                // among every project on this machine, not this window's only.
                let project = (self.issues_file(&root, cx))
                    .and_then(|kept| crate::board::project_of_file(&kept.file, cx));
                match project {
                    Some(id) => crate::board::add(&id, number, window, cx),
                    None => self.say_refused("Its project is not kept here".into(), window, cx),
                }
            }
            E::QueueAll(items) => {
                // Each found by its issues file, as one issue's *Queue* is.
                let (mut found, mut lost) = (Vec::new(), Vec::new());
                for (root, number, seen) in items {
                    match self.board_at(&root, cx) {
                        Some(id) => found.push((id, number, seen)),
                        None => lost.push(number),
                    }
                }
                crate::board::queue_all(found, lost, window, cx);
            }
            E::ReadPull { url } => crate::pulls::refresh(&url, cx),
            E::MergePull { root, url } => self.begin_merge(&root, &url, window, cx),
            E::ClosePull { root, url } => self.ask_close_pull(root, url, window, cx),
            E::ShowPull(ask) => crate::pulls::show(ask, crate::features::connectors(), cx),
            E::LookAtPulls => crate::pulls::look(cx),
            E::LookUpPull {
                root,
                number,
                conversation,
            } => {
                if let Some(id) = self.board_at(&root, cx) {
                    crate::pulls::look_up(id, number, conversation, cx);
                }
            }
            E::LinkPull {
                root,
                number,
                title,
                by,
                current,
                closes,
                found,
                closes_itself,
            } => {
                let on = super::Linked {
                    root,
                    number,
                    title,
                    by,
                    current,
                    closes,
                    closes_itself,
                };
                self.open_link_pull(on, found, window, cx);
            }
            E::LookAtBoard { root } => {
                if let Some(id) = self.board_at(&root, cx) {
                    crate::board::look(&id, cx);
                }
            }
            E::ShowBoard { root } => match self.board_at(&root, cx) {
                Some(id) => self.show_board(id, window, cx),
                None => self.say_refused("Its project is not kept here".into(), window, cx),
            },
            E::StartOnBoard { root, number } => match self.board_at(&root, cx) {
                Some(id) => crate::board::start_on_press(&id, number, window, cx),
                None => self.say_refused("Its project is not kept here".into(), window, cx),
            },
            E::Queue {
                root,
                number,
                seen,
                saved,
            } => {
                // Found as *Add to board*'s project is.
                let project = (self.issues_file(&root, cx))
                    .and_then(|kept| crate::board::project_of_file(&kept.file, cx));
                match project {
                    Some(id) => crate::board::queue(&id, number, Some(seen), saved, window, cx),
                    None => self.say_refused("Its project is not kept here".into(), window, cx),
                }
            }
        }
    }

    /// The project keeping its issues at `root`, whose board that is.
    fn board_at(&self, root: &Path, cx: &gpui::App) -> Option<onehand_core::project::ProjectId> {
        crate::board::project_of_file(&self.issues_file(root, cx)?.file, cx)
    }

    /// Carry out `act` on the task `id`, which an issue's next action offered:
    /// what the Tasks page does for the same press is what is done here.
    fn on_issue_task(&mut self, id: String, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        use crate::tasks_page::TasksPageEvent as T;
        let event = match act {
            Act::OpenSession | Act::AnswerInSession => {
                match crate::task::session_of(&id, cx) {
                    Some((uid, at)) => self.show_session_in(uid, at, window, cx),
                    None => self.show_task(&id, window, cx),
                }
                return;
            }
            Act::Review | Act::ShowTask => {
                self.show_task(&id, window, cx);
                return;
            }
            Act::Resume => T::ResumeTask(id),
            Act::Retry => T::RetryTask(id),
            Act::RetryCurrent => T::RetryTaskCurrent(id),
            Act::RetryWithText => {
                // Deferred: what refuses it is said in this window's shell.
                let handle = window.window_handle();
                cx.defer(move |cx| crate::task::retry_with_text(&id, handle, cx));
                return;
            }
            Act::RemoveWorktree => T::RemoveWorktree(id),
            Act::Stop => T::StopTask(id),
            Act::Extend => T::ExtendTask(id),
            // The issue's own acts, which its view carries out itself and
            // never sends here.
            Act::WorkOnIssue
            | Act::StartTask
            | Act::HandOn
            | Act::OpenWorkingSession
            | Act::ResumeSession
            | Act::FinishWork
            | Act::Edit
            | Act::CloseIssue
            | Act::ReopenIssue
            | Act::ShowOnBoard
            | Act::StartOnBoard
            | Act::MergePull
            | Act::ClosePull
            | Act::LinkPull
            | Act::CloseWhenMerged
            | Act::KeepWhenMerged
            | Act::OpenPullRequest
            | Act::OpenBranch
            | Act::Refresh => return,
        };
        self.on_tasks_page(&event, window, cx);
    }

    /// Show the Issues page, as it was left. Left the way the other pages
    /// are.
    pub fn show_issues(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tell_issues_page_projects(cx);
        self.docks_aside(window, cx);
        let view = self.issues_page.view();
        self.chat.update(cx, |pane, cx| {
            pane.show_page(crate::chat::pane::PageKind::Issues, view, window, cx)
        });
        self.issues_page.handle(&Request::Shown, cx);
        self.sync_agent_started(cx);
        cx.notify();
    }

    /// Show the Workflows page, as it was left, the docks put away as for
    /// the other pages.
    pub fn show_workflows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tell_workflows_page_projects(cx);
        self.docks_aside(window, cx);
        let view: gpui::AnyView = self.workflows_page.clone().into();
        self.chat.update(cx, |pane, cx| {
            pane.show_page(crate::chat::pane::PageKind::Workflows, view, window, cx)
        });
        self.sync_agent_started(cx);
        cx.notify();
    }

    /// Show the Schedules page, narrowed to project `only` when one is
    /// named, else as it was left, the docks put away as for the other pages.
    pub fn show_schedules(
        &mut self,
        only: Option<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let projects = self
            .local_page_projects()
            .into_iter()
            .map(|project| (project.root, SharedString::from(project.label.to_string())))
            .collect();
        self.schedules_page
            .update(cx, |page, cx| page.set_projects(projects, only, cx));
        self.docks_aside(window, cx);
        let view: gpui::AnyView = self.schedules_page.clone().into();
        self.chat.update(cx, |pane, cx| {
            pane.show_page(crate::chat::pane::PageKind::Schedules, view, window, cx)
        });
        // The page holds the keys while it shows, as Tasks does.
        self.schedules_page.focus_handle(cx).focus(window, cx);
        self.sync_agent_started(cx);
        cx.notify();
    }

    /// Whether the Schedules page is what the centre of the window shows.
    pub fn schedules_shown(&self, cx: &gpui::App) -> bool {
        self.shown_page(cx) == Some(crate::chat::pane::PageKind::Schedules)
    }

    /// Whether the Workflows page is what the centre of the window shows.
    pub fn workflows_shown(&self, cx: &gpui::App) -> bool {
        self.shown_page(cx) == Some(crate::chat::pane::PageKind::Workflows)
    }

    /// Tell the Workflows page which projects a run may start on, and which
    /// one the rail has selected.
    pub(super) fn tell_workflows_page_projects(&mut self, cx: &mut Context<Self>) {
        let projects = self
            .local_page_projects()
            .into_iter()
            .map(|project| (project.root, SharedString::from(project.label.to_string())))
            .collect();
        let selected = self
            .window
            .workspace
            .active_root()
            .and_then(|root| root.local_path())
            .map(Path::to_path_buf);
        self.workflows_page
            .update(cx, |page, cx| page.set_projects(projects, selected, cx));
    }

    /// Show issue `number` of `root` on the Issues page, its filters as they
    /// are.
    pub fn open_issue_on_page(
        &mut self,
        root: &Path,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_issues(window, cx);
        self.issues_page.open(root, number, cx);
    }

    /// Whether the Issues page is what the centre of the window shows.
    pub fn issues_shown(&self, cx: &gpui::App) -> bool {
        self.shown_page(cx) == Some(crate::chat::pane::PageKind::Issues)
    }

    /// Tell the page which projects the workspace has, in rail order.
    pub(super) fn tell_issues_page_projects(&mut self, cx: &mut Context<Self>) {
        let projects = self
            .local_page_projects()
            .into_iter()
            .map(|project| (project.root, SharedString::from(project.label.to_string())))
            .collect();
        self.issues_page.set_projects(projects, cx);
    }

    /// Tell the Issues views where every window's sessions stand, when that
    /// is not what they were last told.
    pub(super) fn sync_live_sessions(&mut self, cx: &mut Context<Self>) {
        let live = crate::live_sessions::all(cx);
        if live == self.live_sessions {
            return;
        }
        (self.workbench).update(cx, |panel, cx| panel.live_sessions(&live, cx));
        self.tell_issues_page(&Request::LiveSessions(&live), cx);
        self.live_sessions = live;
    }

    /// Tell the page what the Workbench's Issues mode is told.
    pub(super) fn tell_issues_page(&mut self, request: &Request<'_>, cx: &mut Context<Self>) {
        self.issues_page.handle(request, cx);
    }

    /// Open a file an issue on the page names: its project on screen, and the
    /// file in the Workbench.
    fn open_page_file(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self
            .window
            .workspace
            .roots
            .iter()
            .position(|root| root.local_path().is_some_and(|root| path.starts_with(root)))
        else {
            return;
        };
        self.select_root(idx, window, cx);
        self.workbench
            .update(cx, |panel, cx| panel.open_file(path, window, cx));
        super::workbench_slot::set_open(self, true, window, cx);
    }
}

#[cfg(test)]
mod tests;
