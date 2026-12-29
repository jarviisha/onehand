//! A list row's surface, a tree's row, the slot a row's mark stands in, and
//! a name cut where its room ends.

use crate::Layout as _;
use crate::Paint as _;
use crate::{chosen_fill, chosen_ink, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Rems, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    div, rems,
};

/// One mark's slot: an icon, a state's mark or a dot, centred in a column one
/// icon wide. Every mark down a column sits in one, so the marks share a
/// centre line whatever each is drawn at, and the labels after them start on
/// one edge.
///
/// A control may stand in one too, wider than the slot: it stays centred on
/// the column's line, its hit area spilling past the slot on both sides.
pub fn mark_slot(mark: impl IntoElement) -> Div {
    div()
        .w_4()
        .flex_none()
        .h_flex()
        .items_center()
        .justify_center()
        .child(mark)
}

/// The name of a thing a person can open or pick, keyed `id`: on one line,
/// cut where its room ends, and said whole in its tooltip, wrapping where a
/// long one would run past a narrow window. The caller gives it its share of
/// the line (`flex_1`, a basis) and its weight; the cut and the tooltip are
/// this one's.
pub fn cut_name(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Stateful<Div> {
    let name = name.into();
    div()
        .id(id)
        .min_w_0()
        .truncate()
        .child(name.clone())
        .tooltip(crate::wrapping_tip(name))
}

/// A tree's row, as Files and Markdown draw theirs: a list row at
/// [`tokens::TREE_ROW_H`] a pitch, its fill [`tokens::ROW_GUTTER`] off both of
/// the dock's side edges and [`tokens::TREE_ROW_ABOVE`] and
/// [`tokens::TREE_ROW_BELOW`] off the rows around it, so a hovered fill never
/// touches the picked one beside it; its content inset [`tokens::ROW_INSET`] and stepped in
/// [`tokens::TREE_INDENT`] per level, the picked row on the selected fill.
/// It stretches itself across the tree's column, less the gutter, rather than
/// taking a width: a full width and a margin would overrun the column.
/// The caller adds its mark in a [`mark_slot`], its name, and its marks in
/// one trailing slot.
pub fn tree_row(
    id: impl Into<ElementId>,
    depth: usize,
    picked: bool,
    cx: &App,
) -> gpui::Stateful<Div> {
    row(picked, cx)
        .id(id)
        .h_flex()
        .items_center()
        .gap_2()
        .self_stretch()
        .mx(tokens::ROW_GUTTER)
        .mt(tokens::TREE_ROW_ABOVE)
        .mb(tokens::TREE_ROW_BELOW)
        .min_h(tokens::TREE_ROW_FILL)
        .h(tokens::TREE_ROW_FILL)
        .text_size(tokens::CHROME_TEXT)
        .pl(gpui::rems(
            tokens::ROW_INSET.0 - tokens::ROW_GUTTER.0 + depth as f32 * tokens::TREE_INDENT.0,
        ))
        .pr(gpui::rems(tokens::ROW_INSET.0 - tokens::ROW_GUTTER.0))
}

/// A control standing in a tree row: well under [`tokens::TREE_ROW_FILL`],
/// so its own hover fill stands clear of the row's edges, with the row's
/// fill showing round it.
const TREE_CONTROL_H: Rems = rems(1.);

/// A tree row's close (a shell's): `close`, held square at the tree's control
/// size whatever it was built at, at the row's end in the slot that keeps its
/// width, shown while the row in group `group` is hovered or holds the
/// keyboard on `focus`.
pub fn tree_close(
    group: impl Into<SharedString>,
    focus: &gpui::FocusHandle,
    close: crate::Action,
) -> AnyElement {
    crate::row_actions::hover_slot(
        group,
        false,
        close.styled(|style| style.size(TREE_CONTROL_H).min_w(TREE_CONTROL_H)),
    )
    .focus(focus)
    .into_any_element()
}

/// The least a row's name keeps before what stands beside it (its answers,
/// its facts) gives way: about ten characters, enough of its
/// start to tell it from its neighbours, and little enough that a board's
/// narrow column keeps its one answer beside a long name.
pub(crate) const NAME_LEAST: Rems = rems(5.);

/// How much faster than the name what stands beside it shrinks. Flex shares
/// a shortfall by each part's shrink factor times its width, so a factor
/// this large makes a part give way all but whole before the name starts to.
pub(crate) const GIVES_FIRST: f32 = 1e3;

/// The surface a row builder draws, keyed and marked for a test as `name`:
/// the [`row`] surface at the chrome size, holding the keyboard on `focus`
/// where it takes it, its ring drawn on a border kept clear at rest. Every
/// builder's row has that border, a tab stop or not, so the words of every
/// kind of row start the same pixel in.
pub(crate) fn keyed_row(
    name: &SharedString,
    focus: Option<&FocusHandle>,
    picked: bool,
    cx: &App,
) -> Stateful<Div> {
    let ring = cx.palette().ring;
    let marked = name.clone();
    row(picked, cx)
        .id(name.clone())
        .debug_selector(move || marked.to_string())
        .when_some(focus, |row, focus| row.track_focus(focus))
        .text_size(tokens::CHROME_TEXT)
        .border_1()
        .border_color(gpui::transparent_black())
        .focus_visible(move |row| row.border_color(ring))
}

/// A list row's surface: at least [`tokens::ROW_H`] tall, inset `px_2`, at
/// the theme's corner, answering the pointer. The hover fills it with
/// `list_hover` and leaves its inks; the picked row stands on the chosen fill in
/// the chosen ink, a quieter ink on it taken through [`middle_ink`](crate::middle_ink)
/// under that ink. The caller lays it out, a line or a line over a second,
/// and adds the ring where the keyboard is.
#[expect(
    clippy::disallowed_methods,
    reason = "a row is a shared builder, and it gives the pointer"
)]
pub fn row(picked: bool, cx: &App) -> Div {
    let theme = cx.palette();
    let hover = theme.list_hover;
    div()
        .min_h(tokens::ROW_H)
        .px_2()
        .rounded(theme.radius)
        .cursor_pointer()
        .map(|row| match picked {
            true => row.bg(chosen_fill(cx)).text_color(chosen_ink(cx)),
            false => row.hover(move |row| row.bg(hover)),
        })
}

#[cfg(test)]
mod tests;
