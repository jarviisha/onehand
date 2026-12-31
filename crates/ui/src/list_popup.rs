//! A list floated over the window, picked from with the keys while something
//! else holds the keyboard: the composer's completions, the palette's hits.
//! What opens from a button is a [`crate::menu_below`] or a [`crate::popup`].

use crate::Layout as _;
use crate::parts::FloatingSurface as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, Rems, Styled, div, rems,
};

/// The inset it pads its contents by, a menu's.
const INSET: Rems = rems(0.25);

/// How far a scrolling list's rows stand off its edge: the thumb and the
/// scrollbar's own inset, with a hair of air after it.
const THUMB_LANE: Rems = rems(0.75);

/// The surface a floated list stands on, as wide as what holds it. The wheel
/// is held on the whole of it, header and inset too: a scrolling box never
/// claims the event, and what is behind would scroll with the list.
pub fn list_popup(cx: &App) -> gpui::Div {
    div()
        .v_flex()
        .w_full()
        .floating_surface(cx)
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .p(INSET)
}

/// Its rows, `list`, scrolling on `scroll`, with the scrollbar on the
/// surface's own right edge.
///
/// The frame reaches back through the surface's inset, so the thumb runs down
/// the edge rather than over the right end of a row. The rows give way only
/// while there is a thumb, read off last frame's layout; one that fits draws
/// no bar.
pub fn popup_list(scroll: &gpui::ScrollHandle, list: impl Styled + IntoElement) -> gpui::Div {
    let scrolls = scroll.max_offset().y > gpui::px(0.);
    div()
        .relative()
        .v_flex()
        .min_h_0()
        .mr(rems(-INSET.0))
        .child(list.pr(if scrolls { THUMB_LANE } else { INSET }))
        .when(scrolls, |list| {
            list.child(crate::scrollbar(scroll).always_shown())
        })
}
