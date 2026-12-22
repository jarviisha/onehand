//! The Issues mode's own state — which project, what it has kept, what is
//! being read or written — and how it is drawn.
//!
//! The issues themselves are core's (`onehand_core::issues`): the file, the
//! numbering, the rules a draft has to meet, and keeping them in step with a
//! forge. What is here is the half that needs a window: the list, the reading,
//! the form, and when a sync runs.

use crate::{BoardOf, IssuesEvent, Tell, WorkOf};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, Task, Window, div,
};
use onehand_core::connector::Connector;
use onehand_core::issues::standing::Live;
use onehand_core::issues::work::OnIssue;
use onehand_core::issues::{self, Issues, LocalIssue};
use onehand_core::task::work::{Next, PrSeen, WorkFilter};
use onehand_core::workbench::KeptIssues;
use onehand_ui::Layout;
use onehand_ui::{Confirm, confirm_on, hint, measure_width, status_ink, status_line};
use onehand_workbench::Asker;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

mod actions;
mod choose;
mod detail;
mod file;
mod form;
mod list;
mod mentions;
mod page;
mod requests;
mod store;
mod tab;
mod work;
use detail::{Doing, issue_view};
use form::{Form, form_view};
use list::Showing;
pub(crate) use store::{IssuesFile, kept};

/// Write `change` into `file`, of the project at `root`, through the drive
/// every view of it shares, made outside every view; `answer` hears what it
/// came to.
pub(crate) fn write_outside(
    root: &Path,
    file: PathBuf,
    change: onehand_core::issues::drive::Change,
    connectors: &'static [&'static dyn Connector],
    answer: store::Answer,
    cx: &mut App,
) {
    let shared = IssuesFile::get(root, file, connectors, cx);
    shared.update(cx, |shared, cx| shared.write_outside(change, answer, cx));
}

/// The file `file`, of the project at `root`, as every view of it holds it:
/// read now if nothing has read it since something marked it.
pub(crate) fn held(
    root: &Path,
    file: PathBuf,
    connectors: &'static [&'static dyn Connector],
    cx: &mut App,
) -> Entity<IssuesFile> {
    let shared = IssuesFile::get(root, file, connectors, cx);
    shared.update(cx, |shared, cx| shared.load_if_stale(cx));
    shared
}

/// Read `file` again where a view holds it, something having written it.
pub(crate) fn reload(file: &Path, cx: &mut App) {
    if let Some(shared) = store::held_already(file, cx) {
        shared.update(cx, |shared, cx| {
            shared.mark_stale();
            shared.load_if_stale(cx);
        });
    }
}

/// An Issues view open on one project, for the tests of what writes an
/// issues file from outside the views.
#[cfg(feature = "test-support")]
pub mod testing {
    use super::IssuesView;
    use gpui::{App, Entity};
    use onehand_core::issues::Issues;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    /// A view of the Workbench's Issues mode, on the project folder `root`
    /// whose issues are kept in `file`, its file read.
    pub struct OpenView {
        view: Entity<IssuesView>,
        root: PathBuf,
    }

    impl OpenView {
        pub fn new(root: &Path, file: &Path, cx: &mut App) -> Self {
            let view = IssuesView::new(
                &[],
                Rc::new(|_, _, _| {}),
                Rc::new(|_, _, _| {}),
                Rc::new(|_, _| Default::default()),
                Rc::new(|_, _| None),
                false,
                cx,
            );
            view.update(cx, |view, cx| {
                let kept = onehand_core::workbench::KeptIssues {
                    file: file.to_path_buf(),
                    home: root.to_path_buf(),
                };
                view.set_files([(root.to_path_buf(), kept)].into(), cx);
                view.set_root(root, cx);
                if let Some(state) = view.state_for(root, cx) {
                    let file = state.file.clone();
                    file.update(cx, |file, cx| file.load_if_stale(cx));
                }
            });
            Self {
                view,
                root: root.to_path_buf(),
            }
        }

