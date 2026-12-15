//! The text fields every crate draws, and a setting stacked over its field.

mod boxes;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the boxes move onto it in a later step")
)]
mod element;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the boxes are drawn in it once they move onto the field state"
    )
)]
mod frame;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the field state keeps it, in the next step")
)]
mod history;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the boxes move onto it in a later step")
)]
mod state;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the field state reads it, in the next step")
)]
mod text;

pub use boxes::{
    BoxEvent, CodeBuffer, INPUT_CONTEXT, TextArea, TextAreaSpec, TextBox, TextBoxSpec,
    code_buffer_view,
};

use crate::Layout as _;
use crate::Paint as _;
use crate::palette::Mix as _;
use crate::tokens;
use gpui::{AnyElement, App, Div, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::input::{Input, Textarea};

/// A text field as the library draws it, edged in `input`, at the theme's
/// corner: the corner [`action`](crate::action) gives a button, so a field and
/// the button beside it are one shape. Focus changes nothing on it: the caret
/// says where the typing goes, and a ring around every field the keyboard
/// lands in was noise.
///
/// Here rather than in the app for the reason [`action`](crate::action) is: a feature crate draws
/// fields too, and one wrapper is one place for the corner to hold.
pub fn text_input(field: &TextBox, cx: &App) -> Field {
    Field(
        Input::new(&field.0)
            .rounded(cx.palette().radius)
            .focus_bordered(false),
    )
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
                        .text_color(cx.palette().muted_foreground)
                        .child(about)
                })),
        )
        .child(control)
}

/// A search field: a [`text_input`] led by the search mark and ended by the
/// library's clear button, so every search in the app and its feature crates is one
/// shape. The caller sizes it, as it would a field.
pub fn search_input(field: &TextBox, cx: &App) -> Field {
    text_input(field, cx).map(|input| {
        input
            .prefix(
                crate::glyph(crate::Icon::Search)
                    .beside_chrome()
                    .text_color(cx.palette().muted_foreground),
            )
            .cleanable(true)
    })
}

/// A field of several lines, at the corner [`text_input`] gives a field of
/// one, so the two read as one control in a form, and like it unchanged by
/// focus.
///
/// **Its fill and edge are drawn here, not by the library**, which offers no
/// way to keep them while dropping its focus ring; a caller whose card or well
/// is the field takes them off with `.bg(transparent)` and `.border_0()`, and
/// a disabled one takes [`disabled_field_fill`].
pub fn text_area(field: &TextArea, cx: &App) -> AreaField {
    let theme = cx.palette();
    AreaField(
        Textarea::new(&field.0)
            .appearance(false)
            .bg(field_fill(&theme))
            .border_1()
            .border_color(theme.input)
            .rounded(theme.radius),
    )
}

/// An Escape a focused field had no use for, on its way out to what holds
/// the field.
pub struct FieldEscape;

/// Hearing an Escape a focused field let pass.
pub trait OnFieldEscape: gpui::InteractiveElement + Sized {
    /// What an Escape a field inside had no use for runs, on its way out.
    fn on_field_escape(
        self,
        heard: impl Fn(&FieldEscape, &mut gpui::Window, &mut App) + 'static,
    ) -> Self {
        self.on_action(move |_: &gpui_component::input::Escape, window, cx| {
            heard(&FieldEscape, window, cx)
        })
    }
}

impl<E: gpui::InteractiveElement> OnFieldEscape for E {}

/// A box of one line drawn: what [`text_input`] and [`search_input`] make.
#[derive(gpui::IntoElement)]
pub struct Field(Input);

impl Field {
    fn map(self, f: impl FnOnce(Input) -> Input) -> Self {
        Self(f(self.0))
    }

    pub(crate) fn map_input(self, f: impl FnOnce(Input) -> Input) -> Self {
        self.map(f)
    }

    /// Its fill, edge and corner left off, for a box a bar's own lines frame
    /// (the Issues tab's filter bar).
    pub fn unframed(self) -> Self {
        self.map(|input| input.appearance(false))
    }

    /// The key that reaches it, shown at its end.
    pub fn key_at_end(self, key: gpui::Keystroke) -> Self {
        self.map(|input| input.suffix(crate::key_cap(key)))
    }

    /// A clear button at its end, for a box a person empties often.
    pub fn with_clear(self) -> Self {
        self.map(|input| input.cleanable(true))
    }

