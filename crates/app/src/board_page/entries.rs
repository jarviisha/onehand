//! The board page's columns: the Backlog, the board's own, each issue a row
//! with its line, its one waiting act and its moves, and Done.

use super::column::{ColumnKey, ColumnParts, column, column_count};
use super::{BoardPage, BoardPageEvent};
use crate::drag::DragGhost;
use gpui::{
    App, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, WeakEntity, div,
};
use onehand_core::board::line::{EntryAct, Line};
use onehand_core::board::offers::{Offer, Standing, offers};
use onehand_core::board::{BOARD_SHOWN, Board, Entry, Work};
use onehand_core::project::ProjectId;
use onehand_core::task::work::{Next, PrSeen};
use onehand_ui::Paint as _;
use onehand_ui::RowAct;
use std::rc::Rc;

/// The line of a board's row whose issue some work has, in the words every
/// view of the issue has, warning where it asks for a person. None where its
/// task `row` waits for a place or for room, which only its own words say.
fn row_reads(
    next: Option<&Next>,
    row: Option<&crate::task::Row>,
) -> Option<(String, onehand_ui::LineInk)> {
    let next = next.filter(|_| !row.is_some_and(|row| row.waits_for_room))?;
    let ink = match next.asks() {
        true => onehand_ui::LineInk::Warning,
        false => onehand_ui::LineInk::Facts,
    };
    Some((next.said.clone()?, ink))
}

/// An issue's row under the pointer. A type of the board's own, as gpui
/// hands a drop only to a target of its type.
#[derive(Clone)]
pub(super) struct EntryDrag {
    pub(super) issue: u64,
    /// The task working it, when one does: back in the Backlog, it goes with
    /// the issue.
    pub(super) task: Option<String>,
}

/// What an empty Backlog says.
const BACKLOG_EMPTY: &str = "No issues yet";

/// Why an issue is not accepted to run, and why its *Queue* refuses, when
/// it does: as its issues were last read.
type NotAccepted = (&'static str, Option<&'static str>);

