//! One attached file as a plate, before it is sent and after, so a picture
//! reads the same in both.
//!
//! One plate whatever is on it: a picture fills it and a file leaves it bare,
//! so a prompt that handed over both is a strip of one kind of thing. The name
//! is its caption, over the plate's foot rather than under it, where a row of
//! its own would make attachments two heights.

use crate::{Icon, Layout as _, Paint as _, Press, glyph, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Rems, RenderOnce, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Window, div, rems,
};
use std::path::PathBuf;
use std::rc::Rc;

/// A plate's size, a picture cropped to it.
pub const THUMB_W: Rems = rems(5.75);
pub const THUMB_H: Rems = rems(3.875);

/// What [`plate`] makes.
#[derive(IntoElement)]
pub struct Plate {
    base: Stateful<Div>,
    picture: Option<PathBuf>,
    name: SharedString,
    fault: Option<&'static str>,
    tip: Option<SharedString>,
    corner: Option<AnyElement>,
    focus: Option<FocusHandle>,
    press: Option<Press>,
}

/// A plate keyed `id` for the file `name`, filled with `picture` where it is
/// one.
pub fn plate(
    id: impl Into<ElementId>,
    picture: Option<PathBuf>,
    name: impl Into<SharedString>,
) -> Plate {
    Plate {
        base: div().id(id),
        picture,
        name: name.into(),
        fault: None,
        tip: None,
        corner: None,
        focus: None,
        press: None,
    }
}

impl Plate {
    /// A word on why the file did not or cannot go, in the danger ink after
    /// its name and round the plate.
    pub fn fault(mut self, word: Option<&'static str>) -> Self {
        self.fault = word;
        self
    }

    /// What a hover over it says.
    pub fn tip(mut self, words: impl Into<SharedString>) -> Self {
        self.tip = Some(words.into());
        self
    }

    /// A control in its corner, over the picture.
    pub fn corner(mut self, control: impl IntoElement) -> Self {
        self.corner = Some(control.into_any_element());
        self
    }

    /// It is a tab stop on `focus`, ringed while the keyboard holds it.
    pub fn holds(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// What a press on it opens. Its edge answers the pointer, since a fill
    /// would be lost behind a picture.
    pub fn opens(mut self, press: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.press = Some(Rc::new(move |_, window, cx| press(window, cx)));
        self
    }
}

impl RenderOnce for Plate {
    #[expect(
        clippy::disallowed_methods,
        reason = "the whole plate is the press, which no button draws; this builder gives it the pointer"
    )]
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        let (muted, corner) = (p.muted_foreground, p.radius);
        let danger = crate::status_ink(cx).danger;
        let ringed = crate::row_frame::keyed(self.focus.as_ref(), window);
        let face = match self.picture {
            // Cropped to fill the plate: fitted inside it, a wide screenshot
            // was a sliver in a box of mostly nothing.
            Some(path) => gpui::img(path)
                .size_full()
                .object_fit(gpui::ObjectFit::Cover)
                .into_any_element(),
            // The file mark, so the plate is not read as a preview still
            // loading.
            None => div()
                .size_full()
                .h_flex()
                .items_center()
                .justify_center()
                .child(glyph(Icon::File).text_color(muted))
                .into_any_element(),
        };
        let caption = div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h_flex()
            .items_center()
            .gap_1()
            .px_1()
            .py_0p5()
            // The page's own fill under the name, so it reads over a picture
            // of any colour.
            .bg(p.background)
            .text_size(tokens::MICRO_TEXT)
            .text_color(p.foreground)
            .child(div().min_w_0().truncate().child(self.name))
            .children((self.fault).map(|word| div().flex_none().text_color(danger).child(word)));
        self.base
            .relative()
            .flex_none()
            .w(THUMB_W)
            .h(THUMB_H)
            .rounded(corner)
            .border_1()
            .border_color(match self.fault {
                Some(_) => danger,
                None => p.border,
            })
            // A fill of its own, so a bare plate reads as a thing and not a
            // hole in what it rests on.
            .bg(p.secondary)
            .when_some(self.tip, |plate, tip| {
                plate.tooltip(crate::wrapping_tip(tip))
            })
            .when_some(self.focus, |plate, focus| plate.track_focus(&focus))
            .when_some(self.press, |plate, press| {
                plate
                    .cursor_pointer()
                    .hover(move |plate| plate.border_color(muted))
                    .on_click(move |event, window, cx| press(event, window, cx))
            })
            // What it shows is cut to its corner; the ring over its edge is not.
            .child(
                div()
                    .size_full()
                    .relative()
                    .overflow_hidden()
                    .rounded(corner)
                    .child(face)
                    .child(caption),
            )
            .children(
                (self.corner)
                    .map(|control| div().absolute().top_0().right_0().p_0p5().child(control)),
            )
            .children(ringed.then(|| crate::row_frame::ring_on_edge(corner, cx)))
    }
}

#[cfg(test)]
mod tests;
