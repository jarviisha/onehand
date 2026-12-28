//! The Tasks page: every task of the window's projects, by what each needs,
//! and one task opened in place of the cards. An entity of the window's,
//! drawn by the chat pane, so what it is narrowed to outlives its leaving
//! the screen.

use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use crate::page_parts::PageProject;
use crate::page_parts::{page_head, pair};
use crate::task::Row;
use crate::tokens::PAGE_WIDE;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, EventEmitter, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use onehand_core::issues::pulls::drive::Reads;
use onehand_core::task::{Group, Section};
use onehand_ui::Layout;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// How many rows each card of the Tasks page draws. Finished tasks are kept
/// by the hundred, and nobody reads that far down a card.
const TASKS_SHOWN: usize = 50;

mod detail;
use detail::TaskDetail;
use detail::task_detail;

/// The page that lists every task of the window's projects, by what each
/// needs: a person, its turn, its place, or nothing any more.
pub(crate) struct TasksPage {
    /// Every project in rail order.
    projects: Vec<PageProject>,
    /// The project the page is narrowed to, or `None` for all of them. Kept
    /// while the page is away, for its next showing.
    filter: Option<PathBuf>,
    /// The task shown in place of the cards, if one is opened.
    open: Option<TaskDetail>,
    /// Focused when the page shows, so Esc reaches the task detail: clicking
    /// through the cards moves no focus, and a page that held none would hear
    /// no key at all.
    focus: FocusHandle,
    /// The rows' focus, by task: a tab stop each, so the keys reach a row's
    /// actions and Enter opens it, and stay on that task as the cards move.
    rows: std::cell::RefCell<std::collections::HashMap<String, FocusHandle>>,
    /// The forges a task's pull request is read from.
    connectors: &'static [&'static dyn onehand_core::connector::Connector],
}

/// What the Tasks page asks of the window, which owns tasks' sessions,
/// retries and worktrees.
#[derive(Clone)]
pub(crate) enum TasksPageEvent {
    /// Show session `uid`, in whichever window holds it.
    ShowSession {
        uid: u64,
        window: gpui::AnyWindowHandle,
    },
    /// Resume the interrupted task `id`.
    ResumeTask(String),
    /// Let the ended task `id` go; it is kept as history.
    DismissTask(String),
    /// Run task `id` again, asking first where from.
    RetryTask(String),
    /// Run task `id` again with what Settings say now, asking first.
    RetryTaskCurrent(String),
    /// Remove task `id`'s worktree and branch after its pull request merged,
    /// asking first.
    RemoveWorktree(String),
    /// Open the pull request at this address.
    OpenPullRequest(String),
    /// Merge the pull request at `url`, of the project at `root`, asking
    /// first.
    MergePullRequest {
        root: std::path::PathBuf,
        url: String,
    },
    /// Close the pull request at `url`, of the project at `root`, without
    /// merging it, asking first.
    ClosePullRequest {
        root: std::path::PathBuf,
        url: String,
    },
    /// Stop task `id`, queued or running.
    StopTask(String),
    /// Give task `id`'s run, which ran out of time, its timeout again.
    ExtendTask(String),
    /// Show the issue a task works, `named` as its link names it.
    OpenIssue {
        issue: onehand_core::task::IssueRef,
        named: String,
    },
}

impl EventEmitter<TasksPageEvent> for TasksPage {}

/// Whether task `id`'s detail shows a way out, its pull request not read
/// yet. For a test that holds the detail to what the task is doing.
#[cfg(test)]
pub(crate) fn shows_way_out(id: &str, cx: &App) -> bool {
    crate::task::task(id, cx).is_some_and(|task| {
        detail::way_of(&task, onehand_core::task::work::PrSeen::Unread, cx).is_some()
    })
}

// The Tasks page's key: the task open in place of the cards closed, the
// cards back.
gpui::actions!(tasks_page, [CloseTaskDetail]);

impl TasksPage {
    /// What `root` is called here, or its folder's name.
    fn label_of(&self, root: &Path) -> String {
        self.projects
            .iter()
            .find(|project| project.root == root)
            .map(|project| project.label.to_string())
            .or_else(|| {
                root.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .unwrap_or_default()
    }
}

impl TasksPage {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            projects: Vec::new(),
            filter: None,
            open: None,
            focus: cx.focus_handle(),
            rows: Default::default(),
            connectors: crate::features::connectors(),
        }
    }

