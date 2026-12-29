//! The sizes a control takes, each the role it serves.
//!
//! What each size measures, in pixels at the 16px base. **px** marks a size
//! held in pixels, which per-panel zoom does not scale; everything else is in
//! rems.
//!
//! | Size | Button: height / words / icon / inset | Field: height / words / inset | Icon alone |
//! |---|---|---|---|
//! | `.on_plate()`: an icon inside a small object only | 20 / – / 12 / 0 | – | 12 |
//! | `.short()`, the size a control starts at | 24 / 12 / 12 / 8 | 24 / 13 / 8 **px** | 14 |
//! | `.short_icon()`: an icon alone beside `.short()` | 24 / – / 14 / 0 | – | 14 |
//! | `.short_icon()` in a tree row, held there by `tree_close` | 16 / – / 14 / 0 | – | 14 |
//! | `.tall()` | 28 / 13 / 14 / 12 | 28 / 13 / 8 **px** | 16 |
//!
//! 4 parts an icon, the words and a caret. A link asked for no size stands in
//! a line of text and takes the short words and no box. A field of several
//! lines, [`crate::AreaField`], takes no size: its words and its inset are a
//! field's, so the two read down one edge.
//!
//! Components that keep geometry of their own, centred in their row rather
//! than sized to it:
//!
//! | Component | Geometry |
//! |---|---|
//! | `Tag` through `badge` | words 11 at 1.25 and medium weight, inset 6 × 0; its height follows its line |
//! | `choice_mark` | mark 16, its dot 8, ringed at 1.5 **px** |
//! | [`toggle`](crate::toggle), drawn here | track 28 × 16 **px**, thumb 12 **px** inset 2; [`labelled_toggle`](crate::labelled_toggle)'s words at the chrome size |
//! | `KeyCap` | words 12, inset 4 × 2 |

use crate::Action;
use crate::button::Size;
use crate::tokens;

/// A page form's control, [`tokens::FIELD_H`] high: a page's form, a
/// dialog's footer.
pub trait Tall {
    /// At [`tokens::FIELD_H`].
    fn tall(self) -> Self;
}

impl Tall for Action {
    fn tall(self) -> Self {
        self.sized(Size::Tall)
    }
}

impl Tall for crate::Field {
    fn tall(self) -> Self {
        self.high(tokens::FIELD_H)
    }
}

/// An icon alone at [`Tall`]'s height: square at [`tokens::FIELD_H`].
pub trait TallIcon {
    /// Square at [`tokens::FIELD_H`].
    fn tall_icon(self) -> Self;
}

impl TallIcon for Action {
    fn tall_icon(self) -> Self {
        self.sized(Size::TallIcon)
    }
}

/// An icon alone beside [`Short`]: square at [`tokens::CONTROL_H`], its icon
/// a step over the one beside words, where nothing else says what it is.
pub trait ShortIcon {
    /// Square at [`tokens::CONTROL_H`].
    fn short_icon(self) -> Self;
}

impl ShortIcon for Action {
    fn short_icon(self) -> Self {
        self.sized(Size::ShortIcon)
    }
}

/// A control in dense chrome: a page's head and filter bar, a strip, a row,
/// a toolbar, the composer. [`tokens::CONTROL_H`] high.
pub trait Short {
    /// At [`tokens::CONTROL_H`].
    fn short(self) -> Self;
}

impl Short for Action {
    fn short(self) -> Self {
        self.sized(Size::Short)
    }
}

impl Short for crate::Field {
    fn short(self) -> Self {
        self.high(tokens::CONTROL_H)
    }
}

/// The sizes a builder's controls take, each the role it serves:
/// `.short()` the default, `.tall()` in a page's form.
///
/// For a builder that sizes the controls it makes, so a caller names one of
/// these rather than a library size.
#[derive(Clone, Copy)]
pub enum ControlSize {
    Short,
    Tall,
}

impl ControlSize {
    /// The height a control of this role stands at.
    pub(crate) fn height(self) -> gpui::Rems {
        match self {
            Self::Short => tokens::CONTROL_H,
            Self::Tall => tokens::FIELD_H,
        }
    }

    pub(crate) fn on(self, button: Action) -> Action {
        match self {
            Self::Short => button.short(),
            Self::Tall => button.tall(),
        }
    }
}

#[cfg(test)]
mod tests;
