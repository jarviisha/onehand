//! A scrollbar drawn here: a thumb laid over the right or bottom edge of
//! what a handle scrolls, which fades in while the pointer is on its strip
//! or the region has just scrolled, widens under the pointer, and is dragged
//! or pressed to scroll.
//!
//! It covers the box its handle reports, not the box it is laid out in, so
//! it stands as a later sibling of what it scrolls, in a `relative` parent.
//! Its strip is [`tokens::SCROLLBAR_W`] wide; its thumb stands [`INSET`] in
//! from the edge and from either end of its travel, at least [`MIN_THUMB`]
//! long.
//!
//! Its timings and the thumb's arithmetic are adapted from gpui-component
//! 0.8.0's scrollbar (Apache-2.0, Longbridge).

use crate::Paint as _;
use crate::tokens;
use gpui::{
    Anchor, App, Axis, Bounds, ContentMask, CursorStyle, ElementId, EntityId, GlobalElementId,
    Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId, ListState,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Position,
    ScrollHandle, ScrollWheelEvent, Size, Style, TouchDragEvent, TouchPhase, Window, fill, point,
    px, relative, size,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How far the thumb stands in from the strip's edge and its travel's ends.
const INSET: Pixels = px(4.);
/// The shortest a thumb is drawn, however long what it scrolls.
const MIN_THUMB: Pixels = px(48.);

/// A box's own bar's thumb, at rest and under the pointer or dragged, where
/// no weight is set on it: [`crate::Scrolls`]' bar.
pub(super) const THUMB_PLAIN: Pixels = px(6.);
pub(super) const THUMB_PLAIN_ACTIVE: Pixels = px(8.);

/// How long the bar stays after the last scroll, hover or drag.
const IDLE: Duration = Duration::from_secs(2);
/// How long it takes to come in, to go, and to change its thumb's width.
const ENTER: Duration = Duration::from_millis(300);
const EXIT: Duration = Duration::from_millis(500);
const EXPAND: Duration = Duration::from_millis(300);
/// How often a drag redraws at most.
const DRAG_FRAME: Duration = Duration::from_micros(1_000_000 / 120);

/// What a scrollbar reads and moves: a box's scroll, or a list's.
pub trait Handle: 'static {
    /// The box the bar lies over.
    fn viewport(&self) -> Bounds<Pixels>;
    /// How far it has scrolled, negative down and right.
    fn offset(&self) -> Point<Pixels>;
    fn set_offset(&self, offset: Point<Pixels>);
    /// The whole of what scrolls.
    fn content(&self) -> Size<Pixels>;
    fn drag_started(&self) {}
    fn drag_ended(&self) {}
}

impl Handle for ScrollHandle {
    fn viewport(&self) -> Bounds<Pixels> {
        self.bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        ScrollHandle::offset(self)
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        ScrollHandle::set_offset(self, offset)
    }

    fn content(&self) -> Size<Pixels> {
        (self.max_offset() + self.bounds().size.into()).into()
    }
}

impl Handle for ListState {
    fn viewport(&self) -> Bounds<Pixels> {
        self.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.scroll_px_offset_for_scrollbar()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.set_offset_from_scrollbar(offset)
    }

    fn content(&self) -> Size<Pixels> {
        self.viewport_bounds().size + self.max_offset_for_scrollbar().into()
    }

    fn drag_started(&self) {
        self.scrollbar_drag_started()
    }

    fn drag_ended(&self) {
        self.scrollbar_drag_ended()
    }
}

/// When the bar shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Mode {
    /// While the pointer is on its strip, and for a while after a scroll.
    Hover,
    /// For a while after a scroll: where the system hides scrollbars.
    Scrolling,
    /// At rest too.
    Always,
    /// While the pointer is anywhere over the box, and at no other time.
    OverBox,
}

/// Which of a region's edges carry a bar.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Axes {
    Vertical,
    Horizontal,
    Both,
}

impl Axes {
    /// The bottom first, so a bar down the side, drawn after, is the one
    /// the bottom one stops short of.
    fn all(self) -> &'static [Axis] {
        match self {
            Self::Vertical => &[Axis::Vertical],
            Self::Horizontal => &[Axis::Horizontal],
            Self::Both => &[Axis::Horizontal, Axis::Vertical],
        }
    }
}

