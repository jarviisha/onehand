//! What can be done with an issue, at the end of its trail: a session on
//! it, and in ⋯ what is done to the issue itself.
//!
//! What to offer is core's (`onehand_core::task::work::next_action`); what is
//! here draws it, and turns a press into the request it names.

use super::IssuesView;
use super::detail::Doing;
use crate::IssuesEvent;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, IntoElement, ParentElement, SharedString, Styled, Window,
    div,
};
use onehand_core::issues::LocalIssue;
use onehand_core::issues::drive::Change;
use onehand_core::issues::pulls::Lookup;
use onehand_core::task::work::{Act, Next};
use onehand_ui::Action;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Named as _;
use onehand_ui::Quiet as _;
use onehand_ui::Short as _;
use onehand_ui::ShortIcon as _;
use onehand_ui::{action, menu_below, menu_item, menu_refused};
use std::path::Path;

/// How many actions get a button of their own; the rest are in the ⋯ menu,
/// with what is done to the issue itself. One, because the actions share the
/// title's row.
const SHOWN: usize = 1;

impl IssuesView {
    /// *Add to board* for issue `number` of `root`: none while its project
    /// has no board, else offered, or refused while the board cannot be read,
    /// the issue is on it, or core will not have it there.
    pub(super) fn board_offer(
        &self,
        root: &Path,
        number: u64,
        cx: &App,
    ) -> Option<Result<(), String>> {
        let board = (self.board_of)(&self.files.get(root)?.file, cx)?;
        if let Some(why) = board.refused {
            return Some(Err(why));
        }
        if board.issues.contains(&number) {
            return Some(Err("On the board".into()));
        }
        let state = self.roots.get(root)?;
        let file = state.file.read(cx);
        let issues = file.issues.as_ref()?;
        Some(onehand_core::board::addable_issue(
            issues, file.forge, number,
        ))
    }

    /// Whether the board of `root`'s project may start `issue` once nothing
    /// holds it.
    pub(super) fn board_starts(&self, root: &Path, issue: &LocalIssue, cx: &App) -> bool {
        (self.files.get(root))
            .and_then(|kept| (self.board_of)(&kept.file, cx))
            .is_some_and(|board| board.may_start.contains(&issue.number()))
            && issue.accepted_once_let_go()
    }

    /// *Queue* for `issue` of `root`: none while its project has no board, it
    /// is closed, or it is on the board accepted or worked; else offered,
    /// or refused for what core says of the board, the issue, or where it
    /// stands on the board.
    pub(super) fn queue_offer(
        &self,
        root: &Path,
        issue: &LocalIssue,
        cx: &App,
    ) -> Option<Result<(), String>> {
        let board = (self.board_of)(&self.files.get(root)?.file, cx)?;
        let on = board.issues.contains(&issue.number());
        // On the board and accepted, or worked there: nothing to queue.
        if !issue.open() || (on && (issue.accepted() || issue.held().is_some())) {
            return None;
        }
        if let Some(why) = board.refused {
            return Some(Err(why));
        }
        if let Some(why) = issue.queue_refused() {
            return Some(Err(why.into()));
        }
        if let Some(why) = board.unqueued.get(&issue.number()) {
            return Some(Err(why.clone()));
        }
        if on {
            return Some(Ok(()));
        }
        let state = self.roots.get(root)?;
        let file = state.file.read(cx);
        let issues = file.issues.as_ref()?;
        Some(onehand_core::board::addable_issue(
            issues,
            file.forge,
            issue.number(),
        ))
    }
}

/// What *Queue* does, said where it is offered.
const QUEUE: &str = "Accept it to run as it reads now, last in To do when no column holds it";

