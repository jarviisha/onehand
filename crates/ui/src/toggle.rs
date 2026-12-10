//! The on-and-off control.

use crate::Layout as _;
use crate::Paint as _;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnimationExt as _, App, ElementId, InteractiveElement as _, MouseButton, ParentElement as _,
    Pixels, SharedString, SpringAnimation, SpringConfig, StatefulInteractiveElement as _,
    Styled as _, Toggled, Window, div, px,
};

use crate::tokens;

/// A switch's track, a pill: as wide as two thumbs and the inset around them.
const TRACK_W: Pixels = px(28.);
const TRACK_H: Pixels = px(16.);
/// The thumb, and the gap between it and the track's edge: a 1px clear
/// border and 1px of padding.
const THUMB: Pixels = px(12.);
const THUMB_INSET: Pixels = px(2.);

/// The thumb's travel: about this long a swing, settling a little past
/// critical damping's edge, within a tenth of a pixel.
const THUMB_SWING: f32 = 0.28;
const THUMB_DAMPING: f32 = 0.85;
const THUMB_SETTLED: f32 = 0.1;

/// What a flip runs, with whether the switch is now on.
type Flip = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A setting turned on or off, `on` when the setting is: a pill track,
/// the one blue while on, with its thumb springing across. A switch with
/// words beside it is a [`labelled_toggle`].
///
/// It draws no focus ring: a press of the pointer gives it focus, so a ring
/// would stay on every switch clicked, which the keyboard never asked for.
pub fn toggle(id: impl Into<ElementId>, on: bool) -> Toggle {
    Toggle {
        id: id.into(),
        on,
        locked: false,
        flip: None,
        tip: None,
        name: None,
    }
}

/// A switch: what [`toggle`] makes.
#[derive(gpui::IntoElement)]
pub struct Toggle {
    id: ElementId,
    on: bool,
    locked: bool,
    flip: Option<Flip>,
    tip: Option<SharedString>,
    name: Option<SharedString>,
}

impl Toggle {
    /// What a flip runs, with whether it is now on.
    pub fn on_click(mut self, flipped: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.flip = Some(Rc::new(flipped));
        self
    }

    /// What a hover over it says.
    pub fn tooltip(mut self, words: impl Into<SharedString>) -> Self {
        self.tip = Some(words.into());
        self
    }

    /// Its accessible name.
    pub fn accessibility_label(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
}

impl gpui::RenderOnce for Toggle {
    /// The switch itself takes focus and the press, and says what it is to a
    /// screen reader; locked, it takes neither, keeps a press from what is
    /// under it, and half fades its track. The tooltip is the track's.
    fn render(self, window: &mut Window, cx: &mut App) -> impl gpui::IntoElement {
        let palette = cx.palette();
        let (on, locked) = (self.on, self.locked);
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let fill = if on {
            palette.primary
        } else {
            palette.switch_track
        };
        let fill = if locked { fill.opacity(0.5) } else { fill };
        let swing = std::f32::consts::TAU / THUMB_SWING;
        let spring = SpringConfig::new(swing * swing, 2. * THUMB_DAMPING * swing, 1.);
        let at = if on {
            TRACK_W - THUMB - THUMB_INSET * 2.
        } else {
            px(0.)
        };
        let thumb = div()
            .when(cfg!(test), |thumb| {
                thumb.debug_selector(|| "switch-thumb".into())
            })
            .size(THUMB)
            .rounded_full()
            .bg(palette.background)
            .with_spring(
                ElementId::NamedChild(Arc::new(self.id.clone()), "thumb".into()),
                SpringAnimation::new(spring)
                    .to(at)
                    .with_epsilon(THUMB_SETTLED),
                |thumb, at| thumb.left(at),
            );
        let track = div()
            .id(ElementId::NamedChild(
                Arc::new(self.id.clone()),
                "track".into(),
            ))
            .when(cfg!(test), |track| {
                track.debug_selector(|| "switch-track".into())
            })
            .w(TRACK_W)
            .h(TRACK_H)
            .flex_shrink_0()
            .rounded_full()
            .flex()
            .items_center()
            // The inset is a 1px clear border and 1px of padding.
            .border_1()
            .border_color(palette.transparent)
            .p_px()
            .bg(fill)
            .when_some(self.tip, |track, words| {
                track.tooltip(crate::tip(move |window, cx| {
                    crate::Tip::new(words.clone()).build(window, cx)
                }))
            })
            .child(thumb);
        let switch = heard(self.id, on, self.name)
            .h_flex()
            .gap_2()
            .items_start()
            .map(|switch| match locked {
                true => switch
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .text_color(palette.muted_foreground)
                    .cursor_not_allowed(),
                false => switch.track_focus(&focus.tab_stop(true)),
            })
            .when_some(self.flip.filter(|_| !locked), |switch, flip| {
                switch.on_click(move |_, window, cx| flip(&!on, window, cx))
            })
            .child(track);
        div().child(crate::inert::inert(switch, locked))
    }
}

/// A switch, `on` or off, named `name`, to a screen reader.
fn heard(id: ElementId, on: bool, name: Option<SharedString>) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(gpui::Role::Switch)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .when_some(name, |switch, name| switch.aria_label(name))
}

/// A switch with its words beside it, at the chrome size, the words
/// flipping it as the switch does; `locked`, neither flips and the words take
/// the muted ink, as a locked switch's own, under the refusing cursor.
///
/// Held to their own width, so the space beside them in the row is not a
/// target; they wrap rather than run past it.
#[expect(
    clippy::disallowed_methods,
    reason = "a switch and the words beside it, which flip it as the switch does"
)]
pub fn labelled_toggle(
    id: impl Into<ElementId>,
    on: bool,
    label: impl Into<SharedString>,
    locked: bool,
    change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    let id = id.into();
    let label = label.into();
    let change = Rc::new(change);
    let flip = change.clone();
    // The gap before the words is theirs, so a press anywhere on the row
    // flips the switch, as a press on a label would.
    let words = div()
        .id(ElementId::NamedChild(Arc::new(id.clone()), "words".into()))
        .min_w_0()
        .pl_2()
        .text_size(tokens::CHROME_TEXT)
        .child(label.clone());
    let words = match locked {
        true => words.text_color(cx.palette().muted_foreground),
        false => words.on_click(move |_, window, cx| flip(&!on, window, cx)),
    };
    // The cursor on the whole row, track and words alike: the switch sets
    // one of its own only while locked.
    let row = div().h_flex().items_center().min_w_0().max_w_full();
    match locked {
        true => row.cursor_not_allowed(),
        false => row.cursor_pointer(),
    }
    .child(
        toggle(id, on)
            .accessibility_label(label)
            .locked(locked)
            .on_click(move |on: &bool, window: &mut Window, cx: &mut App| change(on, window, cx)),
    )
    .child(words)
}

/// A switch a person cannot flip now: its state still shows, its track half
/// faded, and a press does nothing.
///
/// A button refuses with its reason instead, so a switch is locked, not
/// disabled.
pub trait Locked: Sized {
    /// Locked while `locked` holds; otherwise the switch as it was.
    fn locked(self, locked: bool) -> Self;
}

impl Locked for Toggle {
    fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

#[cfg(test)]
mod tests;
