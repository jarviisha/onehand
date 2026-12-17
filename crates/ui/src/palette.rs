//! The palette the app reads, in onehand's own type: the slots a part takes
//! its fill, line, ink, corner and family from, read afresh on every call so
//! a switch of mode shows on the next frame everywhere.
//!
//! The values are written once, in [`setup`], and kept in onehand's own
//! global; the mode is chosen with [`set_mode`].

use gpui::{App, Hsla, Pixels, SharedString, Window, WindowAppearance};
#[cfg(test)]
use gpui_component::Theme;

mod mix;
mod setup;
mod syntax;

pub(crate) use mix::Mix;

pub use setup::{composer_lift, hue_ink, inset, install, raised};
pub use syntax::Syntax;

/// The slots of the palette in force, by the names the parts read them by.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    /// Whether the dark palette is in force.
    pub dark: bool,
    pub background: Hsla,
    pub foreground: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    pub secondary: Hsla,
    pub secondary_foreground: Hsla,
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub list_hover: Hsla,
    pub popover: Hsla,
    pub overlay: Hsla,
    pub transparent: Hsla,
    pub link: Hsla,
    pub info: Hsla,
    /// A long or background action finished well: a toast's mark.
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    /// The word on the danger fill: a pressed or hovered window close.
    pub danger_foreground: Hsla,
    /// The danger fill pressed.
    pub danger_active: Hsla,
    pub red: Hsla,
    pub green: Hsla,
    pub blue: Hsla,
    pub magenta: Hsla,
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_accent_foreground: Hsla,
    pub tab_foreground: Hsla,
    /// The chosen tab's ink.
    pub tab_active_foreground: Hsla,
    /// The one blue: the action to press, and a step done.
    pub primary: Hsla,
    /// The word on the primary fill.
    pub primary_foreground: Hsla,
    pub caret: Hsla,
    /// The fill behind selected words in a field.
    pub selection: Hsla,
    pub popover_foreground: Hsla,
    pub cyan: Hsla,
    pub yellow: Hsla,
    pub red_light: Hsla,
    pub green_light: Hsla,
    pub blue_light: Hsla,
    pub cyan_light: Hsla,
    pub magenta_light: Hsla,
    pub yellow_light: Hsla,
    /// The surface of the bubble a person's prompt is drawn in.
    pub bubble_fill: Hsla,
    /// A switch's track while it is off; on, it takes the primary.
    pub switch_track: Hsla,
    /// The primary's fill under the pointer, and pressed or chosen.
    pub primary_hover: Hsla,
    pub primary_active: Hsla,
    /// The secondary's fill under the pointer, and pressed or chosen.
    pub secondary_hover: Hsla,
    pub secondary_active: Hsla,
    /// A link's ink under the pointer.
    pub link_hover: Hsla,
    /// A scrollbar's thumb at rest, and under the pointer or dragged.
    pub scrollbar_thumb: Hsla,
    pub scrollbar_thumb_hover: Hsla,
    /// The band behind the code editor's line with the caret.
    pub code_active_line: Hsla,
    /// Behind a match find shows that is not the current one.
    pub code_match: Hsla,
    /// Behind a Markdown table's head row.
    pub table_head: Hsla,
    /// The line round the window's content in a frame the app draws.
    pub frame_line: Hsla,
    /// How code is coloured.
    pub syntax: Syntax,
    /// A control's corner: a button, a field, a row, a tab.
    pub radius: Pixels,
    /// A container's corner, a step rounder: a card, a box, a region.
    pub radius_lg: Pixels,
    pub font_family: SharedString,
    pub mono_font_family: SharedString,
}

/// The two palettes [`install`] keeps, and the one in force.
struct Palettes {
    light: Palette,
    dark: Palette,
    now: Palette,
}

impl gpui::Global for Palettes {}

/// Reading the palette in force.
pub trait Paint {
    /// The palette in force now.
    fn palette(&self) -> Palette;
}

impl Paint for App {
    fn palette(&self) -> Palette {
        self.global::<Palettes>().now.clone()
    }
}

/// Which of the two palettes is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
}

impl Mode {
    /// The mode the desktop's appearance asks for.
    pub fn of_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::Dark,
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::Light,
        }
    }
}

/// Draw everything in `mode`, refreshing `window` when there is one.
///
/// Choosing a mode puts that mode's whole palette in force, as [`install`]
/// kept it, so a family written over the palette before this call is gone
/// after it: put it back with [`set_mono_family`].
pub fn set_mode(mode: Mode, window: Option<&mut Window>, cx: &mut App) {
    let now = setup::kept(mode, cx);
    cx.global_mut::<Palettes>().now = now;
    #[cfg(test)]
    setup::follow_in_library(mode, cx);
    if let Some(window) = window {
        window.refresh();
    }
    cx.refresh_windows();
}

/// The monospace family every part sets machine text in, rendered Markdown's
/// code included.
pub fn set_mono_family(family: impl Into<SharedString>, cx: &mut App) {
    let family = family.into();
    cx.global_mut::<Palettes>().now.mono_font_family = family.clone();
    #[cfg(test)]
    if cx.has_global::<Theme>() {
        Theme::update(cx, |theme| theme.mono_font_family = family);
    }
    cx.refresh_windows();
}

/// A face as a frozen table writes it: ink as `#rrggbbaa`, then the
/// weight and the slant when set, or `-` for no face at all.
#[cfg(test)]
pub(crate) fn face(style: Option<gpui::HighlightStyle>) -> String {
    let Some(style) = style else {
        return "-".into();
    };
    assert_eq!(
        gpui::HighlightStyle {
            color: None,
            font_weight: None,
            font_style: None,
            ..style
        },
        gpui::HighlightStyle::default(),
        "a face sets only ink, weight and slant"
    );
    let mut words = vec![match style.color {
        Some(ink) => {
            let ink = gpui::Rgba::from(ink);
            let byte = |c: f32| (c * 255.).round() as u8;
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                byte(ink.r),
                byte(ink.g),
                byte(ink.b),
                byte(ink.a)
            )
        }
        None => "none".into(),
    }];
    if let Some(weight) = style.font_weight {
        words.push(format!("w{}", weight.0));
    }
    if let Some(slant) = style.font_style {
        words.push(format!("{slant:?}").to_lowercase());
    }
    words.join(" ")
}

#[cfg(test)]
mod tests;
