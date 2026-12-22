//! One issue's row in the list: its title over a line of meta that says how
//! it is named, its labels, when it changed and what works it.

use super::super::IssuesView;
use super::super::detail::work::work_mark;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, ClickEvent, Context, IntoElement};
use onehand_core::issues::standing::Standing;
use onehand_core::issues::work::OnIssue;
use onehand_core::issues::{self, LocalIssue};
use onehand_core::task::work::Held;
use onehand_ui::PartInk;

/// What a row says of an issue that changed since the task holding it
/// started, as short as the conflict's *decide* beside it; its detail says it
/// whole.
const CHANGED: &str = "changed";

impl IssuesView {
    /// One issue: its title, up to two lines of it, over a muted line saying
    /// how it is named, its first label and how many more, and when it last
    /// changed, and that a session works it; a mark while a task works it or
    /// waits on a person, from `work`, or the session holding it waits on
    /// one; and, in the warning ink, that it changed since the task holding
    /// it started.
    /// While the list chooses, `choice` says whether it is chosen and, on an
    /// open issue, what keeps it from being; a press then chooses it.
    pub(super) fn row(
        &self,
        issue: &LocalIssue,
        selected: bool,
        work: Option<&OnIssue>,
        choice: Option<(bool, Result<(), String>)>,
        now: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let number = issue.number();
        let muted = onehand_ui::row_muted(selected, cx);
        let conflicted = issue.link().is_some_and(|l| l.conflict.is_some());
        let (held, mark) = self.held_and_mark(issue, work);
        let working = held == Held::Session(Some(Standing::Working));
        let changed = issue.open()
            && work.is_some_and(|work| {
                work.changed_since_started(issue.held(), issue.title(), issue.body())
            });
        let open = issue.open();
        let identity = match issue.reference() {
            Some(reference) => reference.to_string(),
            None => "Draft".to_string(),
        };
        onehand_ui::pick_row(
            format!("issue-row-{number}"),
            selected,
            issue.title().to_string(),
        )
        .done(!issue.open())
        .part(identity, PartInk::Facts)
        .when_some(issue.labels().first(), |row, label| {
            row.part(label.clone(), label_ink(label, cx))
                .when(issue.labels().len() > 1, |row| {
                    row.part(format!("+{}", issue.labels().len() - 1), PartInk::Facts)
                })
        })
        .part(onehand_core::rel_time(now, issue.updated()), PartInk::Facts)
        .when(conflicted, |row| row.part("decide", PartInk::Warning))
        .when(changed, |row| row.part(CHANGED, PartInk::Warning))
        .when(working, |row| row.part("working", PartInk::Facts))
        .when_some(choice, |row, (chosen, can)| {
            row.choice(chosen)
                .when_some(can.err().filter(|_| open), |row, why| {
                    row.part(why, PartInk::Reason)
                })
        })
        .when_some(mark, |row, mark| {
            row.mark(work_mark(("issue-work-mark", number), mark, muted, cx))
        })
        .picks(std::rc::Rc::new(cx.listener(
            move |view, _: &ClickEvent, window, cx| {
                window.focus(&view.tab_focus, cx);
                match (view.root.clone()).filter(|_| view.choosing()) {
                    Some(root) => view.choose(root, number, cx),
                    None => view.select(number, window, cx),
                }
            },
        )))
        .into_any_element()
    }
}

/// The ink a label is written in inside a row's meta: its kind's, or the
/// row's quieter ink for a neutral label. On the selected fill the row takes
/// the quieter ink for every label, since a hue picked against the reading
/// surface is not held to that fill.
fn label_ink(label: &str, cx: &App) -> PartInk {
    match issues::LabelKind::of(label) == issues::LabelKind::Category {
        true => PartInk::Facts,
        false => PartInk::Own(onehand_ui::label_tint(label, cx).ink),
    }
}
