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
use onehand_core::issues::work::{Mark, OnIssue};
use onehand_core::task::work::{Act, Next, pull_request_said};
use onehand_ui::{row, status_ink};

/// What a mark says, on hover and to assistive technology.
pub(crate) fn mark_said(mark: Mark) -> &'static str {
    match mark {
        Mark::AtWork => "A task is at work on it",
        Mark::Queued => "Its task waits for its place",
        Mark::NeedsPerson => "Its task needs you",
    }
}

/// The mark `mark` as a row draws it, its words on hover and to assistive
/// technology. Two shapes: one in `rest`, the row's quieter ink, while a
/// task works or waits for its place, those two told apart by their words
/// alone; a bell in the warning ink while it needs a person, so that one is
/// never told by its ink alone.
pub(crate) fn work_mark(
    id: impl Into<ElementId>,
    mark: Mark,
    rest: gpui::Hsla,
    cx: &App,
) -> AnyElement {
    let (icon, ink) = match mark {
        Mark::AtWork | Mark::Queued => (IconName::Loader, rest),
        Mark::NeedsPerson => (IconName::Bell, status_ink(cx).warning),
    };
    let said = mark_said(mark);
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
pub(super) fn work_line(doing: &Doing, next: &Next, open: bool, cx: &App) -> Option<AnyElement> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let warning = status_ink(cx).warning;
    let said_ink = match (next.muted, doing.work.mark(open)) {
        (true, _) => muted,
        (false, Some(Mark::NeedsPerson)) => warning,
        (false, Some(Mark::AtWork | Mark::Queued) | None) => theme.foreground,
    };
    let worked = doing.work.in_hand.as_ref();
    // The step by its place alone: the line above names it. Its words are
    // glued by no-break spaces, so a narrow column never strands its number.
    let place = worked.map(|worked| {
        let step = worked.work.step.as_ref();
        std::iter::once(worked.workflow.clone())
            .chain(step.map(|s| format!("step\u{a0}{}\u{a0}of\u{a0}{}", s.at, s.of)))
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
/// newest first: its workflow over how it stands, in the words a list of
/// tasks says it in, and when it last moved, pressed to show the task. The
/// issue's title is not said again: every task on it carries that.
pub(super) fn work_list(work: &OnIssue, cx: &mut Context<IssuesView>) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let left_out = work.earlier_left_out;
    let now = onehand_core::issues::now();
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
                    let stands = format!(
                        "{} · {}",
                        worked.work.group.section().heading(),
                        onehand_core::rel_time(now, worked.moved)
                    );
                    let whole = [worked.workflow.as_str(), stands.as_str()]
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
                        .tooltip(onehand_ui::tip(move |window, cx| {
                            Tooltip::new(whole.clone()).build(window, cx)
                        }))
                        .child(
                            div()
                                .text_size(onehand_ui::tokens::CHROME_TEXT)
                                .truncate()
                                .child(worked.workflow.clone()),
                        )
                        .child(div().text_xs().text_color(muted).truncate().child(stands))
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
