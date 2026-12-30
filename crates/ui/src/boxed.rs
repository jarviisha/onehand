//! The boxes content stands in, each with one edge, one corner, one inset and
//! one lift, and none open to a caller's style: what differs from place to
//! place is what a box holds and where it stands, which a caller says with
//! children and with an element round it.
//!
//! | Box | For | Stands on |
//! |---|---|---|
//! | [`card_box`], [`page_card`](crate::page_card) | one thing's facts on a page | the page, edged |
//! | [`form_box`] | fields, a step roomier | the page, edged |
//! | [`list_frame`] | a list that is the whole of its view | the page, edged |
//! | [`record_box`] | a block of reading content | the page, on a hairline |
//! | [`input_surface`] | where words are typed, and what goes with them | lifted off the page |
//! | [`waiting_box`] | a question resting on that | lifted, on a hairline |
//! | [`float_panel`] | content opened over the page | lifted over everything |

use crate::{Layout as _, Paint as _, Press, composer_lift, raised, ruled, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, Div, ElementId, ExternalPaths, FocusHandle, Hsla,
    InteractiveElement, Interactivity, IntoElement, ParentElement, RenderOnce, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use std::rc::Rc;

/// The ring a file dragged over an input draws: a hairline's width, in
/// pixels. A shadow rather than a border, so the box does not shift by it.
const DROP_RING: gpui::Pixels = px(1.);

/// A box of this module: it takes children, keys and marks, and no style.
pub struct Boxed(Div);

/// [`input_surface`], which alone takes files.
pub struct InputSurface(Div);

macro_rules! closed {
    ($($name:ident),*) => {$(
        impl IntoElement for $name {
            type Element = Div;
            fn into_element(self) -> Div {
                self.0
            }
        }
        impl ParentElement for $name {
            fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
                self.0.extend(elements)
            }
        }
        impl InteractiveElement for $name {
            fn interactivity(&mut self) -> &mut Interactivity {
                self.0.interactivity()
            }
        }
    )*};
}
closed!(Boxed, InputSurface);

/// The shape under every one: a column at the box's corner, edged in `edge`,
/// which what it holds may be placed in.
fn shape(edge: Hsla, cx: &App) -> Div {
    div()
        .relative()
        .v_flex()
        .min_w_0()
        .rounded(cx.palette().radius_lg)
        .border_1()
        .border_color(edge)
}

impl Boxed {
    /// It stands in a column of a height, and what it holds scrolls or cuts
    /// itself rather than the box growing past that.
    pub fn bounded(self) -> Self {
        Self(self.0.min_h_0())
    }
}

/// The box a page groups one thing's facts in: a card on Tasks, a task's row,
/// an issue's conflict or review. Edged in a control's edge: the hairline is
/// too near the page's fill in the dark palette to group anything.
pub fn card_box(cx: &App) -> Boxed {
    Boxed(shape(cx.palette().border_strong, cx).gap_2().p_3())
}

/// The box a form groups its fields in, its heading and its line about itself
/// at the top. The first of a page may have neither, the page's head naming
/// what it holds.
pub fn form_box(title: Option<&'static str>, about: Option<SharedString>, cx: &App) -> Boxed {
    let muted = cx.palette().muted_foreground;
    let head = title.map(|title| {
        div()
            .v_flex()
            .gap_1()
            .child(
                div()
                    .text_size(tokens::CHROME_TEXT)
                    .font_semibold()
                    .child(title),
            )
            .children(about.map(|about| div().text_xs().text_color(muted).child(about)))
    });
    let form = shape(cx.palette().border_strong, cx).w_full().gap_4().p_4();
    Boxed(form.children(head))
}

/// Rows that are the whole of their view, parted by hairlines, their fills
/// standing off the edge.
pub fn list_frame(rows: impl IntoIterator<Item = AnyElement>, cx: &App) -> Boxed {
    Boxed(
        shape(cx.palette().border_strong, cx)
            .p_1()
            .child(ruled(rows, cx)),
    )
}

/// A block of reading content: a hairline on the page's own fill, since a
/// heavier edge down a transcript is louder than what it says. What it holds
/// insets itself.
pub fn record_box(cx: &App) -> Boxed {
    let fill = cx.palette().background;
    Boxed(
        shape(cx.palette().border, cx)
            .w_full()
            .overflow_hidden()
            .bg(fill),
    )
}

