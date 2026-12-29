//! The badge: a short state, count or label on a tag of its own, coloured by
//! what it means and never by a colour its caller mixed.

use crate::palette::Mix as _;
use crate::{Layout as _, Paint as _, Palette, Tint, tint, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div,
};
use onehand_core::issues::LabelKind;

/// What a badge says of the thing it stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    /// A plain tag, or a count of nothing: no hue, no fill.
    Neutral,
    /// Under way.
    Info,
    /// Open, passed, in place.
    Success,
    /// Waits on the person.
    Warning,
    /// Failed.
    Danger,
    /// Over and done.
    Settled,
}

/// Where a badge's colours come from.
#[derive(Clone, Copy)]
enum Look {
    Tone(BadgeTone),
    /// Sunk on the rail, in full ink where it counts what needs the person.
    Count {
        needed: bool,
    },
    /// An issue label's kind, the one colour that comes from data.
    Label(LabelKind),
}

/// A short state, count or label: what [`badge`] and its neighbours make. Its
/// place is its caller's, its look its builder's.
#[derive(IntoElement)]
pub struct Badge {
    words: SharedString,
    look: Look,
    /// What tells it from the others of its row, where it gives way.
    gives_way: Option<ElementId>,
}

/// `words` as a tag that means `tone`: lettered at the micro size a step
/// heavier than the text around it, on a slim inset, so it marks a row
/// without outweighing it.
pub fn badge(words: impl Into<SharedString>, tone: BadgeTone) -> Badge {
    Badge::new(words, Look::Tone(tone))
}

/// A count at the end of a row of the rail: sunk on the page's fill, which
/// stands off the rail, a hovered row and the chosen one alike; in full ink
/// where it counts what is `needed` of the person, else in the muted one.
pub fn count_badge(words: impl Into<SharedString>, needed: bool) -> Badge {
    Badge::new(words, Look::Count { needed })
}

/// An issue's label, coloured by its kind. Every badge of a label is drawn
/// through this, so a label reads one way wherever it is.
pub fn label_badge(label: impl Into<SharedString>) -> Badge {
    let label = label.into();
    let kind = LabelKind::of(&label);
    Badge::new(label, Look::Label(kind))
}

/// The ink of an issue's label written inside a line of meta text, in the hue
/// its badge has; none for a label that only files the issue, which takes the
/// line's own.
pub fn label_ink(label: &str, cx: &App) -> Option<Hsla> {
    label_hue(LabelKind::of(label), &cx.palette()).map(|hue| tint(hue, cx).ink)
}

/// The hue of a label's kind: one that asks for something is blue, an
/// enhancement green, one about the code's structure violet, one about the
/// documents yellow, an agent's report cyan; one that only files the issue
/// has none.
fn label_hue(kind: LabelKind, p: &Palette) -> Option<Hsla> {
    match kind {
        LabelKind::Category => None,
        LabelKind::Action => Some(p.blue),
        LabelKind::Enhancement => Some(p.green),
        LabelKind::Structure => Some(p.magenta),
        LabelKind::Docs => Some(p.yellow),
        LabelKind::Report => Some(p.cyan),
    }
}

fn tone_hue(tone: BadgeTone, p: &Palette) -> Option<Hsla> {
    match tone {
        BadgeTone::Neutral => None,
        BadgeTone::Info => Some(p.blue),
        BadgeTone::Success => Some(p.green),
        BadgeTone::Warning => Some(p.yellow),
        BadgeTone::Danger => Some(p.red),
        BadgeTone::Settled => Some(p.magenta),
    }
}

/// How much of its ink a neutral badge's edge keeps.
pub(crate) const NEUTRAL_EDGE: f32 = 0.4;

impl Look {
    /// Its fill, its ink and its edge. A hue's edge stands halfway from its
    /// fill to its ink, so the badge stands out of its row rather than lying
    /// on it as a smudge of colour. A neutral one has no fill, so it reads
    /// the same on any row, and its edge is its own ink thinned, since a
    /// control's edge is lost on a chosen row by night.
    fn colors(self, cx: &App) -> (Hsla, Hsla, Hsla) {
        let p = cx.palette();
        let hued = |Tint { fill, ink }| (fill, ink, ink.mix_oklab(fill, 0.5));
        let hue = match self {
            Self::Count { needed } => {
                let ink = match needed {
                    true => p.secondary_foreground,
                    false => p.muted_foreground,
                };
                return hued(Tint {
                    fill: crate::inset(cx),
                    ink,
                });
            }
            Self::Tone(tone) => tone_hue(tone, &p),
            Self::Label(kind) => label_hue(kind, &p),
        };
        match hue {
            Some(hue) => hued(tint(hue, cx)),
            None => (
                p.transparent,
                p.muted_foreground,
                p.muted_foreground.opacity(NEUTRAL_EDGE),
            ),
        }
    }
}

impl Badge {
    fn new(words: impl Into<SharedString>, look: Look) -> Self {
        Self {
            words: words.into(),
            look,
            gives_way: None,
        }
    }

    /// Where its row runs out of room it narrows, its words cut with an
    /// ellipsis and said whole in a tooltip: for words the app did not write.
    /// `id` tells it from the others of its row.
    pub fn gives_way(mut self, id: impl Into<ElementId>) -> Self {
        self.gives_way = Some(id.into());
        self
    }
}

/// The line height a badge's words stand in, as a share of their size.
const LEADING: f32 = 1.25;

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (fill, ink, edge) = self.look.colors(cx);
        let tag = div()
            .h_flex()
            .px_1p5()
            .border_1()
            .border_color(edge)
            .bg(fill)
            .text_color(ink)
            .text_size(tokens::MICRO_TEXT)
            .line_height(gpui::relative(LEADING))
            .font_medium()
            .rounded(cx.palette().radius)
            .whitespace_nowrap()
            .when(cfg!(test), |tag| tag.debug_selector(|| "badge".into()));
        match self.gives_way {
            Some(id) => {
                let (words, whole) = crate::cut_words::cut_words(id, self.words);
                tag.flex_shrink_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(words)
                    .child(whole)
            }
            None => tag.flex_none().child(self.words),
        }
    }
}

#[cfg(test)]
mod tests;
