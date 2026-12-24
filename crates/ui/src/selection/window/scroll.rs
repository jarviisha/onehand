//! A drag held past the edge of what shows scrolls it; and, as a scroll
//! moves the words and not the pointer, the drag's far end follows the words.

use super::{Selection, redraw, with};
use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Pixels, Point, ScrollDelta, ScrollWheelEvent, Style, Task, Window, px,
};
use std::time::Duration;

/// A drag scrolling: each tick a wheel of `delta` at `at`, until the box
/// stops moving.
pub(super) struct Autoscroll {
    delta: Pixels,
    at: Point<Pixels>,
    /// The far end's view and its place last tick, and the ticks they have
    /// kept: the anchor's view may scroll out of a list and stop painting.
    still: (Option<Place>, u8),
    _ticking: Task<()>,
}

/// A view, its box and its content's origin.
type Place = (gpui::EntityId, Bounds<Pixels>, Point<Pixels>);

/// A drag scrolls once a tick.
const SCROLL_TICK: Duration = Duration::from_millis(16);
/// It scrolls this far a tick at least,
const SCROLL_LEAST: Pixels = px(12.);
/// and this far at most;
const SCROLL_MOST: Pixels = px(64.);
/// it starts this far inside the edge,
const SCROLL_INSIDE: Pixels = px(16.);
/// and reaches full speed this far past it.
const SCROLL_PAST: Pixels = px(80.);
/// The wheel lands this far inside the box, so the box hears it.
const WHEEL_INSET: Pixels = px(1.);
/// A box that has not moved for this many ticks has nowhere left to go.
const STILL_TICKS: u8 = 3;

/// How far a tick scrolls with the pointer at `y` over `shown`: down past
/// its bottom, up (negative) past its top, faster the further past.
fn scroll_speed(y: Pixels, shown: Bounds<Pixels>) -> Option<Pixels> {
    let ramp = SCROLL_INSIDE + SCROLL_PAST;
    let speed = |past: Pixels| SCROLL_LEAST + (SCROLL_MOST - SCROLL_LEAST) * (past / ramp).min(1.);
    let (bottom, top) = (shown.bottom() - SCROLL_INSIDE, shown.top() + SCROLL_INSIDE);
    if y > bottom {
        Some(speed(y - bottom))
    } else if y < top {
        Some(-speed(top - y))
    } else {
        None
    }
}

impl Selection {
    /// What shows of the box the anchor's view scrolls in.
    fn scrolled_box(&self) -> Option<Bounds<Pixels>> {
        let view = self.live(&self.anchor?.view)?;
        let mask = view.hitbox.content_mask.bounds;
        let shown = match view.scrolls_itself {
            true => view.bounds.intersect(&mask),
            false => mask,
        };
        (shown.size.width >= WHEEL_INSET * 2. && shown.size.height >= WHEEL_INSET * 2.)
            .then_some(shown)
    }
}

/// A drag at `position` scrolls the box its anchor's view shows in when
/// past that box's edge, and stops when back inside.
pub(super) fn aim_scroll(position: Point<Pixels>, window: &Window, cx: &mut App) {
    let start = with(window, cx, |selection| {
        let aim = selection.scrolled_box().and_then(|shown| {
            let delta = scroll_speed(position.y, shown)?;
            let at = gpui::point(
                position
                    .x
                    .clamp(shown.left() + WHEEL_INSET, shown.right() - WHEEL_INSET),
                position
                    .y
                    .clamp(shown.top() + WHEEL_INSET, shown.bottom() - WHEEL_INSET),
            );
            Some((delta, at))
        });
        match (aim, selection.scroll.as_mut()) {
            (None, _) => {
                selection.scroll = None;
                None
            }
            (Some((delta, at)), Some(scroll)) => {
                (scroll.delta, scroll.at, scroll.still) = (delta, at, (None, 0));
                None
            }
            (Some(aim), None) => Some(aim),
        }
    });
    let Some((delta, at)) = start else {
        return;
    };
    let ticking = window.spawn(cx, async move |cx| {
        loop {
            cx.background_executor().timer(SCROLL_TICK).await;
            if !matches!(cx.update(scroll_tick), Ok(true)) {
                break;
            }
        }
    });
    with(window, cx, |selection| {
        selection.scroll = Some(Autoscroll {
            delta,
            at,
            still: (None, 0),
            _ticking: ticking,
        });
    });
}

/// One tick of a drag's scroll: a wheel to the box, unless it has stopped
/// moving. False once the scroll is over.
fn scroll_tick(window: &mut Window, cx: &mut App) -> bool {
    let wheel = with(window, cx, |selection| {
        let place = selection.cursor.and_then(|cursor| {
            let view = selection.views.get(&cursor.view)?;
            Some((cursor.view, view.bounds, view.origin))
        });
        let selecting = selection.selecting;
        let scroll = selection.scroll.as_mut().filter(|_| selecting)?;
        let (last, still) = &mut scroll.still;
        if *last == place {
            *still = still.saturating_add(1);
        } else {
            (*last, *still) = (place, 0);
        }
        Some((*still < STILL_TICKS).then_some((scroll.delta, scroll.at)))
    });
    let Some(wheel) = wheel else {
        return false;
    };
    if let Some((delta, at)) = wheel {
        let event = ScrollWheelEvent {
            position: at,
            delta: ScrollDelta::Pixels(gpui::point(px(0.), -delta)),
            ..Default::default()
        };
        // Each tick on its own, or a box at the edge that came to its end
        // would keep the drag from scrolling what holds it.
        crate::surface::gesture::end(cx);
        window.dispatch_event(gpui::InputEvent::to_platform_input(event), cx);
    }
    true
}

/// The element that, last in every frame, moves a drag's far end to the
/// words now under the pointer: a scroll moves the words, not the pointer.
pub(crate) struct Aim;

impl IntoElement for Aim {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Aim {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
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
            position: gpui::Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if cx.has_active_drag() {
            return;
        }
        let pointer = window.mouse_position();
        let moved = with(window, cx, |selection| {
            if !selection.selecting {
                return false;
            }
            let Some(end) = selection.end_at(pointer, window) else {
                return false;
            };
            selection.hit_words |= end.on_words;
            selection.cursor.replace(end) != Some(end)
        });
        if moved {
            window.defer(cx, |window, cx| redraw(window, cx));
        }
    }
}
