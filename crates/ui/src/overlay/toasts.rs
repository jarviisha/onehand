//! The layer a window's toasts stand in: a plain column at the window's top
//! right, the newest on top, each its own card.
//!
//! A toast slides in, stands five seconds, and slides out; the seconds count
//! only while it stands, and wait while the pointer is over the column or
//! the keyboard is inside it. A toast with a way out stays until it is
//! answered or closed. The same failure again takes the place of the one
//! standing. Past ten, the oldest leaves as the newest comes in. The column is drawn over the dialogs, and beside a sheet rather
//! than over it.

use super::{TITLE_BAND, layer};
use crate::{Layout as _, Named as _, Paint as _, Quiet as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, App, BoxShadow, ClickEvent, Context, ElementId, Entity,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, point, px,
};
use std::rc::Rc;
use std::time::Duration;

/// How long a toast takes to come in, and to go.
const ENTER: Duration = Duration::from_millis(400);
const EXIT: Duration = Duration::from_millis(200);
/// How long a toast stands once in.
const STAND: Duration = Duration::from_secs(5);
/// How often the seconds are counted.
const TICK: Duration = Duration::from_millis(50);
/// How many toasts the column holds; one more sends the oldest away.
const SHOWN: usize = 10;

/// The column's width, how far in from the window's side it stands, how far
/// apart its toasts, and how far one slides.
const COLUMN_W: Pixels = px(382.);
const COLUMN_EDGE: Pixels = px(16.);
const TOAST_GAP: Pixels = px(14.);
const TRAVEL: Pixels = px(96.);
/// Where a toast's mark stands from its top.
const MARK_TOP: Pixels = px(18.);
/// A toast's inset top and bottom, and its way out's room on the right.
const TOAST_PAD_Y: Pixels = px(14.);
const WAY_OUT_RIGHT: Pixels = px(14.);

/// How much black a toast's two shadows take.
const SHADOW_INK: f32 = 0.1;

/// What a toast says: its kind, chosen by what the news means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Info,
    Success,
    Warning,
    Error,
}

/// What a way out's press runs.
pub(crate) type Press = Rc<dyn Fn(&mut Window, &mut App)>;

/// A toast: what [`crate::toast`] makes.
pub struct Toast {
    pub(crate) kind: Kind,
    pub(crate) text: SharedString,
    /// A toast pushed with the key of one standing takes its place.
    pub(crate) key: Option<SharedString>,
    /// The words of its one way out and what a press runs; a toast with one
    /// never leaves by itself.
    pub(crate) way_out: Option<(SharedString, Press)>,
}

impl Toast {
    pub(crate) fn new(kind: Kind, text: impl Into<SharedString>) -> Self {
        Self {
            kind,
            text: text.into(),
            key: None,
            way_out: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// Coming in, so long already.
    Entering(Duration),
    /// In, so long left before it goes.
    Standing(Duration),
    /// Going, so long already.
    Ending(Duration),
}

struct Item {
    id: u64,
    toast: Toast,
    phase: Phase,
}

/// A window's toasts.
pub(crate) struct Toasts {
    items: Vec<Item>,
    next: u64,
    hovered: bool,
    /// The pointer left the window and has not moved in it since.
    outside: bool,
    ticking: bool,
}

impl Toasts {
    pub(super) fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            items: Vec::new(),
            next: 0,
            hovered: false,
            outside: false,
            ticking: false,
        }
    }

    fn of(window: &Window, cx: &App) -> Option<Entity<Self>> {
        Some(super::root::Root::of(window)?.read(cx).toasts().clone())
    }

    /// How many toasts stand in the window, those still going included.
    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn shown(window: &Window, cx: &App) -> usize {
        Self::of(window, cx).map_or(0, |toasts| toasts.read(cx).items.len())
    }

