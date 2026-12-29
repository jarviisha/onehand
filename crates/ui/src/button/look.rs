//! A button's colours: for each variant, its fill, edge and ink at rest,
//! under the pointer, pressed, chosen and refusing, all from the palette.

use crate::palette::Mix as _;
use crate::{Paint as _, Palette};
use gpui::{App, Hsla};

/// The role a button plays, which picks its colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Variant {
    /// A plain button: the page's fill inside an edge.
    Plain,
    Primary,
    Secondary,
    Danger,
    /// No fill or edge at rest.
    Ghost,
    /// Underlined words in the link ink.
    Link,
    /// Words alone.
    Text,
    /// A builder's own colours.
    Own(Colors),
}

/// A builder's own colours for a button: its fill at rest (shown thinned),
/// its ink, and its fill under the pointer and pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Colors {
    fill: Hsla,
    ink: Hsla,
    hover: Hsla,
    active: Hsla,
}

impl Colors {
    /// No fill at any step, in the prose ink.
    pub(crate) fn new(cx: &App) -> Self {
        let p = cx.palette();
        Self {
            fill: p.transparent,
            ink: p.foreground,
            hover: p.transparent,
            active: p.transparent,
        }
    }

    /// Its fill at rest, and its edge.
    pub(crate) fn color(mut self, fill: Hsla) -> Self {
        self.fill = fill;
        self
    }

    /// Its ink.
    pub(crate) fn foreground(mut self, ink: Hsla) -> Self {
        self.ink = ink;
        self
    }

    /// Its fill under the pointer.
    pub(crate) fn hover(mut self, fill: Hsla) -> Self {
        self.hover = fill;
        self
    }

    /// Its fill pressed, and chosen.
    pub(crate) fn active(mut self, fill: Hsla) -> Self {
        self.active = fill;
        self
    }
}

/// One step's fill, edge and ink, and whether its words are underlined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Step {
    pub(crate) bg: Hsla,
    pub(crate) border: Hsla,
    pub(crate) fg: Hsla,
    pub(crate) underline: bool,
}

/// What a press fills a plain button or a ghost with: the edge's grey, thinned.
fn plain_active(p: &Palette) -> Hsla {
    p.border_strong.mix_oklab(gpui::transparent_black(), 0.7)
}

/// The danger fill, and its steps under the pointer and pressed: the danger
/// hue thinned.
fn danger(p: &Palette, factor: f32) -> Hsla {
    p.danger.mix_oklab(gpui::transparent_black(), factor)
}

impl Variant {
    /// Words with no padding: a link, or words alone.
    pub(crate) fn bare(self) -> bool {
        matches!(self, Self::Link | Self::Text)
    }

    /// Drawn inside an edge.
    pub(crate) fn edged(self) -> bool {
        matches!(self, Self::Plain)
    }

    fn fill(self, p: &Palette) -> Hsla {
        match self {
            Self::Plain => match p.dark {
                true => p.border_strong.mix_oklab(gpui::transparent_black(), 0.3),
                false => p.background,
            },
            Self::Primary => p.primary,
            Self::Secondary => p.secondary,
            Self::Danger => danger(p, 0.2),
            Self::Ghost | Self::Link | Self::Text => p.transparent,
            Self::Own(c) => c.fill.mix_oklab(p.transparent, 0.2),
        }
    }

    fn ink(self, p: &Palette) -> Hsla {
        match self {
            Self::Plain => p.foreground,
            Self::Primary => p.primary_foreground,
            Self::Secondary | Self::Ghost => p.secondary_foreground,
            Self::Danger => p.danger,
            Self::Link => p.link,
            Self::Text => p.foreground.opacity(0.9),
            Self::Own(c) => c.ink,
        }
    }

    /// Its focus ring, laid over its fill: the ring's grey, or on the primary
    /// fill, where that grey is lost, the button's own ink.
    pub(crate) fn ring(self, p: &Palette) -> Hsla {
        match self {
            Self::Primary => p.primary_foreground,
            _ => p.ring,
        }
    }

    fn edge(self, p: &Palette) -> Hsla {
        match self {
            Self::Plain => p.border_strong,
            Self::Secondary => p.border,
            Self::Primary => p.primary,
            Self::Danger => danger(p, 0.2),
            Self::Ghost | Self::Link | Self::Text => p.transparent,
            Self::Own(c) => c.fill,
        }
    }

    fn step(self, bg: Hsla, fg: Hsla, p: &Palette) -> Step {
        Step {
            bg,
            border: self.edge(p),
            fg,
            underline: self == Self::Link,
        }
    }

    /// At rest.
    pub(crate) fn rest(self, p: &Palette) -> Step {
        self.step(self.fill(p), self.ink(p), p)
    }

    /// Under the pointer.
    pub(crate) fn hovered(self, p: &Palette) -> Step {
        let bg = match self {
            Self::Plain => p.border_strong.mix_oklab(gpui::transparent_black(), 0.5),
            Self::Primary => p.primary_hover,
            Self::Secondary => p.secondary_hover,
            Self::Danger => danger(p, 0.3),
            Self::Own(c) => c.hover,
            Self::Ghost => match p.dark {
                true => p.selected.opacity(0.5),
                false => p.selected,
            },
            Self::Link | Self::Text => p.transparent,
        };
        let fg = match self {
            Self::Link => p.link_hover,
            Self::Text => p.foreground,
            Self::Ghost => p.selected_foreground,
            _ => self.ink(p),
        };
        self.step(bg, fg, p)
    }

    /// Pressed.
    pub(crate) fn pressed(self, p: &Palette) -> Step {
        let bg = match self {
            Self::Plain | Self::Ghost => plain_active(p),
            Self::Primary => p.primary_active,
            Self::Secondary => p.secondary_active,
            Self::Danger => danger(p, 0.4),
            Self::Own(c) => c.active,
            Self::Link | Self::Text => p.transparent,
        };
        self.step(bg, self.pressed_ink(p), p)
    }

    fn pressed_ink(self, p: &Palette) -> Hsla {
        match self {
            Self::Link => p.link,
            Self::Text => p.foreground.opacity(0.7),
            _ => self.ink(p),
        }
    }

    /// Chosen among its neighbours, or holding its menu open.
    pub(crate) fn chosen(self, p: &Palette) -> Step {
        let bg = match self {
            Self::Plain => plain_active(p),
            Self::Primary => p.primary_active,
            Self::Secondary | Self::Ghost => p.secondary_active,
            Self::Danger => danger(p, 0.4),
            Self::Own(c) => c.active,
            Self::Link | Self::Text => p.transparent,
        };
        self.step(bg, self.pressed_ink(p), p)
    }

    /// Refusing: no fill on a bare or quiet one, the fill faded on a filled
    /// one, the ink the muted one at half.
    pub(crate) fn refusing(self, p: &Palette) -> Step {
        let faded = |fill: Hsla| fill.opacity(0.15);
        let (bg, border) = match self {
            Self::Plain => (
                crate::field::field_fill(p).opacity(0.5),
                p.border_strong.opacity(0.5),
            ),
            Self::Ghost | Self::Link | Self::Text => (p.transparent, p.transparent),
            Self::Primary => (faded(p.primary), faded(p.primary)),
            Self::Danger => (faded(danger(p, 0.2)), faded(danger(p, 0.2))),
            Self::Secondary => (p.secondary, p.secondary),
            Self::Own(c) => (faded(c.fill), faded(c.fill)),
        };
        Step {
            bg,
            border,
            fg: p.muted_foreground.opacity(0.5),
            underline: self == Self::Link,
        }
    }
}
