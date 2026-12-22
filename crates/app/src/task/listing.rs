//! The tasks as the pages and the rail read them: the Tasks page's rows and
//! what needs a person.

use super::Tasks;
use gpui::{AnyWindowHandle, App};
use onehand_core::task::work::{Around, PrSeen, Work, next_action};
use onehand_core::task::{Group, Origin, Section, Source, Task, sort_listed};
use onehand_core::workflow::Run;
use std::path::PathBuf;

/// A task as the Tasks page lists it.
#[derive(Clone)]
pub(crate) struct Row {
    pub(crate) id: String,
    pub(crate) title: String,
    /// Its workflow's name, after what started it if that was not a person.
    pub(crate) name: String,
    /// The step it is at while it works, or how it ended.
    pub(crate) at: String,
    /// What it waits on a person for, or why it ended, in the words its
    /// detail has; none for a task working or finished.
    pub(crate) waits: Option<String>,
    /// It works, but waits for room at a full step before going on there.
    pub(crate) waits_for_room: bool,
    /// Its run ended done, having opened the pull request of this number.
    pub(crate) opened: Option<u64>,
    /// The address of its pull request, read open and waiting for a review.
    pub(crate) to_review: Option<String>,
    /// The project it was started from.
    pub(crate) project: PathBuf,
    pub(crate) group: Group,
    /// The session it runs in, and the window that holds it.
    pub(crate) session: Option<(u64, AnyWindowHandle)>,
    pub(crate) resumable: bool,
    /// Something answers Stop: a place asked for, a run driven or a check
    /// running. A task that ended but still holds its place, its session's
    /// turn not yet over, has nothing left to stop.
    pub(crate) stoppable: bool,
    /// Stop was pressed and the task has not given its place up yet: its
    /// step's command, or its check, is still being stopped.
    pub(crate) stopping: bool,
    /// Its run ran out of time and waits to be extended.
    pub(crate) extendable: bool,
}

impl Row {
    /// The heading the task is listed under.
    pub(crate) fn section(&self) -> Section {
        match self.to_review {
            Some(_) => Section::ToReview,
            None => self.group.section(),
        }
    }
}

/// Whether a check is running on the project at `root`, so its *Run check*
/// says it is busy.
pub(crate) fn checking(root: &std::path::Path, cx: &App) -> bool {
    cx.try_global::<Tasks>().is_some_and(|t| {
        t.tasks().iter().any(|task| {
            task.setup().repo == root
                && *task.source() == Source::Check
                && t.live.contains_key(task.id())
        })
    })
}

/// Every task of the projects at `roots`: finished ones newest first, every
/// other group oldest first.
pub(crate) fn rows(roots: &[PathBuf], cx: &App) -> Vec<Row> {
    let Some(t) = cx.try_global::<Tasks>() else {
        return Vec::new();
    };
    let mut rows: Vec<(Option<&Task>, Row)> = Vec::new();
    let tasks = t
        .tasks()
        .iter()
        .filter(|task| roots.contains(&task.setup().repo) || roots.contains(&task.setup().dir));
    let boards = &crate::state::Shared::global(cx).boards;
    for task in tasks {
        let held_at = boards.column_holding(task.id());
        rows.push((Some(task), row_of(t, task, held_at, cx)));
    }
    sort_listed(&mut rows, |(task, row)| (row.group, *task));
    rows.into_iter().map(|(_, row)| row).collect()
}

/// What `task`, under way, waits for before it goes on: a place on its
/// board's team, or room at its step.
pub(super) fn waits_for(t: &Tasks, task: &Task) -> Option<String> {
    if t.return_asked(task.id()).is_some() {
        return Some("Waiting for a team place".to_string());
    }
    t.drive.waits_for_room(task.id())?;
    let step = task.runs().last().and_then(Run::current)?;
    Some(format!("Waiting for room at {}", step.label))
}

