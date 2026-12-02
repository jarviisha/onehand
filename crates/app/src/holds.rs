//! An issue's hold as the app carries it: a start takes its issue before it
//! makes anything, and waits for the file's own answer, since only the
//! write's read under the file's lock can say which of two racing starts
//! came first; what the work gives back afterwards is written and left.
//!
//! A project with no issues file here, one on a host or gone, keeps no
//! holds, so nothing there is refused by one.

use gpui::{App, AsyncApp};
use gpui_component::WindowExt as _;
use onehand_core::issues::Holder;
use onehand_core::issues::drive::Change;
use onehand_core::task::IssueRef;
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
    let (tell, told) = futures::channel::oneshot::channel();
    let change = Change::Take { number, by };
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
    match told.await {
        Ok(done) => done.map(|_| ()),
        Err(_) => Err(format!("#{number} was not taken")),
    }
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
    let Some((root, file)) = crate::board::local(&issue.project, cx) else {
        return;
    };
    let (what, at) = (what.to_string(), root.clone());
    let answer = move |done: Result<_, String>, cx: &mut App| {
        let Err(why) = done else {
            return;
        };
        let note = crate::toast::failed(&what, why);
        if let Some((window, _)) = crate::windows::holding_root(&at, cx).into_iter().next() {
            let _ = window.update(cx, |_, window, cx| window.push_notification(note, cx));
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

#[cfg(test)]
pub(crate) mod tests;