/// The actions, at the end of the title's row: the first that has a button,
/// then ⋯ for the rest, *Edit* among them.
pub(super) fn actions(
    root: &Path,
    issue: &LocalIssue,
    doing: &Doing,
    publish_to: Option<&'static str>,
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let next = &doing.next;
    let number = issue.number();
    // No forge call gives a branch's address, so *Open branch* has nothing to
    // open; *Show task* stands beside it.
    let mut rest: Vec<Act> = next
        .primary
        .into_iter()
        .chain(next.secondary.clone())
        .filter(|act| *act != Act::OpenBranch)
        .collect();
    // *Queue*, while offered, takes the one button where the work asks for
    // nothing else: the rest go to ⋯.
    let asks = next.primary.is_some_and(|act| act != Act::OpenBranch);
    let queue = doing.queue == Some(Ok(())) && !asks;
    // *Edit*, *Hand on* and *Finish work* live in ⋯, never in a button of
    // their own; so do closing and reopening, and what changes the result,
    // until the work asks for it.
    let shown: Vec<Act> = rest
        .iter()
        .copied()
        .filter(|act| {
            next.primary == Some(*act)
                || !matches!(
                    act,
                    Act::Edit
                        | Act::HandOn
                        | Act::FinishWork
                        | Act::CloseIssue
                        | Act::ReopenIssue
                        | Act::ClosePull
                        | Act::LinkPull
                        | Act::CloseWhenMerged
                        | Act::KeepWhenMerged
                )
        })
        .take(if queue { 0 } else { SHOWN })
        .collect();
    let seen = (issue.title().to_string(), issue.body().to_string());
    rest.retain(|act| !shown.contains(act));
    div()
        .h_flex()
        .flex_none()
        .items_center()
        .gap_2()
        .children(
            shown
                .into_iter()
                .enumerate()
                .map(|(i, act)| act_button(("issue-action", i), act, number, doing, cx).quiet(cx)),
        )
        .when(queue, |row| {
            row.child(
                action("issue-queue")
                    .short()
                    .label("Queue")
                    .tooltip(QUEUE)
                    .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                        view.queue(number, seen.clone(), false, window, cx)
                    }))
                    .quiet(cx),
            )
        })
        .child(more_menu(root, issue, doing, rest, queue, publish_to, cx))
        .into_any_element()
}

fn tooltip(act: Act) -> Option<&'static str> {
    match act {
        Act::OpenWorkingSession => Some("Show the session on this issue"),
        Act::ResumeSession => Some("Open its conversation again"),
        Act::WorkOnIssue => Some("Start a session on it from the project's page"),
        Act::StartTask => Some("Start a task on this issue with a workflow you pick"),
        Act::RetryWithText => Some(
            "It changed since its task started: run the task again from its first step on the text it reads now",
        ),
        Act::ShowOnBoard => Some("Show the project's board"),
        Act::StartOnBoard => Some("Start it in its column of the board"),
        Act::Edit | Act::HandOn | Act::FinishWork | Act::CloseIssue | Act::ReopenIssue => None,
        Act::LinkPull => Some("Pick which pull request this work opened"),
        Act::MergePull => Some("Merge its pull request on the forge"),
        Act::OpenSession
        | Act::AnswerInSession
        | Act::Review
        | Act::Extend
        | Act::Stop
        | Act::ShowTask
        | Act::Resume
        | Act::Retry
        | Act::RetryCurrent
        | Act::RemoveWorktree
        | Act::CloseWhenMerged
        | Act::KeepWhenMerged
        | Act::OpenPullRequest
        | Act::ClosePull
        | Act::OpenBranch
        | Act::Refresh => None,
    }
}