fn along(axis: Axis, p: Point<Pixels>) -> Pixels {
    match axis {
        Axis::Vertical => p.y,
        Axis::Horizontal => p.x,
    }
}

fn length(axis: Axis, s: Size<Pixels>) -> Pixels {
    match axis {
        Axis::Vertical => s.height,
        Axis::Horizontal => s.width,
    }
}

pub(super) fn ease_out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

pub(super) fn ease_in_cubic(t: f32) -> f32 {
    t * t * t
}

/// A value moving from one figure to another over a while.
#[derive(Clone, Copy, Debug)]
pub(super) struct Transition<T> {
    from: T,
    target: T,
    started: Instant,
    duration: Duration,
}

impl<T: Copy + PartialEq> Transition<T> {
    fn settled(value: T, now: Instant) -> Self {
        Self {
            from: value,
            target: value,
            started: now,
            duration: Duration::ZERO,
        }
    }

    /// Where it stands at `now`, and whether it is still moving.
    fn sample(&self, now: Instant, between: impl FnOnce(T, T, f32) -> T) -> (T, bool) {
        if self.from == self.target || self.duration.is_zero() {
            return (self.target, false);
        }
        let t =
            now.saturating_duration_since(self.started).as_secs_f32() / self.duration.as_secs_f32();
        match t >= 1. {
            true => (self.target, false),
            false => (between(self.from, self.target, t.clamp(0., 1.)), true),
        }
    }

    fn start(&mut self, from: T, target: T, duration: Duration, now: Instant) {
        *self = Self {
            from,
            target,
            started: now,
            duration,
        };
    }

    fn settle(&mut self, target: T, now: Instant) {
        self.start(target, target, Duration::ZERO, now);
    }
}

/// The thumb's width, easing out toward the width its state asks.
#[derive(Clone, Copy, Debug)]
pub(super) struct Width {
    move_: Transition<Pixels>,
    drawn: bool,
}

impl Width {
    fn new(now: Instant) -> Self {
        Self {
            move_: Transition::settled(px(0.), now),
            drawn: false,
        }
    }

    fn sample(&self, now: Instant) -> (Pixels, bool) {
        self.move_
            .sample(now, |a, b, t| a + (b - a) * ease_out_cubic(t))
    }

    /// Toward `target`; the first width drawn, or with no time to move,
    /// taken at once.
    pub(super) fn to(&mut self, target: Pixels, over: Duration, now: Instant) -> (Pixels, bool) {
        if over.is_zero() || !self.drawn {
            self.move_.settle(target, now);
            self.drawn = true;
        } else if self.move_.target != target {
            let from = self.sample(now).0;
            self.move_.start(from, target, over, now);
        }
        self.sample(now)
    }
}

/// How the bar comes in: fading where it stands, or sliding in from the edge
/// as it fades.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Entrance {
    Fade,
    Slide,
}

/// How far in the bar has come: its opacity and how far it has slid.
#[derive(Clone, Copy, Debug)]
pub(super) struct Showing {
    opacity: Transition<f32>,
    position: Transition<f32>,
    entrance: Entrance,
}

impl Showing {
    fn hidden(now: Instant) -> Self {
        Self {
            opacity: Transition::settled(0., now),
            position: Transition::settled(0., now),
            entrance: Entrance::Fade,
        }
    }

    /// Opacity, position, and whether either is still moving. Coming in, the
    /// opacity is linear and the slide eases out; going, both ease in.
    pub(super) fn sample(&self, now: Instant) -> (f32, f32, bool) {
        let entering =
            self.opacity.target > self.opacity.from || self.position.target > self.position.from;
        let (opacity, a) = self.opacity.sample(now, |from, to, t| {
            from + (to - from) * if entering { t } else { ease_in_cubic(t) }
        });
        let (position, b) = self.position.sample(now, |from, to, t| {
            from + (to - from)
                * if entering {
                    ease_out_cubic(t)
                } else {
                    ease_in_cubic(t)
                }
        });
        (opacity, position, a || b)
    }

