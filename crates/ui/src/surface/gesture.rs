//! Which region a touchpad's or a finger's scroll belongs to.
//!
//! **A gesture stays with the region it began in**, its momentum included: one
//! begun over a box goes on moving the box and stops at its end, and one begun
//! over the page is not caught by a box that slides under the pointer. A mouse
//! wheel has no gesture: each notch goes to what lies under it.
//!
//! One gesture for the whole app, as there is one pointer. The window's root
//! hears every scroll first ([`watch`]); a window not built under it has no
//! gestures, and each event there stands alone.

use gpui::{
    App, Axis, Global, GlobalElementId, IntoElement, Pixels, Point, ScrollWheelEvent, Styled as _,
    TouchPhase, canvas, px,
};
use std::time::{Duration, Instant};

/// The quiet after which a scroll is a new gesture, where the system does not
/// say when one begins: it says so on macOS and for a finger on the screen,
/// and never for a touchpad on Linux. X11 sends a touchpad's scroll as a
/// wheel's, so there it has no gesture at all.
const GAP: Duration = Duration::from_millis(150);
/// How far a gesture travels before its axis is settled for good: its first
/// pixel can go either way.
const SETTLES: Pixels = px(4.);

/// Whose the gesture is.
#[derive(Clone, PartialEq, Debug, Default)]
enum Owner {
    /// Nobody's yet: it has not moved down or up.
    #[default]
    Nobody,
    /// What holds the boxes: no box under the pointer took it.
    Holder,
    /// The box with this id.
    Box(GlobalElementId),
}

/// The scroll under way.
#[derive(Default, Debug)]
pub(super) struct Gesture {
    last: Option<Instant>,
    /// Between a start and an end the system told of: no quiet ends it.
    held: bool,
    travel: Point<Pixels>,
    axis: Option<Axis>,
    owner: Owner,
}

impl Global for Gesture {}

impl Gesture {
    /// One more event of it, or the first of the next.
    fn hear(&mut self, delta: Point<Pixels>, phase: TouchPhase, now: Instant) {
        let quiet = self
            .last
            .is_none_or(|last| now.saturating_duration_since(last) >= GAP);
        if phase == TouchPhase::Started || (quiet && !self.held) {
            *self = Self {
                held: phase == TouchPhase::Started,
                ..Self::default()
            };
        } else if self.owner == Owner::Nobody
            && self.axis == Some(Axis::Vertical)
            && self.travel.y >= SETTLES
        {
            // What came before went by every box, and was no stray pixel the
            // other way.
            self.owner = Owner::Holder;
        }
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.held = false;
        }
        self.last = Some(now);
        if self.travel.x.max(self.travel.y) < SETTLES {
            self.travel.x += delta.x.abs();
            self.travel.y += delta.y.abs();
            self.axis = larger(self.travel);
        }
    }
}

/// The axis `delta` goes further along; none for one that does not move.
fn larger(delta: Point<Pixels>) -> Option<Axis> {
    let (x, y) = (delta.x.abs(), delta.y.abs());
    match (x > px(0.) || y > px(0.), x > y) {
        (false, _) => None,
        (true, true) => Some(Axis::Horizontal),
        (true, false) => Some(Axis::Vertical),
    }
}

/// The one axis `event`, of `delta`, scrolls along: its gesture's, or its own
/// larger one where it is part of none.
pub(super) fn axis(event: &ScrollWheelEvent, delta: Point<Pixels>, cx: &App) -> Option<Axis> {
    match cx.try_global::<Gesture>() {
        Some(gesture) if event.delta.precise() => gesture.axis,
        _ => larger(delta),
    }
}

/// Whether `event` may go to the box `id`: `None` where the gesture is
/// another's, else whether it is this box's already.
pub(super) fn may_take(event: &ScrollWheelEvent, id: &GlobalElementId, cx: &App) -> Option<bool> {
    let owner = match cx.try_global::<Gesture>() {
        Some(gesture) if event.delta.precise() => &gesture.owner,
        _ => return Some(false),
    };
    match owner {
        Owner::Nobody => Some(false),
        Owner::Box(owner) if owner == id => Some(true),
        Owner::Holder | Owner::Box(_) => None,
    }
}

