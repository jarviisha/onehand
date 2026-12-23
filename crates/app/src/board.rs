//! The boards' carrier: what `onehand_core::board::drive::BoardDrive`
//! decides, carried out. It writes the board files, times the team's track,
//! reads a board's issues off the UI thread with what the tasks and the
//! library say beside them, starts the tasks the drive picked, and closes the
//! issues it names; which and when are the drive's.

use crate::state::Shared;
use crate::task::Placed;
use gpui::{App, BorrowAppContext as _};
use onehand_core::board;
use onehand_core::board::drive::{BoardWrite, Effect, Facts, Input, Signal};
use onehand_core::connector::Connector;
use onehand_core::issues::Issues;
use onehand_core::project::ProjectId;
use onehand_core::task::{Grant, IssueRef, Origin, Starting};
use onehand_core::workflow::Template;
use onehand_ui::Overlays as _;
use std::path::{Path, PathBuf};

/// Hand `input` to the boards' drive and carry out what it answers.
fn handle(input: Input, cx: &mut App) {
    let now = onehand_core::Now::read();
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.boards.handle(input, now));
    carry(fx, cx);
}

/// Carry out the boards' effects, in order, each once.
pub(crate) fn carry(fx: Vec<Effect>, cx: &mut App) {
    for effect in fx {
        match effect {
            Effect::Write(write) => {
                let BoardWrite {
                    id,
                    pending,
                    board,
                    dir,
                    seq,
                } = *write;
                let written = Shared::global(cx).writer.write(move || {
                    board::file::save_blocking(&dir, board.as_ref()).map_err(|why| why.to_string())
                });
                cx.spawn(async move |cx| {
                    let result = written.await;
                    cx.update(|cx| {
                        handle(
                            Input::Written {
                                id,
                                pending,
                                seq,
                                result,
                            },
                            cx,
                        )
                    });
                })
                .detach();
            }
            Effect::Arm { token, after } => {
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(after).await;
                    cx.update(|cx| handle(Input::Elapsed { token }, cx));
                })
                .detach();
            }
            Effect::Changed(id) => {
                crate::projects::for_each_holding(&id, cx, |_, window, _| window.refresh());
            }
            Effect::Signal(Signal::SaveFailed { id, why }) => {
                let name = (Shared::global(cx).projects.get(&id))
                    .map_or_else(String::new, |project| project.name.clone());
                let what = format!("Saving the board of {name}");
                crate::projects::for_each_holding(&id, cx, move |_, window, cx| {
                    window.toast(crate::toast::failed(&what, why.clone()), cx);
                });
            }
            Effect::Signal(Signal::NotStarted { id, issue, why }) => {
                if let Some((window, _)) = holding(&id, cx) {
                    let why = format!("Could not start #{issue} from the board: {why}");
                    crate::holds::refused(window, why, cx);
                }
            }
            Effect::ReadIssues { id } => read_issues(id, cx),
            Effect::GivePlace { task } => crate::task::give_place(&task, cx),
            // Resumed as a person's Resume is, unless it is no longer cut off:
            // resumed by hand since, or let go.
            Effect::Resume { id, task } => {
                let still = crate::task::task(&task, cx).is_some_and(|t| cut_off(&t))
                    && !crate::task::is_working(&task, cx);
                match holding(&id, cx).filter(|_| still) {
                    Some((window, _)) => crate::task::resume(&task, window, cx),
                    // Its place goes to the next in line.
                    None => look(&id, cx),
                }
            }
            Effect::Start {
                id,
                issue,
                task,
                template,
                column,
                by_person,
            } => start(id, issue, task, template, column, by_person, cx),
            Effect::Accept {
                id,
                issue,
                seen,
                said,
            } => {
                let what = format!("Queueing #{issue}");
                let change = onehand_core::issues::drive::Change::Accept {
                    number: issue,
                    seen,
                };
                if let Some((root, file)) = local(&id, cx) {
                    // Looked at again once it lands: the look that placing it
                    // asked for may have read the issue before.
                    let then = move |cx: &mut App| look(&id, cx);
                    let what = said.then_some(what);
                    crate::holds::write_then(&root, file, change, what, then, cx);
                }
            }
            Effect::NextRun {
                id,
                issue,
                task,
                run,
                template,
                column,
            } => next_run(id, issue, task, run, template, column, cx),
            Effect::Held { tasks } => {
                crate::task::with_drive(cx, |d| {
                    ((), {
                        d.set_held(tasks);
                        Vec::new()
                    })
                });
            }
            Effect::KeepOpen { id, issue } => keep_open(&id, issue, cx),
            Effect::EnteredDone {
                id,
                issue,
                forge,
                task,
            } => {
                if let Some((root, file)) = local(&id, cx) {
                    entered_done(root, file, issue, forge, task, cx);
                }
            }
        }
    }
}