    /// Come on screen over `projects`, narrowed to `filter` if one is asked
    /// for, else to what was left narrowed last time, so long as it is one of
    /// them; the cards, not a task.
    pub(crate) fn show(
        &mut self,
        projects: Vec<PageProject>,
        filter: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A filter asked for (a project's page's line) wins; else the one left
        // when the page was last shown is kept.
        self.filter = filter
            .or_else(|| self.filter.take())
            .filter(|only| projects.iter().any(|project| &project.root == only));
        self.projects = projects;
        self.open = None;
        self.focus.clone().focus(window, cx);
        cx.notify();
    }

    /// The window's projects changed: a filter on one gone lets go.
    pub(crate) fn set_projects(&mut self, projects: Vec<PageProject>, cx: &mut Context<Self>) {
        if let Some(only) = &self.filter
            && !projects.iter().any(|project| &project.root == only)
        {
            self.filter = None;
        }
        let came = |project: &PageProject| !self.projects.iter().any(|p| p.root == project.root);
        if projects.iter().any(came) {
            cx.defer(crate::pulls::look);
        }
        self.projects = projects;
        cx.notify();
    }

    /// Task `id`'s row's focus, made the first time the row is drawn.
    // ponytail: kept for every task the page has drawn, a few hundred at
    // most; let go of with the page. A detail's fold rows keep theirs in the
    // detail.
    fn row_focus(&self, id: &str, cx: &mut App) -> FocusHandle {
        self.rows
            .borrow_mut()
            .entry(id.to_string())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// Open task `id` from its row. The keyboard goes to the page first: the
    /// row that may hold it leaves the frame with the cards.
    fn open_from_row(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.clone().focus(window, cx);
        self.open_task(Some(id), cx);
    }

    /// Close the task's detail. The keyboard goes to the page first: the
    /// detail's fold row that may hold it leaves the frame with the detail.
    fn close_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.clone().focus(window, cx);
        self.open_task(None, cx);
    }

    fn filter_tasks(&mut self, only: Option<PathBuf>, cx: &mut Context<Self>) {
        self.filter = only;
        cx.notify();
    }

    /// The Tasks page. Rows are read per frame: a task moving
    /// already refreshes every window.
    fn page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let page = self;
        let roots: Vec<PathBuf> = match &page.filter {
            Some(only) => vec![only.clone()],
            None => page.projects.iter().map(|p| p.root.clone()).collect(),
        };
        // The rows come in group order, so waiting ones lead ended ones.
        let (mut needs_attention, mut running, mut queued, mut finished) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut to_review = Vec::new();
        for row in crate::task::rows(&roots, cx) {
            match row.section() {
                Section::NeedsAttention => needs_attention.push(row),
                Section::ToReview => to_review.push(row),
                Section::Running => running.push(row),
                Section::Queued => queued.push(row),
                Section::Finished => finished.push(row),
            }
        }
        let removed = crate::task::removed(&roots, cx);
        // An opened task is read per frame too; one let go meanwhile leaves
        // the cards on screen.
        let opened = page.open.as_ref().and_then(|detail| {
            let row = [&needs_attention, &to_review, &running, &queued, &finished]
                .into_iter()
                .flatten()
                .find(|row| row.id == detail.id)?;
            Some((detail, crate::task::task(&detail.id, cx)?, row))
        });
        if let Some((detail, task, row)) = opened {
            let body = task_detail(detail, &task, row, page, cx);
            return self.tasks_frame(Vec::new(), column(body, crate::tokens::PAGE_PROSE), cx);
        }
        // No task at all: one line for the page, not one per empty box. A
        // removed task's line keeps the boxes, Finished saying it.
        let none = [&needs_attention, &to_review, &running, &queued, &finished]
            .iter()
            .all(|rows| rows.is_empty())
            && removed == 0;

        let this = cx.entity();
        let filter = crate::page_parts::project_filter(
            "tasks-filter",
            page.filter
                .as_deref()
                .map(|root| page.label_of(root).into()),
            page.projects
                .iter()
                .map(|project| (project.label.clone(), project.root.clone())),
            page.filter.clone(),
            onehand_ui::ControlSize::Short,
            move |only, cx| {
                this.update(cx, |page: &mut Self, cx| page.filter_tasks(only, cx));
            },
            cx,
        );

