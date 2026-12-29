//! A button's colours: for each variant, its fill and ink at rest,
//! under the pointer, pressed, chosen and refusing, all from the palette.

use crate::palette::Mix as _;
use crate::{Paint as _, Palette};
use gpui::{App, Hsla};

/// The role a button plays, which picks its colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Variant {
    Primary,
    Secondary,
    /// The secondary fill, its words in the danger ink.
    Removes,
    Danger,
    /// No fill at rest.
    Ghost,
    /// The ghost in the muted ink.
    QuietMuted,
    /// The ghost in the warning ink.
    QuietWarning,
    /// Underlined words in the link ink.
    Link,
    /// Words alone.
    Text,
    /// A builder's own colours.
    Own(Colors),
}

/// What holds a button at its chosen fill: three facts with one look, kept
/// apart so any can take a look of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Held {
    /// The choice in force.
    Selected,
    /// What it opens is showing.
    Open,
    /// A list's keys stand on it.
    Highlighted,
}

impl Held {
    /// What holds it, of what is true: the choice in force first.
    pub(crate) fn of(selected: bool, open: bool, highlighted: bool) -> Option<Self> {
        match (selected, open, highlighted) {
            (true, ..) => Some(Self::Selected),
            (_, true, _) => Some(Self::Open),
            (_, _, true) => Some(Self::Highlighted),
            _ => None,
        }
    }

    /// The grey a quiet button stands on while held so.
    fn fill(self, p: &Palette) -> Hsla {
        match self {
            Self::Selected => p.selected,
            Self::Open => p.selected,
            Self::Highlighted => p.selected,
        }
    }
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

    /// Its fill at rest.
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

/// One step's fill and ink, and whether its words are underlined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Step {
    pub(crate) bg: Hsla,
    pub(crate) fg: Hsla,
    pub(crate) underline: bool,
}

/// The danger fill, and its steps under the pointer and pressed: the danger
/// hue thinned.
fn danger(p: &Palette, factor: f32) -> Hsla {
    p.danger.mix_oklab(gpui::transparent_black(), factor)
}

/// How much of its own fill a grey button keeps while held; the rest is the
/// content ink, so it steps away from the page in both modes.
const HELD_FILL: f32 = 0.88;

/// How much of the danger hue its words keep on its tint.
const DANGER_INK: f32 = 0.45;

/// How much of the content ink a quiet button lays over what it stands on,
/// under the pointer and pressed. A wash rather than a grey of its own: it
/// shows on a page, a bar, a well and a hovered row alike, and a fixed grey is
/// lost on whichever of them it matches. On a page and a bar it stays short of
/// the chosen grey; in a well, where nothing is chosen, it reaches it.
const QUIET_HOVER: f32 = 0.08;
const QUIET_PRESSED: f32 = 0.14;

/// A quiet control's fill under the pointer.
pub(crate) fn quiet_hover(p: &Palette) -> Hsla {
    p.foreground.opacity(QUIET_HOVER)
}

impl Variant {
    /// Words with no padding: a link, or words alone.
    pub(crate) fn bare(self) -> bool {
        matches!(self, Self::Link | Self::Text)
    }

    /// On no fill of its own at rest, and on a wash of ink under the pointer.
    fn quiet(self) -> bool {
        matches!(self, Self::Ghost | Self::QuietMuted | Self::QuietWarning)
    }

    fn fill(self, p: &Palette) -> Hsla {
        match self {
            Self::Primary => p.primary,
            Self::Secondary | Self::Removes => p.secondary,
            Self::Danger => danger(p, 0.2),
            Self::Ghost | Self::QuietMuted | Self::QuietWarning | Self::Link | Self::Text => {
                p.transparent
            }
            Self::Own(c) => c.fill.mix_oklab(p.transparent, 0.2),
        }
    }

