//! A meter's ring: a faint track and the share filled over it, drawn on a
//! canvas, easing to a new value, and named to a screen reader as a progress
//! indicator from 0 to 100.

use gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, point, px, relative,
};
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

/// The widest the ring's stroke grows, however large the ring.
const RING_STROKE_MAX: Pixels = px(5.);

/// How long the ring takes to ease to a new value.
const EASE_TIME: Duration = Duration::from_millis(180);

/// A ring filled to `percent`, in `ink`, named `name` to a screen reader: how
/// much of a budget a session has spent.
pub fn progress_ring(
    id: impl Into<ElementId>,
    percent: f32,
    ink: Hsla,
    name: impl Into<SharedString>,
) -> AnyElement {
    Ring {
        id: id.into(),
        percent: percent.clamp(0., 100.),
        ink,
        name: name.into(),
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct Ring {
    id: ElementId,
    percent: f32,
    ink: Hsla,
    name: SharedString,
}

impl RenderOnce for Ring {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = eased(&self.id, self.percent, window, cx);
        let ink = self.ink;
        named(self.id, self.name, self.percent)
            .flex()
            .items_center()
            .justify_center()
            .line_height(relative(1.))
            .size_3()
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| paint(bounds, shown, ink, window),
                )
                .absolute()
                .size_full(),
            )
    }
}

/// A progress indicator from 0 to 100 named `name`, at `percent`, to a
/// screen reader.
fn named(id: ElementId, name: SharedString, percent: f32) -> gpui::Stateful<gpui::Div> {
    gpui::div()
        .id(id)
        .role(Role::ProgressIndicator)
        .aria_label(name)
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(100.)
        .aria_numeric_value(percent as f64)
}

/// Where the ring's value is on its way to a new one.
struct Easing {
    from: f32,
    to: f32,
    since: Instant,
}

impl Easing {
    /// Resting at `value` since `now`.
    fn at_rest(value: f32, now: Instant) -> Self {
        Self {
            from: value,
            to: value,
            since: now,
        }
    }

    /// The value shown at `now`, and whether it is still moving.
    fn shown(&self, now: Instant) -> (f32, bool) {
        let done =
            now.saturating_duration_since(self.since).as_secs_f32() / EASE_TIME.as_secs_f32();
        let value = self.from + (self.to - self.from) * settle(done.min(1.));
        (value.clamp(0., 100.), done < 1. && self.from != self.to)
    }

    /// Heads for `target` from wherever it shows at `now`; there at once when
    /// motion is `reduced`.
    fn aim(&mut self, target: f32, now: Instant, reduced: bool) {
        if self.to == target {
            return;
        }
        *self = match reduced {
            true => Self::at_rest(target, now),
            false => Self {
                from: self.shown(now).0,
                to: target,
                since: now,
            },
        };
    }
}

/// The value the ring shows now: `target` at once the first time and when
/// motion is reduced, else eased from wherever it was when `target` changed.
fn eased(id: &ElementId, target: f32, window: &mut Window, cx: &mut App) -> f32 {
    let now = cx.background_executor().now();
    let key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "value".into());
    let state = window.use_keyed_state(key, cx, |_, _| Easing::at_rest(target, now));
    let reduced = cx.reduce_motion();
    let (shown, moving) = state.update(cx, |easing, _| {
        easing.aim(target, now, reduced);
        easing.shown(now)
    });
    if moving {
        window.request_animation_frame();
    }
    shown
}

/// The move curve, CSS's `cubic-bezier(0.2, 0, 0, 1)`: quick out of the old
/// value, settling into the new one. `done` runs 0 to 1.
fn settle(done: f32) -> f32 {
    cubic_bezier(0.2, 0., 0., 1.)(done)
}

/// CSS's `cubic-bezier(x1, y1, x2, y2)`, its time running 0 to 1.
pub(crate) fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 {
    let bezier = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    move |done| {
        // x rises with t, so halving finds the t at `done`.
        let (mut low, mut high) = (0f32, 1f32);
        for _ in 0..24 {
            let mid = (low + high) / 2.;
            if bezier(x1, x2, mid) < done {
                low = mid;
            } else {
                high = mid;
            }
        }
        bezier(y1, y2, (low + high) / 2.)
    }
}

/// The track in a fifth of `ink`, then the share filled clockwise from the
/// top, in `ink`.
fn paint(bounds: Bounds<Pixels>, percent: f32, ink: Hsla, window: &mut Window) {
    let stroke = (bounds.size.width * 0.15).min(RING_STROKE_MAX);
    let radius = (bounds.size.width.min(bounds.size.height) - stroke) / 2.;
    let center = bounds.center();
    let at = |angle: f32| {
        let angle = angle - PI / 2.;
        point(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        )
    };
    let arc = |sweep: f32| {
        let mut path = PathBuilder::stroke(stroke);
        path.move_to(at(0.));
        let radii = point(radius, radius);
        if sweep >= TAU {
            path.arc_to(radii, px(0.), false, true, at(PI));
            path.arc_to(radii, px(0.), false, true, at(0.));
        } else {
            path.arc_to(radii, px(0.), sweep > PI, true, at(sweep));
        }
        path.build().ok()
    };
    if let Some(track) = arc(TAU) {
        window.paint_path(track, ink.opacity(0.2));
    }
    if percent > 0.
        && let Some(share) = arc(percent / 100. * TAU)
    {
        window.paint_path(share, ink);
    }
}

#[cfg(test)]
mod tests;
