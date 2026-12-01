//! The work on an issue, as its views draw it: the line saying where the
//! work in hand stands, the list of every task on the issue, and the mark a
//! list row carries while a task works it or waits on a person.
//!
//! Which task is in hand, what it waits on and what its pull request says are
//! core's; this only lays them out.

use super::super::IssuesView;
use super::Doing;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, InteractiveElement as _, IntoElement,
    ParentElement, StatefulInteractiveElement as _, Styled, div,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme, Icon, IconName, Sizable as _, StyledExt};
use onehand_core::issues::work::OnIssue;
use onehand_core::task::Group;
use onehand_core::task::work::{Act, Next, pull_request_said};
use onehand_ui::{row, status_ink};

/// What a list row says of the work on its issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// A task works it, or waits for its place to.
    AtWork,
    /// Its task waits on a person, or ended where one should look.
    NeedsPerson,
}

/// The mark for the work on an issue: by how its work in hand stands, and
/// none for an issue no task works or whose work is history.
pub(crate) fn mark_of(work: &OnIssue) -> Option<Mark> {
    match work.in_hand.as_ref()?.work.group {
        Group::Running | Group::Queued => Some(Mark::AtWork),
        Group::Waiting | Group::Ended => Some(Mark::NeedsPerson),
        Group::Finished => None,
    }
}

/// The mark `mark` as a row draws it, in `rest`, the row's quieter ink, while
/// a task works: a shape of its own for each, so neither is told by its ink
/// alone, and its words on hover and to assistive technology.
pub(crate) fn work_mark(
    id: impl Into<ElementId>,
    mark: Mark,
    rest: gpui::Hsla,
    cx: &App,
) -> AnyElement {
    let (icon, ink, said) = match mark {
        Mark::AtWork => (IconName::Loader, rest, "A task is at work on it"),
        Mark::NeedsPerson => (IconName::Bell, status_ink(cx).warning, "Its task needs you"),
    };
    div()
        .id(id)
        .flex_none()
        .role(gpui::accesskit::Role::Image)
        .aria_label(said)
        .tooltip(onehand_ui::tip(move |window, cx| {
            Tooltip::new(said).build(window, cx)
        }))
        .child(Icon::new(icon).xsmall().text_color(ink))
        .into_any_element()
}

/// Under an issue's facts, what its work in hand waits on, then where that
/// task is in its workflow and what its pull request says once read. `None`
/// for an issue with nothing to say there.
pub(super) fn work_line(doing: &Doing, next: &Next, cx: &App) -> Option<AnyElement> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let warning = status_ink(cx).warning;
    let said_ink = match (next.muted, mark_of(&doing.work)) {
        (true, _) => muted,
        (false, Some(Mark::NeedsPerson)) => warning,
        (false, Some(Mark::AtWork) | None) => theme.foreground,
    };
    let worked = doing.work.in_hand.as_ref();
    let place = worked.map(|worked| {
        let step = worked.work.step.as_ref();
        [Some(worked.workflow.clone()), step.map(|s| s.label.clone())]
            .into_iter()
            .flatten()
            .chain(step.map(|s| format!("step {} of {}", s.at, s.of)))
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    });
    let pull_request = doing
        .pr
        .as_ref()
        .and_then(|read| read.read.as_ref())
        .and_then(|read| read.as_ref().ok())
        .and_then(Option::as_ref)
        .map(pull_request_said);
    let meta: Vec<String> = place
        .into_iter()
        .chain(pull_request)
        .filter(|part| !part.is_empty())
        .collect();
    if !next.still_active && next.said.is_none() && meta.is_empty() {
        return None;
    }
    let line = |text: String, ink| {
        div()
            .text_size(onehand_ui::tokens::CHROME_TEXT)
            .text_color(ink)
            .child(text)
    };
    Some(
        div()
            .v_flex()
            .gap_1()
            .when(next.still_active, |lines| {
                lines.child(line(
                    "Closed while its task still works".to_string(),
                    warning,
                ))
            })
            .children(next.said.clone().map(|said| line(said, said_ink)))
            .when(!meta.is_empty(), |lines| {
                lines.child(div().text_xs().text_color(muted).child(meta.join(" · ")))
            })
            .into_any_element(),
    )
}

/// How many tasks have worked the issue, listed or not.
pub(super) fn count(work: &OnIssue) -> usize {
    usize::from(work.in_hand.is_some()) + work.earlier.len() + work.earlier_left_out
}

/// Every task on the issue, the one in hand first, then the earlier ones
/// newest first: its title over its workflow and how it stands, in the words
/// a list of tasks says it in, pressed to show the task.
pub(super) fn work_list(work: &OnIssue, cx: &mut Context<IssuesView>) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let left_out = work.earlier_left_out;
    div()
        .flex_none()
        .v_flex()
        .px_4()
        .py_3()
        .children(
            work.in_hand
                .iter()
                .chain(&work.earlier)
                .enumerate()
                .map(|(i, worked)| {
                    let task = worked.task.clone();
                    let said = [
                        worked.workflow.as_str(),
                        worked.work.group.section().heading(),
                    ]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                    row(false, cx)
                        .id(("issue-work", i))
                        .v_flex()
                        .gap_0p5()
                        .py_1p5()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(onehand_ui::tokens::CHROME_TEXT)
                                .truncate()
                                .child(worked.title.clone()),
                        )
                        .child(div().text_xs().text_color(muted).truncate().child(said))
                        .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                            view.tell_task(task.clone(), Act::ShowTask, window, cx)
                        }))
                }),
        )
        .when(left_out > 0, |list| {
            list.child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("and {left_out} more")),
            )
        })
        .into_any_element()
}