        // The head names the page and holds no action, the page having none;
        // then the filter at the row's end, the two kept over the cards,
        // which hold the counts. The cards two by two while the column holds
        // two.
        let top = vec![
            page_head(
                "Tasks",
                Some(
                    "Agent work started by hand, by a schedule or from an issue".into_any_element(),
                ),
                Vec::new(),
                cx,
            )
            .into_any_element(),
            div()
                .h_flex()
                .justify_end()
                .child(filter)
                .into_any_element(),
        ];
        if none {
            let line = match page.filter {
                Some(_) => "No tasks match",
                None => "No tasks yet",
            };
            return self.tasks_frame(top, onehand_ui::hint(line, cx), cx);
        }
        // Each card says what it holds when it holds nothing, and how many it
        // left out when the cap bites.
        let card = |title: &'static str,
                    key: &'static str,
                    rows: Vec<Row>,
                    empty: Option<&str>,
                    cx: &mut Context<Self>| {
            let (count, hidden) = (rows.len(), rows.len().saturating_sub(TASKS_SHOWN));
            let drawn: Vec<gpui::AnyElement> = rows
                .into_iter()
                .take(TASKS_SHOWN)
                .enumerate()
                .map(|(i, row)| {
                    let focus = page.row_focus(&row.id, cx);
                    task_row((key, i), row, &focus, page, cx)
                })
                .collect();
            onehand_ui::list_box(title)
                .count(count)
                .rows(drawn)
                .when_some(empty, |card, empty| card.empty(empty.to_string()))
                .cut(onehand_ui::Cut::more(hidden))
        };
        let attention = card(
            Section::NeedsAttention.heading(),
            "tasks-attention",
            needs_attention,
            Some("Nothing needs you"),
            cx,
        );
        let reads = crate::pulls::reads(&roots, cx);
        let waiting = onehand_ui::wait::hold(
            SharedString::from(format!("{}-pulls-reading", cx.entity_id())),
            to_review.is_empty() && reads.reading,
            cx,
            || onehand_ui::waiting_line("Reading the pull requests…", cx).into_any_element(),
        );
        // Rows already read keep their place, and a note under them says more
        // may come: a wait of its own, so the last read to land under the
        // line above never starts it.
        let more = onehand_ui::wait::waiting(
            SharedString::from(format!("{}-more-pulls-reading", cx.entity_id())),
            !to_review.is_empty() && reads.reading,
            cx,
        ) && !to_review.is_empty()
            && waiting.is_none();
        let to_review = card(
            Section::ToReview.heading(),
            "tasks-to-review",
            to_review,
            nothing_to_review(reads),
            cx,
        )
        .when(more, |card| card.note("Reading more pull requests…"))
        .when_some(waiting, |card, waiting| card.waiting(waiting));
        let to_review = (not_read(reads).into_iter()).fold(to_review, |card, why| card.failed(why));
        let running = card(
            Section::Running.heading(),
            "tasks-running",
            running,
            Some("Nothing is running"),
            cx,
        );
        let queued = card(
            Section::Queued.heading(),
            "tasks-queued",
            queued,
            Some("Nothing is queued"),
            cx,
        );
        let finished = card(
            Section::Finished.heading(),
            "tasks-finished",
            finished,
            Some("Nothing has finished yet"),
            cx,
        )
        .when(removed > 0, |card| {
            card.note(match removed {
                1 => "1 older task was removed".to_string(),
                n => format!("{n} older tasks were removed"),
            })
        });

        let body = vec![
            pair(attention, to_review).into_any_element(),
            pair(running, queued).into_any_element(),
            finished.into_any_element(),
        ];
        self.tasks_frame(top, column(body, PAGE_WIDE), cx)
    }

    /// The page around `body`: `top` kept in place when there is one, then
    /// what fills the rest.
    fn tasks_frame(
        &self,
        top: Vec<gpui::AnyElement>,
        body: gpui::AnyElement,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .key_context("TasksPage")
            .track_focus(&self.focus)
            .on_action(
                cx.listener(|page: &mut Self, _: &CloseTaskDetail, window, cx| {
                    page.close_detail(window, cx);
                }),
            )
            .size_full()
            .v_flex()
            .when(!top.is_empty(), |page| {
                page.child(crate::page_parts::page_top(Some(PAGE_WIDE), top))
            })
            .child(body)
            .into_any_element()
    }
}

/// One scrolled column `width` wide, holding `body`.
fn column(body: Vec<gpui::AnyElement>, width: gpui::Rems) -> gpui::AnyElement {
    div()
        .id("tasks-page")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px_8()
        .py_6()
        .child(
            div().h_flex().w_full().justify_center().child(
                div()
                    .v_flex()
                    .gap_6()
                    .w_full()
                    .max_w(width)
                    .text_size(crate::tokens::CHROME_TEXT)
                    .children(body),
            ),
        )
        .into_any_element()
}

impl Render for TasksPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.read_pr(cx);
        self.page(cx)
    }
}