    /// Toward shown or gone, for `enter` or `exit` scaled by the way still to
    /// go, so a reversal keeps its speed; with no time to move, at once.
    pub(super) fn show(
        &mut self,
        shown: bool,
        entrance: Entrance,
        enter: Duration,
        exit: Duration,
        now: Instant,
    ) {
        let target = if shown { 1. } else { 0. };
        let full = if shown { enter } else { exit };
        if full.is_zero() {
            self.opacity.settle(target, now);
            self.position.settle(target, now);
            self.entrance = entrance;
            return;
        }
        if self.opacity.target == target
            && self.position.target == target
            && self.entrance == entrance
        {
            return;
        }
        let (opacity, position, _) = self.sample(now);
        let from_position = match shown && entrance == Entrance::Fade {
            true => 1.,
            false => position,
        };
        let way = (target - opacity).abs().max((target - from_position).abs());
        let duration = full.mul_f32(way);
        self.opacity.start(opacity, target, duration, now);
        self.position.start(from_position, target, duration, now);
        self.entrance = entrance;
    }
}

/// Whether the bar is asked to show: always; while dragged; on its strip
/// where the pointer shows it; or within [`IDLE`] of the last scroll. Over its
/// box, `hovered` is the pointer over the whole of it, and no scroll counts.
pub(super) fn wanted(
    mode: Mode,
    hovered: bool,
    dragging: bool,
    last_scroll: Option<Instant>,
    now: Instant,
) -> bool {
    mode == Mode::Always
        || dragging
        || (matches!(mode, Mode::Hover | Mode::OverBox) && hovered)
        || (mode != Mode::OverBox
            && last_scroll.is_some_and(|last| now.saturating_duration_since(last) < IDLE))
}

/// Whether the pointer on its strip keeps it: where hover shows it, or
/// where it shows already.
fn hover_keeps(mode: Mode, hovered: bool, showing: bool) -> bool {
    hovered && (mode == Mode::Hover || (mode == Mode::Scrolling && showing))
}

/// What a bar remembers between frames.
#[derive(Clone, Copy, Debug)]
struct Memory {
    /// The pointer is over the box, kept where that is what shows the bar.
    over_box: bool,
    hovered: Option<Axis>,
    on_thumb: Option<Axis>,
    dragged: Option<Axis>,
    /// The bar whose strip took the press now held, till its release.
    pressed: Option<Axis>,
    grab: Point<Pixels>,
    last_offset: Point<Pixels>,
    last_scroll: Option<Instant>,
    last_drawn: Instant,
    drag_frame_due: bool,
    drag_generation: u64,
    idle_timer: bool,
    showing: Showing,
    width_v: Width,
    width_h: Width,
}

impl Memory {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            over_box: false,
            hovered: None,
            on_thumb: None,
            dragged: None,
            pressed: None,
            grab: point(px(0.), px(0.)),
            last_offset: point(px(0.), px(0.)),
            last_scroll: None,
            last_drawn: now,
            drag_frame_due: false,
            drag_generation: 0,
            idle_timer: false,
            showing: Showing::hidden(now),
            width_v: Width::new(now),
            width_h: Width::new(now),
        }
    }

    fn showing(&self) -> bool {
        self.dragged.is_some() || self.showing.sample(Instant::now()).0 > 0.
    }

    fn width(&mut self, axis: Axis) -> &mut Width {
        match axis {
            Axis::Vertical => &mut self.width_v,
            Axis::Horizontal => &mut self.width_h,
        }
    }
}

#[derive(Clone)]
struct Shared(Rc<Cell<Memory>>);

impl Shared {
    fn get(&self) -> Memory {
        self.0.get()
    }

    fn set(&self, m: Memory) {
        self.0.set(m)
    }

    fn change(&self, f: impl FnOnce(&mut Memory)) {
        let mut m = self.get();
        f(&mut m);
        self.set(m);
    }

    /// Redraws a drag at most every [`DRAG_FRAME`]: at once when one is due,
    /// else once at the end of the frame, which a release or a new drag
    /// calls off.
    fn drag_frame(&self, now: Instant, view: EntityId, window: &mut Window, cx: &mut App) {
        let mut m = self.get();
        if m.drag_frame_due {
            return;
        }
        let elapsed = now.saturating_duration_since(m.last_drawn);
        if elapsed >= DRAG_FRAME {
            m.last_drawn = now;
            self.set(m);
            cx.notify(view);
            return;
        }
        m.drag_frame_due = true;
        self.set(m);
        let generation = m.drag_generation;
        let shared = self.clone();
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(DRAG_FRAME - elapsed).await;
                let mut m = shared.get();
                if !m.drag_frame_due || m.drag_generation != generation {
                    return;
                }
                m.drag_frame_due = false;
                m.last_drawn = Instant::now();
                shared.set(m);
                cx.update(|_, cx| cx.notify(view)).ok();
            })
            .detach();
    }
}

