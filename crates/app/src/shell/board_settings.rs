//! Binding a workflow as a project's board, and the size of its team, from
//! Settings' Projects page.

use super::Confirm;
use super::Shell;
use gpui::{BorrowAppContext as _, Context, Window};
use onehand_core::project::ProjectId;
use std::path::{Path, PathBuf};

impl Shell {
    /// Why the board of the project at `root` was not bound, once it was
    /// refused.
    pub(crate) fn board_refusal(&self, root: &Path) -> Option<&str> {
        self.board_refused
            .as_ref()
            .filter(|(at, _)| at == root)
            .map(|(_, why)| why.as_str())
    }

    /// Bind the workflow `workflow` as the board of the project at `root`,
    /// or take its board away with none. A workflow a board cannot run binds
    /// nothing and leaves its reason on the page.
    pub(crate) fn bind_board(
        &mut self,
        root: PathBuf,
        workflow: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.board_refused = None;
        let Some(id) = self.project_of_row(&root) else {
            return;
        };
        let Some(workflow) = workflow else {
            let shared = crate::state::Shared::global(cx);
            if !shared.boards.unbinding_asks(&id) {
                return self.unbind_board(root, window, cx);
            }
            let name = shared
                .projects
                .get(&id)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let ask = Confirm {
                id: "remove-board",
                title: format!("Remove the board from {}?", name).into(),
                description: "Its Backlog and To do go; the issues stay open, in no list. Tasks \
                              already started run on."
                    .into(),
                act: "Remove",
                ..Default::default()
            };
            self.confirm(ask, window, cx, move |shell, window, cx| {
                shell.unbind_board(root.clone(), window, cx)
            });
            return;
        };
        // A new board asks what its runs may do first, with nothing
        // preselected; one bound already keeps its own.
        let has_board = crate::state::Shared::global(cx).boards.board(&id).is_some();
        let level = match (self.board_level_of(&root), has_board) {
            (Some(level), _) => level,
            (None, true) => onehand_core::chat::Permissions::default(),
            (None, false) => {
                self.board_refused = Some((root, CHOOSE_FIRST.to_string()));
                return cx.notify();
            }
        };
        let template = crate::control::template(&workflow, cx).ok();
        let bound = cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared
                .boards
                .bind(&id, template.as_ref(), level, onehand_core::Now::read())
        });
        if bound.is_ok() {
            self.board_level = None;
        }
        self.bound(root, id, bound, cx);
    }

    /// Bind `template`, a copy of workflow `from` the board of `project`
    /// runs, just saved, where the board runs `from`, and say so.
    pub(super) fn board_uses_copy(
        &mut self,
        project: ProjectId,
        from: String,
        template: onehand_core::workflow::Template,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.board_refused = None;
        let Some((root, name)) = crate::state::Shared::global(cx)
            .projects
            .get(&project)
            .map(|p| (p.path.clone(), p.name.clone()))
        else {
            return;
        };
        // Passed as written: the list on offer is read again only after.
        let Some(bound) = cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared
                .boards
                .bind_copy(&project, &from, &template, onehand_core::Now::read())
        }) else {
            return;
        };
        let said = match &bound {
            Ok(_) => crate::toast::success(now_uses(&name, &template.name)),
            Err(why) => crate::toast::failed(&format!("Binding the copy to {name}'s board"), why),
        };
        self.bound(root, project, bound, cx);
        onehand_ui::Overlays::toast(window, said, cx);
    }

    /// *Remove the board…*: ask first, then take the board of the project at
    /// `root` away.
    pub(crate) fn remove_board(
        &mut self,
        root: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.board_refused = None;
        let Some(id) = self.project_of_row(&root) else {
            return;
        };
        let name = (crate::state::Shared::global(cx).projects.get(&id))
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let ask = Confirm {
            id: "remove-board",
            title: format!("Remove the board from {}?", name).into(),
            description: "Its columns and its To do go; the issues stay open, in no list. Tasks \
                          already started run on, as yours."
                .into(),
            act: "Remove",
            ..Default::default()
        };
        self.confirm(ask, window, cx, move |shell, window, cx| {
            shell.unbind_board(root.clone(), window, cx)
        });
    }

    fn unbind_board(&mut self, root: PathBuf, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.project_of_row(&root) {
            let fx =
                cx.update_global::<crate::state::Shared, _>(|shared, _| shared.boards.unbind(&id));
            self.bound(root, id, Ok(fx), cx);
        }
    }

    /// Carry out what binding the board of project `id`, at `root`, came to:
    /// written and its To do looked at, or its refusal left on the page.
    fn bound(
        &mut self,
        root: PathBuf,
        id: ProjectId,
        bound: Result<Vec<onehand_core::board::drive::Effect>, String>,
        cx: &mut Context<Self>,
    ) {
        match bound {
            Ok(fx) => {
                crate::board::carry(fx, cx);
                crate::board::look(&id, cx);
            }
            Err(why) => self.board_refused = Some((root, why)),
        }
        cx.notify();
    }

    /// Set the size of the team of the board of the project at `root`.
    pub(crate) fn set_board_team(&mut self, root: &Path, team: u8, cx: &mut Context<Self>) {
        let Some(id) = self.project_of_row(root) else {
            return;
        };
        let fx = cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared.boards.set_team(&id, team)
        });
        crate::board::carry(fx, cx);
        // A bigger team has room at once.
        crate::board::look(&id, cx);
        cx.notify();
    }
}