    pub(super) fn push(toast: Toast, window: &mut Window, cx: &mut App) {
        let Some(toasts) = Self::of(window, cx) else {
            return;
        };
        toasts.update(cx, |toasts, cx| {
            if let Some(key) = &toast.key {
                toasts
                    .items
                    .retain(|item| item.toast.key.as_ref() != Some(key));
            }
            toasts.next += 1;
            toasts.items.push(Item {
                id: toasts.next,
                toast,
                phase: Phase::Entering(Duration::ZERO),
            });
            let mut staying = toasts
                .items
                .iter_mut()
                .rev()
                .filter(|item| !matches!(item.phase, Phase::Ending(_)));
            if let Some(oldest) = staying.nth(SHOWN) {
                oldest.phase = Phase::Ending(Duration::ZERO);
            }
            toasts.tick_on(window, cx);
            cx.notify();
        });
    }

    fn dismiss(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return;
        };
        if !matches!(item.phase, Phase::Ending(_)) {
            item.phase = Phase::Ending(Duration::ZERO);
            self.tick_on(window, cx);
            cx.notify();
        }
    }

    /// Count the seconds while any toast is coming, standing to leave by
    /// itself, or going.
    fn tick_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        cx.spawn_in(window, async move |toasts, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let more = toasts.update_in(cx, |toasts, _, cx| {
                    toasts.tick(toasts.hovered && !toasts.outside, cx)
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// One tick on: whether the clock is still needed.
    fn tick(&mut self, held: bool, cx: &mut Context<Self>) -> bool {
        let before = self.items.len();
        let mut began_ending = false;
        for item in &mut self.items {
            let was_standing = matches!(item.phase, Phase::Standing(_));
            item.phase = match item.phase {
                Phase::Entering(was) if was + TICK >= ENTER => Phase::Standing(STAND),
                Phase::Entering(was) => Phase::Entering(was + TICK),
                Phase::Standing(left) if held || item.toast.way_out.is_some() => {
                    Phase::Standing(left)
                }
                Phase::Standing(left) => match left.saturating_sub(TICK) {
                    Duration::ZERO => Phase::Ending(Duration::ZERO),
                    left => Phase::Standing(left),
                },
                Phase::Ending(was) => Phase::Ending(was + TICK),
            };
            began_ending |= was_standing && matches!(item.phase, Phase::Ending(_));
        }
        self.items
            .retain(|item| !matches!(item.phase, Phase::Ending(was) if was >= EXIT));
        if self.items.is_empty() {
            self.hovered = false;
        }
        if began_ending || self.items.len() != before {
            cx.notify();
        }
        self.ticking = self.items.iter().any(|item| match item.phase {
            Phase::Standing(_) => item.toast.way_out.is_none(),
            _ => true,
        });
        self.ticking
    }
}

impl Render for Toasts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.items.is_empty() {
            return div().into_any_element();
        }
        // Newest on top.
        let shown: Vec<_> = self.items.iter().rev().map(|item| card(item, cx)).collect();
        // The pointer that leaves the window over the column stays where it
        // was to the column, so its going is heard here, and its next move.
        let (gone, back) = (cx.entity().downgrade(), cx.entity().downgrade());
        let left = gpui::canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, _, cx| {
                    if phase.bubble() {
                        gone.update(cx, |toasts, _| toasts.outside = true).ok();
                    }
                });
                window.on_mouse_event(move |_: &gpui::MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        back.update(cx, |toasts, _| toasts.outside = false).ok();
                    }
                });
            },
        );
        #[expect(
            clippy::disallowed_methods,
            reason = "the toast column stands against the whole window"
        )]
        let tall = window.viewport_size().height;
        let sheet = layer::Layer::sheet_width(window, cx);
        let column = div()
            .id("toasts")
            .occlude()
            .absolute()
            .top(TITLE_BAND + COLUMN_EDGE)
            .right(COLUMN_EDGE)
            .w(COLUMN_W)
            .max_h(tall)
            .v_flex()
            .gap(TOAST_GAP)
            .on_hover(cx.listener(|toasts, hovered: &bool, _, cx| {
                toasts.hovered = *hovered;
                cx.notify();
            }))
            .children(shown);
        // The root's layers fill the window inside its frame; the column
        // keeps clear of a sheet on the window's right.
        div()
            .absolute()
            .inset_0()
            .when_some(sheet, |this, width| this.mr(width))
            .child(column)
            .child(left)
            .into_any_element()
    }
}