/// The thumb's place along its axis: where a press, a drag and the paint all
/// measure it from. `length` leaves out the inset, `travel` the whole thumb.
#[derive(Clone, Copy, Debug)]
pub(super) struct Thumb {
    origin: Pixels,
    inset: Pixels,
    pub(super) length: Pixels,
    pub(super) travel: Pixels,
    extent: Pixels,
}

impl Thumb {
    pub(super) fn new(
        origin: Pixels,
        track: Pixels,
        viewport: Pixels,
        content: Pixels,
        margin_end: Pixels,
    ) -> Self {
        let track = (track - margin_end).max(px(0.));
        let logical = (viewport / content * track).max(MIN_THUMB).min(track);
        let inset = INSET.clamp(px(0.), logical / 2.);
        Self {
            origin,
            inset,
            length: logical - inset * 2.,
            travel: track - logical,
            extent: content - viewport,
        }
    }

    /// Where the thumb starts at `offset`.
    pub(super) fn start(self, offset: Pixels) -> Pixels {
        self.origin + self.inset + (-offset / self.extent).clamp(0., 1.) * self.travel
    }

    /// The offset that puts the point `grab` into the thumb under `at`.
    pub(super) fn offset(self, at: Pixels, grab: Pixels) -> Pixels {
        if self.travel <= px(0.) {
            return px(0.);
        }
        -self.extent * ((at - self.origin - self.inset - grab) / self.travel).clamp(0., 1.)
    }

    /// `offset` with this axis moved so `grab` lies under `at`; unmoved where
    /// the thumb fills its track.
    fn moved(
        self,
        axis: Axis,
        at: Point<Pixels>,
        grab: Point<Pixels>,
        mut offset: Point<Pixels>,
    ) -> Point<Pixels> {
        if self.travel <= px(0.) {
            return offset;
        }
        match axis {
            Axis::Vertical => offset.y = self.offset(at.y, grab.y),
            Axis::Horizontal => offset.x = self.offset(at.x, grab.x),
        }
        offset
    }
}

/// A scrollbar following `handle`.
pub(super) struct Element {
    pub(super) id: ElementId,
    pub(super) handle: Rc<dyn Handle>,
    pub(super) axes: Axes,
    pub(super) always: bool,
    /// Shown by the pointer over the box, whatever else would show it.
    pub(super) over_box: bool,
    /// The thumb's width at rest, and under the pointer or dragged.
    pub(super) rest: Pixels,
    pub(super) active: Pixels,
    /// Lying over the box it is laid out in rather than the handle's.
    pub(super) over_layout: bool,
}

impl Element {
    fn mode(&self, cx: &App) -> Mode {
        match (self.always, cx.should_auto_hide_scrollbars()) {
            _ if self.over_box => Mode::OverBox,
            (true, _) => Mode::Always,
            (false, true) => Mode::Scrolling,
            (false, false) => Mode::Hover,
        }
    }
}

pub(super) struct AxisPaint {
    axis: Axis,
    strip: Hitbox,
    /// Where a press takes the thumb, and where it is painted.
    thumb_hit: Bounds<Pixels>,
    thumb_fill: Bounds<Pixels>,
    color: Hsla,
    thumb: Thumb,
    opacity: f32,
    position: f32,
    asked: bool,
}

pub(super) struct Prepainted {
    viewport: Hitbox,
    memory: Shared,
    axes: Vec<AxisPaint>,
}

impl IntoElement for Element {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl gpui::Element for Element {
    type RequestLayoutState = ();
    type PrepaintState = Prepainted;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            flex_grow: 1.,
            flex_shrink: 1.,
            size: size(relative(1.).into(), relative(1.).into()),
            ..Style::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepainted {
        let bounds = match self.over_layout {
            true => bounds,
            false => self.handle.viewport(),
        };
        let viewport = window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        });
        let memory = Shared(
            window
                .use_state(cx, |_, _| Rc::new(Cell::new(Memory::new())))
                .read(cx)
                .clone(),
        );

        let now = Instant::now();
        let mode = self.mode(cx);
        let still = cx.reduce_motion();
        let (enter, exit) = match mode != Mode::Always && !still {
            true => (ENTER, EXIT),
            false => (Duration::ZERO, Duration::ZERO),
        };
        let expand = if still { Duration::ZERO } else { EXPAND };

