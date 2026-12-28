//! The tasks' drive as the app carries it out: every start asked for, the
//! place each task waits for, and what an ended run still holds, written,
//! looked up, watched and said here, and decided in
//! `onehand_core::task::tasks`.

use super::{Tasks, with_drive};
use crate::chat::session::{ChatEvent, ChatSession};
use futures::channel::oneshot;
use gpui::{AnyWindowHandle, App, BorrowAppContext as _, Entity, Subscription, Task as GpuiTask};
use onehand_core::base;
use onehand_core::git::snapshot;
use onehand_core::git::worktree::removal;
use onehand_core::issues::link;
use onehand_core::task::tasks::{
    Effect, Input, Judging, OffScreen, Placed, Signal, link as tasks_link,
};
use onehand_core::task::{Launch, Task, marks, queue};
use onehand_core::workflow::Failure;
use onehand_core::workspace::WorkspaceDrive;
use onehand_ui::Overlays as _;

/// What watches a run that ended while its session's turn still goes: the
/// session's events, its release, and the drain limit's clock.
pub(super) struct Drain {
    _watch: Vec<Subscription>,
    _limit: GpuiTask<()>,
}

/// Keep `task`, new, and ask for its place from `window`: the one way in for
/// a task that did not exist before, whatever started it.
pub(crate) fn submit(task: Task, window: AnyWindowHandle, cx: &mut App) {
    let id = task.id().to_string();
    super::add(task, cx);
    request(id, window, cx);
}

/// Start `launch` off screen as task `id`, from `window`, answering where it
/// landed once that is known.
pub(crate) fn start_off_screen(
    id: String,
    launch: Result<Launch, String>,
    window: AnyWindowHandle,
    cx: &mut App,
) -> oneshot::Receiver<Placed> {
    let told = told(&id, cx);
    with_drive(cx, |d| ((), d.start_off_screen(id, launch, window)));
    told
}

/// Where task `id` lands, once it is told.
fn told(id: &str, cx: &mut App) -> oneshot::Receiver<Placed> {
    let (tell, told) = oneshot::channel();
    cx.default_global::<Tasks>()
        .told
        .insert(id.to_string(), tell);
    told
}

/// Start task `id` once its place is free, saying in `window` what happens.
/// It starts in `window`, or, when it waited, in the window it was asked
/// from, if that is still open.
fn request(id: String, window: AnyWindowHandle, cx: &mut App) {
    with_drive(cx, |d| ((), d.request(&id, window)));
}

/// Task `id`, holding its place, could not start for `why`, of `kind`: the
/// drive says whether its run ends failed or its place only passes on.
pub(crate) fn not_started(id: String, why: String, kind: Failure, cx: &mut App) {
    with_drive(cx, |d| {
        ((), d.not_started(&id, why, kind, onehand_core::Now::read()))
    });
}

/// Tell the tasks' drive what the world found, and carry out what it says.
/// What removing a task's worktree came to, carried to the task and to the
/// project recording it.
fn removed_worktree(input: Input<AnyWindowHandle>, cx: &mut App) {
    if !cx.has_global::<Tasks>() {
        return;
    }
    let (fx, said) = cx.update_global::<Tasks, _>(|t, cx| {
        cx.update_global::<crate::state::Shared, _>(|shared, _| {
            onehand_core::task::tasks::link::worktree_removed(
                &mut t.drive,
                &mut shared.projects,
                input,
            )
        })
    });
    crate::projects::carry(said, cx);
    perform(fx, None, cx);
}

fn feed(input: Input<AnyWindowHandle>, cx: &mut App) {
    with_drive(cx, |d| ((), d.handle(input)));
}

