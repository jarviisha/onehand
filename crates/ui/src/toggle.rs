//! The on-and-off control.

use crate::Layout as _;
use crate::Paint as _;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, ElementId, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::switch::Switch;
use gpui_component::{Disableable as _, FocusableExt as _, Sizable as _};

use crate::tokens;

/// A setting turned on or off: the library's `Switch` at its small size,
/// `on` when the setting is. A switch with words beside it is a
/// [`labelled_toggle`].
///
/// Its focus ring is off. The library draws it whenever the switch holds
/// focus, and a press of the pointer gives it focus, so every switch clicked
/// kept a ring the keyboard never asked for.
pub fn toggle(id: impl Into<ElementId>, on: bool) -> Toggle {
    Toggle(Switch::new(id).checked(on).small().focus_ring(false))
}

/// A switch: what [`toggle`] makes.
#[derive(gpui::IntoElement)]
pub struct Toggle(Switch);

impl Toggle {
    /// What a flip runs, with whether it is now on.
    pub fn on_click(self, flipped: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        Self(self.0.on_click(flipped))
    }

    /// What a hover over it says.
    pub fn tooltip(self, words: impl Into<SharedString>) -> Self {
        Self(self.0.tooltip(words))
    }

    /// Its accessible name.
    pub fn accessibility_label(self, name: impl Into<SharedString>) -> Self {
        Self(self.0.accessibility_label(name))
    }
}

impl gpui::RenderOnce for Toggle {
    fn render(self, _: &mut Window, _: &mut App) -> impl gpui::IntoElement {
        self.0
    }
}

/// A switch with its words beside it, at the chrome size, the words
/// flipping it as the switch does; `locked`, neither flips and the words take
/// the muted ink, as the library draws a disabled switch's, under the
/// refusing cursor.
///
/// The words are drawn here rather than as the library's label, which
/// letters them at its own size a step over the chrome around them, past
/// any size set from outside. Held to their own width, so the space beside
/// them in the row is not a target; they wrap rather than run past it.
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
    // flips the switch, as one on the library's own label does.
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
    // The cursor on the whole row, track and words alike: the library's
    // switch sets none of its own unless it refuses.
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

/// A switch a person cannot flip now, drawn as the library draws a disabled
/// one: its state still shows, and a press does nothing.
///
/// A switch's own word for it is the library's `disabled`, which a button
/// shares; a button refuses with its reason instead, so a switch is locked
/// here and the library's word stays out of the call sites.
pub trait Locked: Sized {
    /// Locked while `locked` holds; otherwise the switch as it was.
    fn locked(self, locked: bool) -> Self;
}

impl Locked for Toggle {
    #[expect(
        clippy::disallowed_methods,
        reason = "a switch is the one control locked through the library's disabled"
    )]
    fn locked(self, locked: bool) -> Self {
        Self(self.0.disabled(locked))
    }
}

#[cfg(test)]
mod tests;
