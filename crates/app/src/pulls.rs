//! The pull requests' carrier: what
//! `onehand_core::issues::pulls::drive::PullsDrive` decides, carried out. It
//! gathers what the projects here delivered, reads each pull request off the
//! UI thread, times the turns, and writes and syncs what a merge comes to;
//! which and when are the drive's.

use crate::state::Shared;
use gpui::{App, BorrowAppContext as _};
use onehand_core::connector::Connector;
use onehand_core::issues::Holder;
use onehand_core::issues::drive::Change;
use onehand_core::issues::pulls::drive::{Ask, Effect, Input, Project, Reads, deliveries};
use onehand_core::issues::pulls::look_up_blocking;
use onehand_core::issues::{PullRef, sync};
use onehand_core::project::ProjectId;
use onehand_core::task::PrAsk;
use onehand_core::task::work::read_pull_request_blocking;
use std::path::{Path, PathBuf};

/// Look now at what was delivered, and read what was never read.
pub(crate) fn look(cx: &mut App) {
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.pulls.look());
    carry(fx, cx);
}

/// Read the pull request at `url` again.
pub(crate) fn refresh(url: &str, cx: &mut App) {
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.pulls.refresh(url));
    carry(fx, cx);
}

/// The close of the pull request at `url` is over: read what it is now.
pub(crate) fn close_over(url: &str, cx: &mut App) {
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.pulls.close_over(url));
    carry(fx, cx);
}

/// A person opened a task or an issue on the pull request `ask` names, or
/// asked for it again: read it now, on the one of `connectors` it names.
pub(crate) fn show(ask: PrAsk, connectors: &'static [&'static dyn Connector], cx: &mut App) {
    let forge = onehand_core::connector::named(connectors, &ask.forge);
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.pulls.show(ask, forge));
    carry(fx, cx);
}

/// The session on `conversation` finished its work on issue `number` of
/// project `id`: look once for the pull request it opened, from the branch of
/// the folder it ran in.
pub(crate) fn look_up(id: ProjectId, number: u64, conversation: String, cx: &mut App) {
    let Some((root, file)) = crate::board::local(&id, cx) else {
        return;
    };
    let connectors = crate::features::connectors();
    let worktrees = (Shared::global(cx).projects.get(&id))
        .map(|project| project.worktrees.clone())
        .unwrap_or_default();
    cx.spawn(async move |cx| {
        let named = conversation.clone();
        let found = cx
            .background_executor()
            .spawn(async move {
                let store = onehand_core::chat::conversations_dir();
                let (folder, _) = onehand_core::chat::find_conversation(&store, &named)?;
                Some(look_up_blocking(
                    connectors,
                    (&root, &file),
                    number,
                    &folder,
                    &worktrees,
                ))
            })
            .await;
        // One not kept names no folder, so no branch to ask by.
        let Some(found) = found else {
            return;
        };
        cx.update(|cx| {
            handle(
                Input::LookedUp {
                    id,
                    issue: number,
                    by: Holder::Session {
                        conversation: Some(conversation),
                    },
                    found,
                },
                cx,
            )
        });
    })
    .detach();
}

/// Hand `input` to the drive and carry out what it answers.
fn handle(input: Input, cx: &mut App) {
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.pulls.handle(input));
    carry(fx, cx);
}