/// Where words are typed, and what waits to go with them: opaque and lifted,
/// the page running under it, in a field's edge.
pub fn input_surface(cx: &App) -> InputSurface {
    InputSurface(
        shape(cx.palette().border_strong, cx)
            .w_full()
            .gap_1()
            .p_1p5()
            .bg(raised(cx))
            .shadow(composer_lift(cx)),
    )
}

impl InputSurface {
    /// Files let go over it are handed to `drop`; it is ringed while they are
    /// held there.
    pub fn takes_files(
        self,
        drop: impl Fn(&ExternalPaths, &mut Window, &mut App) + 'static,
        cx: &App,
    ) -> Self {
        let mut held = composer_lift(cx);
        held.push(BoxShadow::new(px(0.), px(0.), cx.palette().ring).spread_radius(DROP_RING));
        Self(
            self.0
                .drag_over::<ExternalPaths>(move |style, _, _, _| style.shadow(held.clone()))
                .on_drop(drop),
        )
    }
}

/// A question resting on an input, its foot tucked under it by `tuck`: on the
/// input's fill and lift, in a hairline, so the input stays the heavier of
/// the two. What it holds insets itself.
pub fn waiting_box(tuck: gpui::Rems, cx: &App) -> Boxed {
    Boxed(
        shape(cx.palette().border, cx)
            .w_full()
            .overflow_hidden()
            .bg(raised(cx))
            .shadow(composer_lift(cx))
            .pb(tuck),
    )
}

/// The top edge of a [`waiting_box`] standing behind another, as tall as the
/// element round it.
pub fn waiting_edge(cx: &App) -> Boxed {
    Boxed(
        div()
            .size_full()
            .bg(raised(cx))
            .border_1()
            .border_b_0()
            .border_color(cx.palette().border)
            .rounded_t(cx.palette().radius_lg),
    )
}

/// Content opened over the page it came from: a menu's fill and edge under the
/// app's lift. It fills the column round it, no taller than that leaves it.
pub fn float_panel(cx: &App) -> Boxed {
    let p = cx.palette();
    let (fill, ink) = (p.popover, p.popover_foreground);
    Boxed(
        shape(p.border, cx)
            .w_full()
            .flex_grow_1()
            .min_h_0()
            .overflow_hidden()
            .bg(fill)
            .text_color(ink)
            .shadow(tokens::lift(cx)),
    )
}

/// What [`press_card`] makes.
#[derive(IntoElement)]
pub struct PressCard {
    base: Stateful<Div>,
    focus: Option<FocusHandle>,
    press: Option<Press>,
    children: Vec<AnyElement>,
}

/// A card pressed whole, keyed `id` and a tab stop on `focus`, sharing the
/// row it stands in and as tall as it. It takes no fill: the pointer raises its edge and the
/// keyboard rings it. Without a press it is a [`card_box`].
pub fn press_card(id: impl Into<ElementId>, focus: Option<&FocusHandle>) -> PressCard {
    PressCard {
        base: div().id(id),
        focus: focus.cloned(),
        press: None,
        children: Vec::new(),
    }
}

impl PressCard {
    /// What a press on it, or Enter or Space while the keyboard holds it, runs.
    pub fn on_click(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Rc::new(press));
        self
    }
}

impl ParentElement for PressCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl InteractiveElement for PressCard {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl RenderOnce for PressCard {
    #[expect(
        clippy::disallowed_methods,
        reason = "the whole card is the press, which no button draws; this builder gives it the pointer"
    )]
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        let (edge, raised, corner) = (p.border_strong, p.muted_foreground, p.radius_lg);
        let ringed = crate::row_frame::keyed(self.focus.as_ref(), window);
        self.base
            .relative()
            .v_flex()
            .flex_1()
            .min_w_0()
            .min_h_full()
            .gap_2()
            .p_3()
            .rounded(corner)
            .border_1()
            .border_color(crate::row_frame::edge(ringed, edge, cx))
            .when_some(self.focus, |card, focus| card.track_focus(&focus))
            .when_some(self.press, |card, press| {
                card.cursor_pointer()
                    .when(!ringed, |card| {
                        card.hover(move |card| card.border_color(raised))
                    })
                    .on_click(move |event, window, cx| press(event, window, cx))
            })
            .children(self.children)
    }
}

#[cfg(test)]
mod tests;