/// Do what the tasks' drive said, in order. `session` is the session of the
/// run that just ended, if that is what this answers.
pub(super) fn perform(
    effects: Vec<Effect<AnyWindowHandle>>,
    session: Option<&Entity<ChatSession>>,
    cx: &mut App,
) {
    for effect in effects {
        match effect {
            Effect::Save(task) => {
                // Ended with a pull request: read it now, not the next turn.
                // One on an issue is once the issue names it.
                let delivered = task.delivered_pull().filter(|_| task.issue().is_none());
                let pulls = &crate::state::Shared::global(cx).pulls;
                if delivered.is_some_and(|pull| pulls.known(&pull.url).is_none()) {
                    cx.defer(crate::pulls::look);
                }
                let written = cx.global::<Tasks>().writer.save_said(*task);
                cx.spawn(async move |cx| {
                    let written = written.await;
                    cx.update(|cx| feed(Input::Saved(written), cx));
                })
                .detach();
            }
            Effect::SaveDismissed(task) => {
                let id = task.id().to_string();
                let written = cx.global::<Tasks>().writer.save_said(*task);
                cx.spawn(async move |cx| {
                    let written = written.await;
                    cx.update(|cx| feed(Input::Dismissed { task: id, written }, cx));
                })
                .detach();
            }
            Effect::Remove(id) => cx.global::<Tasks>().writer.remove(id),
            Effect::DropMarks { dir, repo, id } => cx
                .background_executor()
                .spawn(async move {
                    let at = if dir.is_dir() { dir } else { repo };
                    if let Err(why) = marks::drop_blocking(&at, &id) {
                        eprintln!("onehand: the marks of an old task were not dropped: {why}");
                    }
                })
                .detach(),
            Effect::FindPlace { task, dir, window } => {
                cx.spawn(async move |cx| {
                    let place = cx
                        .background_executor()
                        .spawn(async move { queue::place_blocking(&dir) })
                        .await;
                    cx.update(|cx| {
                        let window_open =
                            crate::windows::with_shell(window, cx, |_, _, _| ()).is_some();
                        feed(
                            Input::PlaceFound {
                                task,
                                place,
                                window,
                                window_open,
                            },
                            cx,
                        );
                    });
                })
                .detach();
            }
            Effect::Cut(start) => {
                let launch = &start.launch;
                let (repo, title) = (launch.repo().to_path_buf(), launch.title().to_string());
                let repo_of_cut = repo.clone();
                // In the project's worktree folder, set on its page.
                let parent = crate::projects::worktree_parent(&repo, cx);
                let from = crate::projects::start_from(&repo, cx);
                cx.spawn(async move |cx| {
                    let made = cx
                        .background_executor()
                        .spawn(async move {
                            let forges = crate::features::connectors();
                            // Nobody is there to take the last copy of a
                            // branch that cannot be fetched, nor to cancel.
                            let never = base::Stop::default();
                            let start = base::settle_blocking(&repo, &from, forges, &never)
                                .map_err(|why| why.to_string())?;
                            let parent = parent.as_deref();
                            onehand_core::task::cut_blocking(&repo, &title, parent, forges, start)
                        })
                        .await;
                    cx.update(|cx| {
                        // The worktree is its project's from the moment it is
                        // cut, whatever becomes of the task.
                        if let Ok(cut) = &made {
                            crate::projects::record_cut(
                                &repo_of_cut,
                                cut,
                                start.launch.issue(),
                                cx,
                            );
                        }
                        feed(Input::Cut { start, made }, cx)
                    });
                })
                .detach();
            }
            Effect::Keep(start) => keep(start, cx),
            Effect::JudgeRemoval(asked) => judge_removal(asked, cx),
            Effect::ConfirmRemoval {
                task,
                facts,
                judged,
                window,
            } => cx.defer(move |cx| {
                crate::windows::with_shell(window, cx, |shell, window, cx| {
                    shell.confirm_removal(task, *facts, judged, window, cx)
                });
            }),
            Effect::RemoveWorktree {
                task,
                repo,
                folder,
                branch,
                window,
            } => {
                // Not tied to the window: a removal that went is kept with
                // its task even when the window closed meanwhile.
                cx.spawn(async move |cx| {
                    let removed =
                        cx.background_executor()
                            .spawn({
                                let (folder, branch) = (folder.clone(), branch.clone());
                                async move {
                                    removal::remove_blocking(&repo, &folder, branch.as_deref())
                                }
                            })
                            .await;
                    let input = Input::WorktreeRemoved {
                        task,
                        window,
                        folder,
                        branch,
                        removed,
                    };
                    // To the task, and to its project, which forgets the
                    // worktree gone: core's link.
                    cx.update(|cx| removed_worktree(input, cx));
                })
                .detach();
            }
            Effect::Drive { task, window } => drive(task, window, cx),
            Effect::WatchDrain { task, limit } => watch_drain(task, limit, session, cx),
            Effect::Pin {
                task,
                dir,
                refs,
                from,
            } => {
                cx.spawn(async move |cx| {
                    let pinned = cx
                        .background_executor()
                        .spawn(async move { snapshot::pin_blocking(&dir, &refs) })
                        .await;
                    cx.update(|cx| feed(Input::Pinned { task, from, pinned }, cx));
                })
                .detach();
            }
            Effect::Defer(input) => cx.defer(move |cx| feed(input, cx)),
            Effect::Told { task, placed } => tell(&task, placed, cx),
            Effect::CloseSession { uids, window } => cx.defer(move |cx| {
                crate::windows::with_shell(window, cx, |shell, window, cx| {
                    for uid in uids {
                        shell.close_finished(uid, window, cx);
                    }
                });
            }),
            Effect::Signal(signal) => say(signal, cx),
            Effect::Refresh => cx.refresh_windows(),
            // Deferred: the run given room may be the one whose effects
            // are being carried, its drive not to be entered again inside.
            Effect::GiveRoom { task } => cx.defer(move |cx| {
                super::carrier::feed(&task, onehand_core::task::drive::Input::RoomGiven, cx)
            }),
            // The board of the project there may have room for its To do
            // again; deferred, as the tasks may be lent while this is said.
            Effect::RoomFreed { repo } => cx.defer(move |cx| {
                if let Some(project) = crate::projects::of(&repo, cx) {
                    crate::board::look(&project.id, cx);
                }
            }),
        }
    }
}

