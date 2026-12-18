//! The window's frame when the app draws its own decorations: room for a
//! shadow on each side not tiled against a screen edge or another window, a
//! line round the content, two shadows while nothing is tiled, and a narrow
//! band astride the line that resizes the window from that edge or corner.
//! With the system's decorations, nothing: the content fills the window.
//!
//! Adapted from gpui-component 0.8.0's `window_border.rs` (Apache-2.0,
//! Longbridge), itself from Zed's `window_shadow.rs` example.

use crate::Paint as _;
use gpui::{
    AnyElement, App, Bounds, CursorStyle, Decorations, Edges, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, Point, RenderOnce, ResizeEdge, Size, Styled as _,
    Tiling, Window, div, point, prelude::FluentBuilder as _, px,
};

/// The room round the content a shadow is drawn in. Linux alone draws its
/// own decorations.
#[cfg(target_os = "linux")]
const SHADOW_ROOM: Pixels = px(20.);
#[cfg(not(target_os = "linux"))]
const SHADOW_ROOM: Pixels = px(0.);
/// The frame's line round the content.
pub(super) const LINE: Pixels = px(1.);
/// Half the band astride the line that resizes the window.
const HIT: Pixels = px(4.);
/// A shadow's ink while the window is in front, and the share of it kept
/// while another window is.
const SHADOW_INK: f32 = 0.18;
const SHADOW_BEHIND: f32 = 0.7;

/// The room round the content on each side: the shadow's where not tiled,
/// none with the system's decorations. `inset` is the room the platform was
/// told, if it was.
pub(crate) fn insets(decorations: Decorations, inset: Option<Pixels>) -> Edges<Pixels> {
    match decorations {
        Decorations::Server => Edges::default(),
        Decorations::Client { tiling } => sides(inset.unwrap_or(SHADOW_ROOM), &tiling),
    }
}

/// `room` on each side `tiling` leaves free.
fn sides(room: Pixels, tiling: &Tiling) -> Edges<Pixels> {
    let side = |tiled: bool| if tiled { px(0.) } else { room };
    Edges {
        top: side(tiling.top),
        right: side(tiling.right),
        bottom: side(tiling.bottom),
        left: side(tiling.left),
    }
}

/// The room inside the frame's line: [`insets`] and the line on each side
/// not tiled.
pub(crate) fn content_insets(decorations: Decorations, inset: Option<Pixels>) -> Edges<Pixels> {
    let mut insets = insets(decorations, inset);
    if let Decorations::Client { tiling } = decorations {
        let line = sides(LINE, &tiling);
        insets.top += line.top;
        insets.right += line.right;
        insets.bottom += line.bottom;
        insets.left += line.left;
    }
    insets
}

fn tiled_all_round(tiling: &Tiling) -> bool {
    tiling.top && tiling.bottom && tiling.left && tiling.right
}

/// The edge or corner a press at `at` resizes from, in a window of `size`
/// whose line stands `insets` in: within `hit` of a line not tiled, along
/// that line's length; a corner before its edges.
fn resize_edge(
    at: Point<Pixels>,
    size: Size<Pixels>,
    insets: Edges<Pixels>,
    tiling: &Tiling,
    hit: Pixels,
) -> Option<ResizeEdge> {
    let (left, right) = (insets.left, size.width - insets.right);
    let (top, bottom) = (insets.top, size.height - insets.bottom);
    let near = |x: Pixels, line: Pixels| x >= line - hit && x <= line + hit;
    let along_x = at.x >= left - hit && at.x <= right + hit;
    let along_y = at.y >= top - hit && at.y <= bottom + hit;
    let on_left = !tiling.left && near(at.x, left) && along_y;
    let on_right = !tiling.right && near(at.x, right) && along_y;
    let on_top = !tiling.top && near(at.y, top) && along_x;
    let on_bottom = !tiling.bottom && near(at.y, bottom) && along_x;
    [
        (on_top && on_left, ResizeEdge::TopLeft),
        (on_top && on_right, ResizeEdge::TopRight),
        (on_bottom && on_left, ResizeEdge::BottomLeft),
        (on_bottom && on_right, ResizeEdge::BottomRight),
        (on_top, ResizeEdge::Top),
        (on_bottom, ResizeEdge::Bottom),
        (on_left, ResizeEdge::Left),
        (on_right, ResizeEdge::Right),
    ]
    .into_iter()
    .find_map(|(on, edge)| on.then_some(edge))
}