        let mut m = memory.get();
        let offset = self.handle.offset();
        if offset != m.last_offset {
            m.last_offset = offset;
            m.last_scroll = Some(now);
        }
        // The box can go from under a pointer that rests.
        m.over_box &= viewport.bounds.contains(&window.mouse_position());
        let hovered = match mode {
            Mode::OverBox => m.over_box,
            _ => m.hovered.is_some() || m.on_thumb.is_some(),
        };
        let dragging = m.dragged.is_some();
        let showing_now = m.showing.sample(now).0 > 0.;
        let asked = hover_keeps(mode, hovered, showing_now)
            || wanted(mode, hovered, dragging, m.last_scroll, now);
        let entrance = match mode == Mode::Hover && m.on_thumb.is_some() {
            true => Entrance::Slide,
            false => Entrance::Fade,
        };
        m.showing.show(asked, entrance, enter, exit, now);
        let (opacity, position, moving) = m.showing.sample(now);
        if moving {
            window.request_animation_frame();
        }
        if !hovered
            && !dragging
            && let Some(last) = m.last_scroll
        {
            let elapsed = now.saturating_duration_since(last);
            if elapsed < IDLE && !m.idle_timer {
                m.idle_timer = true;
                let memory = memory.clone();
                let view = window.current_view();
                window
                    .spawn(cx, async move |cx| {
                        cx.background_executor().timer(IDLE - elapsed).await;
                        memory.change(|m| m.idle_timer = false);
                        cx.update(|_, cx| cx.notify(view)).ok();
                    })
                    .detach();
            }
        }