        /// What the view shows of its project's issues.
        pub fn shown(&self, cx: &App) -> Option<Issues> {
            let state = self.view.read(cx).roots.get(&self.root)?;
            state.file.read(cx).issues.clone()
        }
    }
}

/// How often the view is drawn again with nothing having changed, so the
/// footer's "synced 3m ago" keeps telling the time. When a file syncs is its
/// drive's clock.
const TICK: Duration = Duration::from_secs(60);

/// How many rows the list draws. A project with more than this many issues is
/// said to have them, and the rest are not built: every row is an element, and
/// a list nobody scrolls to the end of is not worth building to the end.
const LIST_CAP: usize = 500;

/// How many of the files a body names are listed under it. A body that names
/// more is a list of files, and the list says how many it left out.
const FILES_SHOWN: usize = 20;

/// How many entries of an issue's history are drawn under it: the latest ones,
/// since the last thing that happened to it is the one read first.
const HISTORY_SHOWN: usize = 50;

pub(crate) struct IssuesView {
    root: Option<PathBuf>,
    /// Each project folder of the window with the issues file its project
    /// keeps, as the window last told it. A folder left out keeps no issues
    /// here (a host's, one whose project is still being found), which is
    /// said on screen rather than offering a form whose work would be thrown
    /// away.
    files: HashMap<PathBuf, KeptIssues>,
    /// Each project's issues file, and what is open in it.
    roots: HashMap<PathBuf, RootIssues>,
    split: onehand_ui::SplitState,
    /// Whether the issue or the form shows rather than the list, while the
    /// tab is too narrow for the two side by side. Opening an issue or the
    /// form sets it and the way back clears it; what is picked is kept.
    detail: bool,
    /// The tab's width in rems as last laid out. Infinite until measured, so
    /// the first frame draws the two side by side.
    width: onehand_ui::Measured,
    /// A read that could not be done, as a standing line under the body.
    /// Cleared by the next one that works.
    status: Option<String>,
    /// A press that failed, what it was and why, said once as a toast on the
    /// next frame, where the window is to hand.
    failed: Option<(&'static str, String)>,
    /// The connectors a project may be kept in step with, in the order one is
    /// offered them.
    connectors: &'static [&'static dyn Connector],
    /// The timer drawing the view again, held for as long as the view.
    _tick: Task<()>,
    /// The file of the project this view is on, as last told so.
    watching: Option<Entity<IssuesFile>>,
    /// The id this view tells a file it is on it by.
    viewer: u64,
    /// The list's search box, made on its first draw.
    query: Option<onehand_ui::TextBox>,
    /// Which half of the issues the list shows.
    showing: Showing,
    /// Where the Workbench tab's keys land: a row picked by the pointer takes
    /// it, so ↑ and ↓ step the list from there.
    tab_focus: gpui::FocusHandle,
    /// The focus of each row the issue's Work tab lists, by task: a tab stop
    /// each, which Enter or Space shows as a press does.
    // ponytail: kept for every task an issue has listed, a few dozen at most;
    // let go of with the view.
    work_rows: HashMap<String, gpui::FocusHandle>,
    /// The one label the list is narrowed to, if any. Dropped on a switch of
    /// project, whose issues carry labels of their own.
    label: Option<String>,
    /// What the open issues are narrowed to by the work on them, if anything.
    work_filter: Option<WorkFilter>,
    /// How the mode asks the Workbench for something — a file opened in the
    /// editor.
    ask: Asker,
    /// How the view reaches the shell with what is the app's own to do.
    tell: Tell,
    /// Which task works each issue of a file, as the tasks stand now.
    work_of: WorkOf,
    /// The board of a file's project, as it stands now.
    board_of: BoardOf,
    /// The selected issue's pull request, as last read.
    pr: Option<work::PrRead>,
    /// The project and issue `pr` was read for: opening another issue
    /// forgets it, so coming back reads again.
    pr_issue: Option<(PathBuf, u64)>,
    /// The conversations open in every window, each with where its session
    /// stands: what an issue held by one of them says.
    live: Live,
    /// What the Issues page holds beside what the tab does: `None` for the
    /// Workbench's Issues mode, which draws one project at the dock's width.
    page: Option<page::PageState>,
    /// Which of an issue's sections shows: kept from one issue to the next,
    /// so stepping through the list reads the same section of each.
    issue_tab: detail::IssueTab,
    /// This view's changes whose writes are on their way, by project and
    /// change.
    asked: HashMap<(PathBuf, u64), file::Asked>,
    /// The issue this view asked to send to its forge, whose failure it says.
    publish_asked: Option<(PathBuf, u64)>,
    /// The issues chosen to queue while the list is choosing; none while it
    /// is not.
    chosen: Option<choose::Chosen>,
}

