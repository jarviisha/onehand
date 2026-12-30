//! A line in reading content that opens something: a cluster of steps, a
//! thought, a changed file, a subagent. It is as tall as its words and answers
//! by its ink, never by a fill, which down a column of them would read as
//! tiles.

use crate::{Glyph, Icon, Layout as _, Paint as _, Press, glyph, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, Div, ElementId, FocusHandle, InteractiveElement,
    Interactivity, IntoElement, ParentElement, Rems, RenderOnce, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, rems,
};
use std::rc::Rc;

/// How far the ring stands clear of a line's words on each side.
const RING_CLEAR: Rems = rems(0.25);

/// What leads a line, in a column one meta icon wide.
enum Lead {
    /// The column stands empty, so the words keep their peers' edge.
    Empty,
    Fold(bool),
    Mark(Box<Glyph>),
}

/// What [`reading_line`] makes. Without a press it is plain words: no pointer
/// and no light, since a line that would not answer must not look as if it did.
#[derive(IntoElement)]
pub struct ReadingLine {
    base: Stateful<Div>,
    lead: Lead,
    focus: Option<FocusHandle>,
    press: Option<Press>,
    children: Vec<AnyElement>,
}

/// A line of reading content keyed `id`, in the muted ink and lit to full ink
/// under the pointer. The caller adds its words.
pub fn reading_line(id: impl Into<ElementId>) -> ReadingLine {
    ReadingLine {
        base: div().id(id),
        lead: Lead::Empty,
        focus: None,
        press: None,
        children: Vec::new(),
    }
}

/// A disclosure's arrow: one shape that turns as its block opens, so opening
/// moves nothing beside it.
fn chevron(open: bool) -> Glyph {
    glyph(Icon::ChevronRight)
        .beside_meta()
        .turned(gpui::radians(match open {
            true => std::f32::consts::FRAC_PI_2,
            false => 0.,
        }))
}

impl ReadingLine {
    /// It opens what is under it, which is `open` or shut.
    pub fn folds(mut self, open: bool) -> Self {
        self.lead = Lead::Fold(open);
        self
    }

    /// It is led by `mark`, for a line that opens nothing in place.
    pub fn mark(mut self, mark: Glyph) -> Self {
        self.lead = Lead::Mark(Box::new(mark));
        self
    }

    /// It is a tab stop on `focus`, ringed while the keyboard holds it.
    pub fn holds(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// What a press on it runs, or Enter or Space while the keyboard holds it.
    pub fn on_click(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Rc::new(press));
        self
    }
}

impl ParentElement for ReadingLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl InteractiveElement for ReadingLine {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl RenderOnce for ReadingLine {
    #[expect(
        clippy::disallowed_methods,
        reason = "the whole line is the press, which no button draws; this builder gives it the pointer"
    )]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        let (lit, ring) = (p.foreground, p.ring);
        let lead = div().w_3().flex_none().children(match self.lead {
            Lead::Empty => None,
            Lead::Fold(open) => Some(chevron(open)),
            Lead::Mark(mark) => Some(mark.beside_meta()),
        });
        self.base
            .h_flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .text_xs()
            .text_color(p.muted_foreground)
            // One that holds the keys runs past its column by what its ring
            // stands clear, which a full width would not allow.
            .when(self.focus.is_none(), |line| line.w_full())
            .when_some(self.focus, |line, focus| {
                line.track_focus(&focus)
                    // The ring stands clear of the words, which stay put.
                    .mx(rems(-RING_CLEAR.0))
                    .px(RING_CLEAR)
                    .rounded(p.radius)
                    .focus_visible(move |line| {
                        line.shadow(vec![
                            BoxShadow::new(gpui::px(0.), gpui::px(0.), ring)
                                .spread_radius(tokens::BARE_RING_W)
                                .inset(),
                        ])
                    })
            })
            .when_some(self.press, |line, press| {
                line.cursor_pointer()
                    .hover(move |line| line.text_color(lit))
                    .on_click(move |event, window, cx| press(event, window, cx))
            })
            .child(lead)
            .children(self.children)
    }
}

#[cfg(test)]
mod tests;
