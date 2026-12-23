//! The pages a window shows in a session's place, the tasks' and a board's,
//! and the projects each lists.

use super::Shell;
use gpui::{App, Context, SharedString, Window};

impl Shell {
    /// Show the Tasks page, narrowed to the project at `filter` or not.
    /// Leaving it is [`Self::show_active_session`]'s, which every rail click
    /// goes through, and which puts back the Workbench this put away.
    pub fn show_tasks(
        &mut self,
        filter: Option<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let projects = self.local_page_projects();
        self.docks_aside(window, cx);
        let view: gpui::AnyView = self.tasks_page.clone().into();
        self.chat.update(cx, |pane, cx| {
            pane.show_page(crate::chat::pane::PageKind::Tasks, view, window, cx)
        });
        self.tasks_page
            .update(cx, |page, cx| page.show(projects, filter, window, cx));
        // A project opened since the last look has said nothing yet.
        cx.defer(crate::pulls::look);
        // No session is showing now, so there is no running agent to be
        // behind on anything.
        self.sync_agent_started(cx);
        cx.notify();
    }

    /// Show the Tasks page with task `id` open in it.
    pub fn show_task(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show_tasks(None, window, cx);
        let id = id.to_string();
        self.tasks_page
            .update(cx, |page, cx| page.open_task(Some(id), cx));
    }

    /// Show project `project`'s board. Left the way the Tasks page is.
    pub(crate) fn show_board(
        &mut self,
        project: onehand_core::project::ProjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.docks_aside(window, cx);
        let view: gpui::AnyView = self.board_page.clone().into();
        self.chat.update(cx, |pane, cx| {
            pane.show_page(crate::chat::pane::PageKind::Board, view, window, cx)
        });
        self.board_page
            .update(cx, |page, cx| page.show(project, window, cx));
        self.sync_agent_started(cx);
        cx.notify();
    }

    /// Show the Workflows page on the workflow of id `id`, its step `step`
    /// open if one is named, for the board of `for_board` if it was asked
    /// for from one.
    pub(crate) fn show_workflow(
        &mut self,
        id: &str,
        step: Option<&str>,
        for_board: Option<onehand_core::project::ProjectId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_workflows(window, cx);
        self.workflows_page.update(cx, |page, cx| {
            page.open_workflow(id, step, for_board, window, cx)
        });
    }

    /// The board of the project at row `root_idx`, if it has one and is on
    /// this machine.
    pub(crate) fn board_of_row(
        &self,
        root_idx: usize,
        cx: &App,
    ) -> Option<onehand_core::project::ProjectId> {
        crate::projects::board_here(self.window.workspace.roots.get(root_idx)?, cx)
    }

    /// Show the board of the project on screen, or say it has none.
    pub(super) fn show_active_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.window.workspace.active_root;
        match self.board_of_row(at, cx) {
            Some(project) => self.show_board(project, window, cx),
            None => {
                let on_host = self.window.workspace.active_root().is_some_and(|root| {
                    root.project
                        .as_ref()
                        .and_then(|id| crate::state::Shared::global(cx).projects.get(id))
                        .is_some_and(|p| {
                            crate::state::Shared::global(cx).boards.kept(&p.id)
                                && (p.host.is_some() || root.local_path().is_none())
                        })
                });
                let note = crate::toast::info(match on_host {
                    true => "A board works on a project on this machine",
                    false => "This project has no board",
                });
                onehand_ui::Overlays::toast(window, note, cx);
            }
        }
    }

    /// Answer what the board page asked.
    pub(super) fn on_board_page(
        &mut self,
        event: &crate::board_page::BoardPageEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::board_page::BoardPageEvent as E;
        match event {
            E::OpenTask(id) => self.show_task(id, window, cx),
            E::OpenIssue(number) => {
                let Some(project) = self.board_page.read(cx).project().cloned() else {
                    return;
                };
                let issue = onehand_core::task::IssueRef {
                    project,
                    number: *number,
                };
                self.open_issue_ref(&issue, &format!("#{number}"), window, cx);
            }
            E::Task(event) => self.on_tasks_page(event, window, cx),
            E::ProjectSettings(root) => self.show_project_settings(root.clone(), window, cx),
            E::EditWorkflow { workflow } => {
                let Some(project) = self.board_page.read(cx).project().cloned() else {
                    return;
                };
                self.show_workflow(workflow, None, Some(project), window, cx);
            }
            E::EditColumn { column } => {
                let Some(project) = self.board_page.read(cx).project().cloned() else {
                    return;
                };
                let root = crate::state::Shared::global(cx)
                    .projects
                    .get(&project)
                    .map(|p| p.path.clone());
                if let Some(root) = root {
                    self.open_column_form(root, Some(column.clone()), window, cx);
                }
            }
        }
    }

    /// Both docks hold one project's things, and a page is about all of
    /// them. Put away, not closed: the terminal's state is filed under its
    /// project and the root on screen let go, so the next arrival is a handover
    /// that restores it, and the Workbench comes back on leaving.
    pub(super) fn docks_aside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page_shown(cx) {
            return;
        }
        let live = self.dock.is_open(onehand_ui::Side::Bottom, cx);
        self.terminal_homes.put_away(live);
        self.set_terminal_visible(false, window, cx);
        self.page_hid_workbench = self.workbench_open(cx) || self.stepped_aside;
        self.hide_workbench(window, cx);
    }

    /// The projects the Tasks, Issues, Workflows and Schedules pages list:
    /// those on this machine.
    pub(super) fn local_page_projects(&self) -> Vec<crate::page_parts::PageProject> {
        page_projects_in(&self.window.workspace)
    }

    /// Whether the Tasks page is what the centre of the window shows.
    pub fn tasks_shown(&self, cx: &App) -> bool {
        self.shown_page(cx) == Some(crate::chat::pane::PageKind::Tasks)
    }

    /// Which page the centre of the window shows, if any.
    pub fn shown_page(&self, cx: &App) -> Option<crate::chat::pane::PageKind> {
        self.chat.read(cx).shown_page()
    }

    /// Whether a page is what the centre of the window shows: no
    /// project is on screen, and neither dock is.
    pub fn page_shown(&self, cx: &App) -> bool {
        self.chat.read(cx).showing_page()
    }

    /// The projects the pages list, as paths.
    pub fn page_roots(&self) -> Vec<std::path::PathBuf> {
        page_roots_in(&self.window.workspace)
    }
}

/// Whether the pages list a project. A run's own worktree is not a project
/// anybody chose, and its issues are the project's it was cut from; a folder
/// on a host has no issue files, runs or checks this machine can reach.
fn listed(root: &onehand_core::workspace::ProjectRoot) -> bool {
    !root.transient && root.runs_here()
}

/// The projects the pages list, in rail order.
pub(super) fn page_projects_in(
    workspace: &onehand_core::workspace::Workspace,
) -> Vec<crate::page_parts::PageProject> {
    workspace
        .display_order()
        .into_iter()
        .map(|idx| &workspace.roots[idx])
        .filter(|root| listed(root))
        .map(|root| crate::page_parts::PageProject {
            label: SharedString::from(root.label.clone()),
            root: root.path.clone(),
        })
        .collect()
}

/// The projects the pages list, as paths.
pub(super) fn page_roots_in(
    workspace: &onehand_core::workspace::Workspace,
) -> Vec<std::path::PathBuf> {
    workspace
        .roots
        .iter()
        .filter(|root| listed(root))
        .map(|root| root.path.clone())
        .collect()
}