/// Task `task` as the pages list it; `held_at`, the board's column holding
/// it, is said while it is not at work.
fn row_of(t: &Tasks, task: &Task, held_at: Option<&str>, cx: &App) -> Row {
    let working = t.working(task.id());
    let run = task.runs().last();
    // A prompt's one step is the task itself: naming it would only say
    // *Prompt* twice.
    let step = run
        .filter(|run| !run.template.is_prompt())
        .and_then(Run::current)
        .map_or_else(String::new, |step| step.label.clone());
    let waits_for_room = working.is_some() && t.drive.waits_for_room(task.id()).is_some();
    let opened = task.done_with_pull_request().filter(|_| working.is_none());
    let waits_for = working.and_then(|_| waits_for(t, task));
    let at = match (working, task.ended_said()) {
        (None, Some(said)) => opened.map_or(said, opened_said),
        (Some(_), _) if waits_for.is_some() => waits_for.unwrap_or_default(),
        // Its session's level comes down to the board's: not sure to hold
        // until the agent answers.
        (Some(_), _) => match super::session_chat(task.id(), cx).and_then(|chat| chat.lowering()) {
            Some(level) => [step, format!("Lowering to {}…", level.label())]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            None => step,
        },
        (None, None) if step.is_empty() => "cut off".to_string(),
        (None, None) => format!("cut off at {step}"),
    };
    let group = task.group(working);
    let waits = match group {
        Group::Waiting | Group::Ended => {
            let mut work = Work::of(task, working, None);
            work.card = super::card_of(task.id(), cx);
            let around = Around::alone(PrSeen::Unread, onehand_core::Now::read().secs);
            next_action(Some(&work), around).said
        }
        Group::Running | Group::Queued | Group::Finished => None,
    };
    let live = t.live.get(task.id());
    let to_review = (task.delivered_pull())
        .filter(|_| working.is_none() && crate::state::Shared::global(cx).pulls.to_review(task));
    Row {
        id: task.id().to_string(),
        title: task.brief().title.clone(),
        name: {
            let workflow = run.map_or_else(String::new, |run| run.template.name.clone());
            match &task.origin() {
                Some(Origin::Schedule { name, .. }) => format!("{name} · {workflow}"),
                Some(Origin::Board { .. }) => board_name(&workflow, working.is_some(), held_at),
                Some(Origin::Tool) => format!("by a tool · {workflow}"),
                None => workflow,
            }
        },
        at,
        waits,
        waits_for_room,
        opened,
        to_review: to_review.map(|pull| pull.url),
        project: task.setup().repo.clone(),
        group,
        session: live.and_then(|d| Some((d.uid()?, d.window))),
        resumable: task.resumable(),
        stoppable: live.is_some() || t.drive.queue().queued(task.id()),
        stopping: t.stopping(task.id()),
        extendable: live.is_some_and(|d| d.run().awaiting_extend())
            && t.return_asked(task.id()).is_none(),
    }
}

/// A pull request a done run opened, its state unread: never said open.
pub(crate) fn opened_said(number: u64) -> String {
    format!("Pull request #{number} opened")
}

/// How many tasks of the projects at `roots` need a person, waiting on one or
/// ended on something nobody chose, and how many delivered a pull request to
/// review. Counted from [`rows`], so the rail and the page cannot disagree.
pub(crate) fn needing(roots: &[PathBuf], cx: &App) -> (usize, usize) {
    let rows = rows(roots, cx);
    let under = |section| rows.iter().filter(|row| row.section() == section).count();
    (under(Section::NeedsAttention), under(Section::ToReview))
}

/// How many finished tasks of the projects at `roots` were let go since
/// the app started, to keep the history bounded.
pub(crate) fn removed(roots: &[PathBuf], cx: &App) -> usize {
    cx.try_global::<Tasks>()
        .map_or(0, |t| roots.iter().map(|root| t.drive.removed(root)).sum())
}