/// Why a workflow does not make a board before its runs' level is chosen.
pub(crate) const CHOOSE_FIRST: &str = "Choose what its runs may do first";

/// What choosing *Everything* asks the person to agree to, whole.
const EVERYTHING_CONSENT: &str = "Runs act with your user account: any file it can read or \
    write, your credentials (gh, git, cloud tools), the network, any git operation including \
    pushing to other branches, and anything external those reach. No card is shown. A worktree \
    is not a sandbox. onehand still never answers its questions and never merges. GitHub branch \
    protection limits some git operations and nothing else.";

impl Shell {
    /// What the runs of the board not yet made at `root` may do, once
    /// chosen.
    pub(crate) fn board_level_of(&self, root: &Path) -> Option<onehand_core::chat::Permissions> {
        (self.board_level.as_ref())
            .filter(|(at, _)| at == root)
            .map(|(_, level)| *level)
    }

    /// *Runs may*: let the runs of the board of the project at `root` run at
    /// most at `level`, or choose it for the board about to be made.
    /// *Everything* is agreed to first; a lower level reaches its sessions
    /// at once.
    pub(crate) fn set_board_permissions(
        &mut self,
        root: PathBuf,
        level: onehand_core::chat::Permissions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use onehand_core::chat::Permissions;
        if level == Permissions::Bypass {
            let ask = Confirm {
                id: "board-everything",
                title: "Let this board's runs do everything?".into(),
                description: EVERYTHING_CONSENT.into(),
                act: "Allow everything",
                ..Default::default()
            };
            self.confirm(ask, window, cx, move |shell, _, cx| {
                shell.board_permissions_agreed(root.clone(), Permissions::Bypass, cx)
            });
            return;
        }
        self.board_permissions_agreed(root, level, cx);
    }

    fn board_permissions_agreed(
        &mut self,
        root: PathBuf,
        level: onehand_core::chat::Permissions,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.project_of_row(&root) else {
            return;
        };
        if crate::state::Shared::global(cx).boards.board(&id).is_none() {
            if self.board_refusal(&root) == Some(CHOOSE_FIRST) {
                self.board_refused = None;
            }
            self.board_level = Some((root, level));
            return cx.notify();
        }
        let fx = cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared.boards.set_permissions(&id, level)
        });
        crate::board::carry(fx, cx);
        // Deferred: the sessions held are reached into, and one may be what
        // this update came from.
        cx.defer(move |cx| crate::task::board_policy_changed(&id, cx));
        cx.notify();
    }
}

/// What a board bound to a copy of its workflow says.
fn now_uses(project: &str, copy: &str) -> String {
    format!("{project}'s board now uses {copy}")
}

#[cfg(test)]
mod tests;
