//! What the view asks of the app: a file put on screen goes to the Workbench,
//! which knows the mode that edits files; a session on an issue or a
//! conversation goes to the shell, whose they are. Each is
//! put once the view is no longer being updated.

use super::*;
use onehand_core::task::work::Act;
use onehand_workbench::Ask;

impl IssuesView {
    /// Put a request to the Workbench about the project on screen, once this
    /// view is no longer being updated: the Workbench puts what it is asked to
    /// every mode, this one included, and a press inside this view lands while
    /// the view is mid-update.
    pub(super) fn ask_later(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        put: impl FnOnce(&Asker, &Path, &mut Window, &mut App) + 'static,
    ) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let ask = self.ask.clone();
        window.defer(cx, move |window, cx| put(&ask, &root, window, cx));
    }

    /// Tell the shell something about the project on screen, once this view
    /// is no longer being updated, for the reason [`Self::ask_later`] waits:
    /// the shell reaches back into this view.
    pub(super) fn tell_later(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        put: impl FnOnce(&Path) -> IssuesEvent + 'static,
    ) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let tell = self.tell.clone();
        window.defer(cx, move |window, cx| tell(put(&root), window, cx));
    }

    /// Put issue `number` on its project's page, to start a session on it.
    pub(super) fn ask_to_work(&mut self, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(issue) = (self.root.as_deref())
            .and_then(|root| self.issues_of(root, cx)?.get(number))
            .cloned()
        else {
            return;
        };
        self.tell_later(window, cx, move |root| IssuesEvent::WorkOnIssue {
            root: root.to_path_buf(),
            issue: Box::new(issue),
        });
    }

    /// Ask the shell to start a task on issue `number`, its workflow picked
    /// in a dialog of the shell's.
    pub(super) fn start_task(&mut self, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some((title, closes_itself)) = (self.root.as_deref())
            .and_then(|root| self.issues_of(root, cx))
            .and_then(|issues| {
                let title = issues.get(number)?.title().to_string();
                Some((title, issues::closes_itself(issues, number)))
            })
        else {
            return;
        };
        self.tell_later(window, cx, move |root| IssuesEvent::StartTask {
            root: root.to_path_buf(),
            number,
            title,
            closes_itself,
        });
    }

    /// Put issue `number` of the project on screen on the Issues page.
    pub(super) fn open_in_issues(
        &mut self,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tell_later(window, cx, move |root| IssuesEvent::OpenInIssues {
            root: root.to_path_buf(),
            number,
        });
    }

    /// Put issue `number` of the project on screen on its board's Backlog.
    pub(super) fn add_to_board(
        &mut self,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tell_later(window, cx, move |root| IssuesEvent::AddToBoard {
            root: root.to_path_buf(),
            number,
        });
    }

    /// Queue issue `number` of the project on screen to run, as `seen` says
    /// it; `saved` when the form that wrote it asked.
    pub(super) fn queue(
        &mut self,
        number: u64,
        seen: (String, String),
        saved: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tell_later(window, cx, move |root| IssuesEvent::Queue {
            root: root.to_path_buf(),
            number,
            seen,
            saved,
        });
    }

    /// Put the conversation the agent named `session` on screen.
    pub(super) fn open_session(
        &mut self,
        session: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tell_later(window, cx, move |_| IssuesEvent::OpenConversation(session));
    }

    /// Tell the shell to do `act` on the task `id`.
    pub(super) fn tell_task(
        &mut self,
        id: String,
        act: Act,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tell_later(window, cx, move |_| IssuesEvent::Task { id, act });
    }

    /// Ask which pull request is what `by` delivered on issue `number`, those
    /// `found` offered.
    pub(super) fn link_pull(
        &mut self,
        number: u64,
        by: onehand_core::issues::Holder,
        found: Vec<onehand_core::connector::PullRequest>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((title, finished, closes_itself)) = (self.root.as_deref())
            .and_then(|root| self.issues_of(root, cx))
            .and_then(|issues| {
                let issue = issues.get(number)?;
                let finished = issue.finished().filter(|f| f.by == by).cloned();
                let closes_itself = issues::closes_itself(issues, number);
                Some((issue.title().to_string(), finished, closes_itself))
            })
        else {
            return;
        };
        self.tell_later(window, cx, move |root| IssuesEvent::LinkPull {
            root: root.to_path_buf(),
            number,
            title,
            by,
            closes: finished.as_ref().is_some_and(|f| f.close_on_merge),
            current: finished.and_then(|f| f.pull),
            found,
            closes_itself,
        });
    }

    /// Open `path`, relative to the project on screen, in the editor.
    pub(super) fn open_path(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let path = path.to_string();
        self.ask_later(window, cx, move |ask, root, window, cx| {
            ask(&Ask::OpenFile(&root.join(&path)), window, cx)
        });
    }
}