impl BoardPage {
    /// Every column, left to right: the Backlog, the board's own, Done.
    pub(super) fn columns(
        &mut self,
        id: &ProjectId,
        board: &Board,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let view = crate::task::board_view(id, cx);
        let (muted, warning) = (
            cx.palette().muted_foreground,
            crate::theme::status_ink(cx).warning,
        );
        // What the rows need of the issues, taken out first so the rows can
        // be drawn while the page is borrowed to make their focus handles.
        let kept = self.issues.as_ref().map(|(_, held)| held.kept(cx));
        // Unread, the titles wait and *Add issue…* refuses saying why; the
        // page's foot says how the read stands.
        // Why each issue on a column is not accepted to run, when it is not.
        let mut unaccepted = std::collections::HashMap::<u64, NotAccepted>::new();
        // What each issue its work speaks for reads as, in the words every
        // view of the issue has.
        let mut read_as = std::collections::HashMap::<u64, Next>::new();
        let (titles, picks) = match kept {
            Some(onehand_core::issues::drive::Kept {
                issues: Some(issues),
                forge,
                ..
            }) => {
                let titles: std::collections::HashMap<u64, String> = (board.backlog().iter())
                    .chain(board.columns.iter().flat_map(|c| c.entries.iter()))
                    .chain(board.done())
                    .filter_map(|e| Some((e.issue, issues.get(e.issue)?.title().to_string())))
                    .collect();
                unaccepted = (board.columns.iter().flat_map(|c| c.entries.iter()))
                    .filter_map(|e| {
                        let issue = issues.get(e.issue)?;
                        Some((e.issue, (issue.not_accepted()?, issue.queue_refused())))
                    })
                    .collect();
                if let Some((file, _)) = &self.issues {
                    let work = crate::task::work_on(file, issues, cx);
                    let live = crate::live_sessions::all(cx);
                    let now = onehand_core::issues::now();
                    read_as = (board.columns.iter().flat_map(|c| c.entries.iter()))
                        .chain(board.done())
                        .filter_map(|e| {
                            let issue = issues.get(e.issue).filter(|i| i.current().is_some())?;
                            let on = work.get(&e.issue);
                            Some((e.issue, issue.next(on, &live, PrSeen::Unread, now)))
                        })
                        .collect();
                }
                (titles, Ok(super::add::picks(issues, *forge, board)))
            }
            unread => {
                let why = match unread.and_then(|kept| kept.failed.as_ref()) {
                    // Core's reason names the file and says it could not be
                    // read: said as it stands, once.
                    Some(why) => why.clone(),
                    None => "Reading the issues…".to_string(),
                };
                (Default::default(), Err(why))
            }
        };
        let title_of = |n: u64| titles.get(&n).cloned().unwrap_or_else(|| format!("#{n}"));
        let backlog = self.backlog(id, board, &title_of, picks, cx);
        let mut columns = vec![backlog];
        let now = onehand_core::chat::now_secs();
        // Read once, from the library as it stands, before the rows borrow the
        // page: why each column cannot start, and whether its workflow is gone.
        let templates = crate::workflow::library(cx);
        let standing: Vec<(Option<String>, bool)> = (board.columns.iter())
            .map(|col| {
                let gone = match &col.work {
                    Work::Workflow { id } => crate::workflow::find(templates, id).is_none(),
                    Work::Person => false,
                };
                (crate::board::start_refused(&col.work, templates), gone)
            })
            .collect();
        for ((at, col), (start, gone)) in board.columns.iter().enumerate().zip(standing) {
            let drawn = (col.entries.iter())
                .take(BOARD_SHOWN)
                .map(|entry| {
                    let title = title_of(entry.issue);
                    let start = start.clone();
                    let why = unaccepted.get(&entry.issue).copied();
                    let next = read_as.get(&entry.issue);
                    self.entry_row(
                        id, board, &col.id, entry, &view, title, now, start, why, next, cx,
                    )
                })
                .collect();
            let key = ColumnKey::Board(col.id.clone());
            let more = self.column_more(at, col, gone, cx);
            // A drop off its rows puts the issue last. A column with rows
            // says so by a line under its last, where a drop lands too; one
            // with none fills, as a whole column taking the drop.
            let (to, empty) = (place_last(id, col.id.clone()), col.entries.is_empty());
            // Not past the cap: under the last row drawn, a drop would land
            // after rows not drawn.
            let end = (!empty && col.entries.len() <= BOARD_SHOWN).then(|| {
                let last = place_last(id, col.id.clone());
                end_line(
                    &col.id,
                    &col.entries,
                    move |drag, window, cx| last(drag.issue, window, cx),
                    cx,
                )
            });
            columns.push(
                column(
                    ColumnParts {
                        title: col.name.clone().into(),
                        end,
                        count: col.entries.len(),
                        said: column_count(col).into(),
                        rows: drawn,
                        // Its rows say why it cannot start; with none, the
                        // column says it.
                        note: col.entries.is_empty().then(|| match start {
                            Some(why) => (why, warning),
                            None => ("Nothing here".to_string(), muted),
                        }),
                        control: Some(more),
                        scroll: self.column_scroll(&key),
                        key,
                    },
                    cx,
                )
                .drag_over::<EntryDrag>(move |style, _, _, cx| match empty {
                    true => style.bg(cx.palette().list_hover),
                    false => style,
                })
                .on_drop(move |drag: &EntryDrag, window, cx| to(drag.issue, window, cx))
                .into_any_element(),
            );
        }
        let done: Vec<gpui::AnyElement> = (board.done().iter())
            .take(BOARD_SHOWN)
            .map(|entry| {
                let page = cx.entity().downgrade();
                let offered = offers(board, entry.issue, None, &Default::default());
                let acts = row_acts(&page, id, board, entry.issue, &offered, None);
                let next = read_as.get(&entry.issue);
                self.done_row(entry, &view, title_of(entry.issue), next, acts, cx)
            })
            .collect();
        columns.push(
            column(
                ColumnParts {
                    title: "Done".into(),
                    end: None,
                    count: board.done().len(),
                    said: board.done().len().to_string().into(),
                    note: done
                        .is_empty()
                        .then(|| ("Nothing done yet".to_string(), muted)),
                    rows: done,
                    control: None,
                    scroll: self.column_scroll(&ColumnKey::Done),
                    key: ColumnKey::Done,
                },
                cx,
            )
            .drag_over::<EntryDrag>(|style, _, _, cx| style.bg(cx.palette().list_hover))
            .on_drop({
                let id = id.clone();
                move |drag: &EntryDrag, window, cx| {
                    crate::board::place(&id, drag.issue, None, None, window, cx)
                }
            })
            .into_any_element(),
        );
        columns
    }

