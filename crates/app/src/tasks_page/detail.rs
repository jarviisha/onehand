//! The task detail: one task in place of the Tasks page's cards, its head,
//! what it waits on approval for, its last run's visits with what each kept
//! and changed, and its earlier runs.

use super::{Press, TasksPage, TasksPageEvent, open_session, row_said, task_acts};
use crate::controls::Named as _;
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use crate::page_parts::page_card;
use crate::task::Row;
use crate::task::approval::{open_review, open_revise, press_continue};
use crate::tokens::LEADING_TIGHT;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    Styled, div,
};
use onehand_core::chat::now_secs;
use onehand_core::diff::Row as DiffRow;
use onehand_core::git::snapshot::{self, Change};
use onehand_core::rel_time;
use onehand_core::task::Group;
use onehand_core::task::work::{
    ANSWER_LINES, Act, PrSeen, UnderReview, last_lines, pull_request_said,
};
use onehand_core::task::{Approval, PrAsk};
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::ShortIcon as _;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

mod visits;

/// How many lines of a visit's output are drawn: their last ones, where an
/// output says how it ended.
const OUTPUT_LINES: usize = 60;

/// How many earlier runs a task's detail lists, its newest ones.
const EARLIER_SHOWN: usize = 20;

/// Something read off the UI thread: `None` while it is being read.
type Loaded<T> = Option<Result<T, String>>;

/// Where a run's marks are read: its worktree, then its project.
type Dirs = (PathBuf, PathBuf);

/// The task a detail shows, and what of it is opened.
pub(super) struct TaskDetail {
    pub(super) id: String,
    /// Visits opened, by run id and visit id.
    expanded: HashSet<(String, u32)>,
    /// Earlier runs opened, by id.
    earlier_open: HashSet<String>,
    /// What changed between two marks, once asked for.
    changes: HashMap<(String, String), Loaded<Vec<Change>>>,
    /// Files opened, by the two marks and the path, with their diffs.
    files: HashMap<(String, String, String), Loaded<Vec<DiffRow>>>,
    /// The pull request last asked to be read: as the detail opens on a task
    /// that opened one, and again once the task is on another run.
    pr_asked: Option<PrAsk>,
    /// Its fold rows' focus (its earlier runs, visits and files), by row:
    /// a tab stop each, made the first time the row is drawn and let go of
    /// with the detail.
    folds: std::cell::RefCell<HashMap<String, FocusHandle>>,
}

impl TaskDetail {
    /// Fold row `name`'s focus, made the first time the row is drawn.
    pub(super) fn fold_focus(&self, name: &str, cx: &mut App) -> FocusHandle {
        self.folds
            .borrow_mut()
            .entry(name.to_string())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }
}

impl TasksPage {
    fn detail_mut(&mut self) -> Option<&mut TaskDetail> {
        self.open.as_mut()
    }

    /// Show task `id` in place of the cards, or the cards again for `None`.
    pub(crate) fn open_task(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.open = id.clone().map(|id| TaskDetail {
            id,
            expanded: HashSet::new(),
            earlier_open: HashSet::new(),
            changes: HashMap::new(),
            files: HashMap::new(),
            pr_asked: None,
            folds: Default::default(),
        });
        cx.notify();
        self.read_pr(cx);
    }

    /// Have the pull request the shown task opened read, unless that was asked
    /// for already: asked each time the page is drawn, so a Retry's new run is
    /// read again. What it says is the pull requests' drive's to keep.
    pub(super) fn read_pr(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.open.as_mut() else {
            return;
        };
        let Some(ask) = crate::task::task(&detail.id, cx).and_then(|t| t.pull_request_ask()) else {
            return;
        };
        if detail.pr_asked.as_ref() == Some(&ask) {
            return;
        }
        detail.pr_asked = Some(ask.clone());
        let connectors = self.connectors;
        cx.defer(move |cx| crate::pulls::show(ask, connectors, cx));
    }

    /// Read the shown task's pull request again, after a read that failed.
    fn refresh_pr(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.detail_mut() else {
            return;
        };
        detail.pr_asked = None;
        self.read_pr(cx);
    }