    fn ink(self, p: &Palette) -> Hsla {
        match self {
            Self::Primary => p.primary_foreground,
            Self::Secondary | Self::Ghost => p.secondary_foreground,
            // Further toward the content ink than a status word goes: its own
            // hue is under it, and a status word pales there.
            Self::Danger => p.red.mix_oklab(p.foreground, DANGER_INK),
            Self::Removes => crate::status_hue(p.red, p.foreground),
            Self::QuietMuted => p.muted_foreground,
            Self::QuietWarning => crate::status_hue(p.yellow, p.foreground),
            Self::Link => p.link,
            Self::Text => p.tab_foreground,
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

    fn step(self, bg: Hsla, fg: Hsla) -> Step {
        Step {
            bg,
            fg,
            underline: self == Self::Link,
        }
    }

    /// At rest.
    pub(crate) fn rest(self, p: &Palette) -> Step {
        self.step(self.fill(p), self.ink(p))
    }

    /// Under the pointer: a step short of the chosen grey, so a control
    /// pointed at is never taken for one chosen.
    pub(crate) fn hovered(self, p: &Palette) -> Step {
        let bg = match self {
            Self::Primary => p.primary_hover,
            Self::Secondary | Self::Removes => p.secondary_hover,
            Self::Danger => danger(p, 0.25),
            Self::Own(c) => c.hover,
            Self::Ghost | Self::QuietMuted | Self::QuietWarning => quiet_hover(p),
            Self::Link | Self::Text => p.transparent,
        };
        let fg = match self {
            Self::Link => p.link_hover,
            Self::Text => p.foreground,
            _ => self.ink(p),
        };
        self.step(bg, fg)
    }

    /// Pressed.
    pub(crate) fn pressed(self, p: &Palette) -> Step {
        let bg = match self {
            Self::Primary => p.primary_active,
            Self::Secondary | Self::Removes => p.secondary_active,
            Self::Ghost | Self::QuietMuted | Self::QuietWarning => {
                p.foreground.opacity(QUIET_PRESSED)
            }
            Self::Danger => danger(p, 0.3),
            Self::Own(c) => c.active,
            Self::Link | Self::Text => p.transparent,
        };
        self.step(bg, self.ink(p))
    }

    /// Held at its chosen look: chosen among its neighbours, holding what it
    /// opens, or under a list's keys. A quiet one speaks in the content ink
    /// there, but for the warning, which is still so.
    pub(crate) fn held(self, held: Held, p: &Palette) -> Step {
        let bg = match self {
            Self::Primary => p.primary_active,
            Self::Danger => danger(p, 0.3),
            Self::Own(c) => c.active,
            Self::Link | Self::Text => p.transparent,
            // Its own fill is by day the chosen grey already.
            Self::Secondary | Self::Removes => p.secondary.mix_oklab(p.foreground, HELD_FILL),
            Self::Ghost | Self::QuietMuted | Self::QuietWarning => held.fill(p),
        };
        let fg = match self {
            Self::Text | Self::QuietMuted => p.foreground,
            Self::Ghost => p.selected_foreground,
            _ => self.ink(p),
        };
        self.step(bg, fg)
    }

    /// Refusing: no fill on a bare or quiet one, the fill faded on a filled
    /// one, the ink the muted one at half. Under a list's keys it keeps their
    /// fill, so a row that starts refusing does not lose the person's place.
    pub(crate) fn refusing(self, held: Option<Held>, p: &Palette) -> Step {
        let faded = |fill: Hsla| fill.opacity(0.15);
        let bg = match self {
            _ if held == Some(Held::Highlighted) => self.held(Held::Highlighted, p).bg,
            _ if self.quiet() || self.bare() => p.transparent,
            Self::Primary => faded(p.primary),
            Self::Danger => faded(danger(p, 0.2)),
            Self::Own(c) => faded(c.fill),
            _ => p.secondary,
        };
        Step {
            bg,
            fg: p.muted_foreground.opacity(0.5),
            underline: self == Self::Link,
        }
    }
}