    /// The Backlog: its entries in the person's order, each its issue's row
    /// even when the entry keeps a task (no work starts from the Backlog, so
    /// a task's acts are not offered there), *Add issue…* at its head offering `picks` (or why it
    /// cannot yet), and a line saying so when it holds none. A drop on a
    /// row puts the issue just before it, anywhere else last.
    fn backlog(
        &mut self,
        id: &ProjectId,
        board: &Board,
        title_of: &dyn Fn(u64) -> String,
        picks: Result<Vec<super::add::Pick>, String>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let page = cx.entity().downgrade();
        let entries = board.backlog();
        let drawn = (entries.iter().enumerate())
            .take(BOARD_SHOWN)
            .map(|(at, entry)| {
                let n = entry.issue;
                let working =
                    (entry.task.as_deref()).is_some_and(|t| crate::task::is_working(t, cx));
                let standing = Standing {
                    working,
                    ..Default::default()
                };
                let offered = offers(board, n, None, &standing);
                let acts = row_acts(&page, id, board, n, &offered, None);
                let key = super::RowKey::Issue(n);
                // A drop before itself, or before the row after it, moves nothing.
                let above = at.checked_sub(1).map(|i| entries[i].issue);
                let still = std::iter::once(n).chain(above).collect();
                let line = drop_line(super::rows::row_group(&key), still, cx);
                let land = to_backlog(id, Some(n));
                let drag = (!working).then(|| draggable(n, entry.task.clone(), title_of(n)));
                let drags = move |row: onehand_ui::NamedRow| {
                    let row = row.lands(line, land);
                    match drag {
                        Some(drag) => drag(row),
                        None => row,
                    }
                };
                let line = (format!("#{n}"), onehand_ui::LineInk::Detail);
                self.issue_row(n, title_of(n), line, acts.into(), drags, cx)
            })
            .collect();
        let empty = entries.is_empty();
        let end = (!empty && entries.len() <= BOARD_SHOWN)
            .then(|| end_line("backlog", entries, to_backlog(id, None), cx));
        column(
            ColumnParts {
                title: "Backlog".into(),
                end,
                count: entries.len(),
                said: entries.len().to_string().into(),
                rows: drawn,
                note: empty.then(|| (BACKLOG_EMPTY.to_string(), cx.palette().muted_foreground)),
                control: Some(super::add::add_issue(id, picks, cx)),
                scroll: self.column_scroll(&ColumnKey::Backlog),
                key: ColumnKey::Backlog,
            },
            cx,
        )
        .drag_over::<EntryDrag>(move |style, _, _, cx| match empty {
            true => style.bg(cx.palette().list_hover),
            false => style,
        })
        .on_drop(to_backlog(id, None))
        .into_any_element()
    }