    /// Open or close a visit; opening one pinned at both ends, `pinned`,
    /// reads what it changed, once.
    fn toggle_visit(
        &mut self,
        key: (String, u32),
        pinned: Option<(String, String)>,
        dirs: Dirs,
        cx: &mut Context<Self>,
    ) {
        let Some(detail) = self.detail_mut() else {
            return;
        };
        if !detail.expanded.remove(&key) {
            detail.expanded.insert(key);
            // Read again unless it is under way or landed: a failed read is
            // tried again on the next opening.
            let held = |pair: &(String, String)| {
                matches!(detail.changes.get(pair), Some(None | Some(Ok(_))))
            };
            if let Some(pair) = pinned.filter(|pair| !held(pair)) {
                detail.changes.insert(pair.clone(), None);
                let (from, to) = pair.clone();
                self.read_marks(
                    dirs,
                    move |dir| snapshot::changes_blocking(dir, &from, &to),
                    move |detail, read| {
                        detail.changes.insert(pair, Some(read));
                    },
                    cx,
                );
            }
        }
        cx.notify();
    }

    /// Open a changed file's diff, or close it.
    fn toggle_file(&mut self, key: (String, String, String), dirs: Dirs, cx: &mut Context<Self>) {
        let Some(detail) = self.detail_mut() else {
            return;
        };
        if detail.files.remove(&key).is_none() {
            detail.files.insert(key.clone(), None);
            let (from, to, path) = key.clone();
            self.read_marks(
                dirs,
                move |dir| snapshot::file_diff_blocking(dir, &from, &to, &path),
                move |detail, read| {
                    // Only into a file still open: one closed meanwhile stays closed.
                    if let Some(slot) = detail.files.get_mut(&key) {
                        *slot = Some(read);
                    }
                },
                cx,
            );
        }
        cx.notify();
    }

    fn toggle_earlier(&mut self, run: String, cx: &mut Context<Self>) {
        if let Some(detail) = self.detail_mut() {
            if !detail.earlier_open.remove(&run) {
                detail.earlier_open.insert(run);
            }
            cx.notify();
        }
    }