fn carry(fx: Vec<Effect>, cx: &mut App) {
    for effect in fx {
        match effect {
            Effect::Gather => gather(cx),
            Effect::Read(asks) => read(asks, cx),
            Effect::Show { ask, forge } => {
                cx.spawn(async move |cx| {
                    let (ask, read) = cx
                        .background_executor()
                        .spawn(async move {
                            let read = read_pull_request_blocking(forge, &ask);
                            (ask, read)
                        })
                        .await;
                    let now = onehand_core::Now::read();
                    cx.update(|cx| handle(Input::Shown { ask, read, now }, cx));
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
            Effect::Write { id, change } => write(id, change, cx),
            Effect::Sync { id } => sync(id, cx),
            Effect::Changed => cx.refresh_windows(),
        }
    }
}

/// How well what the tasks of the projects at `roots` delivered is known. One
/// not kept here is read by nothing, so nothing is waited for from it.
pub(crate) fn reads(roots: &[PathBuf], cx: &App) -> Reads {
    let shared = Shared::global(cx);
    let kept: Vec<PathBuf> = (shared.projects.iter())
        .filter_map(|project| Some(onehand_core::board::local(project).ok()?.0))
        .filter(|root| roots.contains(root))
        .collect();
    shared.pulls.reads(&kept, &on_no_issue(cx))
}

/// What each task on no issue delivered, with its project's folder.
fn on_no_issue(cx: &App) -> Vec<(PathBuf, PullRef)> {
    crate::task::each(cx, |task, _| {
        let pull = task.delivered_pull()?;
        (task.issue().is_none()).then(|| (task.setup().repo.clone(), pull))
    })
}

/// Read the issues of every project a window holds, with the forge serving
/// each and what its tasks on no issue delivered.
fn gather(cx: &mut App) {
    let held: Vec<(ProjectId, PathBuf, PathBuf)> = (Shared::global(cx).projects.iter())
        .filter_map(|project| {
            let (root, file) = onehand_core::board::local(project).ok()?;
            Some((project.id.clone(), root, file))
        })
        .filter(|(_, root, _)| !crate::windows::holding_root(root, cx).is_empty())
        .collect();
    let mut tasks = on_no_issue(cx);
    cx.spawn(async move |cx| {
        let (read, unread) = cx
            .background_executor()
            .spawn(async move {
                let mut unread = Vec::new();
                let read = (held.into_iter())
                    .filter_map(|(id, root, file)| {
                        let (issues, forge) = match crate::board::read_blocking(&file, &root) {
                            Ok(read) => read,
                            Err(why) => {
                                eprintln!("onehand: {why}");
                                unread.push((id, root));
                                return None;
                            }
                        };
                        let mine = tasks.extract_if(.., |(repo, _)| *repo == root);
                        let project = Project {
                            id,
                            forge,
                            deliveries: deliveries(&issues),
                            tasks: mine.map(|(_, pull)| pull).collect(),
                            root,
                        };
                        Some((project, issues))
                    })
                    .collect::<Vec<_>>();
                (read, unread)
            })
            .await;
        cx.update(|cx| {
            // Closed since by whatever closed it, an issue leaves the column
            // its entry still stands in.
            for (project, issues) in &read {
                let at_work = |task: &str| crate::task::is_working(task, cx);
                let due = (Shared::global(cx).boards.board(&project.id))
                    .is_some_and(|board| board.closed_at_rest(issues, &at_work));
                if due {
                    crate::board::look(&project.id, cx);
                }
            }
            let read = read.into_iter().map(|(project, _)| project).collect();
            handle(Input::Gathered { read, unread }, cx);
        });
    })
    .detach();
}

/// Read each of `asks`, one after the other.
fn read(asks: Vec<Ask>, cx: &mut App) {
    cx.spawn(async move |cx| {
        for Ask { url, root, forge } in asks {
            let at = url.clone();
            let read = cx
                .background_executor()
                .spawn(async move { forge.pull_request_at_blocking(&root, &at) })
                .await;
            let now = onehand_core::Now::read();
            cx.update(|cx| handle(Input::Answered { url, read, now }, cx));
        }
        cx.update(|cx| handle(Input::TurnRead, cx));
    })
    .detach();
}

/// Write `change` into project `id`'s issues, said nowhere when it fails: a
/// merge is written again the next turn, and a link can be made by hand.
fn write(id: ProjectId, change: Change, cx: &mut App) {
    let Some((root, file)) = crate::board::local(&id, cx) else {
        return;
    };
    let linked = matches!(change, Change::LinkPull { .. });
    let then = move |cx: &mut App| match linked {
        true => look(cx),
        // Closed, its entry goes to Done.
        false => crate::board::look(&id, cx),
    };
    crate::holds::write_then(&root, file, change, None, then, cx);
}

/// Keep project `id`'s issues in step with their forge, a merge having maybe
/// closed one there.
fn sync(id: ProjectId, cx: &mut App) {
    let place = crate::board::local(&id, cx);
    cx.spawn(async move |cx| {
        let done = cx
            .background_executor()
            .spawn(async move {
                let (root, file) = place.ok_or("the project is not kept here")?;
                sync_blocking(&root, &file)?;
                Ok::<_, String>(file)
            })
            .await;
        cx.update(|cx| {
            let landed = match done {
                Ok(file) => {
                    onehand_issues::reload(&file, cx);
                    crate::board::look(&id, cx);
                    true
                }
                Err(why) => {
                    eprintln!("onehand: syncing after a merge: {why}");
                    false
                }
            };
            handle(Input::Synced { id, landed }, cx);
        });
    })
    .detach();
}

fn sync_blocking(root: &Path, file: &Path) -> Result<(), String> {
    let forge = crate::board::serving(root).ok_or("no forge serves the project")?;
    sync::sync_blocking(file, root, forge, onehand_core::issues::now()).map(|_| ())
}

#[cfg(test)]
mod tests;
