//! A project's board: its Backlog, the board's own columns and what is
//! done, side by side, scrolling sideways when they do
//! not fit, each column scrolling its own rows. What stands in each column is `onehand_core::board`'s to say;
//! this draws it and carries the person's moves to the boards' drive. An entity of the window's, drawn by the chat pane as the Tasks
//! page is.

use crate::controls::Short as _;
use crate::page_parts::{page_head, page_top};
use crate::state::Shared;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, EventEmitter, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    Render, ScrollHandle, StatefulInteractiveElement, Styled, Subscription, Window, div,
};
use onehand_core::project::ProjectId;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::Refuses as _;
use std::collections::HashMap;
use std::path::PathBuf;

mod add;
mod column;
mod entries;
mod rows;

use column::ColumnKey;
#[cfg(test)]
use entries::press;
#[cfg(test)]
use rows::{task_line, task_offers};

/// The page of one project's board.
pub(crate) struct BoardPage {
    /// The project whose board it shows; none before it is first shown.
    project: Option<ProjectId>,
    /// The project's issues, as every view of them holds them, so the rows'
    /// titles and *Add issue…*'s picks follow an issue an agent writes as
    /// it lands; with the file they are kept in.
    issues: Option<(PathBuf, onehand_issues::Held)>,
    _issues_seen: Option<Subscription>,
    /// One tab stop per row drawn, so the keyboard reaches each row's `⋯`.
    rows: HashMap<RowKey, FocusHandle>,
    /// Where the columns stand scrolled sideways.
    across: ScrollHandle,
    /// Where each column's rows stand scrolled, by the column's key.
    down: HashMap<ColumnKey, ScrollHandle>,
    /// Focused when the page shows, so its keys have somewhere to land.
    focus: FocusHandle,
    /// Where an issue dragged over the board was last, against the
    /// columns' scroller's left and right: what scrolls it while the issue
    /// is held near an edge.
    dragged_at: Option<(gpui::Pixels, gpui::Pixels, gpui::Pixels)>,
    /// The ticks scrolling the board while an issue is held near its edge.
    scrolling: Option<gpui::Task<()>>,
}

/// Which row a focus handle is kept for.
#[derive(Clone, PartialEq, Eq, Hash)]
enum RowKey {
    /// An issue no task works, by its number.
    Issue(u64),
    Task(String),
}

/// What the board page asks of the window.
pub(crate) enum BoardPageEvent {
    /// Show task `id` in full, on the Tasks page.
    OpenTask(String),
    /// Show issue `number` of the board's project.
    OpenIssue(u64),
    /// Do to a task what the Tasks page would.
    Task(crate::tasks_page::TasksPageEvent),
    /// Open the settings of the project at this folder, where its board is
    /// bound.
    ProjectSettings(PathBuf),
    /// Open the workflow of id `workflow`, a column's, on the Workflows page.
    EditWorkflow { workflow: String },
    /// Open the column dialog on the board's column of id `column`.
    EditColumn { column: String },
}

impl EventEmitter<BoardPageEvent> for BoardPage {}