    /// The row of `entry` of `board`: a task's when a kept task works it, an
    /// issue's else, its line from where it stands, its one waiting act drawn
    /// and its moves in its menu.
    #[allow(clippy::too_many_arguments)]
    fn entry_row(
        &mut self,
        id: &ProjectId,
        board: &Board,
        column: &str,
        entry: &Entry,
        view: &crate::task::BoardView,
        title: String,
        now: u64,
        start: Option<String>,
        not_accepted: Option<NotAccepted>,
        next: Option<&Next>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let issue = entry.issue;
        let task = entry.task.as_deref();
        let row = task.and_then(|t| view.rows.get(t)).cloned();
        let facts = onehand_core::board::line::Facts {
            not_accepted: not_accepted.map(|(why, _)| why.to_string()),
            ..crate::board::entry_facts(id, entry, start, cx)
        };
        let (working, starting) = (facts.working, facts.starting);
        let (line, act) = onehand_core::board::line::line(board, issue, &facts);
        let standing = Standing {
            working,
            starting,
            start: facts.start,
            queue: not_accepted
                .and_then(|(_, refused)| refused)
                .map(str::to_string),
        };
        let offered = offers(board, issue, act.as_ref(), &standing);
        let page = cx.entity().downgrade();
        let moves = row_acts(&page, id, board, issue, &offered, act.as_ref());
        let read_as = row_reads(next, row.as_ref());
        let words = match &line {
            Line::Task => None,
            Line::Since(since) => Some(format!("#{issue} · {}", onehand_core::age(now, *since))),
            // Done here, and where its work went, its state not yet read.
            Line::DoneHere => Some(match row.as_ref().and_then(|row| row.opened) {
                Some(number) => format!("{} · {}", line.words(), crate::task::opened_said(number)),
                None => line.words(),
            }),
            Line::WaitingForStart
            | Line::WaitingForTeam
            | Line::Starting
            | Line::WaitingForRoom(_)
            | Line::DidNotStart
            | Line::CannotStart(_)
            | Line::NotAccepted(_) => Some(line.words()),
        };
        // A row whose task works stays where it is; any other drags, and
        // every row takes a dragged issue in just before itself.
        let lands = {
            let (id, column) = (id.clone(), column.to_string());
            let key = match &row {
                Some(row) => super::RowKey::Task(row.id.clone()),
                None => super::RowKey::Issue(issue),
            };
            // A drop before itself, or before the row after it, moves nothing.
            let above = (board.column(&column)).and_then(|col| {
                let at = col.entries.iter().position(|e| e.issue == issue)?;
                Some(col.entries.get(at.checked_sub(1)?)?.issue)
            });
            let still = std::iter::once(issue).chain(above).collect();
            let line = drop_line(super::rows::row_group(&key), still, cx);
            move |row: onehand_ui::NamedRow| {
                row.lands(line, move |drag: &EntryDrag, window, cx| {
                    if drag.issue != issue {
                        let to = Some(column.clone());
                        crate::board::place(&id, drag.issue, to, Some(issue), window, cx)
                    }
                })
            }
        };
        let drag = (!working).then(|| draggable(issue, entry.task.clone(), title.clone()));
        let drags = move |row: onehand_ui::NamedRow| {
            let row = lands(row);
            match drag {
                Some(drag) => drag(row),
                None => row,
            }
        };
        let ink = match line {
            Line::DidNotStart | Line::CannotStart(_) => onehand_ui::LineInk::Warning,
            Line::Since(_) => onehand_ui::LineInk::Detail,
            Line::Task
            | Line::WaitingForStart
            | Line::WaitingForTeam
            | Line::Starting
            | Line::DoneHere
            | Line::WaitingForRoom(_)
            | Line::NotAccepted(_) => onehand_ui::LineInk::Facts,
        };
        // Its work says itself where it has the issue; its place says the
        // rest.
        let words = words.map(|words| (words, ink));
        let words = match line {
            Line::Task => read_as,
            // Held by other work, which no acceptance is about.
            Line::NotAccepted(_) => read_as.or(words),
            Line::Since(_)
            | Line::WaitingForStart
            | Line::WaitingForTeam
            | Line::Starting
            | Line::DoneHere
            | Line::WaitingForRoom(_)
            | Line::DidNotStart
            | Line::CannotStart(_) => words,
        };
        match row {
            Some(row) => self.task_row(row, words, moves, drags, cx),
            None => {
                let line = words.unwrap_or_else(|| (format!("#{issue}"), ink));
                self.issue_row(issue, title, line, moves.into(), drags, cx)
            }
        }
    }

    /// A row of Done, offering `acts`: its task's, which it opens, or its
    /// issue's.
    fn done_row(
        &mut self,
        entry: &Entry,
        view: &crate::task::BoardView,
        title: String,
        next: Option<&Next>,
        acts: Vec<RowAct>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let row = entry
            .task
            .as_deref()
            .and_then(|t| view.rows.get(t))
            .cloned();
        let read_as = row_reads(next, row.as_ref());
        match row {
            Some(row) => self.task_row(row, read_as, acts, |row| row, cx),
            None => {
                let line = read_as
                    .unwrap_or_else(|| (format!("#{}", entry.issue), onehand_ui::LineInk::Detail));
                self.issue_row(entry.issue, title, line, acts.into(), |row| row, cx)
            }
        }
    }

