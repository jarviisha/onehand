//! The text fields every crate draws, and a setting stacked over its field.

use crate::tokens;
use gpui::{
    AnyElement, App, Div, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, div,
};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _};

/// A text field as the library draws it, edged in `input`, at the theme's
/// corner: the corner [`action`](crate::action) gives a button, so a field and
/// the button beside it are one shape. Focus changes nothing on it: the caret
/// says where the typing goes, and a ring around every field the keyboard
/// lands in was noise.
///
/// Here rather than in the app for the reason [`action`](crate::action) is: a feature crate draws
/// fields too, and one wrapper is one place for the corner to hold.
pub fn text_input(state: &Entity<InputState>, cx: &App) -> Input {
    Input::new(state)
        .rounded(cx.theme().radius)
        .focus_bordered(false)
}

/// One setting, stacked: its name, a line about it in meta text, and the
/// control under both at the column's full width -- so a field is as wide as
/// what can be typed into it, and a long description wraps above it rather
/// than beside it.
///
/// Here rather than in the app for the reason [`action`](crate::action) is: a feature crate's form
/// asks for settings too, and a second copy is a second place for a field's
/// rhythm to drift.
pub fn field(
    title: impl Into<SharedString>,
    about: Option<AnyElement>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    // The chrome size on the whole field, so words the control shows as
    // they are (a value, a place) letter as its title and the fields do.
    div()
        .v_flex()
        .gap_2()
        .w_full()
        .text_size(tokens::CHROME_TEXT)
        .child(
            div()
                .v_flex()
                .gap_0p5()
                .child(div().font_medium().child(title.into()))
                .children(about.map(|about| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(about)
                })),
        )
        .child(control)
}

/// A search field: a [`text_input`] led by the search mark and ended by the
/// library's clear button, so every search in the app and its feature crates is one
/// shape. The caller sizes it, as it would a field.
pub fn search_input(state: &Entity<InputState>, cx: &App) -> Input {
    text_input(state, cx)
        .prefix(
            Icon::new(IconName::Search)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .cleanable(true)
}

/// A field of several lines, at the corner [`text_input`] gives a field of
/// one, so the two read as one control in a form, and like it unchanged by
/// focus.
///
/// **Its fill and edge are drawn here, not by the library**, which offers no
/// way to keep them while dropping its focus ring; a caller whose card or well
/// is the field takes them off with `.bg(transparent)` and `.border_0()`, and
/// a disabled one takes [`disabled_field_fill`].
pub fn text_area(state: &Entity<TextareaState>, cx: &App) -> Textarea {
    let theme = cx.theme();
    Textarea::new(state)
        .appearance(false)
        .bg(theme.input_background())
        .border_1()
        .border_color(theme.input)
        .rounded(theme.radius)
}

/// The fill the library gives a disabled field, for a [`text_area`], whose
/// fill is drawn here rather than by the library.
pub fn disabled_field_fill(cx: &App) -> gpui::Hsla {
    use gpui_component::Colorize as _;
    cx.theme().input.mix_oklab(cx.theme().transparent, 0.8)
}

/// A text box whose words can be read, whichever kind it is.
pub trait Typed: 'static {
    /// What the box holds now, a word an input method is composing included:
    /// the box's own rope, whose clone shares its text, so a box observed at
    /// every blink of its caret copies nothing, an editor's whole file
    /// included.
    fn typed(&self) -> gpui_component::Rope;
}

impl Typed for InputState {
    fn typed(&self) -> gpui_component::Rope {
        self.text().clone()
    }
}

impl Typed for TextareaState {
    fn typed(&self) -> gpui_component::Rope {
        self.text().clone()
    }
}

impl Typed for gpui_component::input::EditorState {
    fn typed(&self) -> gpui_component::Rope {
        self.text().clone()
    }
}

/// Call `typed` on `T` whenever what `state` holds changes, a word an input
/// method is composing included. The library's `InputEvent::Change` comes
/// only for text put in outright: a composed word, and the end of its
/// composition, send none, so a box read on it lags behind every word typed
/// through an input method, and may miss one for good. Enter and focus stay
/// the subscription's.
pub fn on_typed<T: 'static, S: Typed>(
    state: &Entity<S>,
    cx: &mut gpui::Context<T>,
    typed: impl Fn(&mut T, &Entity<S>, &mut gpui::Context<T>) + 'static,
) -> gpui::Subscription {
    let mut last = state.read(cx).typed();
    cx.observe(state, move |this, state, cx| {
        let now = state.read(cx).typed();
        if now != last {
            last = now;
            typed(this, &state, cx);
        }
    })
}

/// [`on_typed`], with the window the box is drawn in.
pub fn on_typed_in<T: 'static, S: Typed>(
    state: &Entity<S>,
    window: &mut gpui::Window,
    cx: &mut gpui::Context<T>,
    typed: impl Fn(&mut T, &Entity<S>, &mut gpui::Window, &mut gpui::Context<T>) + 'static,
) -> gpui::Subscription {
    let mut last = state.read(cx).typed();
    cx.observe_in(state, window, move |this, state, window, cx| {
        let now = state.read(cx).typed();
        if now != last {
            last = now;
            typed(this, &state, window, cx);
        }
    })
}

#[cfg(test)]
mod tests;