impl BoardPage {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            project: None,
            issues: None,
            _issues_seen: None,
            rows: HashMap::new(),
            across: ScrollHandle::new(),
            down: HashMap::new(),
            focus: cx.focus_handle(),
            dragged_at: None,
            scrolling: None,
        }
    }

    /// Scroll the board a step toward the edge the dragged issue is held
    /// near: whether it moved, none away from the edges or at the end.
    fn scroll_dragged(&mut self, window: &Window) -> bool {
        let Some((x, left, right)) = self.dragged_at else {
            return false;
        };
        let rem = window.rem_size();
        let edge_step = (
            column::DRAG_EDGE.to_pixels(rem),
            column::DRAG_STEP.to_pixels(rem),
        );
        let mut at = self.across.offset();
        let most = self.across.max_offset().x;
        let Some(to) = column::dragged_to(x, (left, right), (at.x, most), edge_step) else {
            return false;
        };
        at.x = to;
        self.across.set_offset(at);
        true
    }

    /// Keep scrolling while the issue is held near an edge, a step a tick,
    /// until it leaves the edge, the board's end is reached or the drag
    /// ends.
    fn keep_scrolling(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scrolling.is_some() {
            return;
        }
        self.scrolling = Some(cx.spawn_in(window, async move |page, cx| {
            loop {
                cx.background_executor().timer(column::DRAG_TICK).await;
                let going = page.update_in(cx, |page, window, cx| {
                    let going = cx.has_active_drag() && page.scroll_dragged(window);
                    if going {
                        cx.notify();
                    } else {
                        page.scrolling = None;
                        page.dragged_at = None;
                    }
                    going
                });
                if !matches!(going, Ok(true)) {
                    break;
                }
            }
        }));
    }

    /// The project whose board it shows.
    pub(crate) fn project(&self) -> Option<&ProjectId> {
        self.project.as_ref()
    }

    /// Come on screen on `project`'s board.
    pub(crate) fn show(&mut self, project: ProjectId, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.as_ref() != Some(&project) {
            self.rows.clear();
            self.down.clear();
            self.across = ScrollHandle::new();
        }
        let local = (Shared::global(cx).projects.get(&project))
            .and_then(|p| onehand_core::board::local(p).ok());
        match local {
            Some((root, file)) => {
                if self.issues.as_ref().is_none_or(|(at, _)| *at != file) {
                    let held = onehand_issues::Held::new(
                        &root,
                        file.clone(),
                        crate::features::connectors(),
                        cx,
                    );
                    self._issues_seen = Some(held.observe(|_: &mut Self, cx| cx.notify(), cx));
                    self.issues = Some((file, held));
                }
            }
            None => {
                self.issues = None;
                self._issues_seen = None;
            }
        }
        self.project = Some(project);
        self.focus.clone().focus(window, cx);
        cx.notify();
    }

    /// How far the columns can scroll sideways, as last drawn.
    #[cfg(test)]
    pub(crate) fn across_max(&self) -> gpui::Pixels {
        self.across.max_offset().x
    }

    fn handle(&mut self, key: RowKey, cx: &mut Context<Self>) -> FocusHandle {
        // ponytail: kept for every row the page has drawn on this project, a
        // few hundred at most; let go of when another project is shown.
        self.rows
            .entry(key)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// Where the rows of the column `key` stand scrolled.
    fn column_scroll(&mut self, key: &ColumnKey) -> ScrollHandle {
        self.down.entry(key.clone()).or_default().clone()
    }

    /// The page, read per frame: a task moving already redraws every window,
    /// and a write to the issues wakes it through the file it holds.
    fn page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        // Asked on every path the page is drawn by, so a reading line that
        // showed is known to have ended when the page shows something else.
        const READING: &str = "board-issues-reading";
        let reading_key = gpui::SharedString::from(format!("{}-{READING}", cx.entity_id()));
        let not_reading = |cx: &App| {
            onehand_ui::wait::waiting(reading_key.clone(), false, cx);
        };
        let Some(id) = self.project.clone() else {
            not_reading(cx);
            return self.frame(
                head("Board", String::new(), Vec::new(), cx),
                onehand_ui::hint("No board shown", cx),
            );
        };
        let Some(project) = Shared::global(cx).projects.get(&id).cloned() else {
            not_reading(cx);
            return self.frame(
                head("Board", String::new(), Vec::new(), cx),
                onehand_ui::hint("This project is no longer kept", cx),
            );
        };
        let boards = &Shared::global(cx).boards;
        let Some(board) = boards.board(&id).cloned() else {
            let head = head("Board", project.name.clone(), Vec::new(), cx);
            let Some(why) = boards.unreadable(&id).map(str::to_string) else {
                not_reading(cx);
                return self.frame(head, onehand_ui::hint("This project has no board", cx));
            };
            let body = refusal(
                format!("This board cannot be read: {why}"),
                project.path.clone(),
                cx.entity().downgrade(),
                cx,
            );
            not_reading(cx);
            return self.frame(head, body);
        };
        let line = format!("{} · team of {}", project.name, board.team);
        let acts = resume_all(&id, cx)
            .into_iter()
            .chain([edit_columns(project.path.clone(), cx)])
            .collect();
        let head = head("Board", line, acts, cx);
        if let Err(why) = onehand_core::board::local(&project) {
            let body = refusal(why, project.path.clone(), cx.entity().downgrade(), cx);
            not_reading(cx);
            return self.frame(head, body);
        }
        let columns = self.columns(&id, &board, cx);
        // Sideways alone: gpui turns a plain wheel into sideways travel only
        // on a box that scrolls on x and not y, so the gaps and the heads
        // move the board while each column moves its own rows. The scroller
        // is the row of columns itself: a row nested inside it is only as
        // wide as the scroller, so the columns past its edge would overflow
        // that row and leave the scroller nothing to scroll.
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("board-columns")
                    .debug_selector(|| "board-columns".into())
                    .size_full()
                    .h_flex()
                    .items_start()
                    .gap_6()
                    .overflow_x_scroll()
                    .track_scroll(&self.across)
                    // An issue dragged near an edge scrolls the board that way,
                    // so a column past it can be reached without letting go.
                    .on_drag_move::<entries::EntryDrag>(cx.listener(
                        |page, event: &gpui::DragMoveEvent<entries::EntryDrag>, window, cx| {
                            // Heard wherever the pointer is: off the board, over
                            // the rail or a dock, it scrolls nothing.
                            if !event.bounds.contains(&event.event.position) {
                                page.dragged_at = None;
                                return;
                            }
                            let (left, right) = (event.bounds.left(), event.bounds.right());
                            page.dragged_at = Some((event.event.position.x, left, right));
                            // Once scrolling, the ticks alone step it, so its
                            // speed is not how much the pointer moves.
                            if page.scrolling.is_none() && page.scroll_dragged(window) {
                                cx.notify();
                                page.keep_scrolling(window, cx);
                            }
                        },
                    ))
                    .px_8()
                    .py_6()
                    .text_size(crate::tokens::CHROME_TEXT)
                    .children(columns),
            )
            .child(onehand_ui::scrollbar_horizontal(&self.across).id("board-columns-bar"));
        // How the read of the issues stands, said once along the page's foot
        // while it is not done: the rows wait on it for their titles.
        let read = self.issues.as_ref().and_then(|(_, held)| {
            let kept = held.kept(cx);
            // Core's reason names the file and says it could not be read.
            match (&kept.failed, &kept.issues) {
                (Some(why), _) => Some((
                    why.clone(),
                    crate::theme::status_ink(cx).danger,
                    "board-issues-failed",
                )),
                (None, None) => Some((
                    "Reading the issues…".to_string(),
                    cx.palette().muted_foreground,
                    READING,
                )),
                (None, Some(_)) => None,
            }
        });
        // A read that ends at once never says it is reading: the line keeps
        // its place unseen until it is due, and once shown stands its least.
        let shows =
            onehand_ui::wait::waiting(reading_key, matches!(read, Some((_, _, READING))), cx);
        let read = match read {
            None if shows => Some((
                "Reading the issues…".to_string(),
                cx.palette().muted_foreground,
                READING,
            )),
            read => read,
        };
        let body = div()
            .flex_1()
            .min_h_0()
            .v_flex()
            .child(body)
            .children(read.map(|(said, ink, selector)| {
                div()
                    .when(selector == READING && !shows, |line| line.invisible())
                    .debug_selector(|| selector.into())
                    // The page's own inset, so it starts under the columns.
                    .px_8()
                    .pt_1()
                    .pb_3()
                    .text_xs()
                    .text_color(ink)
                    .child(said)
            }))
            .into_any_element();
        self.frame(head, body)
    }

    /// The page around `body`: its head kept in place over it.
    fn frame(&self, head: gpui::AnyElement, body: gpui::AnyElement) -> gpui::AnyElement {
        div()
            .key_context("BoardPage")
            .track_focus(&self.focus)
            .size_full()
            .v_flex()
            .child(page_top(None, [head]))
            .child(body)
            .into_any_element()
    }
}