/// Keep task `task`'s project in `window`'s workspace and the task with it,
/// through their link; the window gone, with no workspace.
fn keep(start: OffScreen<AnyWindowHandle>, cx: &mut App) {
    let project = crate::projects::of(start.launch.dir(), cx);
    let link = move |workspace: Option<&mut WorkspaceDrive>, start, cx: &mut App| {
        cx.update_global::<Tasks, _>(|t, _| {
            let (fx, kept) = tasks_link::keep(&mut t.drive, workspace, project.as_ref(), start);
            (kept, fx)
        })
    };
    let window = start.window;
    let asked = start.clone();
    let in_window = crate::windows::with_shell(window, cx, |shell, window, cx| {
        shell.with_workspace(
            |workspace, cx| {
                let (kept, out) = link(Some(workspace), asked, cx);
                (out, kept)
            },
            window,
            cx,
        )
    });
    let fx = match in_window {
        Some(fx) => fx,
        None => link(None, start, cx).1,
    };
    perform(fx, None, cx);
}

/// Judge the removal `asked`: its worktree's top found off the UI thread,
/// what uses it read from every window, then the forge and git asked off
/// it; what it came to told to the drive, `None` when the window it was
/// pressed in went meanwhile.
fn judge_removal(asked: Judging<AnyWindowHandle>, cx: &mut App) {
    let window = asked.window;
    cx.spawn(async move |cx| {
        let folder = cx
            .background_executor()
            .spawn({
                let dir = asked.dir.clone();
                async move { removal::top_blocking(&dir) }
            })
            .await;
        let reading = cx.update(|cx| {
            let (users, processes) = crate::windows::with_shell(window, cx, |shell, _, cx| {
                shell.folder_users(&folder, cx)
            })?;
            Some(onehand_core::task::tasks::Asked {
                repo: asked.repo.clone(),
                folder,
                branch: asked.branch.clone(),
                forge: asked.forge.as_deref().and_then(|name| {
                    onehand_core::connector::named(crate::features::connectors(), name)
                }),
                users,
                processes,
            })
        });
        let judged = match reading {
            Some(reading) => {
                let (facts, judged) = cx
                    .background_executor()
                    .spawn(async move { reading.judge_blocking() })
                    .await;
                Some((Box::new(facts), judged))
            }
            None => None,
        };
        let input = Input::Judged { asked, judged };
        cx.update(|cx| feed(input, cx));
    })
    .detach();
}

/// Answer whoever asked where task `id` landed, if anybody did.
fn tell(id: &str, placed: Placed, cx: &mut App) {
    if let Some(tell) = cx.update_global::<Tasks, _>(|t, _| t.told.remove(id)) {
        let _ = tell.send(placed);
    }
}

/// Drive task `id`, which holds its place, in `window`. Its refusal is said
/// in the window, and comes back to the drive as a start that failed.
fn drive(id: String, window: AnyWindowHandle, cx: &mut App) {
    let task = id.clone();
    let driven = crate::windows::with_shell(window, cx, |shell, window, cx| {
        shell.drive_task(task, window, cx)
    });
    match driven {
        Some(started) => feed(Input::Driven { task: id, started }, cx),
        None => feed(Input::NotDriven(id), cx),
    }
}

/// Tell the drive once task `id`'s session's turn is over, the session goes,
/// or `limit` runs out, whichever is first.
fn watch_drain(
    id: String,
    limit: std::time::Duration,
    session: Option<&Entity<ChatSession>>,
    cx: &mut App,
) {
    let drained = {
        let id = id.clone();
        move |cx: &mut App| {
            let id = id.clone();
            cx.defer(move |cx| {
                cx.update_global::<Tasks, _>(|t, _| t.draining.remove(&id));
                feed(Input::Drained(id), cx);
            });
        }
    };
    let Some(session) = session else {
        return drained(cx);
    };
    let late = drained.clone();
    let limit = cx.spawn(async move |cx| {
        cx.background_executor().timer(limit).await;
        cx.update(|cx| late(cx));
    });
    let on_event = drained.clone();
    let watch = cx.subscribe(session, move |_, event: &ChatEvent, cx| {
        use onehand_core::chat::drive::Signal as S;
        match event {
            ChatEvent::Session(S::TurnEnded | S::Disconnected(_)) => on_event(cx),
            ChatEvent::Session(
                S::Appended
                | S::AwaitingUser(_)
                | S::PickRefused(_)
                | S::CycleEnded
                | S::StopRefused(_)
                | S::EarlierFailed(_)
                | S::SaveFailed(_)
                | S::CodeFailed(_)
                | S::RenameFailed(_)
                | S::Switched { .. }
                | S::SwitchFailed(_)
                | S::HandoffFailed(_),
            )
            | ChatEvent::OpenFile(_)
            | ChatEvent::Fork(_)
            | ChatEvent::HostSession(_)
            | ChatEvent::HostBusy
            | ChatEvent::RestartHost(_)
            | ChatEvent::Look(_)
            | ChatEvent::Unsent(_)
            | ChatEvent::OpenSubagent(_)
            | ChatEvent::SwitchAgent(_) => {}
        }
    });
    let gone = cx.observe_release(session, move |_, cx| drained(cx));
    cx.update_global::<Tasks, _>(|t, _| {
        t.draining.insert(
            id,
            Drain {
                _watch: vec![watch, gone],
                _limit: limit,
            },
        );
    });
}

