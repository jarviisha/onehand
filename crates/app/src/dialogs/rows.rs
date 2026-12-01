//! The rows the workspace page lists issues, sessions and conversations
//! with.

use gpui::{
    App, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, div,
};
use gpui_component::{ActiveTheme, StyledExt};

/// One issue as a pressable row: how it is named — the forge's number, or
/// *Draft* — in its slot in the middle ink, then the title, a few labels
/// tinted by kind, and a muted word at the end saying where it lives or whose
/// it is.
///
/// One builder for every list of issues, so an issue reads the same
/// wherever it is listed.
pub(crate) fn issue_row(
    id: impl Into<gpui::ElementId>,
    shown: String,
    title: String,
    labels: &[String],
    trailing: String,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let muted = cx.theme().muted_foreground;
    row_shell(id, lead_slot(shown, cx), title, cx)
        // A few labels, not all: the row is for telling issues apart, and the
        // title is what does most of that.
        .children(
            labels
                .iter()
                .take(3)
                .map(|label| onehand_ui::label_badge(label.clone(), cx)),
        )
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(muted)
                .child(trailing),
        )
}

/// A row in the issue row's shape with something other than a number at its
/// head — a conversation's age — and no labels. What the
/// workspace page lists that is not an issue.
pub(crate) fn page_row(
    id: impl Into<gpui::ElementId>,
    lead: impl IntoElement,
    title: String,
    trailing: String,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    row_shell(id, lead_slot(lead, cx), title, cx).child(trailing_word(trailing, cx))
}

/// A [`page_row`] headed by a mark rather than words: the mark in a slot as
/// wide as an icon, so the title stands beside it rather than a column away.
pub(crate) fn mark_row(
    id: impl Into<gpui::ElementId>,
    mark: impl IntoElement,
    title: String,
    trailing: String,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    row_shell(id, onehand_ui::mark_slot(mark), title, cx).child(trailing_word(trailing, cx))
}

/// The muted word at a row's end.
fn trailing_word(trailing: String, cx: &App) -> gpui::Div {
    div()
        .flex_none()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(trailing)
}

/// The slot a row's worded head stands in, in the middle ink, so every
/// title after one starts on one edge.
fn lead_slot(lead: impl IntoElement, cx: &App) -> gpui::Div {
    div()
        .flex_none()
        .w(crate::page_parts::ROW_LEAD_W)
        .whitespace_nowrap()
        .text_xs()
        .text_color(crate::theme::meta_ink(cx))
        .child(lead)
}

/// What every row shape shares: a list row's surface, its head in a slot of
/// its own, and its title, cut where the row is short and said whole in its
/// tooltip.
fn row_shell(
    id: impl Into<gpui::ElementId>,
    lead: gpui::Div,
    title: String,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    onehand_ui::row(false, cx)
        .id(id)
        .h_flex()
        .items_center()
        .gap_2()
        .w_full()
        .child(lead)
        .child(name_tipped("row-title", title))
}

/// A name cut where its room ends, said whole in its tooltip.
pub(crate) fn name_tipped(
    id: impl Into<gpui::ElementId>,
    name: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    let name = name.into();
    let whole = name.clone();
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .truncate()
        .child(name)
        .tooltip(onehand_ui::tip(move |window, cx| {
            gpui_component::tooltip::Tooltip::new(whole.clone()).build(window, cx)
        }))
}