/// Look at `project`'s board: what it starts and gives is the drive's.
pub(crate) fn look(project: &ProjectId, cx: &mut App) {
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.boards.look(project));
    carry(fx, cx);
}

/// Put `issue` of `project`'s board in column `to`, just before `before`
/// when it stands there, or in Done with none; what refuses it is said in
/// `window`.
pub(crate) fn place(
    project: &ProjectId,
    issue: u64,
    to: Option<String>,
    before: Option<u64>,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    let working = entry_works(project, issue, cx);
    let now = onehand_core::Now::read();
    let placed = cx.update_global::<Shared, _>(|shared, _| {
        shared
            .boards
            .place(project, issue, to.as_deref(), before, working, now)
    });
    match placed {
        Ok(fx) => carry(fx, cx),
        Err(why) => window.toast(crate::toast::failed(&format!("Moving #{issue}"), why), cx),
    }
}

/// The project on this machine keeping the issues `file`.
pub(crate) fn project_of_file(file: &std::path::Path, cx: &App) -> Option<ProjectId> {
    (Shared::global(cx).projects.iter())
        .find(|p| p.host.is_none() && onehand_core::project::file::issues_file(&p.id) == file)
        .map(|p| p.id.clone())
}

/// Whether the board of the project keeping the issues `file` may start issue
/// `number` by itself once nothing holds it.
pub(crate) fn may_start(file: &std::path::Path, number: u64, cx: &App) -> bool {
    project_of_file(file, cx)
        .and_then(|id| Some(Shared::global(cx).boards.board(&id)?.may_start(number)))
        .unwrap_or(false)
}

/// The board of the project on this machine keeping the issues `file`, as
/// an Issues view reads it: none when it has no board, and why nothing can
/// be added to one that cannot be read.
pub(crate) fn on_board_of_file(
    file: &std::path::Path,
    cx: &App,
) -> Option<onehand_issues::OnBoard> {
    let id = project_of_file(file, cx)?;
    let boards = &Shared::global(cx).boards;
    let board = boards.board(&id);
    let issues = board.map(board::Board::on_board).unwrap_or_default();
    let unqueued = (board.into_iter())
        .flat_map(|board| (issues.iter()).filter_map(|&n| Some((n, board.queue_refused(n)?))))
        .collect();
    boards.kept(&id).then(|| onehand_issues::OnBoard {
        may_start: (issues.iter().copied())
            .filter(|&n| board.is_some_and(|board| board.may_start(n)))
            .collect(),
        issues,
        refused: boards.refuses(&id),
        unqueued,
    })
}

/// Add `issue` last to `project`'s Backlog, once its issues are read off the
/// UI thread to say whether it may go on a board; what refuses it is said in
/// `window`. Needs no board page open: the project and the number are
/// enough.
pub(crate) fn add(project: &ProjectId, issue: u64, window: &mut gpui::Window, cx: &mut App) {
    let (project, handle) = (project.clone(), window.window_handle());
    let local = (Shared::global(cx).projects.get(&project))
        .ok_or_else(|| "The project is no longer kept".to_string())
        .and_then(board::local);
    cx.spawn(async move |cx| {
        let can = match local {
            Ok((root, file)) => cx
                .background_executor()
                .spawn(async move { read_blocking(&file, &root) })
                .await
                .and_then(|(issues, forge)| board::addable_issue(&issues, forge, issue)),
            Err(why) => Err(why),
        };
        cx.update(|cx| {
            let now = onehand_core::Now::read();
            let added = cx.update_global::<Shared, _>(|shared, _| {
                shared.boards.add(&project, issue, can, now)
            });
            match added {
                Ok(fx) => carry(fx, cx),
                Err(why) => {
                    let note = crate::toast::failed(&format!("Adding #{issue} to the board"), why);
                    let _ = handle.update(cx, |_, window, cx| window.toast(note, cx));
                }
            }
        });
    })
    .detach();
}

