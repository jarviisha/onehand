//! A board's rows: an issue's, a task's, and the row both are drawn in,
//! with what a task's row offers.

use super::{BoardPage, BoardPageEvent, RowKey};
use crate::task::Row;
use gpui::prelude::FluentBuilder as _;
use gpui::{Context, IntoElement, SharedString};
use onehand_core::task::Section;
use onehand_ui::{LineInk, NamedRow, RowAct};
use std::rc::Rc;

impl BoardPage {
    /// A row of an issue no task works: its title over `line`, its acts in
    /// its `⋯` and on a right-click, the one it waits on drawn beside them.
    pub(super) fn issue_row(
        &mut self,
        number: u64,
        title: String,
        line: (String, LineInk),
        acts: Rc<[RowAct]>,
        drags: impl FnOnce(NamedRow) -> NamedRow,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        self.row(RowKey::Issue(number), title, line, acts, None, drags, cx)
    }

    /// A row of a task: its title over `line`, else what it waits on as the
    /// Tasks page sorts it and its detail says it. Pressed, it opens the
    /// task; its `⋯` and right-click offer the Tasks page's acts, then
    /// `more`.
    pub(super) fn task_row(
        &mut self,
        row: Row,
        line: Option<(String, LineInk)>,
        more: Vec<RowAct>,
        drags: impl FnOnce(NamedRow) -> NamedRow,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (said, ink) = match line {
            Some(line) => line,
            None => {
                let ink = match row.group.section() == Section::NeedsAttention {
                    true => LineInk::Warning,
                    false => LineInk::Facts,
                };
                (task_line(&row, ""), ink)
            }
        };
        let open = open_task(&row.id, cx);
        let page = cx.entity().downgrade();
        let acts: Rc<[RowAct]> = task_offers(&row)
            .into_iter()
            .map(|act| match act {
                None => RowAct::new("Show task", open.clone()),
                Some(act) => {
                    let (event, page) = (act.event(&row), page.clone());
                    let press: onehand_ui::Press = Rc::new(move |_, _, cx| {
                        if let Some(event) = event.clone() {
                            let _ = page.update(cx, |_, cx| cx.emit(BoardPageEvent::Task(event)));
                        }
                    });
                    RowAct::new(act.label(), press)
                }
            })
            .chain(more)
            .collect();
        let key = RowKey::Task(row.id.clone());
        self.row(key, row.title, (said, ink), acts, Some(open), drags, cx)
    }

    /// A row in a column: `title` over `line`, a tab stop whose `⋯` and
    /// right-click offer `acts`, the one it waits on drawn beside them;
    /// pressing its text runs `open` if it has one. `drags` adds what the row
    /// does under a drag.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        key: RowKey,
        title: String,
        (line, ink): (String, LineInk),
        acts: Rc<[RowAct]>,
        open: Option<onehand_ui::Press>,
        drags: impl FnOnce(NamedRow) -> NamedRow,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let focus = self.handle(key.clone(), cx);
        let (name, what) = match &key {
            RowKey::Issue(n) => (format!("board-issue-{n}"), "Issue actions"),
            RowKey::Task(id) => (format!("board-task-{id}"), "Task actions"),
        };
        onehand_ui::named_row(name, &focus, title)
            .line_in(line, ink)
            .when_some(open, |row, open| row.opens(open))
            .acts(what, acts)
            .map(drags)
            .into_any_element()
    }
}

/// The line under a board task's title: needing attention, running or
/// queued as the Tasks page sorts it, then what it waits on a person for or
/// why it ended, or else the step it is at when that is not `column`. One
/// waiting for room says only that, which *Running* would contradict.
pub(super) fn task_line(row: &Row, column: &str) -> String {
    if row.waits_for_room {
        return row.at.clone();
    }
    let word = match row.group.section() {
        Section::Finished | Section::ToReview => None,
        section @ (Section::NeedsAttention | Section::Running | Section::Queued) => {
            Some(section.heading())
        }
    };
    let at = match &row.waits {
        Some(waits) => Some(waits.as_str()),
        None => (row.at != column).then_some(row.at.as_str()),
    };
    word.into_iter()
        .chain(at)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// What a board task's row offers: the task itself (`None`), then what the
/// Tasks page's row offers it.
pub(super) fn task_offers(row: &Row) -> Vec<Option<crate::tasks_page::TaskAct>> {
    use crate::tasks_page::TaskAct;
    // A task the board holds is let go of from the board, never dismissed.
    let kept = |act: &TaskAct| match act {
        TaskAct::Dismiss => false,
        TaskAct::Extend
        | TaskAct::OpenSession
        | TaskAct::Stop
        | TaskAct::Resume
        | TaskAct::OpenPullRequest
        | TaskAct::MergePullRequest
        | TaskAct::ClosePullRequest
        | TaskAct::Retry => true,
    };
    std::iter::once(None)
        .chain(
            crate::tasks_page::task_acts(row, false)
                .into_iter()
                .filter(kept)
                .map(Some),
        )
        .collect()
}

/// A press that opens task `id`.
pub(super) fn open_task(id: &str, cx: &Context<BoardPage>) -> onehand_ui::Press {
    let (id, page) = (id.to_string(), cx.entity().downgrade());
    Rc::new(move |_, _, cx| {
        let _ = page.update(cx, |_, cx| cx.emit(BoardPageEvent::OpenTask(id.clone())));
    })
}

/// The group a row of `key` is drawn as, which what shows on its hover and
/// under a drag keys on.
pub(super) fn row_group(key: &RowKey) -> SharedString {
    onehand_ui::named_row_group(&match key {
        RowKey::Issue(n) => format!("board-issue-{n}"),
        RowKey::Task(id) => format!("board-task-{id}"),
    })
}
