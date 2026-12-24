//! Changes mode: what the checkout on screen holds now, against the last
//! commit, the project's base branch or where it stood as the session on
//! screen started, kept up to date while somebody looks.
//!
//! It only reads: nothing here stages, discards, commits or pushes. What was
//! changed by an agent, a terminal or another program shows alike.

// Nothing here is `pub` unless the binary names it: `dead_code` stops at a
// `pub` item in a library, so one that lost its last caller looks exactly like
// a working feature.
#![warn(unreachable_pub)]

use gpui::{AnyView, App, Entity, Window};
use onehand_core::base::StartFrom;
use onehand_core::git::start::Began;
use onehand_workbench::{Asker, ModeId, Request, WorkbenchMode, WorkbenchModeSpec};
use std::path::Path;
use std::rc::Rc;

mod view;
use view::ChangesView;

// The list's keys, which the app's keymap binds in its `Changes` context.
gpui::actions!(changes, [FileUp, FileDown]);

/// Scroll the list, the lines of its open files with it.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = changes, no_json)]
pub struct Scroll {
    pub to: onehand_ui::Travel,
}

/// What this mode declares about itself, which is what the panel reads
/// instead of matching the ID against a list it has to know by heart.
pub const SPEC: WorkbenchModeSpec =
    WorkbenchModeSpec::element(ModeId::new("workbench.changes"), "Changes");

/// How the mode finds where the new work of the project holding a folder
/// starts, which is the branch its work is compared with.
pub type BaseOf = Rc<dyn Fn(&Path, &App) -> StartFrom>;

/// How the mode finds when the session on a window's screen began; none with
/// none on it.
pub type SessionOf = Rc<dyn Fn(&Window, &App) -> Option<Began>>;

/// The Changes mode: a view and nothing else.
pub struct Mode {
    view: Entity<ChangesView>,
}

impl Mode {
    pub fn new(ask: Asker, base_of: BaseOf, session_of: SessionOf, cx: &mut App) -> Self {
        Self {
            view: ChangesView::new(ask, base_of, session_of, cx),
        }
    }
}

impl WorkbenchMode for Mode {
    fn spec(&self) -> WorkbenchModeSpec {
        SPEC
    }

    fn view(&self) -> AnyView {
        self.view.clone().into()
    }

    /// On the list, whose keys move it.
    fn focus(&self, window: &mut Window, cx: &mut App) -> bool {
        self.view.update(cx, |view, cx| view.focus(window, cx));
        true
    }

    fn set_root(&mut self, root: &Path, _disk: &onehand_workbench::Disk, cx: &mut App) {
        self.view.update(cx, |view, cx| view.set_root(root, cx));
    }

    fn forget_root(&mut self, root: &Path, cx: &mut App) {
        self.view.update(cx, |view, cx| view.forget_root(root, cx));
    }

    fn handle(&mut self, request: &Request<'_>, cx: &mut App) -> bool {
        match request {
            // A turn ended, the window came forward, or the mode came to
            // show: the files are read as it is next drawn.
            Request::Rescan | Request::Shown => {
                self.view.update(cx, |view, cx| view.look_again(cx));
                true
            }
            // Not this mode's to answer. The status the workspace reads is
            // no answer to it either: it knows no lines and no base.
            Request::Save
            | Request::Start
            | Request::Reap
            | Request::SetGit(_)
            | Request::IssueFiles(_)
            | Request::SetFontSize(_)
            | Request::ShowIssue(_)
            | Request::AgentStarted(_)
            | Request::LiveSessions(_)
            | Request::Locked(_)
            | Request::Offloaded(_) => false,
        }
    }
}