/// Whether task `id` is queued, running or waiting on a person.
pub(crate) fn is_working(id: &str, cx: &App) -> bool {
    cx.try_global::<Tasks>().is_some_and(|t| t.busy(id))
}

/// What a cut-off write left owed to `issues`, given every task kept and
/// the second the boot began.
pub(crate) fn owed_at_boot(
    issues: &onehand_core::issues::Issues,
    booted: u64,
    cx: &App,
) -> Vec<onehand_core::issues::drive::Change> {
    let kept: Vec<&Task> = cx
        .try_global::<Tasks>()
        .map_or(Vec::new(), |t| t.tasks().iter().collect());
    onehand_core::issues::link::owed_at_boot(issues, &kept, booted)
}

/// How many of `project`'s board tasks hold a place on its team.
pub(crate) fn board_running(project: &onehand_core::project::ProjectId, cx: &App) -> usize {
    let Some(board) = crate::state::Shared::global(cx).boards.board(project) else {
        return 0;
    };
    cx.try_global::<Tasks>().map_or(0, |t| {
        onehand_core::board::running(t.tasks().iter(), board, &|id| t.holds_team(id, Some(board)))
    })
}

/// `project`'s board tasks whose extend waits for a team place, first
/// asked first.
pub(crate) fn board_returns_waiting(
    project: &onehand_core::project::ProjectId,
    cx: &App,
) -> Vec<String> {
    let Some(board) = crate::state::Shared::global(cx).boards.board(project) else {
        return Vec::new();
    };
    cx.try_global::<Tasks>().map_or(Vec::new(), |t| {
        onehand_core::board::returns_waiting(t.tasks().iter(), board, &|id| t.return_asked(id))
    })
}

/// The limit of `template`'s step at `at`, for runs of the project at
/// `root`, and how many hold room there and wait for it; none when the step
/// is not limited.
pub(crate) fn room_at(
    root: &std::path::Path,
    template: &onehand_core::workflow::Template,
    at: usize,
    cx: &App,
) -> Option<onehand_core::task::rooms::Room> {
    // With no tasks kept yet there is no room to count: no limit and no
    // first-step cap apply before the tasks' drive exists.
    cx.try_global::<Tasks>()?.drive.room(root, template, at)
}

/// The tasks of project `project`'s board, as the pages list them, by id.
pub(crate) struct BoardView {
    pub(crate) rows: std::collections::HashMap<String, Row>,
}

/// What project `project`'s board page reads of the tasks.
pub(crate) fn board_view(project: &onehand_core::project::ProjectId, cx: &App) -> BoardView {
    let (Some(t), Some(board)) = (
        cx.try_global::<Tasks>(),
        crate::state::Shared::global(cx).boards.board(project),
    ) else {
        return BoardView {
            rows: Default::default(),
        };
    };
    let named = |task: &Task| board.names(task.id()).is_some();
    BoardView {
        rows: (t.tasks().iter())
            .filter(|task| named(task))
            // The board's own rows stand in their column already.
            .map(|task| (task.id().to_string(), row_of(t, task, None, cx)))
            .collect(),
    }
}

/// What a board task's row names it by, of its `workflow`: where its board
/// holds it, at `column`, while it is not `working`, between two runs, else
/// that the board started it. The place comes first, so a long ending cut
/// short never hides it, and *board* is said once.
fn board_name(workflow: &str, working: bool, column: Option<&str>) -> String {
    match (working, column) {
        (false, Some(column)) => format!("on the board at {column} · {workflow}"),
        (true, _) | (false, None) => format!("from the board · {workflow}"),
    }
}

#[cfg(test)]
mod tests {
    use super::board_name;

    #[test]
    fn a_held_task_between_runs_says_where_the_board_holds_it() {
        assert_eq!(
            board_name("Build", false, Some("Review")),
            "on the board at Review · Build"
        );
        assert_eq!(
            board_name("Build", true, Some("Review")),
            "from the board · Build"
        );
        assert_eq!(board_name("Build", false, None), "from the board · Build");
    }
}