/// Queue `issue` of `project` to run, accepted as a person saw it (`seen`,
/// its title and body), once its issues are read off the UI thread to say
/// whether it may go on a board; what refuses it is said in `window`, as a
/// part done when the issue was `saved` by the press that queues it.
pub(crate) fn queue(
    project: &ProjectId,
    issue: u64,
    seen: Option<(String, String)>,
    saved: bool,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    let (project, handle) = (project.clone(), window.window_handle());
    let local = (Shared::global(cx).projects.get(&project))
        .ok_or_else(|| "The project is no longer kept".to_string())
        .and_then(board::local);
    cx.spawn(async move |cx| {
        let can = match local {
            Ok((root, file)) => cx
                .background_executor()
                .spawn(async move { read_blocking(&file, &root) })
                .await
                .and_then(|(issues, forge)| board::addable_issue(&issues, forge, issue)),
            Err(why) => Err(why),
        };
        cx.update(|cx| {
            let now = onehand_core::Now::read();
            let (queued, fx) = cx.update_global::<Shared, _>(|shared, _| {
                shared.boards.queue(&project, issue, can, seen, now)
            });
            carry(fx, cx);
            match queued {
                Ok(()) => {}
                Err(why) if saved => {
                    let note = crate::toast::warning(format!("Saved #{issue}, not queued: {why}"));
                    let _ = handle.update(cx, |_, window, cx| window.toast(note, cx));
                }
                Err(why) => {
                    let note = crate::toast::failed(&format!("Queueing #{issue}"), why);
                    let _ = handle.update(cx, |_, window, cx| window.toast(note, cx));
                }
            }
        });
    })
    .detach();
}

