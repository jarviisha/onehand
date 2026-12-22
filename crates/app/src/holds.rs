//! An issue's hold as the app carries it: a start takes its issue before it
//! makes anything, and waits for the file's own answer, since only the
//! write's read under the file's lock can say which of two racing starts
//! came first; what the work gives back afterwards is written and left.
//!
//! A project with no issues file here, one on a host or gone, keeps no
//! holds, so nothing there is refused by one.

use gpui::{App, AsyncApp};
use onehand_core::issues::Holder;
use onehand_core::issues::drive::{Applied, Change};
use onehand_core::task::IssueRef;
use onehand_ui::Overlays as _;
use std::path::{Path, PathBuf};

/// Take `issue` for `by`: refused with why while other work holds it or it
/// is closed.
pub(crate) async fn take(issue: &IssueRef, by: Holder, cx: &mut AsyncApp) -> Result<(), String> {
    let project = issue.project.clone();
    let Some((root, file)) = cx.update(|cx| crate::board::local(&project, cx)) else {
        return Ok(());
    };
    take_in(&root, file, issue.number, by, cx).await
}

/// [`take`], for issue `number` of the issues file `file` of the project at
/// `root`.
pub(crate) async fn take_in(
    root: &Path,
    file: PathBuf,
    number: u64,
    by: Holder,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let change = Change::Take { number, by };
    write_told(root, file, change, cx).await.map(|_| ())
}

/// Write `change` into the issues file `file` of the project at `root`, and
/// wait for what it came to.
pub(crate) async fn write_told(
    root: &Path,
    file: PathBuf,
    change: Change,
    cx: &mut AsyncApp,
) -> Result<Applied, String> {
    let (tell, told) = futures::channel::oneshot::channel();
    cx.update(|cx| {
        let answer = move |done, _: &mut App| {
            let _ = tell.send(done);
        };
        onehand_issues::write(
            root,
            file,
            change,
            crate::features::connectors(),
            answer,
            cx,
        );
    });
    told.await
        .unwrap_or_else(|_| Err("The issue was not written".into()))
}

/// Take `issue`, when there is one, for `by`, then `go` with what the take
/// came to: at once with no issue.
pub(crate) fn then(
    issue: Option<IssueRef>,
    by: Holder,
    go: impl FnOnce(Result<(), String>, &mut App) + 'static,
    cx: &mut App,
) {
    let Some(issue) = issue else {
        return go(Ok(()), cx);
    };
    cx.spawn(async move |cx| {
        let taken = take(&issue, by, cx).await;
        cx.update(|cx| go(taken, cx));
    })
    .detach();
}

/// Write `change` into `issue`'s file and leave it: a failure is said, as
/// `what` went wrong, in a window holding the project.
pub(crate) fn write(issue: &IssueRef, change: Change, what: &str, cx: &mut App) {
    if let Some((root, file)) = crate::board::local(&issue.project, cx) {
        write_in(&root, file, change, what, cx);
    }
}

/// [`write`], into the issues file `file` of the project at `root`.
pub(crate) fn write_in(root: &Path, file: PathBuf, change: Change, what: &str, cx: &mut App) {
    write_then(root, file, change, Some(what.to_string()), |_| {}, cx);
}

/// [`write_in`], then `then` once the change is written; a refusal is said
/// as failing `what`, or nowhere with none.
pub(crate) fn write_then(
    root: &Path,
    file: PathBuf,
    change: Change,
    what: Option<String>,
    then: impl FnOnce(&mut App) + 'static,
    cx: &mut App,
) {
    let at = root.to_path_buf();
    let answer = move |done: Result<_, String>, cx: &mut App| {
        let Err(why) = done else {
            return then(cx);
        };
        let Some(what) = what else {
            return;
        };
        let note = crate::toast::failed(&what, why);
        if let Some((window, _)) = crate::windows::holding_root(&at, cx).into_iter().next() {
            let _ = window.update(cx, |_, window, cx| window.toast(note, cx));
        }
    };
    onehand_issues::write(
        root,
        file,
        change,
        crate::features::connectors(),
        answer,
        cx,
    );
}

/// Write what a write cut off by the last exit left owed to the issues of
/// every project here, read off the UI thread, each file's in order. Only
/// ends, give-backs and results recalled, each guarded by the ids it names,
/// so one landing after a newer start or mark changes nothing; nothing is taken, and no
/// hold taken since `booted`, the second the boot began, is given back.
pub(crate) fn settle(booted: u64, cx: &mut App) {
    let files: Vec<(PathBuf, PathBuf)> = (crate::state::Shared::global(cx).projects.iter())
        .filter_map(|project| onehand_core::board::local(project).ok())
        .collect();
    cx.spawn(async move |cx| {
        let read = cx
            .background_executor()
            .spawn(async move {
                (files.into_iter())
                    .filter_map(|(root, file)| {
                        let issues = onehand_core::issues::load_blocking(&file)
                            .inspect_err(|why| eprintln!("onehand: {why}"))
                            .ok()?;
                        Some((root, file, issues))
                    })
                    .collect::<Vec<_>>()
            })
            .await;
        cx.update(|cx| {
            for (root, file, issues) in read {
                for change in crate::task::owed_at_boot(&issues, booted, cx) {
                    write_in(&root, file.clone(), change, "Settling the issues", cx);
                }
            }
        });
    })
    .detach();
}

/// Task `id`, which took `issue` for a run that was then refused, holding
/// it again for the run it last made, so the hold names a run that is.
/// Always taken: the issue is that task's.
pub(crate) fn back_to_last_run(issue: &IssueRef, id: &str, cx: &mut App) {
    let Some(run) = crate::task::task(id, cx).and_then(|t| t.runs().last().map(|r| r.id.clone()))
    else {
        return;
    };
    let by = onehand_core::issues::link::take_for(id, &run);
    let change = Change::Take {
        number: issue.number,
        by,
    };
    write(issue, change, &format!("Holding #{}", issue.number), cx);
}

/// Say `why` a start was refused, in `window`, and, for a test, on that
/// window's shell.
pub(crate) fn refused(window: gpui::AnyWindowHandle, why: String, cx: &mut App) {
    #[cfg(test)]
    if let Some((_, shell)) = crate::windows::live(cx)
        .into_iter()
        .find(|(w, _)| *w == window)
    {
        shell.update(cx, |shell, _| shell.refused.push(why.clone()));
    }
    let _ = window.update(cx, |_, window, cx| {
        window.toast(crate::toast::warning(why), cx)
    });
}

#[cfg(test)]
pub(crate) mod tests;