/// One toast's card.
fn card(item: &Item, cx: &mut Context<Toasts>) -> impl IntoElement + use<> {
    let palette = cx.palette().clone();
    let id = item.id;
    let (icon, ink) = match item.toast.kind {
        Kind::Info => (crate::Icon::Info, palette.info),
        Kind::Success => (crate::Icon::CircleCheck, palette.success),
        Kind::Warning => (crate::Icon::TriangleAlert, palette.warning),
        Kind::Error => (crate::Icon::CircleX, palette.danger),
    };
    let toasts = cx.entity().downgrade();
    let way_out = item.toast.way_out.clone().map(|(then, press)| {
        let toasts = toasts.clone();
        crate::action("toast-way-out")
            .pointer_only()
            .debug_selector(move || format!("toast-way-out-{id}"))
            .secondary()
            .small_step()
            .label(then)
            .mr(WAY_OUT_RIGHT)
            .on_click(move |_, window, cx| {
                press(window, cx);
                _ = toasts.update(cx, |toasts, cx| toasts.dismiss(id, window, cx));
            })
    });
    let closing = matches!(item.phase, Phase::Ending(_));
    #[expect(
        clippy::disallowed_methods,
        reason = "a toast's words, as gpui-component 0.8.0 lettered them"
    )]
    let words = div().text_sm();
    div()
        .id(ElementId::NamedInteger("toast".into(), id))
        .debug_selector(move || format!("toast-{id}"))
        .role(Role::Alert)
        .h_flex()
        .group("toast")
        .relative()
        .w_full()
        .border_1()
        .border_color(palette.border)
        .bg(palette.popover)
        .rounded(palette.radius_lg)
        .shadow(toast_shadow(1.))
        .py(TOAST_PAD_Y)
        .px_4()
        .gap_3()
        .child(
            div()
                .absolute()
                .top(MARK_TOP)
                .left_4()
                .child(crate::glyph(icon).text_color(ink)),
        )
        .child(
            div()
                .v_flex()
                .flex_1()
                .overflow_hidden()
                .pl_6()
                .child(words.child(item.toast.text.clone())),
        )
        .children(way_out)
        .child(
            div()
                .absolute()
                .top_1()
                .right_1()
                .invisible()
                .group_hover("toast", |this| this.visible())
                .child(
                    crate::action("close")
                        .pointer_only()
                        .debug_selector(move || format!("toast-close-{id}"))
                        .quiet(cx)
                        .xsmall_step()
                        .icon(crate::glyph(crate::Icon::Close))
                        .named("Close")
                        .on_click(cx.listener(move |toasts, _, window, cx| {
                            cx.stop_propagation();
                            toasts.dismiss(id, window, cx);
                        })),
                ),
        )
        .on_aux_click(cx.listener(move |toasts, event: &ClickEvent, window, cx| {
            if event.is_middle_click() {
                toasts.dismiss(id, window, cx);
            }
        }))
        .with_animation(
            ElementId::NamedInteger(if closing { "toast-out" } else { "toast-in" }.into(), id),
            Animation::new(if closing { EXIT } else { ENTER }).with_easing(ease),
            move |card, delta| {
                let shown = if closing { 1. - delta } else { delta };
                card.top(-TRAVEL * (1. - shown))
                    .opacity(shown)
                    .shadow(toast_shadow(shown.powi(3)))
            },
        )
}

/// CSS's `ease`, `cubic-bezier(0.25, 0.1, 0.25, 1)`.
fn ease(t: f32) -> f32 {
    crate::parts::ring::cubic_bezier(0.25, 0.1, 0.25, 1.)(t)
}

/// A toast's two shadows, `strength` of their ink.
#[expect(
    clippy::disallowed_methods,
    reason = "a shadow is black thinned, the one colour a shadow is made of"
)]
fn toast_shadow(strength: f32) -> Vec<BoxShadow> {
    let ink = gpui::black().alpha(SHADOW_INK * strength.clamp(0., 1.));
    let layer = |y: f32, blur: f32, spread: f32| BoxShadow {
        color: ink,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    };
    vec![layer(10., 7.5, -3.), layer(4., 3., -4.)]
}

#[cfg(test)]
mod tests;