/// Where each edge and corner shows its resize pointer, in window points:
/// a band `hit` either side of each line not tiled, the corners last so
/// they stand over the edges; none when tiled all round.
fn zones(
    size: Size<Pixels>,
    insets: Edges<Pixels>,
    tiling: &Tiling,
    hit: Pixels,
) -> Vec<(ResizeEdge, Bounds<Pixels>)> {
    if tiled_all_round(tiling) {
        return Vec::new();
    }
    let (left, right) = (insets.left - hit, size.width - insets.right - hit);
    let (top, bottom) = (insets.top - hit, size.height - insets.bottom - hit);
    let band = hit * 2.;
    let (span_x, span_y) = (right - left + band, bottom - top + band);
    let zone = |x, y, w, h| Bounds::new(point(x, y), gpui::size(w, h));
    [
        (!tiling.top, ResizeEdge::Top, zone(left, top, span_x, band)),
        (
            !tiling.bottom,
            ResizeEdge::Bottom,
            zone(left, bottom, span_x, band),
        ),
        (
            !tiling.left,
            ResizeEdge::Left,
            zone(left, top, band, span_y),
        ),
        (
            !tiling.right,
            ResizeEdge::Right,
            zone(right, top, band, span_y),
        ),
        (
            !tiling.top && !tiling.left,
            ResizeEdge::TopLeft,
            zone(left, top, band, band),
        ),
        (
            !tiling.top && !tiling.right,
            ResizeEdge::TopRight,
            zone(right, top, band, band),
        ),
        (
            !tiling.bottom && !tiling.left,
            ResizeEdge::BottomLeft,
            zone(left, bottom, band, band),
        ),
        (
            !tiling.bottom && !tiling.right,
            ResizeEdge::BottomRight,
            zone(right, bottom, band, band),
        ),
    ]
    .into_iter()
    .filter_map(|(free, edge, bounds)| free.then_some((edge, bounds)))
    .collect()
}

fn pointer(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// The frame's two shadows: a broad one for the lift and a tight one for
/// the edge, both kept inside the room (GPUI paints no blur past the
/// window), fainter while another window is in front.
#[expect(
    clippy::disallowed_methods,
    reason = "a shadow is black thinned, the one colour a shadow is made of"
)]
fn shadows(in_front: bool) -> Vec<gpui::BoxShadow> {
    let ink = gpui::black().alpha(SHADOW_INK * if in_front { 1. } else { SHADOW_BEHIND });
    let layer = |y: f32, blur: f32, spread: f32| gpui::BoxShadow {
        color: ink,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    };
    vec![layer(2., 10., -1.), layer(1., 3., 0.)]
}

/// `child`, the window's whole content, in the window's frame.
#[derive(IntoElement)]
pub(crate) struct Frame {
    child: AnyElement,
}

impl Frame {
    pub(crate) fn new(child: impl IntoElement) -> Self {
        Self {
            child: child.into_any_element(),
        }
    }
}

/// Tests draw the frame as the app's own decorations would: the test
/// platform answers the system's alone.
#[cfg(test)]
pub(crate) struct Drawn;

#[cfg(test)]
impl gpui::Global for Drawn {}

fn decorations(window: &Window, _cx: &App) -> Decorations {
    #[cfg(test)]
    if _cx.has_global::<Drawn>() {
        return Decorations::Client {
            tiling: Tiling::default(),
        };
    }
    window.window_decorations()
}

impl RenderOnce for Frame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Decorations::Client { tiling } = decorations(window, cx) else {
            return self.child;
        };
        // The platform keeps the whole room even while tiled all round:
        // told none, the first resize after a restore jumps larger.
        window.set_client_inset(SHADOW_ROOM);
        let room = match tiled_all_round(&tiling) {
            true => Edges::default(),
            false => sides(SHADOW_ROOM, &tiling),
        };
        let line = sides(LINE, &tiling);
        let size = window.window_bounds().get_bounds().size;
        let at = sides(SHADOW_ROOM, &tiling);
        let resizable = window.is_resizable();
        div()
            .id("window-frame")
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .pt(room.top)
            .pr(room.right)
            .pb(room.bottom)
            .pl(room.left)
            .on_mouse_down(MouseButton::Left, move |_, window, _| {
                let Decorations::Client { tiling } = window.window_decorations() else {
                    return;
                };
                if !window.is_resizable() || tiled_all_round(&tiling) {
                    return;
                }
                let size = window.window_bounds().get_bounds().size;
                let insets = sides(SHADOW_ROOM, &tiling);
                if let Some(edge) = resize_edge(window.mouse_position(), size, insets, &tiling, HIT)
                {
                    window.start_window_resize(edge);
                }
            })
            .child(
                div()
                    .cursor(CursorStyle::default())
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .border_color(cx.palette().frame_line)
                    .border_t(line.top)
                    .border_r(line.right)
                    .border_b(line.bottom)
                    .border_l(line.left)
                    .when(!tiling.is_tiled(), |frame| {
                        frame.shadow(shadows(window.is_window_active()))
                    })
                    // Moves inside the frame leave the resize pointers be.
                    .on_mouse_move(|_, _, cx| cx.stop_propagation())
                    .child(self.child),
            )
            .when(resizable, |frame| {
                let origin = point(at.left, at.top);
                frame.child(
                    div().absolute().size_full().children(
                        zones(size, at, &tiling, HIT)
                            .into_iter()
                            .map(|(edge, bounds)| {
                                let place = bounds.origin - origin;
                                div()
                                    .absolute()
                                    .left(place.x)
                                    .top(place.y)
                                    .w(bounds.size.width)
                                    .h(bounds.size.height)
                                    .cursor(pointer(edge))
                            }),
                    ),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