/// Queue each of `items` (a project, an issue, and its title and body as the
/// person saw them), its project's issues read once off the UI thread; the
/// ones refused, and `lost` more whose project is not kept here, are said
/// once in `window`.
pub(crate) fn queue_all(
    items: Vec<(ProjectId, u64, (String, String))>,
    lost: Vec<u64>,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    let handle = window.window_handle();
    let mut projects: Vec<ProjectId> = Vec::new();
    for (id, _, _) in &items {
        if !projects.contains(id) {
            projects.push(id.clone());
        }
    }
    let locals: Vec<_> = (projects.into_iter())
        .map(|id| {
            let local = (Shared::global(cx).projects.get(&id))
                .ok_or_else(|| "The project is no longer kept".to_string())
                .and_then(board::local);
            (id, local)
        })
        .collect();
    cx.spawn(async move |cx| {
        let read = cx
            .background_executor()
            .spawn(async move {
                (locals.into_iter())
                    .map(|(id, local)| {
                        (
                            id,
                            local.and_then(|(root, file)| read_blocking(&file, &root)),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .await;
        cx.update(|cx| {
            let now = onehand_core::Now::read();
            let all = items.len() + lost.len();
            let mut refused = Vec::new();
            for (id, issue, seen) in items {
                let can = match read.iter().find(|(project, _)| *project == id) {
                    Some((_, Ok((issues, forge)))) => board::addable_issue(issues, *forge, issue),
                    Some((_, Err(why))) => Err(why.clone()),
                    None => Err("Its issues were not read".to_string()),
                };
                let (queued, fx) = cx.update_global::<Shared, _>(|shared, _| {
                    shared.boards.queue(&id, issue, can, Some(seen), now)
                });
                // Each accept quiet, so a file refusing them all is not a
                // toast each: an issue left unaccepted still offers its
                // *Queue* where it stands.
                carry(fx.into_iter().map(quiet).collect(), cx);
                if let Err(why) = queued {
                    refused.push(format!("#{issue} ({why})"));
                }
            }
            let gone = "its project is not kept here";
            refused.extend(lost.iter().map(|issue| format!("#{issue} ({gone})")));
            if let Some((none_went, said)) = not_queued(all, &refused) {
                let note = match none_went {
                    true => crate::toast::failed("Queueing the issues", said),
                    false => crate::toast::warning(said),
                };
                let _ = handle.update(cx, |_, window, cx| window.toast(note, cx));
            }
        });
    })
    .detach();
}

/// How many issues to name in what a queue of several refused, before the
/// rest are counted.
const REFUSED_NAMED: usize = 3;

/// An accept that says nothing when it fails.
fn quiet(effect: Effect) -> Effect {
    match effect {
        Effect::Accept {
            id, issue, seen, ..
        } => Effect::Accept {
            id,
            issue,
            seen,
            said: false,
        },
        other => other,
    }
}

/// What a queue of `all` issues says when some were refused (`refused`, each
/// its number and why): how many went, and why the first few did not:
/// whether none went, and what to say. Nothing when every one went.
fn not_queued(all: usize, refused: &[String]) -> Option<(bool, String)> {
    let missed = refused.len();
    if missed == 0 {
        return None;
    }
    let mut why = refused
        .iter()
        .take(REFUSED_NAMED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    match missed - REFUSED_NAMED.min(missed) {
        0 => {}
        1 => why.push_str(" and 1 more issue"),
        more => why.push_str(&format!(" and {more} more issues")),
    }
    Some(match all - missed {
        0 => (true, why),
        went => (false, format!("Queued {went} of {all}; not queued: {why}")),
    })
}

/// Put `issue` of `project`'s board back in its Backlog, just before
/// `before` when it stands there, else last, unless its task works; what
/// refuses it is said in `window`.
pub(crate) fn back(
    project: &ProjectId,
    issue: u64,
    before: Option<u64>,
    task: Option<&str>,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    let working = task.is_some_and(|id| crate::task::is_working(id, cx));
    let now = onehand_core::Now::read();
    let backed = cx.update_global::<Shared, _>(|shared, _| {
        shared.boards.back(project, issue, before, working, now)
    });
    match backed {
        Ok(fx) => carry(fx, cx),
        Err(why) => window.toast(
            crate::toast::failed(&format!("Moving #{issue} back to the Backlog"), why),
            cx,
        ),
    }
}

/// Start `issue` of `project`'s board in its column, on a press; what
/// refuses it is said in `window`.
pub(crate) fn start_on_press(
    project: &ProjectId,
    issue: u64,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    let shared = Shared::global(cx);
    let found = (shared.boards.board(project)).and_then(|board| {
        let (at, entry) = board.at(issue)?;
        let workflow = match &board.columns[at].work {
            board::Work::Workflow { id } => id.clone(),
            board::Work::Person => return None,
        };
        Some((workflow, entry.task.clone()))
    });
    let Some((workflow, task)) = found else {
        return;
    };
    let template = crate::control::template(&workflow, cx);
    // A task named but never kept is started anew.
    let task_lost = task.is_some_and(|task| crate::task::task(&task, cx).is_none());
    let working = entry_works(project, issue, cx);
    let ids = vec![onehand_core::task::new_id()];
    let (started, fx) = cx.update_global::<Shared, _>(|shared, _| {
        shared
            .boards
            .start(project, issue, task_lost, working, ids, template)
    });
    carry(fx, cx);
    if let Err(why) = started {
        window.toast(crate::toast::failed(&format!("Starting #{issue}"), why), cx);
    }
}

/// Whether the task `issue`'s entry on `project`'s board names works.
fn entry_works(project: &ProjectId, issue: u64, cx: &App) -> bool {
    (Shared::global(cx).boards.board(project))
        .and_then(|board| board.at(issue))
        .and_then(|(_, entry)| entry.task.clone())
        .is_some_and(|task| crate::task::is_working(&task, cx))
}

/// Why a start in a column doing `work` would be refused, of the workflows
/// on offer (`templates`): its workflow gone, or one a board cannot run.
pub(crate) fn start_refused(
    work: &board::Work,
    templates: &[crate::workflow::Entry],
) -> Option<String> {
    match work {
        board::Work::Workflow { id } => match crate::workflow::find(templates, id) {
            None => Some(format!("Its workflow, {id}, is gone")),
            Some(t) => board::usable(Some(t)).err(),
        },
        board::Work::Person => None,
    }
}

/// What the tasks say of `entry` on `project`'s board, as its line takes
/// it, `start` why its column cannot start it.
pub(crate) fn entry_facts(
    project: &ProjectId,
    entry: &board::Entry,
    start: Option<String>,
    cx: &App,
) -> board::line::Facts {
    let task = entry.task.as_deref();
    board::line::Facts {
        working: task.is_some_and(|t| crate::task::is_working(t, cx)),
        run_here: task
            .and_then(|t| cx.try_global::<crate::task::Tasks>()?.task(t))
            .is_some_and(|t| t.runs().iter().any(|r| Some(&r.id) == entry.run.as_ref())),
        starting: (Shared::global(cx).boards.starting(project)).any(|n| n == entry.issue),
        start,
        not_accepted: None,
    }
}

/// What the row of each of `kept`'s issues says on the board of the project
/// keeping them in `file`, for those standing in a column.
pub(crate) fn lines(
    file: &std::path::Path,
    kept: &onehand_core::issues::Issues,
    cx: &App,
) -> Vec<(u64, board::line::Line)> {
    let found =
        project_of_file(file, cx).and_then(|id| Some((Shared::global(cx).boards.board(&id)?, id)));
    let Some((b, project)) = found else {
        return Vec::new();
    };
    let templates = crate::workflow::library(cx);
    (b.columns.iter())
        .flat_map(|column| column.entries.iter().map(move |entry| (column, entry)))
        .map(|(column, entry)| {
            let start = start_refused(&column.work, templates);
            let facts = board::line::Facts {
                not_accepted: (kept.get(entry.issue))
                    .and_then(|issue| issue.not_accepted())
                    .map(str::to_string),
                ..entry_facts(&project, entry, start, cx)
            };
            (entry.issue, board::line::line(b, entry.issue, &facts).0)
        })
        .collect()
}

/// How many entries of `project`'s board wait on a person.
pub(crate) fn waiting(project: &ProjectId, cx: &App) -> usize {
    let Some(b) = Shared::global(cx).boards.board(project) else {
        return 0;
    };
    let templates = crate::workflow::library(cx);
    board::line::waiting(b, |column, entry| {
        entry_facts(project, entry, start_refused(&column.work, templates), cx)
    })
}

/// A new column's id: one no other column has.
pub(crate) fn column_id() -> String {
    format!("col-{}", onehand_core::task::new_id())
}

/// Look at every board, once the tasks and the workflows are read.
pub(crate) fn pull_all(cx: &mut App) {
    let boards: Vec<ProjectId> = Shared::global(cx).boards.ids().cloned().collect();
    for project in &boards {
        look(project, cx);
    }
}

/// Write every board change still waiting on its burst, now.
pub(crate) fn flush(cx: &mut App) {
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.boards.flush());
    carry(fx, cx);
}

/// Task `task` of `project`'s board, on `issue`, ended its run `run` as
/// `outcome`.
pub(crate) fn ended(
    project: ProjectId,
    issue: u64,
    task: String,
    run: Option<String>,
    outcome: Option<onehand_core::workflow::Outcome>,
    cx: &mut App,
) {
    let ended = Input::Ended {
        id: project,
        issue,
        task,
        run,
        outcome,
    };
    handle(ended, cx);
}

/// Tell the boards the tasks are read, so they say what they hold.
pub(crate) fn tasks_read(cx: &mut App) {
    handle(Input::TasksRead, cx);
}

/// Take `issue` off `project`'s board, from whatever entry holds it,
/// unless its task works; what refuses it is said in `window`.
pub(crate) fn remove(
    project: &ProjectId,
    issue: u64,
    task: Option<&str>,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    let working = task.is_some_and(|id| crate::task::is_working(id, cx));
    let removed =
        cx.update_global::<Shared, _>(|shared, _| shared.boards.remove(project, issue, working));
    match removed {
        Ok(fx) => carry(fx, cx),
        Err(why) => window.toast(
            crate::toast::failed(&format!("Removing #{issue} from the board"), why),
            cx,
        ),
    }
}

/// Read `id`'s issues off the UI thread, then what the tasks and the library
/// say of its board as the read lands, and report both.
fn read_issues(id: ProjectId, cx: &mut App) {
    let Some((root, file)) = local(&id, cx) else {
        let facts = Box::new(facts(&id, None, cx));
        let read = Err("the project is not on this machine".to_string());
        return handle(Input::IssuesRead { id, read, facts }, cx);
    };
    cx.spawn(async move |cx| {
        let at = root.clone();
        let read = cx
            .background_executor()
            .spawn(async move { read_blocking(&file, &at) })
            .await;
        cx.update(|cx| {
            let facts = Box::new(facts(&id, Some(&root), cx));
            handle(Input::IssuesRead { id, read, facts }, cx);
        });
    })
    .detach();
}

/// What the tasks and the library say of `id`'s board, at `root`.
fn facts(id: &ProjectId, root: Option<&Path>, cx: &App) -> Facts {
    let board = Shared::global(cx).boards.board(id);
    let workflows: Vec<String> = (board.into_iter())
        .flat_map(|board| board.columns.iter())
        .filter_map(|column| match &column.work {
            board::Work::Workflow { id } => Some(id.clone()),
            board::Work::Person => None,
        })
        .collect();
    let templates: std::collections::HashMap<String, Result<Template, String>> = (workflows.iter())
        .map(|w| (w.clone(), crate::control::template(w, cx)))
        .collect();
    let first = (templates.iter())
        .map(|(w, template)| {
            let room = match (root, template) {
                (Some(root), Ok(template)) => crate::task::room_at(root, template, 0, cx),
                (None, _) | (_, Err(_)) => None,
            };
            (w.clone(), room)
        })
        .collect();
    // A fresh id for each start a look may decide: as many as the team, and
    // one for each issue waiting in a column that starts on entry.
    let waiting = (board.into_iter())
        .flat_map(|board| board.columns.iter())
        .map(|column| column.entries.len())
        .sum::<usize>();
    let window = root.is_some_and(|root| !crate::windows::holding_root(root, cx).is_empty());
    Facts {
        templates,
        running: crate::task::board_running(id, cx),
        returns_waiting: crate::task::board_returns_waiting(id, cx),
        cut_off: cut_off_tasks(id, cx)
            .into_iter()
            .map(|(_, task)| task)
            .collect(),
        at_work: crate::task::each(cx, |task, busy| {
            (busy && board.is_some_and(|board| board.holds(task.id())))
                .then(|| task.id().to_string())
        })
        .into_iter()
        .collect(),
        first,
        window,
        ids: (0..usize::from(board::model::MOST_TEAM) + waiting)
            .map(|_| onehand_core::task::new_id())
            .collect(),
    }
}

/// Start task `task` of `template` on `issue` of `project` in a window
/// holding the project, and report where it landed: the issue admitted and
/// taken first, in one write, and refused unless a person accepted it when
/// the board starts it by itself (not `by_person`).
fn start(
    project: ProjectId,
    issue: u64,
    task: String,
    template: Template,
    column: String,
    by_person: bool,
    cx: &mut App,
) {
    let Some((window, shell)) = holding(&project, cx) else {
        let landed = Input::Landed {
            id: project,
            issue,
            task,
            kept: false,
            result: Err("no window holds the project".to_string()),
        };
        return handle(landed, cx);
    };
    let root = (Shared::global(cx).projects.get(&project)).map(|p| p.path.clone());
    // Its runs start at the board's policy, the most they may do.
    let permissions = Shared::global(cx)
        .boards
        .board(&project)
        .map(|b| b.runs_may());
    cx.spawn(async move |cx| {
        let id = task.clone();
        let started = async {
            let root = root.ok_or("the project is gone")?;
            let file = Some(onehand_core::project::file::issues_file(&project));
            let (at, by) = (root.clone(), onehand_core::issues::link::take_for(&id, &id));
            let brief = cx
                .background_executor()
                .spawn(async move {
                    let forge = serving(&at);
                    onehand_core::issues::admitted_brief_blocking(
                        file, forge, issue, by, !by_person,
                    )
                })
                .await?;
            let starting = Starting {
                project: root,
                template,
                brief,
                origin: Some(Origin::Board {
                    project: project.clone(),
                    issue,
                }),
                issue: Some(IssueRef {
                    project: project.clone(),
                    number: issue,
                }),
                grant: Grant::default(),
                agent: None,
                permissions,
                plan: None,
                mode: None,
                column: Some(column),
                finishes: false,
            };
            let (_, placed) =
                crate::control::start_task_as(id.clone(), window, shell, starting, cx).await?;
            match placed {
                Placed::Started | Placed::Queued(_) => Ok(()),
                Placed::Refused(why) => Err(why),
            }
        }
        .await;
        cx.update(|cx| {
            let kept = crate::task::task(&id, cx).is_some();
            let landed = Input::Landed {
                id: project,
                issue,
                task: id,
                kept,
                result: started,
            };
            handle(landed, cx);
        });
    })
    .detach();
}

/// Start run `run` of `template` on task `task`, which works `issue` of
/// `project` and entered column `column`, and report where it landed: on
/// the work as its last run left it, with what a new task of the board takes
/// now, the issue taken for that run first. A refusal (the issue held by
/// other work, another branch checked out, its worktree removed, the task at
/// work or gone) made no run, and is said by its landing.
#[allow(clippy::too_many_arguments)]
fn next_run(
    project: ProjectId,
    issue: u64,
    task: String,
    run: String,
    template: Template,
    column: String,
    cx: &mut App,
) {
    let refused = |why: String, cx: &mut App| {
        let landed = Input::Landed {
            id: project.clone(),
            issue,
            task: task.clone(),
            kept: false,
            result: Err(why),
        };
        handle(landed, cx);
    };
    let Some((window, shell)) = holding(&project, cx) else {
        return refused("no window holds the project".to_string(), cx);
    };
    let Some(last) = crate::task::task(&task, cx).and_then(|t| t.runs().last().cloned()) else {
        return refused("its task is gone".to_string(), cx);
    };
    let (dir, end) = (last.setup.dir.clone(), last.last_mark().map(str::to_string));
    let check = shell.read(cx).check_of(&last.setup.repo);
    let held = IssueRef {
        project: project.clone(),
        number: issue,
    };
    cx.spawn(async move |cx| {
        let against = match end {
            Some(end) => cx
                .background_executor()
                .spawn(async move { onehand_core::git::snapshot::against_blocking(&dir, &end) })
                .await
                .ok(),
            None => None,
        };
        let landed = |result: Result<(), String>, kept: bool| Input::Landed {
            id: project.clone(),
            issue,
            task: task.clone(),
            kept,
            result,
        };
        // What refuses it before anything is taken: the work, and the task
        // as it stands.
        let before = cx.update(|cx| {
            (against
                .as_ref()
                .and_then(onehand_core::task::marks::refuses_retry))
            .or_else(|| crate::task::next_run_refused(&task, cx))
        });
        if let Some(why) = before {
            return cx.update(|cx| handle(landed(Err(why), false), cx));
        }
        // Taken first: refused, the row reads *Did not start* with why.
        let by = onehand_core::issues::link::take_for(&task, &run);
        if let Err(why) = crate::holds::take(&held, by, cx).await {
            return cx.update(|cx| handle(landed(Err(why), false), cx));
        }
        cx.update(|cx| {
            let mut current = crate::task::facts::now_for(check, cx);
            // The board's policy now: a raised one reaches the next run.
            current.permissions = Shared::global(cx)
                .boards
                .board(&project)
                .map(|b| b.runs_may());
            let made = crate::task::with_drive(cx, |d| {
                match d.next_run(&task, run, template, current, column, window) {
                    Ok(fx) => (Ok(()), fx),
                    Err(why) => (Err(why), Vec::new()),
                }
            })
            .unwrap_or_else(|| Err("no tasks are kept yet".to_string()));
            // Refused meanwhile, after the take: the hold goes back to the
            // run the task last made.
            if made.is_err() {
                crate::holds::back_to_last_run(&held, &task, cx);
            }
            // A next run refused made no run, so nobody else says why.
            let kept = made.is_ok();
            handle(landed(made, kept), cx);
        });
    })
    .detach();
}

/// Write what a person's asking for issue `number` of project `id` to be
/// worked again owes it.
fn keep_open(id: &ProjectId, number: u64, cx: &mut App) {
    if let Some((root, file)) = local(id, cx) {
        let change = onehand_core::issues::link::asked_again(number);
        crate::holds::write_in(&root, file, change, &format!("Keeping #{number} open"), cx);
    }
}

/// Write that issue `number` entered Done, `forge` being the name of the
/// forge the board read its issues with and `task` the one its entry named:
/// what that comes to is the change's.
fn entered_done(
    root: PathBuf,
    file: PathBuf,
    number: u64,
    forge: Option<String>,
    task: Option<String>,
    cx: &mut App,
) {
    // How its task stands is read now, not when the entry moved.
    let task = task.and_then(|id| crate::task::task(&id, cx));
    let entry = (task.as_ref()).map(|task| (task, crate::task::is_working(task.id(), cx)));
    let change = onehand_core::issues::link::entered_done(number, forge, entry);
    let at = root.clone();
    let answer = move |written: Result<_, String>, cx: &mut App| {
        if let Err(why) = written {
            let note = crate::toast::failed(&format!("Entering #{number} into Done"), why);
            if let Some((window, _)) = crate::windows::holding_root(&at, cx).into_iter().next() {
                let _ = window.update(cx, |_, window, cx| window.toast(note, cx));
            }
        }
    };
    onehand_issues::write(
        &root,
        file,
        change,
        crate::features::connectors(),
        answer,
        cx,
    );
}

/// Whether `task` was cut off where it was, by an exit or a lost agent, and
/// can go on from there: what *Resume all* resumes.
fn cut_off(task: &onehand_core::task::Task) -> bool {
    task.resumable() && task.outcome().is_none()
}

/// The tasks of `project`'s board cut off, not working, each with when its
/// run started.
pub(crate) fn cut_off_tasks(project: &ProjectId, cx: &App) -> Vec<(u64, String)> {
    let Some(board) = Shared::global(cx).boards.board(project) else {
        return Vec::new();
    };
    crate::task::each(cx, |task, busy| {
        let started = (task.runs().last()?.visits().first()).map_or(0, |visit| visit.started_at);
        (board.holds(task.id()) && !busy && cut_off(task)).then(|| (started, task.id().to_string()))
    })
}

/// Resume each cut-off task of `project`'s board, oldest first, as places
/// on its team free.
pub(crate) fn resume_all(project: &ProjectId, cx: &mut App) {
    let cut_off = cut_off_tasks(project, cx);
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.boards.resume_all(project, cut_off));
    carry(fx, cx);
}

/// The first window holding `project`, and its shell.
fn holding(
    project: &ProjectId,
    cx: &App,
) -> Option<(gpui::AnyWindowHandle, gpui::Entity<crate::shell::Shell>)> {
    let (root, _) = local(project, cx)?;
    crate::windows::holding_root(&root, cx).into_iter().next()
}

/// Where project `project`'s board works and where it keeps its issues.
pub(crate) fn local(project: &ProjectId, cx: &App) -> Option<(PathBuf, PathBuf)> {
    board::local(Shared::global(cx).projects.get(project)?).ok()
}

/// The forge serving `root`, if any.
pub(crate) fn serving(root: &Path) -> Option<&'static dyn Connector> {
    let all = crate::features::connectors();
    onehand_core::connector::serving(all, root)
        .ok()
        .map(|at| all[at])
}

/// The issues in `file`, and the forge serving `root` if any. Blocking.
pub(crate) fn read_blocking(
    file: &Path,
    root: &Path,
) -> Result<(Issues, Option<&'static dyn Connector>), String> {
    let kept = onehand_core::issues::load_blocking(file)?;
    Ok((kept, serving(root)))
}

#[cfg(test)]
mod tests;