    /// Read something of a run's marks off the UI thread, in its worktree,
    /// or in its project once the worktree is gone, and `land` it in the
    /// detail if that is still open.
    fn read_marks<T: Send + 'static>(
        &mut self,
        (dir, repo): Dirs,
        read: impl FnOnce(&Path) -> Result<T, String> + Send + 'static,
        land: impl FnOnce(&mut TaskDetail, Result<T, String>) + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |page, cx| {
            let read = cx
                .background_executor()
                .spawn(async move { read(if dir.is_dir() { &dir } else { &repo }) })
                .await;
            let _ = page.update(cx, |page: &mut Self, cx| {
                if let Some(detail) = page.detail_mut() {
                    land(detail, read);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

/// Task `task`, listed as `row`, read as a page: a trail with the way back
/// to the cards and what can be done with it (one primary, one other, the
/// rest in ⋯), its title and one line of facts, what it waits on approval
/// for, its way out, its last run's timeline, then its earlier runs, each a
/// plain section.
pub(super) fn task_detail(
    detail: &TaskDetail,
    task: &onehand_core::task::Task,
    row: &Row,
    page: &TasksPage,
    cx: &mut Context<TasksPage>,
) -> Vec<gpui::AnyElement> {
    let last = task.runs().last();
    // What waits on the person below holds the view's one primary while it
    // shows, so the trail's first action steps down beside it.
    // Once Continue was pressed and waits for a team place, there is
    // nothing left to press here.
    let review = last
        .filter(|_| !crate::task::waits_for_place(task.id(), cx))
        .and_then(UnderReview::of)
        .map(|review| review_card(task.id(), row, &review, cx));
    // Once Extend was pressed and waits for a team place, the row's line
    // says so and there is nothing left to press here.
    let ran_out = last.filter(|_| row.extendable).and_then(|run| {
        let at = run.out_of_time_at()?;
        Some(out_of_time_card(task.id(), row, run, at, cx))
    });
    let way = last.and_then(|_| way_out(task, cx));
    let held =
        review.is_some() || ran_out.is_some() || way.as_ref().is_some_and(|(_, primary)| *primary);
    let mut out = vec![trail(task, row, held, cx).into_any_element()];
    out.push(
        div()
            .v_flex()
            .gap_1()
            .child(
                div()
                    .text_lg()
                    .font_weight(crate::tokens::TITLE_WEIGHT)
                    .line_height(gpui::relative(LEADING_TIGHT))
                    .child(row.title.clone()),
            )
            .child(facts(task, row, page, cx))
            .into_any_element(),
    );
    let Some((last, earlier)) = task.runs().split_last() else {
        return out;
    };
    out.extend(review);
    out.extend(ran_out);
    out.extend(way.map(|(section, _)| section));
    // Only a task at work has a visit under way: an open visit of any other
    // was cut off, by a quit or a lost session, before it could end.
    let live = match row.group {
        Group::Running | Group::Waiting => true,
        Group::Ended | Group::Queued | Group::Finished => false,
    };
    let title = last.label(task.runs().len());
    out.push(
        page_card(title, Some(last.visits().len()), None, cx)
            .children(visits::timeline(detail, last, live, cx))
            .into_any_element(),
    );
    if !earlier.is_empty() {
        let now = now_secs();
        let mut runs = div().v_flex().gap_2();
        for (n, run) in earlier.iter().enumerate().rev().take(EARLIER_SHOWN) {
            let open = detail.earlier_open.contains(&run.id);
            let ended = match &run.outcome {
                Some(outcome) => outcome.said_in(&run.template),
                None => "Cut off".to_string(),
            };
            let at = run
                .history
                .last()
                .map_or_else(String::new, |t| rel_time(now, t.at));
            let id = run.id.clone();
            let name = format!("task-earlier-{}", run.id);
            let focus = detail.fold_focus(&name, cx);
            runs = runs.child(
                onehand_ui::fold_row(name, &focus, run.label(n + 1))
                    .detail(ended)
                    .time(at)
                    .toggles(
                        open,
                        Rc::new(cx.listener(move |page: &mut TasksPage, _, _, cx| {
                            page.toggle_earlier(id.clone(), cx)
                        })),
                    ),
            );
            if open {
                runs = runs.child(
                    div()
                        .v_flex()
                        .gap_2()
                        .pl(onehand_ui::FOLD_ROW_INDENT)
                        // Ending where the last run's own box ends it.
                        .pr_2()
                        .mr_px()
                        .children(visits::timeline(detail, run, false, cx)),
                );
            }
        }
        let hidden = earlier.len().saturating_sub(EARLIER_SHOWN);
        let section = page_card("Earlier runs", Some(earlier.len()), None, cx)
            .child(onehand_ui::under_title(runs))
            .children(onehand_ui::cut_line(
                &onehand_ui::Cut::earlier(hidden).of(onehand_ui::Noun::new("run", "runs")),
                cx,
            ));
        out.push(section.into_any_element());
    }
    out
}

/// The detail's trail: the way back to the cards, then what can be done with
/// the task, the most fitting a primary (a secondary while `held`: a section
/// below holds the view's one primary), the next a secondary, the rest and
/// the removal of its worktree in ⋯. ⋯ is always drawn, so the removal, which
/// arrives once the pull request is read, shifts nothing.
fn trail(
    task: &onehand_core::task::Task,
    row: &Row,
    held: bool,
    cx: &mut Context<TasksPage>,
) -> gpui::Div {
    let project = row
        .project
        .file_name()
        .map(|name| SharedString::from(name.to_string_lossy().into_owned()));
    let back = onehand_ui::crumbs(
        onehand_ui::crumb_link("task-back", "Tasks", cx).on_click(
            cx.listener(|page: &mut TasksPage, _, window, cx| page.close_detail(window, cx)),
        ),
        project
            .into_iter()
            .chain([SharedString::from(row.name.clone())]),
        cx,
    );
    let acts = task_acts(row, true);
    let mut acts = acts.into_iter();
    let primary = acts.next().map(|act| {
        let button = act.button("task-detail", row, cx);
        match held {
            true => button.secondary(),
            false => button.primary(),
        }
    });
    let secondary = acts
        .next()
        .map(|act| act.button("task-detail", row, cx).secondary());
    let rest: Vec<(&'static str, Press)> =
        acts.map(|act| (act.label(), act.press(row, cx))).collect();
    let remove = removable(task, cx)
        .then(|| Rc::new(super::emit(task.id(), cx, TasksPageEvent::RemoveWorktree)) as Press);
    let empty = rest.is_empty() && remove.is_none();
    // What ⋯ holds and is still being read or done waits on ⋯ itself.
    let waits = matches!(
        crate::task::pressed(task.id(), cx),
        Some(Act::RemoveWorktree)
    );
    let more = crate::controls::menu_below(
        SharedString::from(format!("task-more-{}", task.id())),
        crate::controls::action("task-more")
            .short_icon()
            .quiet_icon(false, cx)
            .icon(Icon::Ellipsis)
            .named("More actions")
            .loading(waits)
            .refuses(empty.then_some("Nothing more to do with this task")),
        move |mut menu, _, _| {
            for (label, press) in &rest {
                let press = press.clone();
                menu = menu.item(
                    crate::controls::menu_item(*label)
                        .on_click(move |event, window, cx| press(event, window, cx)),
                );
            }
            if let Some(press) = &remove {
                let press = press.clone();
                if !rest.is_empty() {
                    menu = menu.separator();
                }
                menu = menu.removal(Act::RemoveWorktree.label(), move |event, window, cx| {
                    press(event, window, cx)
                });
            }
            menu
        },
    );
    onehand_ui::strip(cx)
        .px_0()
        .child(back)
        .child(div().flex_1())
        .children(primary)
        .children(secondary)
        .child(more)
}

/// Whether its issue's view would offer removing `task`'s worktree, by
/// core's rule, given the pull request `detail` read: never before it is
/// read and merged.
fn removable(task: &onehand_core::task::Task, cx: &App) -> bool {
    let PrSeen::Read(pr) = seen(task, cx) else {
        return false;
    };
    crate::task::work_now(task, cx).removal_offered(pr)
}

/// The way out core gives `task`, from what it is doing now and its pull
/// request as read, `pr`.
pub(super) fn way_of(
    task: &onehand_core::task::Task,
    pr: PrSeen<'_>,
    cx: &App,
) -> Option<onehand_core::task::work::WayOut> {
    let work = crate::task::work_now(task, cx);
    onehand_core::task::work::way_out(&work, pr, now_secs())
}

/// The task's line of facts: the issue it works, pressed to show it, named
/// as core names it; then the row's. The issue leads, so a line that wraps
/// never leaves it alone on a line of its own.
fn facts(
    task: &onehand_core::task::Task,
    row: &Row,
    page: &TasksPage,
    cx: &mut Context<TasksPage>,
) -> gpui::Div {
    let issue = task.issue().zip(task.issue_named()).map(|(issue, named)| {
        let (told, tip) = (named.clone(), format!("Show issue {named}"));
        crate::controls::action("task-issue")
            .link()
            .beside_meta()
            .label(named)
            .tooltip(tip)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(TasksPageEvent::OpenIssue {
                    issue: issue.clone(),
                    named: told.clone(),
                })
            }))
    });
    div()
        .h_flex()
        .items_start()
        .gap_1()
        .text_xs()
        .text_color(cx.palette().muted_foreground)
        .children(issue.map(|link| div().flex_none().h_flex().gap_1().child(link).child("·")))
        .child(div().flex_1().min_w_0().child(row_said(row, page)))
}

/// What is known of the pull request of `task`, as every view of it is told.
fn seen<'a>(task: &onehand_core::task::Task, cx: &'a App) -> PrSeen<'a> {
    let pulls = &crate::state::Shared::global(cx).pulls;
    PrSeen::of((task.pull_request_ask()).and_then(|ask| pulls.known_of(&ask)))
}

/// A task's way out, as core's `way_out` says it given the pull request as
/// read: what it says, then the pull request in one line pressed to open it,
/// then what the head does not already offer. While the pull request is
/// read its line's place is kept, so the line's arrival moves nothing past
/// the card. A read that fails drops the line and may bring a *Refresh*
/// button, a row the card did not have, so the card can grow then. A task a
/// person stopped after its run opened a pull request has no card at all
/// while the read is on its way, core having nothing to say of it and
/// nothing read yet; the card arrives with the read and moves what is below
/// it. Answers whether it drew a primary, which the trail then steps down
/// beside.
fn way_out(
    task: &onehand_core::task::Task,
    cx: &mut Context<TasksPage>,
) -> Option<(gpui::AnyElement, bool)> {
    let pr = seen(task, cx);
    let way = way_of(task, pr, cx)?;
    let reading = task.pull_request_ask().is_some();
    let recorded = (task.runs().last()).and_then(|run| run.pull_request.as_ref());
    let line = match (pr, recorded) {
        (PrSeen::Read(Some(pr)) | PrSeen::Stale(pr, ..), _) => {
            let said = pull_request_said(pr);
            let tip = format!("{said}: {}", Act::OpenPullRequest.label().to_lowercase());
            let line = pull_request_line(said, tip, pr.url.clone());
            let merge = (pr.state == onehand_core::connector::PrState::Open).then(|| {
                // By the address it is kept under, so it is read again there.
                let kept = task.pull_request_ask().and_then(|ask| ask.url);
                let root = task.setup().repo.clone();
                let url = kept.unwrap_or_else(|| pr.url.clone());
                crate::controls::action("task-merge")
                    .short()
                    .secondary()
                    .flex_none()
                    .debug_selector(|| "task-merge".into())
                    .label(crate::tasks_page::TaskAct::MergePullRequest.label())
                    .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                        cx.emit(TasksPageEvent::MergePullRequest {
                            root: root.clone(),
                            url: url.clone(),
                        })
                    }))
            });
            Some(line.gap_2().children(merge).into_any_element())
        }
        // While it is read: the one its run recorded, which the card's words
        // already number, its state not claimed.
        (PrSeen::Unread, Some(kept)) if reading => {
            let said = Act::OpenPullRequest.label().to_string();
            Some(pull_request_line(said, kept.url.clone(), kept.url.clone()).into_any_element())
        }
        // Its place while the pull request is read: one line of the size the
        // pull request's takes.
        (PrSeen::Unread, _) if reading => Some(div().text_xs().child("\u{a0}").into_any_element()),
        (PrSeen::Unread | PrSeen::Read(None) | PrSeen::Failed(_), _) => None,
    };
    let primary = way.primary.is_some();
    let offers = !way.acts.is_empty();
    let buttons = way.acts.into_iter().map(|act| {
        let button = crate::controls::action(SharedString::from(format!("task-way-{act:?}")))
            .short()
            .label(act.label());
        let button = match Some(act) == way.primary {
            true => button.primary(),
            false => button.quiet(cx),
        };
        let page = cx.entity().downgrade();
        let id = task.id().to_string();
        button.on_click(move |_, _, cx| {
            let _ = page.update(cx, |page, cx| way_pressed(page, act, &id, cx));
        })
    });
    Some((
        page_card("Way out", None, None, cx)
            .children(
                way.said
                    .map(|said| div().text_size(crate::tokens::CHROME_TEXT).child(said)),
            )
            .children(line)
            .when(offers, |card| {
                card.child(div().h_flex().gap_2().children(buttons))
            })
            .into_any_element(),
        primary,
    ))
}

