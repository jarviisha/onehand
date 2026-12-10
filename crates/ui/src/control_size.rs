//! The sizes a control takes, each the role it serves.
//!
//! What each size measures, in pixels at the 16px base: a button as
//! [`Action`] draws it, on its extra-small, small and medium steps; a field
//! and a checkbox as the pinned `gpui-component` draws them (its
//! `sizing.rs`, `input`, `checkbox.rs`). **px** marks a size held in pixels,
//! which per-panel zoom does not scale; everything else is in rems. Moving
//! the library's version means checking a field's and a checkbox's figures.
//!
//! | Size | Button: height / words / icon / icon–label gap / inset | Input: height / words / inset | Icon alone |
//! |---|---|---|---|
//! | `.xsmall()`: an icon-only button inside a small object only | 20 / 12 / 12 / 4 / 4 | 20 / 12 / 4 **px** | 12 |
//! | `.short()`: a button the extra-small step, a field the library's small | 24 / 12 / 12 / 4 / 8 | 24 / 13 / 8 **px** | 14 |
//! | `.short_icon()`: an icon-only button beside `.short()`, the small step held square | 24 / – / 14 / – / 0 | – | 14 |
//! | `.short_icon()` in a tree row, held there by `tree_close` | 16 / – / 14 / – / 0 | – | 14 |
//! | `.tall()`: the small step, held taller | 28 / 13 / 14 / 4 / 12 | 28 / 13 / 8 **px** | 16 |
//!
//! Their words, icons and insets are the step's, but for a tall button's
//! words: the small step letters a label at 14 on a box a size on the
//! button does not reach, so they go in through [`TallLabel`]. A field of
//! several lines is the library's `Textarea`, which takes no size: its text sits at the
//! default's inset, 10 **px**, which no wrapper reaches, so it starts 2px
//! inside a `.short()` field's above it.
//!
//! Components that keep geometry of their own, centred in their row rather
//! than sized to it:
//!
//! | Component | Geometry |
//! |---|---|
//! | `Tag` through `badge` | words 11 at 1.25 and medium weight, inset 6 × 0; its height follows its line |
//! | `Checkbox` | box 12 / 14 / 16 at `.xsmall()` / `.small()` / default; its label 12 / 14 / 16 |
//! | [`toggle`](crate::toggle), drawn here | track 28 × 16 **px**, thumb 12 **px** inset 2; [`labelled_toggle`](crate::labelled_toggle)'s words at the chrome size |
//! | `Kbd` | words 12, inset 4 × 2 |
//! | The library's table rows | 26 / 30 / 32 **px** at `.xsmall()` / `.small()` / default; the app draws its own rows at [`tokens::ROW_H`] |

use crate::Action;
use crate::tokens;
use gpui::{ParentElement as _, SharedString, Styled as _, div};
use gpui_component::Sizable as _;

/// A page form's control, [`tokens::FIELD_H`] high: a page's form, a
/// dialog's footer. Built on the button's small step; a button's words go
/// in through [`TallLabel`], at the chrome size, so a button and the row
/// beside it letter alike.
pub trait Tall {
    /// The medium size at [`tokens::FIELD_H`].
    fn tall(self) -> Self;
}

impl Tall for Action {
    fn tall(self) -> Self {
        // `min_w` rather than `w`, so an icon alone stays square and a label
        // keeps its own width.
        self.small_step()
            .h(tokens::FIELD_H)
            .min_w(tokens::FIELD_H)
            .px_3()
    }
}

/// An icon alone at [`Tall`]'s height: square at [`tokens::FIELD_H`], with
/// no padding of its own.
///
/// Not [`Tall`] on an icon: a button sizes an icon alone by a box of its
/// own, and `Tall`'s padding, meant for words, taken inside that box left
/// the icon a few pixels wide.
pub trait TallIcon {
    /// Square at [`tokens::FIELD_H`].
    fn tall_icon(self) -> Self;
}

impl TallIcon for Action {
    fn tall_icon(self) -> Self {
        self.size(tokens::FIELD_H).px_0()
    }
}

/// An icon alone beside [`Short`]: square at [`tokens::CONTROL_H`], its
/// icon at the small step's size.
///
/// A small-step icon button is a box of its own a step taller than
/// `CONTROL_H`, so beside a worded `short` peer it stood two pixels over it;
/// and `Short` on an icon gave it the extra-small icon, which a chevron reads
/// as a tick at, and padding meant for words that cut the icon's sides off.
pub trait ShortIcon {
    /// Square at [`tokens::CONTROL_H`].
    fn short_icon(self) -> Self;
}

impl ShortIcon for Action {
    fn short_icon(self) -> Self {
        self.small_step().size(tokens::CONTROL_H).px_0()
    }
}

/// A [`Tall`] button's words, at the chrome size: what `label` is for a
/// shorter button.
///
/// A button letters its label on a box of its own at its size's
/// step, which a size set on the button does not reach, so a tall button
/// labelled that way spoke a step over the fields beside it. Its
/// words go in as a child lettered here instead, and name it to a screen
/// reader as a label would.
pub trait TallLabel {
    /// `label` as the button's words, at [`tokens::CHROME_TEXT`].
    fn tall_label(self, label: impl Into<SharedString>) -> Self;
}

impl TallLabel for Action {
    fn tall_label(self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        // Cut as the button cuts its own label.
        self.accessibility_label(label.clone()).child(
            div()
                .min_w_0()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(tokens::CHROME_TEXT)
                .child(label),
        )
    }
}

impl Tall for crate::Field {
    fn tall(self) -> Self {
        // `Styled::h` by name: the field's own `h` sets a multi-line field's
        // height only, and a one-line field kept the small size's.
        self.map_input(|i| {
            gpui::Styled::h(i.small(), tokens::FIELD_H).text_size(tokens::CHROME_TEXT)
        })
    }
}

/// A control in dense chrome: a page's head and filter bar, a strip, a row,
/// a toolbar, the composer. [`tokens::CONTROL_H`] high, on the button's
/// extra-small words, icon and padding.
pub trait Short {
    /// The small size.
    fn short(self) -> Self;
}

impl Short for Action {
    fn short(self) -> Self {
        // `min_w` rather than `w`, so an icon alone stays square and a label
        // keeps its own width.
        self.xsmall_step()
            .h(tokens::CONTROL_H)
            .min_w(tokens::CONTROL_H)
            .px_2()
    }
}

impl Short for crate::Field {
    fn short(self) -> Self {
        // `Styled::h` by name, for the reason `Tall` gives.
        self.map_input(|i| {
            gpui::Styled::h(i.small(), tokens::CONTROL_H).text_size(tokens::CHROME_TEXT)
        })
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

    /// `label` as `button`'s words, at the size this role letters them.
    pub(crate) fn label(self, button: Action, label: impl Into<SharedString>) -> Action {
        match self {
            Self::Short => button.label(label),
            Self::Tall => button.tall_label(label),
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