impl Render for BoardPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.page(cx)
    }
}

/// The page's head: its name over the project and its team, and `acts` at
/// its end.
fn head(
    title: &'static str,
    line: String,
    acts: Vec<gpui::AnyElement>,
    cx: &App,
) -> gpui::AnyElement {
    let line = (!line.is_empty()).then(|| line.into_any_element());
    page_head(title, line, acts, cx).into_any_element()
}

/// *Resume all*, while board `id` has tasks cut off: each resumed, oldest
/// first, as places on its team free. Refused once every one waits for its
/// place.
fn resume_all(id: &ProjectId, cx: &Context<BoardPage>) -> Option<gpui::AnyElement> {
    let cut_off = crate::board::cut_off_tasks(id, cx);
    if cut_off.is_empty() {
        return None;
    }
    let queued: Vec<&str> = Shared::global(cx).boards.resuming(id).collect();
    let waiting = cut_off
        .iter()
        .all(|(_, task)| queued.contains(&task.as_str()));
    let id = id.clone();
    let tasks = match cut_off.len() {
        1 => "the task cut off".to_string(),
        n => format!("the {n} tasks cut off, oldest first,"),
    };
    Some(
        crate::controls::action("board-resume-all")
            .short()
            .secondary()
            .label("Resume all")
            .tooltip(format!("Resume {tasks} as places on the team free"))
            .refuses(waiting.then_some("Each waits for a place on the team"))
            .on_click(cx.listener(move |_, _, _, cx| crate::board::resume_all(&id, cx)))
            .into_any_element(),
    )
}

/// Why the board cannot run, in place of its columns, with the way to the
/// settings that bind it.
fn refusal(
    why: String,
    root: PathBuf,
    page: gpui::WeakEntity<BoardPage>,
    cx: &App,
) -> gpui::AnyElement {
    div()
        .flex_1()
        .v_flex()
        .items_center()
        .justify_center()
        .gap_3()
        .text_size(crate::tokens::CHROME_TEXT)
        .child(div().text_color(cx.palette().muted_foreground).child(why))
        .child(
            crate::controls::action("board-project-settings")
                .short()
                .secondary()
                .label("Project settings…")
                .on_click(move |_, _, cx| {
                    let root = root.clone();
                    let _ = page.update(cx, |_, cx| cx.emit(BoardPageEvent::ProjectSettings(root)));
                }),
        )
        .into_any_element()
}

/// *Edit columns*, opening the settings of the project at `root`, where its
/// board's columns are defined.
fn edit_columns(root: PathBuf, cx: &Context<BoardPage>) -> gpui::AnyElement {
    crate::controls::action("board-edit-columns")
        .short()
        .secondary()
        .label("Edit columns")
        .on_click(
            cx.listener(move |_, _, _, cx| cx.emit(BoardPageEvent::ProjectSettings(root.clone()))),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests;
