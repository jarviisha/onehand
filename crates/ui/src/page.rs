//! The top of a page: its head, and the search and filters a page that has
//! them keeps in reach over what scrolls.
//!
//! Every workspace-wide page starts the same way, whether its body is a
//! column or a list the pane's whole width, so moving between them moves
//! nothing but the width.

use crate::Short as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, Entity, InteractiveElement as _, ParentElement as _, Rems, SharedString,
    Styled as _, div, rems,
};
use gpui_component::input::InputState;
use gpui_component::{ActiveTheme as _, StyledExt as _};

/// The words of a title at the top of a surface, at the size and the weight
/// such a title takes: a page's in its head, and the title of a surface whose
/// frame the library draws (an alert, a sheet), over the library's own
/// lettering of it.
pub fn surface_title(words: impl Into<SharedString>) -> Div {
    div()
        .text_size(crate::tokens::TITLE_TEXT)
        .font_weight(crate::tokens::TITLE_WEIGHT)
        .child(words.into())
}

/// A page's head, in its body: the page's name as a surface's title, a line
/// under it in the muted ink at the meta size (what the page is for, then its
/// facts), and its actions at the end, each `.short()`; a hairline under the
/// whole, which says where the page's own content starts. Its size and its
/// weight set the name over the headings of the boxes under it. The pane's
/// header above it carries only chrome.
pub fn page_head(
    title: impl Into<SharedString>,
    line: Option<AnyElement>,
    actions: Vec<AnyElement>,
    cx: &App,
) -> Div {
    div()
        .debug_selector(|| "page-head".into())
        .h_flex()
        .items_start()
        .gap_4()
        .w_full()
        .pb_3()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .v_flex()
                .gap_1()
                .flex_1()
                .min_w_0()
                .child(
                    surface_title(title)
                        .debug_selector(|| "page-head-title".into())
                        .truncate(),
                )
                .children(line.map(|line| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(line)
                })),
        )
        .child(
            div()
                .debug_selector(|| "page-head-actions".into())
                .flex_none()
                .h_flex()
                .items_center()
                .gap_2()
                .children(actions),
        )
}

/// The part of a page that stays put while the rest scrolls: `parts` (the
/// head, then the search and filters) in a column `width` wide, centred, or
/// the pane's whole width with none; inset as a page's body is at its sides.
/// Nothing under it: the body's own top inset stands what scrolls clear of
/// the head's hairline, or of the search row under it.
pub fn page_top(width: Option<Rems>, parts: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex_none()
        .h_flex()
        .justify_center()
        .text_size(crate::tokens::CHROME_TEXT)
        .px_8()
        .pt_4()
        .child(
            div()
                .v_flex()
                .gap_3()
                .w_full()
                .when_some(width, |column, width| column.max_w(width))
                .children(parts),
        )
}

/// The least a page's search gives way to: room for a title's few words or
/// a `#number`.
const SEARCH_W: Rems = rems(18.);

/// The widest a page's search gets: past it the row's free width opens
/// between the search and the filters, which keep to the row's end.
const SEARCH_MAX: Rems = rems(28.);

/// A page's search, leading the row under its head: [`crate::search_input`]
/// at the head's controls' height. It keeps its widest and gives way only when the row
/// runs short.
pub fn page_search(state: &Entity<InputState>, cx: &App) -> Div {
    div()
        .flex_basis(SEARCH_MAX)
        .min_w(SEARCH_W)
        .max_w(SEARCH_MAX)
        .child(crate::search_input(state, cx).short())
}

#[cfg(test)]
mod tests;
