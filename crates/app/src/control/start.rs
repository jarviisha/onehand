//! Starting a task off screen for a tool or a schedule: the workflow it
//! names, the preflight the launcher asks, and where the task landed.

use crate::task::Placed;
use gpui::App;
use onehand_core::issues::link;
use onehand_core::task::{Launch, Starting};
use onehand_core::workflow::{Brief, Template};
use std::path::PathBuf;

/// The library's workflow whose id is `id`, read.
pub(crate) fn template(id: &str, cx: &App) -> Result<Template, String> {
    crate::workflow::find(&crate::workflow::templates(cx), id)
        .cloned()
        .ok_or_else(|| format!("no workflow with id {id}; list_workflows gives them"))
}

/// A tool's start, said as the caller reads it.
pub(super) async fn start(
    window: gpui::AnyWindowHandle,
    shell: gpui::Entity<crate::shell::Shell>,
    root: PathBuf,
    template: Template,
    brief: Brief,
    issue: Option<onehand_core::task::IssueRef>,
    cx: &mut gpui::AsyncApp,
) -> Result<String, String> {
    let title = brief.title.clone();
    let starting = Starting {
        project: root,
        template,
        brief,
        origin: onehand_core::task::Origin::Tool,
        issue,
        grant: onehand_core::task::Grant::default(),
        agent: None,
        mode: None,
        column: None,
    };
    match start_task(window, shell, starting, cx).await? {
        (id, Placed::Started) => Ok(format!("Task {id} started: {title}")),
        (id, Placed::Queued(said)) => Ok(format!("Task {id} queued: {said}")),
        (_, Placed::Refused(why)) => Err(why),
    }
}

/// Start `starting` off screen in `window`, with what the launcher's
/// preflight finds of it there, and answer the task's id and where it
/// landed. What blocks it, the worktree it needs and its task are the tasks'
/// drive's.
pub(crate) async fn start_task(
    window: gpui::AnyWindowHandle,
    shell: gpui::Entity<crate::shell::Shell>,
    starting: Starting,
    cx: &mut gpui::AsyncApp,
) -> Result<(String, Placed), String> {
    start_task_as(onehand_core::task::new_id(), window, shell, starting, cx).await
}

/// [`start_task`], its task named `id`, minted by the caller. One naming an
/// issue takes it first, before anything is made: refused, it makes
/// nothing; failing before its task is kept, it gives the issue back.
pub(crate) async fn start_task_as(
    id: String,
    window: gpui::AnyWindowHandle,
    shell: gpui::Entity<crate::shell::Shell>,
    starting: Starting,
    cx: &mut gpui::AsyncApp,
) -> Result<(String, Placed), String> {
    let issue = starting.issue.clone();
    if let Some(issue) = &issue
        && let Err(why) = crate::holds::take(issue, link::take_for(&id, &id), cx).await
    {
        return Ok((id, Placed::Refused(why)));
    }
    let placed = place(&id, window, shell, starting, cx).await;
    let kept = cx.update(|cx| crate::task::task(&id, cx).is_some());
    if let Some(issue) = issue.filter(|_| !kept) {
        cx.update(|cx| {
            let back = link::give_back(issue.number, &id);
            let what = format!("Giving #{} back", issue.number);
            crate::holds::write(&issue, back, &what, cx);
        });
    }
    Ok((id, placed?))
}

/// Start `starting` as task `id`, and answer where it landed.
async fn place(
    id: &str,
    window: gpui::AnyWindowHandle,
    shell: gpui::Entity<crate::shell::Shell>,
    starting: Starting,
    cx: &mut gpui::AsyncApp,
) -> Result<Placed, String> {
    let told = cx.update(|cx| {
        let shell = shell.read(cx);
        let found = shell.run_preflight(
            &starting.project,
            Ok(starting.template.clone()),
            None,
            starting.agent.as_deref(),
            starting.mode.as_deref(),
            cx,
        );
        let check = shell.check_of(&starting.project);
        let first = crate::shell::first_agent(cx);
        let launch = Launch::off_screen(&found, starting, check, first);
        crate::task::start_off_screen(id.to_string(), launch, window, cx)
    });
    told.await.map_err(|_| "the task did not start".to_string())
}

#[cfg(test)]
mod tests;