/// What a press of `act` in task `id`'s way out does.
fn way_pressed(page: &mut TasksPage, act: Act, id: &str, cx: &mut Context<TasksPage>) {
    match act {
        Act::RetryCurrent => cx.emit(TasksPageEvent::RetryTaskCurrent(id.to_string())),
        Act::Refresh => page.refresh_pr(cx),
        // Core offers nothing else in a task's way out.
        Act::WorkOnIssue
        | Act::StartTask
        | Act::HandOn
        | Act::OpenWorkingSession
        | Act::ResumeSession
        | Act::FinishWork
        | Act::Edit
        | Act::OpenSession
        | Act::AnswerInSession
        | Act::Review
        | Act::Extend
        | Act::Stop
        | Act::ShowTask
        | Act::Resume
        | Act::Retry
        | Act::RetryWithText
        | Act::RemoveWorktree
        | Act::CloseIssue
        | Act::ReopenIssue
        | Act::ShowOnBoard
        | Act::StartOnBoard
        | Act::MergePull
        | Act::ClosePull
        | Act::LinkPull
        | Act::CloseWhenMerged
        | Act::KeepWhenMerged
        | Act::OpenPullRequest
        | Act::OpenBranch => {}
    }
}

/// A pull request in one line, `said`, pressed to open `url`; cut at the
/// card's width, `tip` on hover.
fn pull_request_line(said: String, tip: String, url: String) -> gpui::Div {
    div().h_flex().min_w_0().child(
        crate::controls::action("task-pull-request")
            .link()
            .beside_meta()
            .min_w_0()
            .flex_shrink_1()
            .debug_selector(|| "task-pull-request".into())
            .label(said)
            .tooltip(tip)
            .on_click(move |_, _, cx| cx.open_url(&url)),
    )
}