fn act_button(
    id: (&'static str, usize),
    act: Act,
    number: u64,
    doing: &Doing,
    cx: &mut Context<IssuesView>,
) -> Action {
    let pressed = Pressed::of(act, number, doing);
    let button = action(id).short().label(act.label());
    let button = match tooltip(act) {
        Some(tip) => button.tooltip(tip),
        None => button,
    };
    button.on_click(
        cx.listener(move |view, _: &ClickEvent, window, cx| pressed.clone().run(view, window, cx)),
    )
}

/// A press of an action, holding the session it was drawn for, so it acts
/// on that one even if another took its place meanwhile.
#[derive(Clone)]
pub(super) struct Pressed {
    act: Act,
    number: u64,
    session: Option<String>,
    /// The task in hand, which a task's act is about.
    task: Option<String>,
    /// What held the issue, which letting it go is about.
    holder: Option<onehand_core::issues::Holder>,
    /// Whose result the issue stands on, which linking and what a merge does
    /// are about.
    finished: Option<(
        onehand_core::issues::Holder,
        Option<onehand_core::issues::PullRef>,
    )>,
    /// The pull request the issue stands on, free.
    stands_on: Option<String>,
    /// Those a lookup left to pick from.
    found: Vec<onehand_core::connector::PullRequest>,
    /// Where the pull request is, once read.
    pub(super) url: Option<String>,
}

impl Pressed {
    pub(super) fn of(act: Act, number: u64, doing: &Doing) -> Self {
        Self {
            act,
            number,
            session: doing.session.clone(),
            holder: doing.holder.clone(),
            task: doing.work.in_hand.as_ref().map(|w| w.task.clone()),
            finished: doing.finished.clone(),
            stands_on: doing.stands_on().map(|pull| pull.url.clone()),
            found: match doing.work.pull.as_ref().and_then(|on| on.looked.as_ref()) {
                Some(Lookup::Offered(found)) => found.clone(),
                Some(Lookup::None | Lookup::One(_) | Lookup::Failed(_)) | None => Vec::new(),
            },
            // The one it stands on before the one its task's run kept, which
            // a person may have replaced.
            url: (doing.stands_on().map(|pull| pull.url.clone()))
                .or_else(|| doing.pull_request().map(|pr| pr.url.clone()))
                .or_else(|| {
                    let kept = doing.work.in_hand.as_ref()?.kept.as_ref()?;
                    Some(kept.url.clone())
                })
                .or_else(|| Some(doing.finished.as_ref()?.1.as_ref()?.url.clone())),
        }
    }

    pub(super) fn run(
        self,
        view: &mut IssuesView,
        window: &mut Window,
        cx: &mut Context<IssuesView>,
    ) {
        let number = self.number;
        match self.act {
            Act::WorkOnIssue => view.ask_to_work(number, window, cx),
            Act::StartTask => view.start_task(number, window, cx),
            // It speaks for the holder it was drawn with, since a menu left
            // open outlives that; whether it is at work is read now.
            Act::HandOn => {
                let change = Change::Release {
                    number,
                    seen: self.holder,
                    at_work: view.holder_at_work(number, cx),
                };
                let event = |root| IssuesEvent::LookAtBoard { root };
                view.change_told(change, event, window, cx)
            }
            Act::OpenWorkingSession | Act::ResumeSession => {
                if let Some(session) = self.session {
                    view.open_session(session, window, cx);
                }
            }
            // Where its session stands is read now, as for *Hand on*.
            Act::FinishWork => {
                if let Some(conversation) = self.session {
                    let standing = view.live.of(&conversation);
                    let change = Change::FinishBySession {
                        number,
                        conversation: conversation.clone(),
                        standing,
                    };
                    let event = move |root| IssuesEvent::LookUpPull {
                        root,
                        number,
                        conversation,
                    };
                    view.change_told(change, event, window, cx)
                }
            }
            Act::Edit => view.open_form(Some(number), window, cx),
            Act::CloseIssue => view.set_open(number, false, self.holder, window, cx),
            Act::ReopenIssue => view.set_open(number, true, self.holder, window, cx),
            Act::ShowOnBoard => view.tell_later(window, cx, |root| IssuesEvent::ShowBoard {
                root: root.to_path_buf(),
            }),
            Act::StartOnBoard => {
                view.tell_later(window, cx, move |root| IssuesEvent::StartOnBoard {
                    root: root.to_path_buf(),
                    number,
                })
            }
            Act::OpenSession
            | Act::AnswerInSession
            | Act::Review
            | Act::Extend
            | Act::Stop
            | Act::ShowTask
            | Act::Resume
            | Act::Retry
            | Act::RetryCurrent
            | Act::RetryWithText
            | Act::RemoveWorktree => {
                if let Some(id) = self.task {
                    view.tell_task(id, self.act, window, cx);
                }
            }
            Act::OpenPullRequest => {
                match self.url {
                    Some(url) => cx.open_url(&url),
                    // Neither the forge nor the run gave an address: said,
                    // not swallowed.
                    None => {
                        view.failed = Some((
                            "Opening the pull request",
                            "No address for it is known yet".into(),
                        ));
                        cx.notify();
                    }
                }
            }
            // Offered on one read open, whose address is known.
            Act::MergePull => {
                if let Some(url) = self.url {
                    view.tell_later(window, cx, |root| IssuesEvent::MergePull {
                        root: root.to_path_buf(),
                        url,
                    })
                }
            }
            Act::ClosePull => {
                if let Some(url) = self.url {
                    view.tell_later(window, cx, |root| IssuesEvent::ClosePull {
                        root: root.to_path_buf(),
                        url,
                    })
                }
            }
            Act::Refresh => view.refresh_pr(self.stands_on, window, cx),
            Act::CloseWhenMerged | Act::KeepWhenMerged => {
                if let Some((by, Some(pull))) = self.finished {
                    let change = Change::CloseWhenMerged {
                        number,
                        by,
                        pull,
                        on: self.act == Act::CloseWhenMerged,
                    };
                    view.change_told(change, |_| IssuesEvent::LookAtPulls, window, cx)
                }
            }
            Act::LinkPull => {
                if let Some((by, _)) = self.finished {
                    view.link_pull(number, by, self.found, window, cx)
                }
            }
            // Left out of what is offered, so a press never arrives.
            Act::OpenBranch => {}
        }
    }
}

/// One row of the ⋯ menu, in the order drawn.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum MoreRow {
    Act(Act),
    /// An act that refuses, for the reason given.
    Refused(Act, &'static str),
    AddToBoard,
    /// *Add to Backlog*, refused for the reason given.
    BoardRefused(String),
    /// *Queue*, offered while another act has the one button.
    Queue,
    /// *Queue*, refused for the reason given.
    QueueRefused(String),
    /// *Publish to* the forge named.
    Publish(&'static str),
    OpenInIssues,
    Separator,
    /// *Open on* the forge named.
    OpenOnForge(String),
    CopyLink,
}

impl MoreRow {
    /// The row's words, `board_starts` saying whether the project's board may
    /// take the issue once it is let go; none for a separator.
    pub(super) fn said(&self, board_starts: bool) -> Option<String> {
        Some(match self {
            // A menu row has no tooltip, and *Finish work*'s words alone would
            // not say the issue is let go.
            MoreRow::Act(Act::FinishWork) => {
                "Finish work: keep its result and free the issue".into()
            }
            MoreRow::Act(Act::HandOn) if board_starts => {
                "Hand on: the board may start it next".into()
            }
            MoreRow::Act(act) | MoreRow::Refused(act, _) => act.label().into(),
            MoreRow::AddToBoard | MoreRow::BoardRefused(_) => "Add to Backlog".into(),
            MoreRow::Queue | MoreRow::QueueRefused(_) => "Queue".into(),
            MoreRow::Publish(forge) => {
                format!("Publish to {forge}: open it there and keep the two in step")
            }
            MoreRow::OpenInIssues => "Open in Issues".into(),
            MoreRow::Separator => return None,
            MoreRow::OpenOnForge(forge) => format!("Open on {forge}"),
            MoreRow::CopyLink => "Copy link".into(),
        })
    }
}

/// What the ⋯ menu holds: the acts that got no button, *Queue* while it has
/// none (`queue`) and *Add to Backlog* while the project has a board,
/// publishing, the way to the Issues page from the tab, then where the issue
/// lives on its forge, parted from what is above it.
pub(super) fn more_rows(
    overflow: &[Act],
    next: &Next,
    queue: Option<&Result<(), String>>,
    board: Option<&Result<(), String>>,
    publish_to: Option<&'static str>,
    in_tab: bool,
    forge: Option<&str>,
) -> Vec<MoreRow> {
    let mut rows: Vec<MoreRow> = (overflow.iter().copied())
        .map(|act| match next.refused(act) {
            Some(why) => MoreRow::Refused(act, why),
            None => MoreRow::Act(act),
        })
        .collect();
    match queue {
        Some(Ok(())) => rows.push(MoreRow::Queue),
        Some(Err(why)) => rows.push(MoreRow::QueueRefused(why.clone())),
        None => {}
    }
    match board {
        Some(Ok(())) => rows.push(MoreRow::AddToBoard),
        Some(Err(why)) => rows.push(MoreRow::BoardRefused(why.clone())),
        None => {}
    }
    rows.extend(publish_to.map(MoreRow::Publish));
    if in_tab {
        rows.push(MoreRow::OpenInIssues);
    }
    if let Some(forge) = forge {
        if !rows.is_empty() {
            rows.push(MoreRow::Separator);
        }
        rows.push(MoreRow::OpenOnForge(forge.to_string()));
        rows.push(MoreRow::CopyLink);
    }
    rows
}

/// The ⋯ menu, drawing [`more_rows`].
fn more_menu(
    root: &Path,
    issue: &LocalIssue,
    doing: &Doing,
    overflow: Vec<Act>,
    queue_has_button: bool,
    publish_to: Option<&'static str>,
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let number = issue.number();
    let forge = issue.link().map(|link| link.connector.clone());
    let board_starts = doing.board_starts;
    let view = cx.entity();
    // The tab leads to the page, where there is room to read the issue.
    let rows = more_rows(
        &overflow,
        &doing.next,
        (doing.queue.as_ref()).filter(|_| !queue_has_button),
        doing.board.as_ref(),
        publish_to,
        !doing.page,
        forge.as_deref(),
    );
    let seen = (issue.title().to_string(), issue.body().to_string());
    let pressed: Vec<(Act, Pressed)> = overflow
        .into_iter()
        .map(|act| (act, Pressed::of(act, number, doing)))
        .collect();
    let trigger = action("issue-more")
        .short_icon()
        .quiet_icon(false, cx)
        .loading(doing.publishing)
        .icon(onehand_ui::glyph(Icon::Ellipsis))
        .named("More actions");
    // Named by the project and the issue, so a menu held open across a switch
    // is one for this issue and never for whichever took its place.
    let id = SharedString::from(format!("issue-more-menu-{}-{number}", root.display()));
    div()
        .flex_none()
        .child(menu_below(id, trigger, move |mut menu, _, _| {
            for row in &rows {
                let said = row.said(board_starts).unwrap_or_default();
                let view = view.clone();
                menu = match row {
                    MoreRow::Act(act) => {
                        let Some((_, pressed)) = pressed.iter().find(|(a, _)| a == act) else {
                            continue;
                        };
                        let pressed = pressed.clone();
                        menu.item(menu_item(said).on_click(move |_, window, cx: &mut App| {
                            let pressed = pressed.clone();
                            view.update(cx, |view, cx| pressed.run(view, window, cx))
                        }))
                    }
                    MoreRow::AddToBoard => {
                        menu.item(menu_item(said).on_click(move |_, window, cx: &mut App| {
                            view.update(cx, |view, cx| view.add_to_board(number, window, cx))
                        }))
                    }
                    MoreRow::Queue => {
                        let seen = seen.clone();
                        menu.item(menu_item(said).on_click(move |_, window, cx: &mut App| {
                            let seen = seen.clone();
                            view.update(cx, |view, cx| view.queue(number, seen, false, window, cx))
                        }))
                    }
                    MoreRow::BoardRefused(why) | MoreRow::QueueRefused(why) => {
                        menu.item(menu_refused(said, why.clone()))
                    }
                    MoreRow::Refused(_, why) => menu.item(menu_refused(said, *why)),
                    MoreRow::Publish(_) => {
                        menu.item(menu_item(said).on_click(move |_, _, cx: &mut App| {
                            view.update(cx, |view, cx| view.publish(number, cx))
                        }))
                    }
                    MoreRow::OpenInIssues => menu.item(
                        menu_item(said)
                            .icon(onehand_ui::glyph(Icon::Maximize))
                            .on_click(move |_, window, cx: &mut App| {
                                view.update(cx, |view, cx| view.open_in_issues(number, window, cx))
                            }),
                    ),
                    MoreRow::Separator => menu.separator(),
                    MoreRow::OpenOnForge(_) => menu.item(
                        menu_item(said)
                            .icon(onehand_ui::glyph(Icon::ExternalLink))
                            .on_click(move |_, _, cx: &mut App| {
                                view.update(cx, |view, cx| {
                                    view.with_url(number, |url, cx| cx.open_url(&url), cx)
                                })
                            }),
                    ),
                    MoreRow::CopyLink => menu.item(
                        menu_item(said)
                            .icon(onehand_ui::glyph(Icon::Copy))
                            .on_click(move |_, _, cx: &mut App| {
                                view.update(cx, |view, cx| {
                                    view.with_url(
                                        number,
                                        |url, cx| {
                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                                url,
                                            ))
                                        },
                                        cx,
                                    )
                                })
                            }),
                    ),
                };
            }
            menu
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests;
