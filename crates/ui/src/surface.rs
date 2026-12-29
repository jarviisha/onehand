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
        .bg(theme.well)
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

/// `control` floating over the middle of what scrolls under it, across its
/// width; the caller says how far up it stands. Over it rather than in a row
/// of its own, so its coming and going moves nothing, and on an opaque lifted
/// surface, so nothing shows through its corners.
///
/// A press on it is its own and never the row's under it as well; a wheel
/// goes on to what scrolls.
pub fn afloat(control: crate::button::Action, cx: &App) -> Div {
    use gpui::{InteractiveElement as _, ParentElement as _};
    let theme = cx.palette();
    div()
        .absolute()
        .left_0()
        .right_0()
        .h_flex()
        .justify_center()
        .child(
            div()
                .block_mouse_except_scroll()
                .rounded(theme.radius)
                .bg(theme.popover.alpha(1.))
                .shadow(tokens::lift(cx))
                .child(control),
        )
}

/// What a scrollbar follows: a box's scroll, or a list's.
pub trait Scrolled: private::Handle {}

impl Scrolled for gpui::ScrollHandle {}
impl Scrolled for gpui::ListState {}
impl Scrolled for RowScroll {}

mod private {
    /// The handle under a [`super::Scrolled`]: sealed, so what a bar reads
    /// stays this crate's.
    pub trait Handle: super::bar::Handle + Clone {}

    impl Handle for gpui::ScrollHandle {}
    impl Handle for gpui::ListState {}
    impl Handle for super::RowScroll {}
}

/// A scrollbar at the app's weight: what [`scrollbar`] and
/// [`scrollbar_horizontal`] make. Its thumb shows while the pointer is on
/// its strip and for a while after a scroll (only after a scroll where the
/// system hides scrollbars), and widens under the pointer.
#[derive(gpui::IntoElement)]
pub struct Bar(bar::Element);

impl Bar {
    /// Shown at rest, not only while scrolling: a cut that could fall between
    /// two fields, where nothing else says more lies under it.
    pub fn always_shown(mut self) -> Self {
        self.0.always = true;
        self
    }

    /// Shown while the pointer is anywhere over the box, and at no other
    /// time: a box among others in a column, where a bar on each would be
    /// louder than what they hold.
    pub fn shown_over_its_box(mut self) -> Self {
        self.0.over_box = true;
        self
    }

    /// Following both axes, for a box that scrolls both ways.
    pub fn both_ways(mut self) -> Self {
        self.0.axes = bar::Axes::Both;
        self
    }

    /// Lying over the box it is laid out in, for a list whose viewport is
    /// that box.
    pub(crate) fn over_its_box(mut self) -> Self {
        self.0.over_layout = true;
        self
    }

    /// Keyed `id`, for a bar beside others of its kind.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.0.id = id.into();
        self
    }
}

impl gpui::RenderOnce for Bar {
    fn render(self, _: &mut gpui::Window, _: &mut App) -> impl gpui::IntoElement {
        self.0
    }
}

/// A bar on `axes` following `handle`, at the app's weight, keyed `id`.
fn bar(handle: &impl Scrolled, axes: bar::Axes, id: &'static str) -> Bar {
    Bar(bar::Element {
        id: id.into(),
        handle: std::rc::Rc::new(handle.clone()),
        axes,
        always: false,
        over_box: false,
        rest: tokens::SCROLLBAR_THUMB,
        active: tokens::SCROLLBAR_THUMB_ACTIVE,
        over_layout: false,
    })
}

/// A vertical bar laid over the box it stands in, over its whole layout
/// box, at the plain weight a scrolling box without a bar of its own takes:
/// the bar a scrolling box draws over its rows' ends, keyed `id`.
pub(crate) fn overlaid_bar(id: impl Into<ElementId>, handle: &gpui::ScrollHandle) -> gpui::Div {
    gpui::ParentElement::child(
        div().absolute().inset_0(),
        bar::Element {
            id: id.into(),
            handle: std::rc::Rc::new(handle.clone()),
            axes: bar::Axes::Vertical,
            always: false,
            over_box: false,
            rest: bar::THUMB_PLAIN,
            active: bar::THUMB_PLAIN_ACTIVE,
            over_layout: true,
        },
    )
}

/// A vertical scrollbar at the app's weight: every scrolling region draws its
/// thumb through this, so none of them is heavier than the next.
pub fn scrollbar(handle: &impl Scrolled) -> Bar {
    bar(handle, bar::Axes::Vertical, "scrollbar")
}