/// The muted line under a task's title: its workflow, where it is or how it
/// ended, and its project.
fn row_said(row: &Row, page: &TasksPage) -> String {
    [
        row.name.clone(),
        row.at.clone(),
        page.label_of(&row.project),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

/// One task: its title, then its workflow, where it is and its project,
/// then what can be done with it from here, in its ⋯ and on a right-click.
/// A row needing attention also keeps those actions drawn as buttons.
/// Pressing the text opens the task; the row is a tab stop, its actions
/// shown while the keyboard holds it, and Enter or Space opens it too.
fn task_row(
    key: (&'static str, usize),
    row: Row,
    focus: &FocusHandle,
    page: &TasksPage,
    cx: &mut Context<TasksPage>,
) -> gpui::AnyElement {
    let said = row_said(&row, page);
    let (name, i) = key;
    // A row needing attention, or a review, keeps its next action drawn: that
    // attention is earned. Every other row shows its actions while it is pointed at.
    let earned = matches!(row.section(), Section::NeedsAttention | Section::ToReview);
    let acts: Rc<[onehand_ui::RowAct]> = task_acts(&row, false)
        .into_iter()
        .map(|act| act.row_act(&row, cx).answer(earned))
        .collect();
    let id = row.id.clone();
    let open: onehand_ui::Press = Rc::new(cx.listener(
        move |page: &mut TasksPage, _: &gpui::ClickEvent, window, cx| {
            page.open_from_row(id.clone(), window, cx)
        },
    ));
    onehand_ui::named_row(format!("{name}-task-{i}"), focus, row.title)
        .line(said)
        .opens(open)
        .acts("Task actions", acts)
        .into_any_element()
}

/// A press, shared by a button and a menu row that do the same thing.
pub(super) type Press = Rc<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>;

/// What can be done with a task from where it is listed.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum TaskAct {
    OpenPullRequest,
    MergePullRequest,
    ClosePullRequest,
    Extend,
    OpenSession,
    Stop,
    Resume,
    Retry,
    Dismiss,
}

impl TaskAct {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::OpenPullRequest => "Open pull request",
            Self::MergePullRequest => "Merge…",
            Self::ClosePullRequest => "Close pull request…",
            Self::Extend => "Extend",
            Self::OpenSession => "Open session",
            Self::Stop => "Stop",
            Self::Resume => "Resume",
            Self::Retry => "Retry…",
            Self::Dismiss => "Dismiss",
        }
    }

    fn tooltip(self) -> Option<&'static str> {
        match self {
            Self::Resume => Some("Carry on from that step in a new session"),
            Self::Retry => Some("Run it again in a new run"),
            Self::Dismiss => Some("Let this task go; it is kept as history and its work stays"),
            Self::Extend => Some("Give it its timeout again and carry on in the same session"),
            Self::MergePullRequest => Some("Merge its pull request on the forge"),
            Self::OpenPullRequest | Self::ClosePullRequest | Self::OpenSession | Self::Stop => None,
        }
    }

    /// What it asks of the window about the task `row`: none for *Open
    /// session* on a task with no session, nor for what is done with
    /// a pull request on one with none to review.
    pub(crate) fn event(self, row: &Row) -> Option<TasksPageEvent> {
        let id = row.id.clone();
        Some(match self {
            Self::OpenSession => {
                let (uid, window) = row.session?;
                TasksPageEvent::ShowSession { uid, window }
            }
            Self::OpenPullRequest => TasksPageEvent::OpenPullRequest(row.to_review.clone()?),
            Self::MergePullRequest => TasksPageEvent::MergePullRequest {
                root: row.project.clone(),
                url: row.to_review.clone()?,
            },
            Self::ClosePullRequest => TasksPageEvent::ClosePullRequest {
                root: row.project.clone(),
                url: row.to_review.clone()?,
            },
            Self::Stop => TasksPageEvent::StopTask(id),
            Self::Extend => TasksPageEvent::ExtendTask(id),
            Self::Resume => TasksPageEvent::ResumeTask(id),
            Self::Retry => TasksPageEvent::RetryTask(id),
            Self::Dismiss => TasksPageEvent::DismissTask(id),
        })
    }

    /// What a press of it does, for a button or a menu row alike.
    pub(super) fn press(self, row: &Row, cx: &Context<TasksPage>) -> Press {
        let (event, page) = (self.event(row), cx.entity().downgrade());
        Rc::new(move |_, _, cx| {
            if let Some(event) = event.clone() {
                let _ = page.update(cx, |_, cx| cx.emit(event));
            }
        })
    }

    /// This act as a row offers it: in its `⋯` and, where the row waits on
    /// the person, as a button, which says what it does and why a blocked
    /// Resume refuses, as [`Self::button`] does.
    fn row_act(self, row: &Row, cx: &Context<TasksPage>) -> onehand_ui::RowAct {
        let refused = match self == Self::Resume {
            true => crate::task::task(&row.id, cx)
                .and_then(|task| crate::task::resume_refused(&task, cx)),
            false => None,
        };
        onehand_ui::RowAct::new(self.label(), self.press(row, cx))
            .tip(self.tooltip())
            .refuses(refused)
            .loading(self == Self::Stop && row.stopping)
    }

    /// The act as a quiet button keyed by `key`.
    pub(super) fn button(
        self,
        key: &str,
        row: &Row,
        cx: &Context<TasksPage>,
    ) -> onehand_ui::Action {
        let press = self.press(row, cx);
        let button = crate::controls::action(SharedString::from(format!("{key}-{}", self.label())))
            .short()
            .label(self.label())
            .loading(self == Self::Stop && row.stopping);
        let button = match self.tooltip() {
            Some(tip) => button.tooltip(tip),
            None => button,
        };
        // A Resume the preflight finds blocked refuses, saying why. Asked
        // here, where a Resume is drawn, not for every row listed.
        let button = match self == Self::Resume {
            true => button.refuses(
                crate::task::task(&row.id, cx)
                    .and_then(|task| crate::task::resume_refused(&task, cx)),
            ),
            false => button,
        };
        button.on_click(move |event, window, cx| press(event, window, cx))
    }
}