/// What the task's run waits for approval on: the answer, what each answer
/// starts, and the two answers, each carrying the visit it was drawn from.
fn review_card(
    task: &str,
    row: &Row,
    review: &UnderReview,
    cx: &mut Context<TasksPage>,
) -> gpui::AnyElement {
    let muted = cx.palette().muted_foreground;
    let open = open_session("task-review-open", row, cx).map(IntoElement::into_any_element);
    let (shown, left_out) = last_lines(&review.answer, ANSWER_LINES);
    let said = match review.answer.trim().is_empty() {
        true => vec![onehand_ui::meta_line("The step kept no answer", cx)],
        false => mono_well(shown, cx),
    };
    let lines = review.answer.lines().count();
    let cut = (left_out > 0).then(|| {
        div()
            .text_xs()
            .text_color(crate::theme::status_ink(cx).warning)
            .child(format!(
                "Showing the last {ANSWER_LINES} of {lines} lines; Review… opens all of it"
            ))
    });
    let approval = Approval {
        task: task.to_string(),
        at: review.at.clone(),
    };
    let (on_read, revised, pressed, read) =
        (task.to_string(), approval.clone(), approval, review.clone());
    let answer_row = |button: onehand_ui::Action, said: String| {
        div()
            .h_flex()
            .gap_2()
            .items_center()
            .child(button)
            .child(div().text_xs().text_color(muted).child(said))
    };
    // Waits on the person: the box a page's others are, the warning ink on
    // its mark and title alone, as a waiting card in a conversation carries it.
    let warning = crate::theme::status_ink(cx).warning;
    page_card(
        div()
            .h_flex()
            .items_center()
            .gap_2()
            .text_color(warning)
            .child(onehand_ui::glyph(Icon::TriangleAlert).beside_chrome())
            .child("Awaiting approval"),
        None,
        open,
        cx,
    )
    .children(said)
    .children(cut)
    .child(
        div().h_flex().child(
            crate::controls::action("task-review-read")
                .quiet(cx)
                .short()
                .label("Review…")
                .on_click(move |_, window, cx| {
                    open_review(&on_read, read.clone(), false, window, cx)
                }),
        ),
    )
    .child(answer_row(
        crate::controls::action("task-review-revise")
            .quiet(cx)
            .short()
            .label("Revise…")
            .on_click(move |_, window, cx| open_revise(revised.clone(), window, cx)),
        review.revise_said(),
    ))
    .child(answer_row(
        crate::controls::action("task-review-continue")
            .primary()
            .short()
            .label("Continue")
            .on_click(move |_, window, cx| press_continue(&pressed, window, cx)),
        review.continue_said(),
    ))
    .into_any_element()
}