        let palette = cx.palette();
        let content = self.handle.content();
        let strip_w = tokens::SCROLLBAR_W;
        let mut both = self.axes == Axes::Both;
        let mut axes = vec![];
        for &axis in self.axes.all() {
            let vertical = axis == Axis::Vertical;
            let (whole, container) = (length(axis, content), length(axis, viewport.size));
            let margin_end = if both && !vertical { strip_w } else { px(0.) };
            if whole <= container {
                both = false;
                continue;
            }
            let strip = match vertical {
                true => Bounds::new(
                    point(
                        viewport.origin.x + viewport.size.width - strip_w,
                        viewport.origin.y,
                    ),
                    size(strip_w, viewport.size.height),
                ),
                false => Bounds::new(
                    point(
                        viewport.origin.x,
                        viewport.origin.y + viewport.size.height - strip_w,
                    ),
                    size(viewport.size.width, strip_w),
                ),
            };
            // On the strip alone draws as at rest; on the thumb or dragged, lit.
            let lit = m.dragged == Some(axis) || m.on_thumb == Some(axis);
            let (width, color) = match lit {
                true => (self.active, palette.scrollbar_thumb_hover),
                false => (self.rest, palette.scrollbar_thumb),
            };
            let (width, running) = m.width(axis).to(width, expand, now);
            if running {
                window.request_animation_frame();
            }
            let origin = along(axis, strip.origin);
            let thumb = Thumb::new(origin, container, container, whole, margin_end);
            let start = thumb.start(along(axis, offset)) - origin;
            let (hit, fill_) = match vertical {
                true => {
                    let at = strip.top_right() + point(-INSET, start);
                    (
                        Bounds::from_anchor_and_size(
                            Anchor::TopRight,
                            at,
                            size(strip_w, thumb.length),
                        ),
                        Bounds::from_anchor_and_size(
                            Anchor::TopRight,
                            at,
                            size(width, thumb.length),
                        ),
                    )
                }
                false => {
                    let at = strip.bottom_left() + point(start, -INSET);
                    (
                        Bounds::from_anchor_and_size(
                            Anchor::BottomLeft,
                            at,
                            size(thumb.length, strip_w),
                        ),
                        Bounds::from_anchor_and_size(
                            Anchor::BottomLeft,
                            at,
                            size(thumb.length, width),
                        ),
                    )
                }
            };
            let strip_hit = window.with_content_mask(Some(ContentMask { bounds: strip }), |w| {
                w.insert_hitbox(strip, HitboxBehavior::Normal)
            });
            axes.push(AxisPaint {
                axis,
                strip: strip_hit,
                thumb_hit: hit,
                thumb_fill: fill_,
                color,
                thumb,
                opacity,
                position,
                asked,
            });
        }
        memory.set(m);
        Prepainted {
            viewport,
            memory,
            axes,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        pre: &mut Prepainted,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mode = self.mode(cx);
        let view = window.current_view();
        let area = pre.viewport.bounds;
        let corner = cx.palette().radius;
        if mode == Mode::OverBox {
            let (viewport, memory) = (pre.viewport.id, pre.memory.clone());
            let scrolls = !pre.axes.is_empty();
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                // Heard whoever takes the move after.
                let over = viewport.is_hovered(window);
                if phase.capture() && over != memory.get().over_box {
                    memory.change(|m| m.over_box = over);
                    if scrolls {
                        cx.notify(view);
                    }
                }
            });
            // Leaving the window is no move.
            let memory = pre.memory.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                if phase.capture() && memory.get().over_box {
                    memory.change(|m| m.over_box = false);
                    cx.notify(view);
                }
            });
        }
        window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
            for a in &pre.axes {
                let (axis, thumb_hit, thumb) = (a.axis, a.thumb_hit, a.thumb);
                let visible = a.asked || a.opacity > 0.;
                let slid = tokens::SCROLLBAR_W * (1. - a.position.clamp(0., 1.));
                let shift = match axis {
                    Axis::Vertical => point(slid, px(0.)),
                    Axis::Horizontal => point(px(0.), slid),
                };
                let painted = a.thumb_fill + shift;
                let radius = match corner == px(0.) {
                    true => px(0.),
                    false => corner
                        .min(painted.size.width / 2.)
                        .min(painted.size.height / 2.),
                };
                let color = a.color.opacity(a.opacity);
                window.set_cursor_style(CursorStyle::default(), &a.strip);
                window.paint_layer(area, |window| {
                    window.paint_quad(fill(painted, color).corner_radii(radius));
                });

                // A scroll under it shows it again.
                window.on_mouse_event({
                    let (memory, handle) = (pre.memory.clone(), self.handle.clone());
                    move |e: &ScrollWheelEvent, phase, _, cx| {
                        if phase.bubble()
                            && area.contains(&e.position)
                            && handle.offset() != memory.get().last_offset
                        {
                            let offset = handle.offset();
                            memory.change(|m| {
                                m.last_offset = offset;
                                m.last_scroll = Some(Instant::now());
                            });
                            cx.notify(view);
                        }
                    }
                });

                // A finger on the thumb drags it, taken before the window
                // turns the touch into a scroll the other way.
                window.on_mouse_event({
                    let (memory, handle) = (pre.memory.clone(), self.handle.clone());
                    move |e: &TouchDragEvent, phase, window, cx| {
                        if !phase.bubble() {
                            return;
                        }
                        match e.phase {
                            TouchPhase::Started => {
                                if !visible
                                    || window.default_prevented()
                                    || !thumb_hit.contains(&e.start_position)
                                {
                                    return;
                                }
                                handle.drag_started();
                                let grab = e.start_position - thumb_hit.origin;
                                memory.change(|m| take_hold(m, axis, grab));
                            }
                            _ if memory.get().dragged != Some(axis) => return,
                            _ => {}
                        }
                        if e.phase != TouchPhase::Cancelled {
                            let grab = memory.get().grab;
                            handle.set_offset(thumb.moved(axis, e.position, grab, handle.offset()));
                        }
                        if matches!(e.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                            handle.drag_ended();
                            memory.change(let_go);
                        }
                        window.prevent_default();
                        cx.stop_propagation();
                        match e.phase {
                            TouchPhase::Moved => {
                                memory.drag_frame(Instant::now(), view, window, cx)
                            }
                            _ => cx.notify(view),
                        }
                    }
                });

                // A press on its strip, where nothing over it takes the
                // press: on the thumb it takes hold of it; elsewhere the
                // thumb's middle comes to the pointer.
                if visible {
                    window.on_mouse_event({
                        let strip = a.strip.clone();
                        let (memory, handle) = (pre.memory.clone(), self.handle.clone());
                        move |e: &MouseDownEvent, phase, window, cx| {
                            if !phase.bubble() || !strip.is_hovered(window) {
                                return;
                            }
                            cx.stop_propagation();
                            memory.change(|m| m.pressed = Some(axis));
                            match thumb_hit.contains(&e.position) {
                                true => {
                                    let grab = e.position - thumb_hit.origin;
                                    handle.drag_started();
                                    memory.change(|m| take_hold(m, axis, grab));
                                    handle.set_offset(thumb.moved(
                                        axis,
                                        e.position,
                                        grab,
                                        handle.offset(),
                                    ));
                                }
                                false => {
                                    let middle = point(thumb.length / 2., thumb.length / 2.);
                                    handle.set_offset(thumb.moved(
                                        axis,
                                        e.position,
                                        middle,
                                        handle.offset(),
                                    ));
                                }
                            }
                            cx.notify(view);
                        }
                    });
                }

                window.on_mouse_event({
                    let strip = a.strip.clone();
                    let (memory, handle) = (pre.memory.clone(), self.handle.clone());
                    move |e: &MouseMoveEvent, _, window, cx| {
                        let mut redraw = false;
                        // A release the window never heard ends here.
                        if e.pressed_button.is_none() {
                            memory.change(|m| m.pressed = None);
                        }
                        let on_strip = strip.is_hovered(window);
                        let m = memory.get();
                        if on_strip && (mode == Mode::Hover || visible) {
                            redraw |= m.hovered != Some(axis);
                            memory.change(|m| {
                                m.hovered = Some(axis);
                                m.last_scroll = Some(Instant::now());
                            });
                        } else if m.hovered == Some(axis) {
                            memory.change(|m| {
                                m.hovered = None;
                                m.last_scroll = Some(Instant::now());
                            });
                            redraw = true;
                        }
                        let tracks = mode == Mode::Hover || visible;
                        let on_thumb = tracks && on_strip && thumb_hit.contains(&e.position);
                        let m = memory.get();
                        if on_thumb && m.on_thumb != Some(axis) {
                            let shown = m.showing();
                            memory.change(|m| {
                                m.on_thumb = Some(axis);
                                if shown {
                                    m.last_scroll = Some(Instant::now());
                                }
                            });
                            redraw = true;
                        } else if !on_thumb && m.on_thumb == Some(axis) {
                            memory.change(|m| m.on_thumb = None);
                            redraw = true;
                        }
                        if memory.get().dragged == Some(axis) && e.dragging() {
                            // Taken here, so a drag selects no text under it.
                            cx.stop_propagation();
                            let to =
                                thumb.moved(axis, e.position, memory.get().grab, handle.offset());
                            if handle.offset() != to {
                                handle.set_offset(to);
                                redraw = true;
                            }
                            if redraw {
                                memory.drag_frame(Instant::now(), view, window, cx);
                            }
                            return;
                        }
                        if redraw {
                            cx.notify(view);
                        }
                    }
                });

                window.on_mouse_event({
                    let (memory, handle) = (pre.memory.clone(), self.handle.clone());
                    move |e: &MouseUpEvent, phase, _, cx| {
                        // The press was the bar's, so its release is too: a
                        // link under either opens on a release alone.
                        if phase.bubble() && memory.get().pressed == Some(axis) {
                            memory.change(|m| m.pressed = None);
                            cx.stop_propagation();
                        }
                        if phase.bubble() && memory.get().dragged == Some(axis) {
                            handle.set_offset(thumb.moved(
                                axis,
                                e.position,
                                memory.get().grab,
                                handle.offset(),
                            ));
                            handle.drag_ended();
                            memory.change(let_go);
                            cx.notify(view);
                        }
                    }
                });
            }
        });
    }
}

/// The thumb held at `grab` along `axis`, a drag frame of its own begun.
fn take_hold(m: &mut Memory, axis: Axis, grab: Point<Pixels>) {
    match axis {
        Axis::Vertical => m.grab.y = grab.y,
        Axis::Horizontal => m.grab.x = grab.x,
    }
    m.dragged = Some(axis);
    m.last_drawn = Instant::now();
    m.drag_frame_due = false;
    m.drag_generation = m.drag_generation.wrapping_add(1);
}

/// The thumb let go: any drag frame still due called off, and the hold
/// before it fades counted from now.
fn let_go(m: &mut Memory) {
    m.dragged = None;
    m.drag_frame_due = false;
    m.drag_generation = m.drag_generation.wrapping_add(1);
    m.last_scroll = Some(Instant::now());
}

#[cfg(test)]
mod tests;
