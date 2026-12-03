//! One issue's row in the list: its title over a line of meta that says how
//! it is named, its labels, when it changed and what works it.

use super::super::IssuesView;
use super::super::detail::work::work_mark;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement,
    StatefulInteractiveElement as _, Styled, div,
};
use onehand_core::issues::work::Mark;
use onehand_core::issues::{self, LocalIssue};
use onehand_ui::Layout;
use onehand_ui::kit::ActiveTheme;
use onehand_ui::{middle_ink, row as row_surface, status_ink};

impl IssuesView {
    /// One issue: its title, up to two lines of it, over a muted line saying
    /// how it is named, its first label and how many more, and when it last
    /// changed, and a mark while a task works it or waits on a person.
    pub(super) fn row(
        &self,
        issue: &LocalIssue,
        selected: bool,
        mark: Option<Mark>,
        now: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let number = issue.number();
        let theme = cx.theme();
        // On the selected fill the quieter ink is taken under that fill's
        // own, so it stays a step quieter there rather than sinking into it.
        let muted = match selected {
            true => middle_ink(onehand_ui::chosen_ink(cx), theme.muted_foreground),
            false => theme.muted_foreground,
        };
        let conflicted = issue.link().is_some_and(|l| l.conflict.is_some());
        let working = issue.working_in(&self.live).is_some();
        let meta = div()
            .h_flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .text_xs()
            .text_color(muted)
            .child(identity(issue, muted))
            // The first label in its kind's ink, written rather than framed:
            // in a line of meta a badge is the heaviest thing on the row. The
            // one part of the line that gives way, so a long label shortens
            // and the reference and the time stay whole.
            .when_some(issue.labels().first(), |meta, label| {
                meta.child(div().flex_none().child("·"))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(label_ink(label, selected, muted, cx))
                            .child(label.clone()),
                    )
                    .when(issue.labels().len() > 1, |meta| {
                        meta.child(
                            div()
                                .flex_none()
                                .child(format!("+{}", issue.labels().len() - 1)),
                        )
                    })
            })
            .child(div().flex_none().child("·"))
            .child(
                div()
                    .flex_none()
                    .child(onehand_core::rel_time(now, issue.updated())),
            )
            // An issue waiting on a person is marked in words, in the warning
            // ink: it is the one row nothing will move until somebody opens it.
            .when(conflicted, |meta| {
                meta.child(div().flex_none().child("·")).child(
                    div()
                        .flex_none()
                        .text_color(status_ink(cx).warning)
                        .child("decide"),
                )
            })
            // One a live session is on, so it is not started a second time.
            .when(working, |meta| {
                meta.child(div().flex_none().child("·"))
                    .child(div().flex_none().child("working"))
            })
            .when_some(mark, |meta, mark| {
                meta.child(div().flex_none().child("·")).child(work_mark(
                    ("issue-work-mark", number),
                    mark,
                    muted,
                    cx,
                ))
            });
        // A selection is a fill and only a fill, the chosen fill, told from
        // the hover step by its hue: no bar or ring beside it.
        row_surface(selected, cx)
            .id(("issue-row", number))
            .v_flex()
            .gap_0p5()
            .w_full()
            .py_1p5()
            .child(
                div()
                    .text_size(onehand_ui::tokens::CHROME_TEXT)
                    .line_clamp(2)
                    .text_ellipsis()
                    // A closed issue stays in the list as a record, drawn
                    // quieter than the work that is still open.
                    .when(!issue.open(), |title| {
                        title.text_color(muted).line_through()
                    })
                    .child(issue.title().to_string()),
            )
            .child(meta)
            .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                window.focus(&view.tab_focus, cx);
                view.select(number, window, cx)
            }))
            .into_any_element()
    }
}

/// How an issue is named on screen, in `ink`: its forge's reference, or the
/// word *Draft* for one that has not left onehand. Its number here is a key and
/// is never shown.
fn identity(issue: &LocalIssue, ink: gpui::Hsla) -> AnyElement {
    div()
        .flex_none()
        .text_xs()
        .text_color(ink)
        .child(match issue.reference() {
            Some(reference) => reference.to_string(),
            None => "Draft".to_string(),
        })
        .into_any_element()
}

/// The ink a label is written in inside a row's meta: its kind's, or the row's
/// quieter ink for a neutral label and on the selected fill, where a hue
/// picked against the reading surface is not held to that fill.
fn label_ink(label: &str, selected: bool, muted: gpui::Hsla, cx: &App) -> gpui::Hsla {
    let neutral = issues::LabelKind::of(label) == issues::LabelKind::Category;
    match selected || neutral {
        true => muted,
        false => onehand_ui::label_tint(label, cx).ink,
    }
}