/// A run that ran out of time, waiting on *Extend* or *Stop*: how long it
/// worked, and *Extend* beside what it does. *Stop* is the trail's.
fn out_of_time_card(
    task: &str,
    row: &Row,
    run: &onehand_core::workflow::Run,
    at: onehand_core::workflow::ApprovalAt,
    cx: &mut Context<TasksPage>,
) -> gpui::AnyElement {
    let muted = cx.palette().muted_foreground;
    let open = open_session("task-out-of-time-open", row, cx).map(IntoElement::into_any_element);
    let pressed = Approval {
        task: task.to_string(),
        at,
    };
    // Waits on the person, as an approval does: the warning ink on its mark
    // and title alone.
    let warning = crate::theme::status_ink(cx).warning;
    page_card(
        div()
            .h_flex()
            .items_center()
            .gap_2()
            .text_color(warning)
            .child(onehand_ui::glyph(Icon::TriangleAlert).beside_chrome())
            .child("Out of time"),
        None,
        open,
        cx,
    )
    .child(div().child(onehand_core::task::work::out_of_time_said(run)))
    .child(
        div()
            .h_flex()
            .gap_2()
            .items_center()
            .child(
                crate::controls::action("task-out-of-time-extend")
                    .primary()
                    .short()
                    .label("Extend")
                    .on_click(move |_, _, cx| {
                        let pressed = pressed.clone();
                        cx.defer(move |cx| crate::task::extend(pressed, cx));
                    }),
            )
            .child(div().text_xs().text_color(muted).child(format!(
                "Gives it {} more and carries on in the same session",
                run.template.timeout_said()
            ))),
    )
    .into_any_element()
}

/// `text`'s last lines in a mono well, saying how many were left out.
fn mono_well(text: &str, cx: &App) -> Vec<gpui::AnyElement> {
    let (shown, hidden) = last_lines(text, OUTPUT_LINES);
    let well = onehand_ui::well(cx)
        .v_flex()
        .p_2()
        .children(shown.lines().map(|line| {
            // An empty line still takes its height.
            div().child(match line.is_empty() {
                true => " ".to_string(),
                false => line.to_string(),
            })
        }));
    let mut out = Vec::new();
    out.extend(onehand_ui::cut_line(
        &onehand_ui::Cut::earlier(hidden)
            .of(onehand_ui::Noun::new("line", "lines"))
            .above(),
        cx,
    ));
    out.push(well.into_any_element());
    out
}

#[cfg(test)]
mod tests;
