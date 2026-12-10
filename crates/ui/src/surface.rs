//! The surfaces a dock, a page and a scrolling region are drawn on.

use crate::Layout as _;
use crate::Paint as _;
use crate::tokens;
use gpui::{App, Div, ElementId, Hsla, Styled as _, div};

/// A sunk box of machine text: full width, the muted fill, the large corner,
/// the mono family at [`tokens::CODE_TEXT`], clipped so a long line cannot push
/// the column wider. The caller sets the padding, which differs by what is in it.
///
/// Here rather than in the app for the reason [`action`](crate::action) is: the Issues mode
/// draws the same well as the conversation's, and a second copy is a second
/// place for its fill to drift.
pub fn well(cx: &App) -> Div {
    let theme = cx.palette();
    div()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .rounded(theme.radius_lg)
        .bg(theme.muted)
        .font_family(theme.mono_font_family.clone())
        .text_size(tokens::CODE_TEXT)
}

/// The surface a dock draws on: the reading surface, as every region's box
/// is, so the Workbench and the terminal read as boxes of the same kind as
/// the conversation's, parted from it by the window's fill around them.
///
/// Here rather than in the app for the reason [`action`](crate::action) is: the Neovim mode
/// draws a terminal grid and has to hand it the surface it is sitting on, and
/// it cannot reach into the binary hosting it. A grid fills every cell it has
/// not been told otherwise about with its palette's default background, so a
/// second copy of this answer is visible as a rectangle of the wrong shade
/// behind a running program.
pub fn dock_surface(cx: &App) -> Hsla {
    cx.palette().background
}

/// A region's box: the agent pane, the Workbench, the terminal. Filling what
/// it is given, on the reading surface, at the large corner, wrapped in the
/// theme's hairline (`border`) so its edge holds where the two fills sit
/// close: it stands on the window's fill and is parted from its
/// neighbours by the gap around it ([`tokens::REGION_GAP`]). Clipped, so nothing inside paints
/// past it; the clip is square, so what touches a corner leaves its own fill
/// off.
pub fn region(cx: &App) -> Div {
    let theme = cx.palette();
    div()
        .size_full()
        .bg(theme.background)
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
}

/// What a scrollbar follows: a box's scroll, or a list's.
pub trait Scrolled: private::Handle {}

impl Scrolled for gpui::ScrollHandle {}
impl Scrolled for gpui::ListState {}

mod private {
    /// The library's handle under a [`super::Scrolled`]: sealed, so the
    /// library's trait never stands in this crate's surface.
    pub trait Handle: gpui_component::scroll::ScrollbarHandle + Clone + 'static {}

    impl Handle for gpui::ScrollHandle {}
    impl Handle for gpui::ListState {}
}

/// A scrollbar at the app's weight: what [`scrollbar`] and
/// [`scrollbar_horizontal`] make.
#[derive(gpui::IntoElement)]
pub struct Bar(gpui_component::scroll::Scrollbar);

impl Bar {
    /// Shown at rest, not only while scrolling: a cut that could fall between
    /// two fields, where nothing else says more lies under it.
    pub fn always_shown(self) -> Self {
        Self(self.0.mode(gpui_component::scroll::ScrollbarMode::Always))
    }

    /// Following both axes, for a box that scrolls both ways.
    pub fn both_ways(self) -> Self {
        Self(self.0.axis(gpui_component::scroll::ScrollbarAxis::Both))
    }

    /// Keyed `id`, for a bar beside others of its kind.
    pub fn id(self, id: impl Into<ElementId>) -> Self {
        Self(self.0.id(id))
    }
}

impl gpui::RenderOnce for Bar {
    fn render(self, _: &mut gpui::Window, _: &mut App) -> impl gpui::IntoElement {
        self.0
    }
}

/// A vertical scrollbar at the app's weight: every scrolling region draws its
/// thumb through this, so none of them is heavier than the next.
pub fn scrollbar(handle: &impl Scrolled) -> Bar {
    Bar(at_app_weight(gpui_component::scroll::Scrollbar::vertical(
        handle,
    )))
}

/// [`scrollbar`]'s sideways twin, at the same weight, for a region that
/// scrolls on x alone.
pub fn scrollbar_horizontal(handle: &impl Scrolled) -> Bar {
    Bar(at_app_weight(
        gpui_component::scroll::Scrollbar::horizontal(handle),
    ))
}

/// A thumb at the app's weight: its width is its thickness, on either axis.
fn at_app_weight(bar: gpui_component::scroll::Scrollbar) -> gpui_component::scroll::Scrollbar {
    bar.styles(|styles| {
        styles
            .thumb(|thumb| thumb.width(tokens::SCROLLBAR_THUMB))
            .thumb_hover(|thumb| thumb.width(tokens::SCROLLBAR_THUMB_ACTIVE))
            .thumb_active(|thumb| thumb.width(tokens::SCROLLBAR_THUMB_ACTIVE))
    })
}

/// The mask over a box scrolling down that hands the wheel on to what holds
/// it once the box is at an end, keyed `id`.
pub fn scroll_mask(id: impl Into<ElementId>, handle: &gpui::ScrollHandle) -> gpui::AnyElement {
    use gpui::IntoElement as _;
    gpui_component::scroll::ScrollableMask::new(gpui::Axis::Vertical, handle)
        .id(id)
        .into_any_element()
}

/// A box scrolling down with its bar.
pub trait Scrolls {
    /// Scrolling down, its bar at the library's weight.
    fn scroll_y_with_bar(self) -> gpui::AnyElement;
}

impl Scrolls for Div {
    fn scroll_y_with_bar(self) -> gpui::AnyElement {
        use gpui::IntoElement as _;
        use gpui_component::scroll::ScrollableElement as _;
        self.overflow_y_scrollbar().into_any_element()
    }
}

impl Scrolls for gpui::Stateful<Div> {
    fn scroll_y_with_bar(self) -> gpui::AnyElement {
        use gpui::IntoElement as _;
        use gpui_component::scroll::ScrollableElement as _;
        self.overflow_y_scrollbar().into_any_element()
    }
}

/// The box a page groups one thing's facts in: a card on the overview or
/// Tasks, a project tile, a task's row, an issue's conflict or review.
/// Padded `p_3`, its parts `gap_2` apart, edged in a control's edge: the
/// hairline is too near the page's fill in the dark palette to group
/// anything.
///
/// Here rather than in the app for the reason [`action`](crate::action) is: the Issues page
/// draws the same box as the overview's.
pub fn card_box(cx: &App) -> Div {
    div()
        .v_flex()
        .gap_2()
        .min_w_0()
        .p_3()
        .rounded(cx.palette().radius_lg)
        .border_1()
        .border_color(cx.palette().input)
}

/// The band over a field's trailing edge: nothing fading to the box's fill
/// ([`dock_surface`]), [`tokens::BAR_FADE`] wide, drawn over the field and
/// taking no room of its own, so text running past the field melts into what
/// follows instead of being cut. The field's parent must be `relative`.
pub fn end_fade(cx: &App) -> gpui::Div {
    let surface = dock_surface(cx);
    gpui::div()
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(tokens::BAR_FADE)
        .bg(gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(surface.alpha(0.), 0.),
            gpui::linear_color_stop(surface, 1.),
        ))
}

#[cfg(test)]
mod tests;