/// What *To review* says with nothing in it: nothing at all while a read is on
/// its way, or where one that never came leaves it unknown, which [`not_read`]
/// says instead.
fn nothing_to_review(reads: Reads) -> Option<&'static str> {
    match reads {
        Reads { reading: true, .. } | Reads { projects: 1.., .. } | Reads { never: 1.., .. } => {
            None
        }
        Reads { stale: 1.., .. } => Some("Nothing to review as last read"),
        Reads { .. } => Some("Nothing to review"),
    }
}

/// What could not be read of what *To review* lists, a line for each kind.
fn not_read(reads: Reads) -> Vec<String> {
    let said = |many: usize, one: &str, more: &str| match many {
        0 => None,
        1 => Some(one.to_string()),
        many => Some(format!("{many} {more}")),
    };
    [
        said(
            reads.projects,
            "The issues of 1 project could not be read",
            "projects\u{2019} issues could not be read",
        ),
        said(
            reads.never,
            "1 pull request could not be read",
            "pull requests could not be read",
        ),
        said(
            reads.stale,
            "1 pull request could not be read again and stands as last read",
            "pull requests could not be read again and stand as last read",
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// What can be done with the task `row` from here, most fitting first. A
/// finished task offers only its pull request to review on a row, and *Retry* in its detail when
/// `retry_finished`.
pub(crate) fn task_acts(row: &Row, retry_finished: bool) -> Vec<TaskAct> {
    let mut acts = Vec::new();
    match row.group {
        Group::Waiting | Group::Running | Group::Queued => {
            if row.extendable {
                acts.push(TaskAct::Extend);
            }
            if row.session.is_some() {
                acts.push(TaskAct::OpenSession);
            }
            if row.stoppable {
                acts.push(TaskAct::Stop);
            }
        }
        Group::Ended => {
            if row.resumable {
                acts.push(TaskAct::Resume);
            }
            acts.push(TaskAct::Retry);
            acts.push(TaskAct::Dismiss);
        }
        Group::Finished => {
            // Its detail's way out opens it already.
            if row.to_review.is_some() && !retry_finished {
                acts.push(TaskAct::OpenPullRequest);
                acts.push(TaskAct::MergePullRequest);
                acts.push(TaskAct::ClosePullRequest);
            }
            if retry_finished {
                acts.push(TaskAct::Retry);
            }
        }
    }
    acts
}

/// *Open session* on the session `row` runs in, if it has one.
pub(super) fn open_session(
    id: &str,
    row: &Row,
    cx: &mut Context<TasksPage>,
) -> Option<onehand_ui::Action> {
    row.session?;
    Some(TaskAct::OpenSession.button(id, row, cx).quiet(cx))
}

/// A press that announces `event` about task `id`.
pub(super) fn emit(
    id: &str,
    cx: &Context<TasksPage>,
    event: fn(String) -> TasksPageEvent,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + use<> {
    let (id, page) = (id.to_string(), cx.entity().downgrade());
    move |_, _, cx| {
        let _ = page.update(cx, |_, cx| cx.emit(event(id.clone())));
    }
}