    /// A column's `⋯`: *Edit column…*, and *Edit workflow* on one that runs
    /// a workflow that is still there.
    fn column_more(
        &mut self,
        at: usize,
        col: &onehand_core::board::Column,
        gone: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let page = cx.entity().downgrade();
        let column = col.id.clone();
        let edit: onehand_ui::Press = {
            let page = page.clone();
            Rc::new(move |_, _, cx| {
                let column = column.clone();
                let _ = page.update(cx, |_, cx| cx.emit(BoardPageEvent::EditColumn { column }));
            })
        };
        let mut acts = vec![RowAct::new("Edit column…", edit)];
        // A workflow that is gone has nothing to edit.
        if let (Work::Workflow { id }, false) = (&col.work, gone) {
            let workflow = id.clone();
            let open: onehand_ui::Press = Rc::new(move |_, _, cx| {
                let workflow = workflow.clone();
                let _ = page.update(cx, |_, cx| {
                    cx.emit(BoardPageEvent::EditWorkflow { workflow })
                });
            });
            acts.push(RowAct::new("Edit workflow", open));
        }
        onehand_ui::row_more(
            format!("board-column-{at}-more"),
            "Column actions",
            acts.into(),
            cx,
        )
        .into_any_element()
    }
}

/// Whether `offer` is what an entry's waiting `act` offers.
fn is_act(offer: &Offer, act: &EntryAct) -> bool {
    match (offer, act) {
        (Offer::Start, EntryAct::Start) | (Offer::Queue, EntryAct::Queue) => true,
        (Offer::MoveTo { column, .. }, EntryAct::MoveTo(to)) => column == to,
        (
            Offer::ShowIssue
            | Offer::Start
            | Offer::Queue
            | Offer::MoveTo { .. }
            | Offer::Up
            | Offer::Down
            | Offer::Back
            | Offer::Remove,
            EntryAct::Start | EntryAct::Queue | EntryAct::MoveTo(_),
        ) => false,
    }
}

/// A row's menu, from what core `offered` it: each refusing where core
/// said why, taking it off the board in the danger ink.
fn row_acts(
    page: &WeakEntity<BoardPage>,
    id: &ProjectId,
    board: &Board,
    issue: u64,
    offered: &[(Offer, Option<String>)],
    waits: Option<&EntryAct>,
) -> Vec<RowAct> {
    (offered.iter())
        .map(|(offer, refused)| {
            let act = RowAct::new(offer.words(), press(page, id, board, issue, offer))
                .refuses(refused.clone())
                // The act its line names, drawn beside its `⋯` as well.
                .answer(waits.is_some_and(|waits| is_act(offer, waits)));
            match offer {
                Offer::Remove => act.danger(),
                Offer::ShowIssue
                | Offer::Start
                | Offer::Queue
                | Offer::MoveTo { .. }
                | Offer::Up
                | Offer::Down
                | Offer::Back => act,
            }
        })
        .collect()
}

/// The press of `offer` on `issue` of project `id`'s `board`, the page
/// asking the window for what is not the board's to do.
pub(super) fn press(
    page: &WeakEntity<BoardPage>,
    id: &ProjectId,
    board: &Board,
    issue: u64,
    offer: &Offer,
) -> onehand_ui::Press {
    let id = id.clone();
    // The task of the entry holding it, wherever that stands.
    let task = (board.at(issue).map(|(_, e)| e))
        .or_else(|| (board.backlog().iter().chain(board.done())).find(|e| e.issue == issue))
        .and_then(|e| e.task.clone());
    match offer {
        Offer::ShowIssue => {
            let page = page.clone();
            Rc::new(move |_, _, cx| {
                let _ = page.update(cx, |_, cx| cx.emit(BoardPageEvent::OpenIssue(issue)));
            })
        }
        Offer::Start => {
            Rc::new(move |_, window, cx| crate::board::start_on_press(&id, issue, window, cx))
        }
        // Accepted as the board shows it: the read the row's title is from.
        Offer::Queue => {
            Rc::new(move |_, window, cx| crate::board::queue(&id, issue, None, false, window, cx))
        }
        Offer::MoveTo { column, .. } => place(&id, issue, column.clone(), None),
        Offer::Up | Offer::Down => {
            let column = board.at(issue).map(|(at, _)| &board.columns[at]);
            let entries = column.map_or(board.backlog(), |c| &c.entries[..]);
            let place_at = entries.iter().position(|e| e.issue == issue).unwrap_or(0);
            // Just before the one above, or before the one two below: the
            // one below then stands above it.
            let before = match offer {
                Offer::Up => place_at.checked_sub(1).map(|i| entries[i].issue),
                Offer::ShowIssue
                | Offer::Start
                | Offer::Queue
                | Offer::MoveTo { .. }
                | Offer::Back
                | Offer::Remove
                | Offer::Down => entries.get(place_at + 2).map(|e| e.issue),
            };
            match column {
                Some(column) => place(&id, issue, Some(column.id.clone()), before),
                None => Rc::new(move |_, window, cx| {
                    crate::board::back(&id, issue, before, task.as_deref(), window, cx)
                }),
            }
        }
        Offer::Back => Rc::new(move |_, window, cx| {
            crate::board::back(&id, issue, None, task.as_deref(), window, cx)
        }),
        Offer::Remove => Rc::new(move |_, window, cx| {
            crate::board::remove(&id, issue, task.as_deref(), window, cx)
        }),
    }
}