/// One project's issues file, shared with every other view of it, and what
/// this view has open in it.
struct RootIssues {
    file: Entity<IssuesFile>,
    /// Draws this view again whenever the file moves.
    _watch: Subscription,
    /// Hears what the file says of this view's changes.
    _said: Subscription,
    selected: Option<u64>,
    /// A new issue or an edit being written: kept across a switch of project
    /// or of page, and asked about before it is dropped.
    form: Option<Form>,
    /// The form's change is being written: its *Save* shows it until it
    /// lands.
    writing: bool,
    /// The selected issue's body, parsed — so it is parsed again when the
    /// issue changes and never on a frame when it has not.
    body: Option<Body>,
}

/// An issue's body as drawn: parsed, and the project's files it names.
struct Body {
    /// The issue and the stamp it was parsed at.
    number: u64,
    updated: u64,
    parsed: onehand_ui::MarkdownState,
    /// The files it names that exist, in the order it names them. Empty
    /// until the check, which reads the disk, has come back.
    files: Vec<String>,
}

impl IssuesView {
    /// The view the Workbench's Issues mode draws, or with `page` the one
    /// the Issues page does, across every project of the workspace.
    pub(crate) fn new(
        connectors: &'static [&'static dyn Connector],
        ask: Asker,
        tell: Tell,
        work_of: WorkOf,
        board_of: BoardOf,
        page: bool,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| {
            // A view going lets go of the file it was on, so the file's clock
            // stops when no view is on it.
            cx.on_release(|view: &mut Self, cx| {
                let id = view.viewer;
                if let Some(file) = view.watching.take() {
                    file.update(cx, |file, cx| file.watched(id, false, cx));
                }
            })
            .detach();
            Self::made(connectors, ask, tell, work_of, board_of, page, cx)
        })
    }

    fn made(
        connectors: &'static [&'static dyn Connector],
        ask: Asker,
        tell: Tell,
        work_of: WorkOf,
        board_of: BoardOf,
        page: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            page: page.then(page::PageState::default),
            root: None,
            files: HashMap::new(),
            roots: HashMap::new(),
            split: onehand_ui::SplitState::new(cx),
            detail: false,
            width: onehand_ui::unmeasured(),
            status: None,
            failed: None,
            connectors,
            query: None,
            issue_tab: detail::IssueTab::default(),
            asked: HashMap::new(),
            publish_asked: None,
            chosen: None,
            showing: Showing::default(),
            tab_focus: cx.focus_handle(),
            work_rows: HashMap::new(),
            label: None,
            work_filter: None,
            ask,
            tell,
            work_of,
            board_of,
            pr: None,
            pr_issue: None,
            live: Live::default(),
            viewer: cx.entity_id().as_u64(),
            watching: None,
            _tick: cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    if view.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }),
        }
    }

    /// Be on `root`'s project, or on none.
    fn look_at(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.root = root;
        self.watch_active(cx);
    }

    /// Tell the file of the project this view is on that it is, and the one
    /// it was on that it no longer is.
    fn watch_active(&mut self, cx: &mut Context<Self>) {
        let active = self
            .root
            .as_ref()
            .and_then(|root| self.roots.get(root))
            .map(|state| state.file.clone());
        if active.as_ref().map(Entity::entity_id) == self.watching.as_ref().map(Entity::entity_id) {
            return;
        }
        let id = self.viewer;
        if let Some(old) = std::mem::replace(&mut self.watching, active.clone()) {
            old.update(cx, |file, cx| file.watched(id, false, cx));
        }
        if let Some(new) = active {
            new.update(cx, |file, cx| file.watched(id, true, cx));
        }
    }

    pub(crate) fn set_root(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.root.as_deref() == Some(root) {
            return;
        }
        self.look_at(Some(root.to_path_buf()), cx);
        // A project's labels are its own, so the label goes; the states are
        // the same in every project, so the state filter stays.
        self.label = None;
        // Arriving reads the project's file again: a session may have written it
        // while another project was on screen.
        if let Some(state) = self.roots.get(root) {
            state.file.update(cx, |file, _| file.mark_stale());
        }
        cx.notify();
    }

    pub(crate) fn forget_root(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.roots.remove(root);
        if self.root.as_deref() == Some(root) {
            self.root = None;
        }
        self.watch_active(cx);
        cx.notify();
    }

    /// Take each folder's issues file as the window now tells it. What was
    /// read for a folder whose file changed or left is dropped: it was
    /// another file, or none; the rest is kept.
    pub(crate) fn set_files(
        &mut self,
        files: HashMap<PathBuf, KeptIssues>,
        cx: &mut Context<Self>,
    ) {
        if self.files == files {
            return;
        }
        let old = std::mem::replace(&mut self.files, files);
        self.roots.retain(|root, _| {
            old.get(root)
                .is_some_and(|was| self.files.get(root) == Some(was))
        });
        self.watch_active(cx);
        cx.notify();
    }

    pub(crate) fn set_live(&mut self, live: &Live, cx: &mut Context<Self>) {
        self.live = live.clone();
        cx.notify();
    }

    /// Read every file this view holds again the next time it draws it.
    pub(crate) fn mark_stale(&mut self, cx: &mut Context<Self>) {
        for state in self.roots.values() {
            state.file.update(cx, |file, _| file.mark_stale());
        }
        cx.notify();
    }

    /// `root`'s entry, made on first use with the file every view of it
    /// shares. `None` for a folder that keeps no issues here.
    fn state_for(&mut self, root: &Path, cx: &mut Context<Self>) -> Option<&mut RootIssues> {
        if !self.roots.contains_key(root) {
            // Read from the project's own folder whichever folder asked: a
            // worktree can go, and the file stays the project's.
            let kept = self.files.get(root)?.clone();
            let file = IssuesFile::get(&kept.home, kept.file, self.connectors, cx);
            let watch = cx.observe(&file, |_, _, cx| cx.notify());
            let at = root.to_path_buf();
            let said = cx.subscribe(&file, move |view: &mut Self, _, signal, cx| {
                view.heard(&at, signal, cx)
            });
            self.roots.insert(
                root.to_path_buf(),
                RootIssues {
                    file,
                    _watch: watch,
                    _said: said,
                    selected: None,
                    form: None,
                    writing: false,
                    body: None,
                },
            );
            self.watch_active(cx);
        }
        self.roots.get_mut(root)
    }

    /// The issues of `root` as last read, if they have been.
    fn issues_of<'a>(&'a self, root: &Path, cx: &'a App) -> Option<&'a Issues> {
        self.roots.get(root)?.file.read(cx).issues.as_ref()
    }

    /// The forge serving the active project, if one does.
    fn forge(&self, cx: &App) -> Option<&'static dyn Connector> {
        let root = self.root.as_deref()?;
        self.roots.get(root)?.file.read(cx).forge
    }

    /// The active project's file, if it keeps one here.
    fn file(&self) -> Option<(PathBuf, PathBuf)> {
        let root = self.root.clone()?;
        let file = self.files.get(&root)?.file.clone();
        Some((root, file))
    }

    fn state_mut(&mut self) -> Option<&mut RootIssues> {
        let root = self.root.clone()?;
        self.roots.get_mut(&root)
    }

    /// Pick issue `number` of the active project. A draft with changes in it
    /// is asked about before it is dropped; one with none goes quietly.
    fn select(&mut self, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.unless_drafting(window, cx, move |view, _, cx| {
            if let Some(state) = view.state_mut() {
                state.selected = Some(number);
                state.form = None;
            }
            view.detail = true;
            cx.notify();
        });
    }

    /// Do `then`, unless a draft with changes in it is open in the active
    /// project: then ask, in a modal, whether to drop it first.
    fn unless_drafting(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let changed = self
            .state_mut()
            .and_then(|state| state.form.as_ref())
            .is_some_and(|form| form.changed(cx));
        if !changed {
            then(self, window, cx);
            return;
        }
        confirm_on(
            cx.entity(),
            Confirm {
                id: "drop-issue-draft",
                title: "Discard this draft?".into(),
                description: "What is written in the issue form has not been saved.".into(),
                act: "Discard",
                ..Default::default()
            },
            window,
            cx,
            move |view, window, cx| {
                if let Some(state) = view.state_mut() {
                    state.form = None;
                }
                then(view, window, cx)
            },
        );
    }

    /// Select issue `number` of the active project, asked from outside the
    /// mode. The project's entry is made here if its first read has not
    /// started yet, and the read only fills the file in, so a selection made
    /// before the issues arrive is the one drawn once they do. A draft is
    /// kept: the form stays in front until it is saved or cancelled.
    pub(crate) fn show_issue(&mut self, number: u64, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if let Some(state) = self.state_for(&root, cx) {
            state.selected = Some(number);
        }
        self.detail = true;
        cx.notify();
    }

    /// Find issue `number`'s address on its forge, then hand it to `then` —
    /// opening it, copying it. Asked of the forge each time rather than built
    /// here, since the forge is the one that knows where a moved repository
    /// went.
    fn with_url(
        &mut self,
        number: u64,
        then: impl FnOnce(String, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some(link) = self
            .issues_of(&root, cx)
            .and_then(|kept| kept.get(number))
            .and_then(|issue| issue.link().cloned())
        else {
            return;
        };
        let Some(forge) = self
            .forge(cx)
            .filter(|forge| forge.name() == link.connector)
        else {
            self.failed = Some((
                "Reaching the issue",
                format!(
                    "{} {} cannot be reached from this project",
                    link.connector, link.reference
                ),
            ));
            cx.notify();
            return;
        };
        cx.spawn(async move |view, cx| {
            let url = cx
                .background_executor()
                .spawn(async move { forge.issue_url_blocking(&root, &link.key) })
                .await;
            let _ = view.update(cx, |view: &mut Self, cx| match url {
                Ok(url) => then(url, cx),
                Err(why) => {
                    view.failed = Some(("Reaching the issue", why));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// What `issue` of `root` reads as, `work` being the work on it: core's
    /// one answer, drawn by every row and the detail alike. Its pull request
    /// speaks once read, which only the issue opened has it.
    fn next_of(&self, issue: &LocalIssue, work: Option<&OnIssue>) -> Next {
        // Read for the work in hand, never for one before it.
        let ask = work.and_then(|on| on.in_hand.as_ref()?.pull_request.as_ref());
        let pr = (self.pr.as_ref())
            .filter(|read| ask.is_some_and(|ask| read.stands_for(ask)))
            .map_or(PrSeen::Unread, work::PrRead::seen);
        issue.next(work, &self.live, pr, issues::now())
    }

    /// Whether what holds issue `number` of the project on screen is at work,
    /// as the tasks and sessions say now.
    fn holder_at_work(&self, number: u64, cx: &App) -> bool {
        (self.root.as_ref()).is_some_and(|root| self.held(root, number, cx).at_work().is_some())
    }

    /// Close issue `number`, or with `open` open it again, `seen` being what
    /// held it when that was drawn. Whether it is at work is read now.
    fn set_open(
        &mut self,
        number: u64,
        open: bool,
        seen: Option<onehand_core::issues::Holder>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let at_work = self.holder_at_work(number, cx);
        let change = onehand_core::issues::drive::Change::SetOpen {
            number,
            open,
            seen,
            at_work,
        };
        // Closed, its entry on the board goes to Done.
        self.change_told(change, |root| IssuesEvent::LookAtBoard { root }, window, cx);
    }
}

/// The conversation of the session holding `issue`, once it is named, or of
/// the one whose result it stands on.
fn conversation_of(issue: &LocalIssue) -> Option<String> {
    issue.current()?.conversation().map(str::to_string)
}

impl Render for IssuesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(root) = self.root.clone()
            && let Some(state) = self.state_for(&root, cx)
        {
            state.file.update(cx, |file, cx| file.load_if_stale(cx));
        }
        // Deferred: the toast layer is drawn by the window's root, which is
        // not to be updated from inside one of its children's renders.
        if let Some((what, why)) = self.failed.take() {
            window.defer(cx, move |window, cx| {
                use onehand_ui::Overlays as _;
                window.toast(onehand_ui::toast::failed(what, why), cx)
            });
        }
        let body = self.body(window, cx);
        div()
            .flex_1()
            .min_h_0()
            .v_flex()
            .relative()
            .child(measure_width(self.width.clone(), cx.entity().downgrade()))
            .child(body)
            .children(
                self.standing(cx)
                    .map(|status| status_line(status, status_ink(cx).warning)),
            )
    }
}

impl IssuesView {
    /// The standing line under the body: what a write or a lookup could not
    /// do, else what reading the active project's file could not.
    fn standing(&self, cx: &App) -> Option<String> {
        self.status.clone().or_else(|| {
            let root = self.root.as_deref()?;
            self.roots.get(root)?.file.read(cx).failed.clone()
        })
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.page.is_some() {
            return self.page_body(window, cx);
        }
        let Some(root) = self.root.clone() else {
            return hint("No project selected", cx);
        };
        if !self.files.contains_key(&root) {
            return hint("Issues are kept for the projects on this machine", cx);
        }
        let key = gpui::SharedString::from(format!(
            "{}-issues-reading-{}",
            cx.entity_id(),
            root.display()
        ));
        let reading = self.issues_of(&root, cx).is_none();
        if let Some(line) = onehand_ui::wait::hold(key, reading, cx, || hint("Reading issues…", cx))
        {
            return line;
        }
        let Some(issues) = self.issues_of(&root, cx).cloned() else {
            return hint("Reading issues…", cx);
        };

        self.tab_body(&root, &issues, window, cx)
    }

    /// The right-hand side: the form while one is open, else the selected
    /// issue, else a line saying what to do.
    fn detail(
        &mut self,
        root: &Path,
        issues: &Issues,
        nav: Option<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(state) = self.roots.get(root) else {
            return hint("Reading issues…", cx);
        };
        if let Some(form) = &state.form {
            let project = self.page.as_ref().and_then(|page| page.label_of(root));
            let templates = state.file.read(cx).templates.clone();
            // A new issue may be queued as it is made while its project has a
            // board, refused while that board cannot be read.
            let queue = (self.files.get(root))
                .and_then(|kept| (self.board_of)(&kept.file, cx))
                .map(|board| board.refused.map_or(Ok(()), Err));
            return form_view(form, project, &templates, state.writing, queue, cx);
        }
        let Some(issue) = state.selected.and_then(|n| issues.get(n)).cloned() else {
            return hint("Pick an issue, or start a new one", cx);
        };
        // Publishing is offered where it can land: a project kept in step with
        // a forge, on an issue not already there.
        let forge = state.file.read(cx).forge;
        let publish_to = forge
            .filter(|forge| onehand_core::issues::drive::publishable(issues, Some(*forge), &issue))
            .map(|forge| forge.name());
        let templates = state.file.read(cx).templates.clone();
        let publishing = state.file.read(cx).publishing == Some(issue.number());
        let body = self.parsed_body(root, &issue, cx);
        let opened = !self.pr_is_of(root, issue.number());
        let (work, pr) = self.work_on(root, issue.number(), cx);
        // Opened anew, what it stands on is read again: a turn may be
        // minutes away.
        if opened && let Some(pull) = issue.stands_on_pull() {
            let url = pull.url.clone();
            self.tell_later(window, cx, move |_| IssuesEvent::ReadPull { url });
        }
        let next = self.next_of(&issue, Some(&work));
        let work_focus = (work.in_hand.iter().chain(&work.earlier))
            .map(|worked| {
                (self.work_rows.entry(worked.task.clone()))
                    .or_insert_with(|| cx.focus_handle().tab_stop(true))
                    .clone()
            })
            .collect();
        let doing = Doing {
            work,
            work_focus,
            pr,
            publishing,
            page: self.page.is_some(),
            session: conversation_of(&issue),
            holder: issue.held().map(|hold| hold.by.clone()),
            finished: (issue.finished()).map(|f| (f.by.clone(), f.pull.clone())),
            next,
            templates,
            project: self
                .page
                .as_ref()
                .and_then(|page| page.label_of(root))
                .unwrap_or_else(|| project_name(root)),
            tab: self.issue_tab,
            nav,
            board: self.board_offer(root, issue.number(), cx),
            board_starts: self.board_starts(root, &issue, cx),
            queue: self.queue_offer(root, &issue, cx),
        };
        issue_view(root, &issue, body, publish_to, doing, window, cx)
    }

    /// The selected issue's body as parsed markdown and the files it names,
    /// parsed again only when the issue has changed since the last time.
    ///
    /// Parsed at once as written, then again with the files it names made
    /// links once a check off the UI loop has said which of them exist.
    fn parsed_body(
        &mut self,
        root: &Path,
        issue: &LocalIssue,
        cx: &mut Context<Self>,
    ) -> Option<(onehand_ui::MarkdownState, Vec<String>)> {
        if issue.body().is_empty() {
            return None;
        }
        let state = self.roots.get_mut(root)?;
        if let Some(body) = &state.body
            && body.number == issue.number()
            && body.updated == issue.updated()
        {
            return Some((body.parsed.clone(), body.files.clone()));
        }
        let parsed = onehand_ui::MarkdownState::new(issue.body(), cx);
        state.body = Some(Body {
            number: issue.number(),
            updated: issue.updated(),
            parsed: parsed.clone(),
            files: Vec::new(),
        });
        let (number, updated) = (issue.number(), issue.updated());
        let (root, text) = (root.to_path_buf(), issue.body().to_string());
        cx.spawn(async move |view, cx| {
            let (linked, files) = cx
                .background_executor()
                .spawn({
                    let root = root.clone();
                    async move {
                        let found = mentions::mentions(&text);
                        let mut files: Vec<String> = Vec::new();
                        for mention in &found {
                            if !files.contains(&mention.path) && root.join(&mention.path).is_file()
                            {
                                files.push(mention.path.clone());
                            }
                        }
                        (mentions::linked(&text, &found, &files), files)
                    }
                })
                .await;
            let _ = view.update(cx, |view: &mut Self, cx| {
                let Some(body) = view
                    .roots
                    .get_mut(&root)
                    .and_then(|state| state.body.as_mut())
                else {
                    return;
                };
                if body.number != number || body.updated != updated || files.is_empty() {
                    return;
                }
                body.files = files;
                body.parsed.set_text(&linked, cx);
                cx.notify();
            });
        })
        .detach();
        Some((parsed, Vec::new()))
    }
}

/// What a project is called where the page has not named it: its folder.
fn project_name(root: &Path) -> gpui::SharedString {
    root.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
        .into()
}