/// Say `signal` where it belongs, in this front end's words.
fn say(signal: Signal<AnyWindowHandle>, cx: &mut App) {
    let toast = |window: AnyWindowHandle, note, cx: &mut App| {
        let _ = window.update(cx, |_, window, cx| window.toast(note, cx));
    };
    match signal {
        Signal::Queued { window, said } => toast(window, crate::toast::info(said), cx),
        // Deferred: a Resume is pressed inside that window.
        Signal::NotResumed { window, why } => {
            cx.defer(move |cx| crate::holds::refused(window, format!("Not resumed: {why}"), cx))
        }
        Signal::NotRemoved { window, why } => {
            let why = format!("Not removed, as things stand now: {}", why.join(" "));
            toast(window, crate::toast::warning(why), cx)
        }
        Signal::Removed {
            window,
            folder,
            branch,
            kept,
        } => {
            let folder = folder.display();
            let note = match (branch, kept) {
                (Some(branch), Some(why)) => crate::toast::warning(format!(
                    "Removed {folder}; the branch {branch} was kept: {why}"
                )),
                (Some(branch), None) => {
                    crate::toast::success(format!("Removed {folder} and {branch}"))
                }
                (None, _) => crate::toast::success(format!("Removed {folder}")),
            };
            toast(window, note, cx)
        }
        Signal::RemoveFailed { window, why } => toast(
            window,
            crate::toast::failed("Removing the worktree", why),
            cx,
        ),
        Signal::CheckEnded {
            window,
            project,
            passed,
        } => {
            let note = match passed {
                true => crate::toast::success(format!("Check passed in {project}")),
                false => crate::toast::warning(format!("Check failed in {project}")),
            };
            toast(window, note, cx);
        }
        // Ended with nobody necessarily watching: said on the desktop as well
        // as on the Tasks page.
        Signal::ScheduleEnded { name, said } => crate::chat::session::notify_scheduled(name, said),
        Signal::BoardEnded {
            project,
            issue,
            task,
            run,
            outcome,
        } => crate::board::ended(project, issue, task, run, outcome, cx),
        // Written in the order said, ahead of anything the board writes of
        // the same end, since the board's comes only after a later read.
        Signal::IssueEnded {
            issue,
            task,
            run,
            outcome,
            finishes,
            session,
            pull,
        } => {
            let owed = link::owed_by_end(
                issue.number,
                &task,
                &run,
                &outcome,
                finishes,
                session,
                pull.as_ref(),
            );
            let what = format!("Reporting to #{}", issue.number);
            if let Some((root, file)) = crate::board::local(&issue.project, cx) {
                // What it delivered is read once its issue names it.
                let then = crate::pulls::look;
                crate::holds::write_then(&root, file, owed, Some(what), then, cx);
            }
        }
        Signal::IssueBegan { issue, task, run } => {
            let what = format!("Noting the start on #{}", issue.number);
            let owed = link::owed_by_beginning(issue.number, &task, &run);
            crate::holds::write(&issue, owed, &what, cx);
        }
        Signal::IssueAskedAgain { issue } => {
            let what = format!("Keeping #{} open", issue.number);
            crate::holds::write(&issue, link::asked_again(issue.number), &what, cx);
        }
        Signal::IssueLetGo { issue, task } => {
            let what = format!("Giving #{} back", issue.number);
            crate::holds::write(&issue, link::let_go(issue.number, &task), &what, cx);
        }
        Signal::DismissFailed { window, why } => {
            toast(window, crate::toast::failed("Dismissing the task", why), cx)
        }
        Signal::SaveFailed(why) => eprintln!("onehand: could not write a task's file: {why}"),
        Signal::PinFailed(why) => eprintln!("onehand: a task's last mark was not pinned: {why}"),
    }
}