/// What a drop on project `id`'s Backlog does: the issue goes back there,
/// just before `before` when it stands there, else last, its task kept.
pub(super) fn to_backlog(
    id: &ProjectId,
    before: Option<u64>,
) -> impl Fn(&EntryDrag, &mut gpui::Window, &mut App) + 'static {
    let id = id.clone();
    move |drag, window, cx| {
        if Some(drag.issue) != before {
            crate::board::back(&id, drag.issue, before, drag.task.as_deref(), window, cx)
        }
    }
}

/// Under the last of `entries`, a column's (by `key`), where a drop puts the
/// issue last through `land`; the last itself stays where it is.
fn end_line(
    key: &str,
    entries: &[Entry],
    land: impl Fn(&EntryDrag, &mut gpui::Window, &mut App) + 'static,
    cx: &App,
) -> gpui::AnyElement {
    let group = SharedString::from(format!("board-column-{key}-end"));
    let still = entries.last().map(|e| e.issue).into_iter().collect();
    // Over the card's padding under its rows, so it takes no room of its
    // own: its line falls just under the last row, inset as the rows are, so
    // it is as long as a row's.
    div()
        .id(group.clone())
        .group(group.clone())
        .absolute()
        .bottom_0()
        .left_3()
        .right_3()
        .h_3()
        .child(drop_line(group, still, cx))
        .on_drop(land)
        .into_any_element()
}

/// What makes a row of `issue`, worked by `task` and titled `title`, drag.
fn draggable(
    issue: u64,
    task: Option<String>,
    title: String,
) -> impl FnOnce(onehand_ui::NamedRow) -> onehand_ui::NamedRow {
    let ghost = SharedString::from(title);
    move |row| {
        row.drags(EntryDrag { issue, task }, move |_, _, _, cx| {
            let ghost = ghost.clone();
            cx.new(|_| DragGhost(ghost))
        })
    }
}

/// What a drop on column `column` of project `id`'s board does: the issue
/// goes last there.
fn place_last(
    id: &ProjectId,
    column: String,
) -> impl Fn(u64, &mut gpui::Window, &mut gpui::App) + 'static {
    let id = id.clone();
    move |issue, window, cx| crate::board::place(&id, issue, Some(column.clone()), None, window, cx)
}

/// A press putting `issue` of project `id`'s board in column `to`, or Done.
fn place(id: &ProjectId, issue: u64, to: Option<String>, before: Option<u64>) -> onehand_ui::Press {
    let id = id.clone();
    Rc::new(move |_, window, cx| crate::board::place(&id, issue, to.clone(), before, window, cx))
}

/// The line drawn along the top of the element of `group` while an issue is
/// dragged over it: where the issue would land, in the ink keyboard focus
/// takes. None for the issues of `still`, which a drop there leaves where
/// they are.
fn drop_line(group: SharedString, still: Vec<u64>, cx: &App) -> gpui::Div {
    let ring = cx.palette().ring;
    div()
        .can_drop(move |dragged, _, _| {
            (dragged.downcast_ref::<EntryDrag>()).is_some_and(|drag| !still.contains(&drag.issue))
        })
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(super::column::DROP_LINE)
        .group_drag_over::<EntryDrag>(group, move |style| style.bg(ring))
        // A style under a group's drag is applied only to an element with a
        // hitbox of its own, which a drag-over style of its own gives it:
        // without one the line never shows.
        .drag_over::<EntryDrag>(|style, _, _, _| style)
}