/// The gesture `event` is part of goes to the box `id` from here on.
pub(super) fn take(event: &ScrollWheelEvent, id: &GlobalElementId, cx: &mut App) {
    if event.delta.precise() && cx.has_global::<Gesture>() {
        cx.global_mut::<Gesture>().owner = Owner::Box(id.clone());
    }
}

/// Ends the gesture under way: a scroll the app makes itself is part of none,
/// and goes on to what holds a box once the box is at its end.
pub(crate) fn end(cx: &mut App) {
    if cx.has_global::<Gesture>() {
        cx.set_global(Gesture::default());
    }
}

/// Hears every scroll in the window before anything in it: laid first in the
/// window's root.
pub(crate) fn watch() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, _| {
            let line_height = window.line_height();
            window.on_mouse_event(move |event: &ScrollWheelEvent, phase, _, cx| {
                if phase.capture() && event.delta.precise() {
                    let delta = event.delta.pixel_delta(line_height);
                    cx.default_global::<Gesture>()
                        .hear(delta, event.touch_phase, Instant::now());
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::point;

    const DOWN: Point<Pixels> = point(px(0.), px(-10.));

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn quiet_begins_a_new_gesture_where_no_start_is_told() {
        let start = Instant::now();
        let mut gesture = Gesture::default();
        gesture.hear(DOWN, TouchPhase::Moved, start);
        assert_eq!(gesture.owner, Owner::Nobody, "a box may still take it");
        gesture.hear(DOWN, TouchPhase::Moved, start + ms(149));
        assert_eq!(gesture.owner, Owner::Holder, "no box took the first");
        gesture.hear(DOWN, TouchPhase::Moved, start + ms(149 + 150));
        assert_eq!(gesture.owner, Owner::Nobody, "a gesture of its own");
    }

    #[test]
    fn a_stray_pixel_the_other_way_gives_it_to_nobody() {
        let start = Instant::now();
        let mut gesture = Gesture::default();
        gesture.hear(point(px(0.), px(0.4)), TouchPhase::Moved, start);
        gesture.hear(DOWN, TouchPhase::Moved, start + ms(8));
        assert_eq!(gesture.owner, Owner::Nobody, "a box may still take it");
        gesture.hear(DOWN, TouchPhase::Moved, start + ms(16));
        assert_eq!(gesture.owner, Owner::Holder);
    }

    #[test]
    fn a_finger_resting_on_the_screen_ends_nothing() {
        let start = Instant::now();
        let mut gesture = Gesture::default();
        gesture.hear(DOWN, TouchPhase::Started, start);
        gesture.hear(DOWN, TouchPhase::Moved, start + ms(900));
        assert_eq!(gesture.owner, Owner::Holder);
        // Lifted: the momentum follows at once, a touchpad's next does not.
        gesture.hear(DOWN, TouchPhase::Ended, start + ms(910));
        gesture.hear(DOWN, TouchPhase::Moved, start + ms(920));
        assert_eq!(gesture.owner, Owner::Holder);
        gesture.hear(DOWN, TouchPhase::Moved, start + ms(1200));
        assert_eq!(gesture.owner, Owner::Nobody);
    }

    #[test]
    fn the_larger_axis_wins_for_the_whole_gesture() {
        let start = Instant::now();
        let mut gesture = Gesture::default();
        gesture.hear(point(px(0.), px(-1.)), TouchPhase::Moved, start);
        gesture.hear(point(px(-9.), px(-3.)), TouchPhase::Moved, start + ms(8));
        assert_eq!(gesture.axis, Some(Axis::Horizontal), "past a stray pixel");
        gesture.hear(point(px(0.), px(-40.)), TouchPhase::Moved, start + ms(16));
        assert_eq!(gesture.axis, Some(Axis::Horizontal), "settled");
    }
}
