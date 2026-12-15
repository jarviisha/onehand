//! The palette the app reads, in onehand's own type: the slots a part takes
//! its fill, line, ink, corner and family from, read afresh on every call so
//! a switch of mode shows on the next frame everywhere.
//!
//! The values are written once, in [`setup`], and kept in onehand's own
//! global; the mode is chosen with [`set_mode`]. The component library's theme
//! is written from them, one way, for the parts the library still draws.

use gpui::{App, Hsla, Pixels, SharedString, Window, WindowAppearance};
use gpui_component::{Theme, ThemeMode};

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

impl Palette {
    /// The library theme's projection onto the palette's slots: what
    /// `cx.palette()` read before the palette was onehand's own, kept to
    /// check that the library's theme still agrees with it.
    #[cfg(test)]
    fn of(theme: &Theme) -> Self {
        Self {
            dark: theme.mode.is_dark(),
            background: theme.background,
            foreground: theme.foreground,
            muted: theme.muted,
            muted_foreground: theme.muted_foreground,
            border: theme.border,
            input: theme.input,
            ring: theme.ring,
            secondary: theme.secondary,
            secondary_foreground: theme.secondary_foreground,
            accent: theme.accent,
            accent_foreground: theme.accent_foreground,
            list_hover: theme.list_hover,
            popover: theme.popover,
            overlay: theme.overlay,
            transparent: theme.transparent,
            link: theme.link,
            info: theme.info,
            success: theme.success,
            warning: theme.warning,
            danger: theme.danger,
            danger_foreground: theme.danger_foreground,
            danger_active: theme.danger_active,
            red: theme.red,
            green: theme.green,
            blue: theme.blue,
            magenta: theme.magenta,
            sidebar: theme.sidebar,
            sidebar_foreground: theme.sidebar_foreground,
            sidebar_accent: theme.sidebar_accent,
            sidebar_accent_foreground: theme.sidebar_accent_foreground,
            tab_foreground: theme.tab_foreground,
            tab_active_foreground: theme.tab_active_foreground,
            primary: theme.primary,
            primary_foreground: theme.primary_foreground,
            caret: theme.caret,
            selection: theme.selection,
            popover_foreground: theme.popover_foreground,
            cyan: theme.cyan,
            yellow: theme.yellow,
            red_light: theme.red_light,
            green_light: theme.green_light,
            blue_light: theme.blue_light,
            cyan_light: theme.cyan_light,
            magenta_light: theme.magenta_light,
            yellow_light: theme.yellow_light,
            bubble_fill: theme.semantic_tokens().colors.muted,
            switch_track: theme.switch,
            primary_hover: theme.primary_hover,
            primary_active: theme.primary_active,
            secondary_hover: theme.secondary_hover,
            secondary_active: theme.secondary_active,
            link_hover: theme.link_hover,
            scrollbar_thumb: theme.scrollbar_thumb,
            scrollbar_thumb_hover: theme.scrollbar_thumb_hover,
            code_active_line: theme
                .highlight_theme
                .style
                .editor_active_line
                .expect("the library's theme sets the active line"),
            syntax: Syntax::of(&theme.highlight_theme.style.syntax),
            radius: theme.radius,
            radius_lg: theme.radius_lg,
            font_family: theme.font_family.clone(),
            mono_font_family: theme.mono_font_family.clone(),
        }
    }
}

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
        match ThemeMode::from(appearance) {
            ThemeMode::Light => Self::Light,
            ThemeMode::Dark => Self::Dark,
        }
    }
}

/// Draw everything in `mode`, refreshing `window` when there is one.
///
/// Choosing a mode applies a whole config, so a family written over the
/// theme before this call is gone after it: put it back with
/// [`set_mono_family`].
pub fn set_mode(mode: Mode, window: Option<&mut Window>, cx: &mut App) {
    let now = setup::kept(mode, cx);
    cx.global_mut::<Palettes>().now = now;
    let mode = match mode {
        Mode::Light => ThemeMode::Light,
        Mode::Dark => ThemeMode::Dark,
    };
    Theme::change(mode, window, cx);
}

/// The monospace family every part sets machine text in, rendered Markdown's
/// code included: written through the theme's update, which hands it on to
/// the layer under the library, where Markdown reads its family.
pub fn set_mono_family(family: impl Into<SharedString>, cx: &mut App) {
    let family = family.into();
    cx.global_mut::<Palettes>().now.mono_font_family = family.clone();
    Theme::update(cx, |theme| theme.mono_font_family = family);
}

/// The code editor's gutter and line numbers, painted from the palette.
///
/// The editor paints its line numbers on an opaque gutter, in whatever the
/// syntax theme names. The only editor with line numbers is the Workbench's,
/// so the gutter takes the dock's surface, the box's own: any other fill is a
/// band down the box beside the code, and squares the box's corner at its
/// foot. Its numbers are a margin read only when looked for, so they rest in
/// the muted ink; the caret's line keeps the full one, so where the caret is
/// still reads down the column. Applied again after every switch of mode,
/// which rebuilds the syntax theme.
pub fn paint_code_gutter(cx: &mut App) {
    let gutter = crate::dock_surface(cx);
    Theme::update(cx, |theme| {
        let mut highlight = (*theme.highlight_theme).clone();
        highlight.style.editor_gutter_background = Some(gutter);
        highlight.style.editor_line_number = Some(theme.muted_foreground);
        highlight.style.editor_active_line_number = Some(theme.foreground);
        theme.highlight_theme = std::sync::Arc::new(highlight);
    });
}

#[cfg(test)]
mod tests;