    /// A search with no clear button, where the bar it sits in clears it
    /// another way.
    pub fn without_clear(self) -> Self {
        self.map(|input| input.cleanable(false))
    }
}

impl gpui::Styled for Field {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        gpui::Styled::style(&mut self.0)
    }
}

impl gpui::RenderOnce for Field {
    fn render(self, _: &mut gpui::Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// A field of several lines drawn: what [`text_area`] makes.
#[derive(gpui::IntoElement)]
pub struct AreaField(Textarea);

impl AreaField {
    /// What a paste into it runs, before the library puts the pasted text in.
    pub fn on_paste(
        self,
        paste: impl Fn(&gpui::ClipboardItem, &mut gpui::Window, &mut App) -> bool + 'static,
    ) -> Self {
        Self(self.0.on_paste(paste))
    }
}

impl crate::Locked for Field {
    fn locked(self, locked: bool) -> Self {
        self.map(|input| input.disabled(locked))
    }
}

impl crate::Locked for AreaField {
    fn locked(self, locked: bool) -> Self {
        Self(self.0.disabled(locked))
    }
}

impl gpui::Styled for AreaField {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        gpui::Styled::style(&mut self.0)
    }
}

impl gpui::RenderOnce for AreaField {
    fn render(self, _: &mut gpui::Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// A field's fill: the page's by day; by night the edge's grey, thinned.
pub(crate) fn field_fill(theme: &crate::Palette) -> gpui::Hsla {
    match theme.dark {
        true => theme.input.mix_oklab(theme.transparent, 0.3),
        false => theme.background,
    }
}

/// The fill the library gives a disabled field, for a [`text_area`], whose
/// fill is drawn here rather than by the library.
pub fn disabled_field_fill(cx: &App) -> gpui::Hsla {
    cx.palette().input.mix_oklab(cx.palette().transparent, 0.8)
}

/// What a box holds at one moment, to tell whether it changed: cheap to keep
/// and compare, the box's own text shared rather than copied.
#[derive(Clone, PartialEq)]
pub struct Typing(gpui_component::Rope);

/// A box whose words can be read, whichever kind it is.
pub trait Typed: Clone + 'static {
    /// What the box holds now, a word an input method is composing included.
    fn typed(&self, cx: &App) -> Typing;

    /// Call `changed` whenever the box notifies, with the box. The watch
    /// holds the box only weakly, so it never keeps a dropped box alive.
    fn observe<T: 'static>(
        &self,
        cx: &mut gpui::Context<T>,
        changed: impl FnMut(&mut T, &Self, &mut gpui::Context<T>) + 'static,
    ) -> gpui::Subscription;

    /// [`Typed::observe`], with the window the box is drawn in.
    fn observe_in<T: 'static>(
        &self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<T>,
        changed: impl FnMut(&mut T, &Self, &mut gpui::Window, &mut gpui::Context<T>) + 'static,
    ) -> gpui::Subscription;
}

/// Call `typed` on `T` whenever what `field` holds changes, a word an input
/// method is composing included. The library's change event comes only for
/// text put in outright: a composed word, and the end of its composition,
/// send none, so a box read on it lags behind every word typed through an
/// input method, and may miss one for good. Enter and focus stay the
/// subscription's.
pub fn on_typed<T: 'static, B: Typed>(
    field: &B,
    cx: &mut gpui::Context<T>,
    typed: impl Fn(&mut T, &B, &mut gpui::Context<T>) + 'static,
) -> gpui::Subscription {
    let mut last = field.typed(cx);
    field.observe(cx, move |this, field, cx| {
        let now = field.typed(cx);
        if now != last {
            last = now;
            typed(this, field, cx);
        }
    })
}

/// [`on_typed`], with the window the box is drawn in.
pub fn on_typed_in<T: 'static, B: Typed>(
    field: &B,
    window: &mut gpui::Window,
    cx: &mut gpui::Context<T>,
    typed: impl Fn(&mut T, &B, &mut gpui::Window, &mut gpui::Context<T>) + 'static,
) -> gpui::Subscription {
    let mut last = field.typed(cx);
    field.observe_in(window, cx, move |this, field, window, cx| {
        let now = field.typed(cx);
        if now != last {
            last = now;
            typed(this, field, window, cx);
        }
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod timing;