/// [`scrollbar`]'s sideways twin, at the same weight, for a region that
/// scrolls on x alone.
pub fn scrollbar_horizontal(handle: &impl Scrolled) -> Bar {
    bar(handle, bar::Axes::Horizontal, "scrollbar-horizontal")
}

/// The mask over a box scrolling down that hands the wheel on to what holds
/// it once the box is at an end, keyed `id`. A touchpad's gesture begun in the
/// box stays in it to its end; only the next one is handed on.
pub fn scroll_mask(id: impl Into<ElementId>, handle: &gpui::ScrollHandle) -> gpui::AnyElement {
    mask(id.into(), handle, gpui::Axis::Vertical)
}

/// [`scroll_mask`]'s sideways twin, for a box that scrolls on x alone: it
/// takes a sideways scroll, and leaves every other to what holds the box.
pub fn scroll_mask_sideways(
    id: impl Into<ElementId>,
    handle: &gpui::ScrollHandle,
) -> gpui::AnyElement {
    mask(id.into(), handle, gpui::Axis::Horizontal)
}

fn mask(id: ElementId, handle: &gpui::ScrollHandle, axis: gpui::Axis) -> gpui::AnyElement {
    use gpui::IntoElement as _;
    mask::Mask {
        id,
        handle: handle.clone(),
        axis,
    }
    .into_any_element()
}

/// A box scrolling down with its bar.
pub trait Scrolls {
    /// Scrolling down, its bar at a box's own weight, a step heavier than
    /// [`scrollbar`]'s; keeping the wheel while it has room to scroll.
    fn scroll_y_with_bar(self) -> gpui::AnyElement;
}

impl Scrolls for Div {
    fn scroll_y_with_bar(self) -> gpui::AnyElement {
        use gpui::InteractiveElement as _;
        use gpui::IntoElement as _;
        let mut this = self;
        let style = gpui::Styled::style(&mut this).clone();
        scrolls::ScrollY {
            content: this.id(scrolls::content_id()),
            style,
        }
        .into_any_element()
    }
}

impl Scrolls for gpui::Stateful<Div> {
    fn scroll_y_with_bar(mut self) -> gpui::AnyElement {
        use gpui::IntoElement as _;
        let style = gpui::Styled::style(&mut self).clone();
        scrolls::ScrollY {
            content: self,
            style,
        }
        .into_any_element()
    }
}

/// The box a page groups one thing's facts in: a card on Tasks,
/// a task's row, an issue's conflict or review. Padded `p_3`, its parts `gap_2` apart, edged in a control's edge: the
/// hairline is too near the page's fill in the dark palette to group
/// anything.
///
/// Here rather than in the app for the reason [`action`](crate::action) is: the Issues page
/// draws the same box as the app's.
pub fn card_box(cx: &App) -> Div {
    div()
        .v_flex()
        .gap_2()
        .min_w_0()
        .p_3()
        .rounded(cx.palette().radius_lg)
        .border_1()
        .border_color(cx.palette().border_strong)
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

/// The band over the top of what scrolls under a bar: the box's fill
/// ([`dock_surface`]) fading to nothing, [`tokens::BAR_FADE`] high, drawn over
/// the content and taking no room of its own. A line would be one more edge;
/// the fade reads as the content running on under the bar. The parent must be
/// `relative`, and holds the scrolling box beside this, not around it; what
/// it scrolls starts that far down, or its head is faded at rest.
pub fn top_fade(cx: &App) -> gpui::Div {
    pinned_fade(180., cx).top_0()
}

/// [`top_fade`] at the other end: over the last of what scrolls, above a foot
/// that stays.
pub fn foot_fade(cx: &App) -> gpui::Div {
    pinned_fade(0., cx).bottom_0()
}

/// A band across its parent, solid where the gradient at `angle` starts.
fn pinned_fade(angle: f32, cx: &App) -> gpui::Div {
    let surface = dock_surface(cx);
    gpui::div()
        .absolute()
        .left_0()
        .right_0()
        .h(tokens::BAR_FADE)
        .bg(gpui::linear_gradient(
            angle,
            gpui::linear_color_stop(surface, 0.),
            gpui::linear_color_stop(surface.alpha(0.), 1.),
        ))
}

pub use capped::{Capped, capped};
pub use rows::{RowScroll, Rows, Travel};

mod bar;
mod capped;
pub(crate) mod gesture;
mod mask;
mod rows;
mod scrolls;

#[cfg(test)]
mod tests;
