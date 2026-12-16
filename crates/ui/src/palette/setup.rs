//! The palette's values: onehand's own, in both modes, and the one-way
//! adapter that writes them into the component library's theme for the parts
//! the library still draws.
//!
//! ## Where every value comes from
//!
//! [`own`] is the one place a slot of the [`Palette`] is written, in both
//! modes. [`install`] keeps the two palettes in onehand's own global and lays
//! them over the library's two shipped configs, so a library part and the
//! app's own parts read one palette. What only a library part draws (its
//! scrollbar, its zebra rows) is written in [`library`] and
//! leaves with the library. The steps no slot holds (the composer's lift, a
//! well on a floating card, a hue tempered for ink, the chosen row's fill) are
//! derived from the slots, here or in `onehand_ui`, never written as values of
//! their own. The terminal's sixteen colours are not the palette's: they stay
//! `onehand_terminal_ui::ansi`, as a program's colours are its own.
//!
//! ## Status colour is still not a surface
//!
//! `danger`, `warning`, `success` and `info` are *fills*, each with a paired
//! foreground meant for text placed on that fill. Using the fill itself as
//! coloured text produces low-contrast amber and green on a light background.
//! That is a property of what the tokens mean, not of which palette is loaded,
//! so it is repaired once rather than at every call site: see [`crate::status_ink`].

use super::{Mix as _, Paint as _};
use super::{Mode, Palette, Palettes, Syntax};
use gpui::{App, Hsla, SharedString};
use gpui_component::{Theme, ThemeConfigColors, ThemeRegistry};
use std::rc::Rc;

/// Keep onehand's two palettes, set in `ui_family` and `mono_family`, and lay
/// them over the library's two configs, named for the app.
///
/// **The configs, not the theme.** Choosing a mode applies a whole config, so
/// a family or a colour set only on the theme would last until the first
/// switch. **Corners by role**: `radius`, 4, is a control's (a button, a
/// field, a row, a tab) and `radius_lg`, 6, a container's (a card, a box, a
/// region, a dialog), a step rounder so what holds controls never looks
/// sharper than they are. The library's configs leave both unset at 6 and 8.
/// Dialogs, toasts and the library's command palette read `radius_lg`;
/// tooltips, popup menus, the library's select and completion lists and
/// popovers read `radius`, and a popover the app builds with its own
/// appearance sets `radius_lg` on it. What the library draws at half its corner (checkboxes,
/// `Kbd`, a small menu row, its tabs) comes out at 2 and is left to it.
///
/// Runs at boot, before a mode is chosen, because choosing one applies whichever
/// of these two configs the mode names. The mode in force is kept.
pub fn install(ui_family: &str, mono_family: &str, cx: &mut App) {
    let light_palette = own(false, ui_family, mono_family);
    let dark_palette = own(true, ui_family, mono_family);
    let dark_now = cx.try_global::<Palettes>().is_some_and(|own| own.now.dark);
    let now = match dark_now {
        true => dark_palette.clone(),
        false => light_palette.clone(),
    };

    let registry = ThemeRegistry::global(cx);
    let mut light = (**registry.default_light_theme()).clone();
    let mut dark = (**registry.default_dark_theme()).clone();
    light.name = "onehand Light".into();
    dark.name = "onehand Dark".into();
    for (config, palette) in [(&mut light, &light_palette), (&mut dark, &dark_palette)] {
        corners(config);
        config.font_family = Some(palette.font_family.clone());
        config.mono_font_family = Some(palette.mono_font_family.clone());
        adapt(&mut config.colors, palette);
    }

    cx.set_global(Palettes {
        light: light_palette,
        dark: dark_palette,
        now,
    });
    let theme = Theme::global_mut(cx);
    theme.light_theme = Rc::new(light);
    theme.dark_theme = Rc::new(dark);
}

/// The palette of `mode`, as [`install`] kept it.
pub(super) fn kept(mode: Mode, cx: &App) -> Palette {
    let own = cx.global::<Palettes>();
    match mode {
        Mode::Light => own.light.clone(),
        Mode::Dark => own.dark.clone(),
    }
}

/// A control's corner and a container's, in pixels.
const CONTROL_CORNER: usize = 4;
const CONTAINER_CORNER: usize = 6;

/// A control's corner and a container's, set on a config like a family.
fn corners(config: &mut gpui_component::ThemeConfig) {
    config.radius = Some(CONTROL_CORNER);
    config.radius_lg = Some(CONTAINER_CORNER);
}

/// A colour written as `#rrggbb` or `#rrggbbaa`.
fn hex(value: &str) -> Hsla {
    gpui::Rgba::try_from(value)
        .unwrap_or_else(|_| panic!("{value} is not a colour"))
        .into()
}

/// `colour` at `saturation`, its hue, lightness and alpha kept.
fn greyed(colour: Hsla, saturation: f32) -> Hsla {
    Hsla {
        s: saturation,
        ..colour
    }
}

/// `colour` with its lightness cut by `share`.
fn darken(colour: Hsla, share: f32) -> Hsla {
    Hsla {
        l: colour.l * (1. - share),
        ..colour
    }
}

/// A colour written as hue in degrees, saturation and lightness in percent.
#[expect(
    clippy::disallowed_methods,
    reason = "the palette's own file, where a colour is written"
)]
fn hsl(hue: f32, saturation: f32, lightness: f32) -> Hsla {
    gpui::hsla(hue / 360., saturation / 100., lightness / 100., 1.)
}

/// The palette, the only place a slot's value is written: each slot's value
/// on the dark page, then on the light one.
///
/// **The page under the chrome.** The reading surface is the deepest of the
/// regions: on the dark page a charcoal still clear of black, the rail, the
/// docks and the bars a step over it, and a floating surface a step over the
/// page, so each region is told from its neighbour by its own fill and a
/// floating one by more than its edge. The light page is a pale grey under
/// white chrome for the same regions.
///
/// **One blue.** The primary is the one hue among the surfaces and inks: the
/// action to press. The item chosen among several stands on the selected
/// grey (`accent`), a step past what the pointer rests on (`list_hover`,
/// `sidebar_accent`), as VS Code marks a selection in a list that does not
/// hold the keys.
///
/// **The hues** are Tailwind's: the 400 step on the dark page and the 600 on
/// the light one, a step lighter for `*_light`, and the 500 for the light
/// page's `info`, `warning` and `danger`.
fn own(dark: bool, ui_family: &str, mono_family: &str) -> Palette {
    macro_rules! own {
        (
            { $($slot:ident: $dark:literal, $light:literal;)* }
            { $($hue:ident: $hue_dark:expr, $hue_light:expr;)* }
        ) => {
            Palette {
                dark,
                $($slot: hex(if dark { $dark } else { $light }),)*
                $($hue: if dark { $hue_dark } else { $hue_light },)*
                syntax: syntax(dark),
                radius: gpui::px(CONTROL_CORNER as f32),
                radius_lg: gpui::px(CONTAINER_CORNER as f32),
                font_family: SharedString::from(ui_family.to_string()),
                mono_font_family: SharedString::from(mono_family.to_string()),
            }
        };
    }
    own! {{
        // The reading surface.
        background: "#181818", "#ffffff";
        // The window's fill under the title bar, the rail and the gaps
        // between the boxes: a step off the reading surface, over it in the
        // dark palette and under it in the light one, so the boxes are the
        // brighter surface by day.
        sidebar: "#1f1f1f", "#f8f8f8";
        // A floating surface: a step over it.
        popover: "#252526", "#ffffff";
        // The well, the step past it, and what rests under the pointer.
        muted: "#2b2b2b", "#f3f3f3";
        bubble_fill: "#2b2b2b", "#f3f3f3";
        // A switch's track while off.
        switch_track: "#4d4d4d", "#c4c4c4";
        secondary: "#313131", "#e5e5e5";
        accent: "#37373d", "#e4e4e4";
        list_hover: "#2a2d2e", "#f2f2f2";
        sidebar_accent: "#2a2d2e", "#ebebeb";
        // Lines.
        border: "#333333", "#e5e5e5";
        input: "#3c3c3c", "#cecece";
        // Inks.
        foreground: "#cccccc", "#3b3b3b";
        popover_foreground: "#cccccc", "#3b3b3b";
        accent_foreground: "#cccccc", "#3b3b3b";
        secondary_foreground: "#cccccc", "#3b3b3b";
        sidebar_foreground: "#cccccc", "#3b3b3b";
        sidebar_accent_foreground: "#cccccc", "#3b3b3b";
        tab_foreground: "#9d9d9d", "#616161";
        tab_active_foreground: "#ffffff", "#3b3b3b";
        caret: "#cccccc", "#3b3b3b";
        link: "#cccccc", "#3b3b3b";
        muted_foreground: "#9d9d9d", "#616161";
        // The one blue, and its word.
        primary: "#0078d4", "#005fb8";
        primary_foreground: "#ffffff", "#ffffff";
        // The one blue's steps under the pointer and pressed, darker in
        // either mode; its word reads on all three.
        primary_hover: "#026ec1", "#0258a8";
        primary_active: "#0264ad", "#014c91";
        // The secondary's steps under the pointer and pressed.
        secondary_hover: "#3c3c3c", "#dcdcdc";
        secondary_active: "#2b2b2b", "#d0d0d0";
        // A link under the pointer.
        link_hover: "#ffffff", "#616161";
        // A scrollbar's thumb at rest, and under the pointer or dragged.
        scrollbar_thumb: "#79797966", "#64646466";
        scrollbar_thumb_hover: "#646464b3", "#646464b3";
        // Behind the words selected in a field.
        selection: "#1c4dd84c", "#54a0fc4c";
        // What a dialog dims the window with, and nothing at all.
        overlay: "#00000033", "#0000000d";
        transparent: "#00000000", "#00000000";
        // The band behind the code editor's line with the caret.
        code_active_line: "#171717", "#f5f5f5";
        // Behind a Markdown table's head row, as the library drew it.
        table_head: "#1f1f1f66", "#fafafa";
        // The line round the window's content in a frame the app draws.
        frame_line: "#333333", "#cccccc";
    } {
        ring: hsl(0., 0., 45.1), hsl(0., 0., 63.9);
        info: hsl(187.9, 85.7, 53.3), hsl(188.7, 94.5, 42.7);
        success: hsl(141.9, 69.2, 58.), hsl(142.1, 70.6, 45.3);
        warning: hsl(47.9, 95.8, 53.1), hsl(45.4, 93.4, 47.5);
        danger: hsl(0., 90.6, 70.8), hsl(0., 84.2, 60.2);
        danger_foreground: hsl(0., 72.2, 50.6), hsl(0., 0., 98.);
        // Behind a match find shows, not the current one: the selection's
        // fill greyed to a tenth of its saturation, as the library drew it.
        code_match: greyed(hex("#1c4dd84c"), 0.1), greyed(hex("#54a0fc4c"), 0.1);
        // The danger fill darkened a fifth by night, a tenth by day.
        danger_active: darken(hsl(0., 90.6, 70.8), 0.2), darken(hsl(0., 84.2, 60.2), 0.1);
        red: hsl(0., 90.6, 70.8), hsl(0., 72.2, 50.6);
        green: hsl(141.9, 69.2, 58.), hsl(142.1, 76.2, 36.3);
        blue: hsl(213.1, 93.9, 67.8), hsl(221.2, 83.2, 53.3);
        magenta: hsl(270., 95.2, 75.3), hsl(271.5, 81.3, 55.9);
        cyan: hsl(187.9, 85.7, 53.3), hsl(191.6, 91.4, 36.5);
        yellow: hsl(47.9, 95.8, 53.1), hsl(40.6, 96.1, 40.4);
        red_light: hsl(0., 93.5, 81.8), hsl(0., 90.6, 70.8);
        green_light: hsl(141.7, 76.6, 73.1), hsl(141.9, 69.2, 58.);
        blue_light: hsl(211.7, 96.4, 78.4), hsl(213.1, 93.9, 67.8);
        cyan_light: hsl(187., 92.4, 69.), hsl(187.9, 85.7, 53.3);
        magenta_light: hsl(269.2, 97.4, 85.1), hsl(270., 95.2, 75.3);
        yellow_light: hsl(50.4, 97.8, 63.5), hsl(47.9, 95.8, 53.1);
    }}
}

/// How code is coloured, each captured name's ink on the dark page, then on
/// the light one: blues for words of the language, greens for strings, a
/// gold or red for constants, the comments muted by night and a clear blue by
/// day. A title in highlighted Markdown is semibold by night.
fn syntax(dark: bool) -> Syntax {
    macro_rules! inks {
        ($($slot:ident: $dark:literal, $light:literal;)*) => {
            Syntax {
                $($slot: Some(hex(if dark { $dark } else { $light })),)*
                // A variable keeps the plain ink by night.
                variable: (!dark).then(|| hex(VARIABLE_BY_DAY)),
                title_weight: dark.then_some(gpui::FontWeight::SEMIBOLD),
            }
        };
    }
    inks! {
        attribute: "#7faef9", "#957931";
        boolean: "#cc9e00", "#c5060b";
        comment: "#9d9d9d", "#007fff";
        comment_doc: "#9d9d9d", "#007fff";
        constant: "#cc9e00", "#c5060b";
        constructor: "#cba6f7", "#0433ff";
        embedded: "#caccca", "#333333";
        function: "#b3c5f3", "#0000a2";
        keyword: "#87b1f6", "#0433ff";
        link_text: "#419cff", "#0000a2";
        link_uri: "#7faef9", "#6a7293";
        number: "#cc9e00", "#0433ff";
        property: "#bcc4e0", "#333333";
        string: "#a3e09f", "#036a07";
        string_escape: "#68dc7c", "#036a07";
        string_regex: "#68dc7c", "#036a07";
        string_special: "#a3e09f", "#d21f07";
        string_special_symbol: "#a3e09f", "#d21f07";
        tag: "#419cff", "#0433ff";
        text_code_span: "#a3e09f", "#6f42c1";
        text_literal: "#a3e09f", "#6f42c1";
        title: "#cc9e00", "#0433ff";
        type_: "#cba6f7", "#6f42c1";
        variable_special: "#419cff", "#c5060b";
    }
}

/// A variable's ink on the light page.
const VARIABLE_BY_DAY: &str = "#333333";

/// The palette of one mode, in no family, for a test to measure.
#[cfg(test)]
pub(super) fn own_for_test(dark: bool) -> Palette {
    own(dark, "", "")
}

/// The one-way adapter: the library's config slots written from `palette`,
/// and what only a library part draws from [`library`]. A hue the palette
/// holds is the library's own default too, so it is left to it.
fn adapt(colors: &mut ThemeConfigColors, palette: &Palette) {
    let ink = |colour: Hsla| -> Option<SharedString> {
        let c = gpui::Rgba::from(colour);
        let byte = |channel: f32| (channel * 255.).round() as u8;
        Some(
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                byte(c.r),
                byte(c.g),
                byte(c.b),
                byte(c.a)
            )
            .into(),
        )
    };
    let p = palette;
    for slot in [
        &mut colors.background,
        &mut colors.list,
        &mut colors.table,
        &mut colors.accordion,
        &mut colors.group_box,
        &mut colors.tab_active,
        &mut colors.slider_thumb,
    ] {
        *slot = ink(p.background);
    }
    for slot in [
        &mut colors.sidebar,
        &mut colors.title_bar,
        &mut colors.status_bar,
        &mut colors.tab_bar,
        &mut colors.description_list_label,
    ] {
        *slot = ink(p.sidebar);
    }
    colors.popover = ink(p.popover);
    colors.muted = ink(p.muted);
    colors.skeleton = ink(p.muted);
    colors.secondary = ink(p.secondary);
    for slot in [
        &mut colors.accent,
        &mut colors.list_active,
        &mut colors.list_active_border,
        &mut colors.table_active,
        &mut colors.table_active_border,
    ] {
        *slot = ink(p.accent);
    }
    colors.list_hover = ink(p.list_hover);
    colors.sidebar_accent = ink(p.sidebar_accent);
    for slot in [
        &mut colors.border,
        &mut colors.sidebar_border,
        &mut colors.title_bar_border,
        &mut colors.status_bar_border,
        &mut colors.window_border,
    ] {
        *slot = ink(p.border);
    }
    colors.input = ink(p.input);
    for slot in [
        &mut colors.foreground,
        &mut colors.group_box_foreground,
        &mut colors.description_list_label_foreground,
    ] {
        *slot = ink(p.foreground);
    }
    colors.popover_foreground = ink(p.popover_foreground);
    colors.accent_foreground = ink(p.accent_foreground);
    colors.secondary_foreground = ink(p.secondary_foreground);
    colors.sidebar_foreground = ink(p.sidebar_foreground);
    colors.sidebar_accent_foreground = ink(p.sidebar_accent_foreground);
    colors.tab_foreground = ink(p.tab_foreground);
    colors.tab_active_foreground = ink(p.tab_active_foreground);
    colors.primary = ink(p.primary);
    colors.primary_foreground = ink(p.primary_foreground);
    colors.switch = ink(p.switch_track);
    colors.primary_hover = ink(p.primary_hover);
    colors.primary_active = ink(p.primary_active);
    colors.secondary_hover = ink(p.secondary_hover);
    colors.secondary_active = ink(p.secondary_active);
    colors.link_hover = ink(p.link_hover);
    colors.scrollbar_thumb = ink(p.scrollbar_thumb);
    colors.scrollbar_thumb_hover = ink(p.scrollbar_thumb_hover);
    colors.caret = ink(p.caret);
    colors.selection = ink(p.selection);
    colors.link = ink(p.link);
    colors.link_active = ink(p.link);
    colors.muted_foreground = ink(p.muted_foreground);
    colors.table_head_foreground = ink(p.muted_foreground);
    colors.table_head = ink(p.table_head);
    library(colors, p.dark);
}

/// What only a library part draws, each slot's value on the dark page, then
/// on the light one. Leaves with the library.
fn library(colors: &mut ThemeConfigColors, dark: bool) {
    macro_rules! set {
        ($($slot:ident: $dark:literal, $light:literal;)*) => {$(
            colors.$slot = Some(if dark { $dark } else { $light }.into());
        )*};
    }
    set! {
        scrollbar: "#18181800", "#ffffff00";
        tab_bar_segmented: "#1f1f1f", "#f3f3f3";
        list_even: "#1f1f1f66", "#f8f8f8";
        list_head: "#1f1f1f66", "#f8f8f8";
        table_row_border: "#333333b3", "#e5e5e5b3";
    }
}

/// A base hue tempered for use as ink where it is already legible.
///
/// **A different problem from status ink, so a different target.** A status
/// colour is pulled toward the *foreground* because it arrives as a fill and
/// has to be made bright or dark enough to read. The hue that marks inline code
/// is already legible; what it does beside neutral prose is glare. Pulling it
/// toward the *meta ink* instead, a neutral of about its own lightness, takes a
/// third of the saturation out and keeps the contrast where it was.
pub fn hue_ink(base: Hsla, cx: &App) -> Hsla {
    temper(base, cx.palette().muted_foreground)
}

fn temper(base: Hsla, neutral: Hsla) -> Hsla {
    base.mix_oklab(neutral, 0.70)
}

/// The composer card's fill, and the waiting cards' tucked under it: the
/// page's own, as each is told apart by its edge and its lift.
///
/// **One surface for the stack, never a grey of its own.** Every fill drawn
/// inside a card (a well, the row under the pointer or the keys, the taken
/// choice, a secondary button) is a step tuned against the page. A card a step
/// off the page sat among those steps and ran them together: on the light page
/// the pointer's row, the keys' row and the taken one came out one grey.
pub fn raised(cx: &App) -> Hsla {
    raised_of(&cx.palette())
}

fn raised_of(palette: &Palette) -> Hsla {
    palette.background
}

/// The fill of a field on the rail, and of a badge in the rail, which has to
/// stand off the rail, a hovered row and a chosen one at once: the page's.
pub fn inset(cx: &App) -> Hsla {
    cx.palette().background
}

/// The composer's lift, in pixels as a hairline is: the tight shadow's blur,
/// then the soft one's drop and blur.
const COMPOSER_EDGE_BLUR: f32 = 1.5;
const COMPOSER_DROP: f32 = 2.;
const COMPOSER_BLUR: f32 = 8.;

/// The composer card's lift: a tight shadow drawn where an edge would be, and a
/// soft one under it.
pub fn composer_lift(cx: &App) -> Vec<gpui::BoxShadow> {
    let palette = cx.palette();
    let (edge, soft) = composer_shades(palette.dark, palette.foreground, palette.border);
    let shadow = |color: Hsla, y: f32, blur: f32| gpui::BoxShadow {
        color,
        offset: gpui::point(gpui::px(0.), gpui::px(y)),
        blur_radius: gpui::px(blur),
        spread_radius: gpui::px(0.),
        inset: false,
    };
    vec![
        shadow(edge, 0., COMPOSER_EDGE_BLUR),
        shadow(soft, COMPOSER_DROP, COMPOSER_BLUR),
    ]
}

/// The two shadows' colours. The prose ink, thinned, on the light page, where
/// pure black reads as a smudge. On the dark page, near black, no shadow
/// shows, so the tight one takes the hairline's colour and draws the edge.
#[expect(
    clippy::disallowed_methods,
    reason = "the palette's own file: the dark broad shadow is black thinned"
)]
fn composer_shades(dark: bool, ink: Hsla, hairline: Hsla) -> (Hsla, Hsla) {
    match dark {
        true => (hairline, gpui::hsla(0., 0., 0., 0.4)),
        false => (ink.alpha(0.18), ink.alpha(0.10)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_component::{ThemeColor, ThemeConfig, ThemeMode};

    /// The ratio small text has to clear to be readable.
    const AA: f32 = 4.5;

    /// The floor for hue ink: status words and marks, a tint's words, a diff
    /// line's sign.
    ///
    /// Under AA on purpose: the hues are the library's and are not lightened
    /// here. Held at this, so a hue that drops further shows.
    const HUE_INK: f32 = 2.7;

    /// The smallest ratio at which a shadow still reads as one rather than
    /// as an artefact of the display.
    const SHADOW: f32 = 1.10;

    /// Relative luminance, as the contrast ratio defines it.
    fn luminance(color: Hsla) -> f32 {
        let rgba = gpui::Rgba::from(color);
        let channel = |c: f32| {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(rgba.r) + 0.7152 * channel(rgba.g) + 0.0722 * channel(rgba.b)
    }

    /// How far apart two opaque colours are, from 1.0 (identical) to 21.0.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// A colour as it lands on screen: `fill` laid over the opaque `under`
    /// at its own alpha, which is how a see-through fill is actually seen.
    fn over(fill: Hsla, under: Hsla) -> Hsla {
        let (f, u) = (gpui::Rgba::from(fill), gpui::Rgba::from(under));
        let mix = |a: f32, b: f32| b + (a - b) * f.a;
        gpui::Rgba {
            r: mix(f.r, u.r),
            g: mix(f.g, u.g),
            b: mix(f.b, u.b),
            a: 1.,
        }
        .into()
    }

    /// The library's own palette in one mode, as [`install`] leaves it.
    fn shipped(mode: ThemeMode) -> Theme {
        let colors = match mode {
            ThemeMode::Dark => ThemeColor::dark(),
            ThemeMode::Light => ThemeColor::light(),
        };
        let mut theme = Theme::from(&*colors);
        theme.mode = mode;
        theme
    }

    /// The palette as [`install`] leaves it: the library's config, under the
    /// app's own.
    fn installed(mode: ThemeMode) -> Theme {
        let mut theme = shipped(mode);
        let mut config = ThemeConfig {
            mode,
            ..Default::default()
        };
        corners(&mut config);
        adapt(&mut config.colors, &own(mode == ThemeMode::Dark, "", ""));
        theme.apply_config(&Rc::new(config));
        theme
    }

    /// Controls land at 4px and containers at 6px, in both modes.
    #[test]
    fn corners_are_four_for_controls_and_six_for_containers() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let theme = installed(mode);
            assert_eq!(theme.radius, gpui::px(4.));
            assert_eq!(theme.radius_lg, gpui::px(6.));
        }
    }

    /// The primary button's word reads on its own fill in both modes, at
    /// rest, pointed at and pressed, and the fill is a blue rather than the
    /// kit's neutral.
    #[test]
    fn the_primary_word_reads_on_the_primary_fill() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            for (state, fill) in [
                ("rest", theme.primary),
                ("hover", theme.primary_hover),
                ("pressed", theme.primary_active),
            ] {
                let ratio = contrast(theme.primary_foreground, fill);
                assert!(ratio >= AA, "{name}: primary word on {state} is {ratio:.2}");
            }
            assert!(
                theme.primary.s > 0.5,
                "{name}: primary is not a blue but {:?}",
                theme.primary
            );
        }
    }

    /// Each region is told from its neighbour by its own fill, and the dark
    /// page, the deepest of them, is a charcoal rather than a black.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "pure black, to measure the page against"
    )]
    fn the_regions_stand_a_step_apart() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            for (region, fill) in [("rail and gaps", theme.sidebar), ("bars", theme.title_bar)] {
                assert!(
                    contrast(fill, theme.background) >= 1.04,
                    "{name}: the {region} are the reading surface"
                );
            }
        }
        let dark = installed(ThemeMode::Dark);
        let black = gpui::hsla(0., 0., 0., 1.);
        assert!(
            contrast(dark.background, black) >= 1.15,
            "dark: the page is near black"
        );
        assert!(
            contrast(dark.popover, dark.background) >= 1.04,
            "dark: a floating surface is the page's own fill"
        );
    }

    /// A box (the page fill) has to stand apart from the window's fill it
    /// sits on by at least this much in both palettes: the window showing
    /// through the gaps between the boxes is what parts them, and a smaller
    /// step lets two boxes and the gap between them read as one fill.
    const BOX_ON_WINDOW: f32 = 1.06;

    #[test]
    fn a_box_stands_apart_from_the_window() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            let ratio = contrast(theme.background, theme.sidebar);
            assert!(ratio >= BOX_ON_WINDOW, "{name}: box on window {ratio:.3}");
        }
    }

    /// A pick-one track stands off the page and off a dialog's fill, and its
    /// pick stands off it on the lighter side, so it reads as raised in both
    /// palettes rather than cut into the track.
    #[test]
    fn a_segment_pick_is_raised_off_its_track() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            let fills = crate::choice::segment_fills(&Palette::of(&theme));
            for (surface, fill) in [("page", theme.background), ("dialog", theme.popover)] {
                let ratio = contrast(fills.track, fill);
                assert!(ratio >= 1.04, "{name}: track on {surface} {ratio:.3}");
            }
            let ratio = contrast(fills.pick, fills.track);
            assert!(ratio >= 1.1, "{name}: pick on track {ratio:.3}");
            assert!(
                luminance(fills.pick) > luminance(fills.track),
                "{name}: the pick is lighter than its track"
            );
        }
    }

    /// The three neutral inks read on every neutral surface text lies on.
    #[test]
    fn the_inks_read_on_every_neutral_surface() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            let middle = crate::middle_ink(theme.foreground, theme.muted_foreground);
            for (surface, fill) in [
                ("page", theme.background),
                ("rail", theme.sidebar),
                ("floating surface", theme.popover),
            ] {
                for (ink, colour) in [
                    ("content", theme.foreground),
                    ("middle", middle),
                    ("muted", theme.muted_foreground),
                ] {
                    let ratio = contrast(colour, fill);
                    assert!(
                        ratio >= AA,
                        "{name}: {ink} ink on the {surface} is {ratio:.2}"
                    );
                }
            }
            let ratio = contrast(theme.foreground, theme.muted);
            assert!(ratio >= AA, "{name}: content ink in a well is {ratio:.2}");
        }
    }

    /// What the pointer or the keys rest on, and the item chosen, are greys:
    /// the hue is kept for the primary.
    #[test]
    fn hover_stays_neutral() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            for (slot, fill) in [
                ("accent", theme.accent),
                ("list_hover", theme.list_hover),
                ("sidebar_accent", theme.sidebar_accent),
            ] {
                assert!(fill.s < 0.1, "{name}: {slot} carries a hue: {fill:?}");
            }
        }
    }

    /// The chosen item's name, and a quieter ink beside it, read on its fill,
    /// and the fill stands off every surface a row lies on and a hovered row
    /// beside it.
    #[test]
    fn the_chosen_row_reads_and_stands_off_a_hovered_one() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            let fill = theme.accent;
            let ink = theme.foreground;
            let quiet = crate::middle_ink(ink, theme.muted_foreground);
            for (what, colour) in [("name", ink), ("quieter ink", quiet)] {
                let ratio = contrast(colour, fill);
                assert!(ratio >= AA, "{name}: the chosen row's {what} is {ratio:.2}");
            }
            for (surface, under) in [
                ("page", theme.background),
                ("rail", theme.sidebar),
                ("floating surface", theme.popover),
                ("hovered row", theme.list_hover),
                ("hovered rail row", theme.sidebar_accent),
            ] {
                assert!(
                    contrast(fill, under) >= 1.05,
                    "{name}: the chosen fill sinks into the {surface}"
                );
            }
        }
    }

    /// What a waiting card draws on its fill shows on it, in both modes: its
    /// hairline, a field's edge, the command's well, and the rows under the
    /// keys and the taken one, each its own step.
    #[test]
    fn a_waiting_card_keeps_every_fill_and_line_drawn_on_it() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            let card = raised_of(&Palette::of(&theme));
            for (what, fill) in [
                ("hairline", theme.border),
                ("field edge", theme.input),
                ("well", theme.muted),
                ("keyboard row", theme.list_hover),
                ("taken row", theme.accent),
            ] {
                assert!(
                    (card.l - fill.l).abs() >= 0.03,
                    "{name}: the {what} {fill:?} is lost on the card {card:?}"
                );
            }
            assert!(
                (theme.accent.l - theme.list_hover.l).abs() >= 0.02,
                "{name}: the keyboard's row reads as the taken one"
            );
        }
    }

    /// Status words and marks are small, and most of them land inside a well —
    /// a tool's status word, a diff's added and removed lines, an exit code.
    ///
    /// The step past the well is checked for `danger` alone because that is the
    /// only status drawn there: an attachment the agent never received is
    /// marked on its caption bar inside the user's own message. Asserting the other two against a surface they are
    /// never drawn on would be inventing a requirement.
    #[test]
    fn status_ink_is_readable_on_every_surface_it_lands_on() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            for (role, base) in [
                ("danger", theme.red),
                ("warning", theme.yellow),
                ("success", theme.green),
                ("closed", theme.magenta),
            ] {
                let ink = crate::status_hue(base, theme.foreground);
                let mut on = vec![
                    ("surface", theme.background),
                    ("well", theme.muted),
                    ("rail", theme.sidebar),
                ];
                // A removal on a secondary button is its word in the danger
                // ink, on the button's own fill.
                if role == "danger" {
                    on.push(("caption bar", theme.secondary));
                    on.push(("secondary button", theme.button_secondary));
                }
                for (surface, fill) in on {
                    let ratio = contrast(ink, fill);
                    assert!(
                        ratio >= HUE_INK,
                        "{name}: {role} ink on the {surface} is {ratio:.2}, under {HUE_INK}"
                    );
                }
            }
        }
    }

    /// A tinted badge or label carries words, so its ink has to read on its
    /// own fill, for every hue one is drawn in.
    #[test]
    fn a_tint_reads_on_its_own_fill() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            for (hue, base) in [
                ("accent", theme.blue),
                ("success", theme.green),
                ("warning", theme.yellow),
                // A failure's banner.
                ("danger", theme.red),
                // A label about the code's structure, and an agent's report.
                ("violet", theme.magenta),
                ("cyan", theme.cyan),
            ] {
                let tint = crate::tint_over(base, theme.background, theme.foreground);
                let ratio = contrast(tint.ink, tint.fill);
                assert!(
                    ratio >= HUE_INK,
                    "{name}: {hue} ink on its tint is {ratio:.2}, under {HUE_INK}"
                );
                assert!(
                    contrast(tint.fill, theme.background) > 1.0,
                    "{name}: the {hue} tint is the surface"
                );
            }
        }
    }

    /// A changed line in a diff lies on its hue's wash, mixed into the well:
    /// the wash shows against the well, and the line's words and its sign
    /// read on it.
    #[test]
    fn a_diff_line_reads_on_its_wash() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            for (side, base) in [("added", theme.green), ("removed", theme.red)] {
                let wash = crate::tint_over(base, theme.muted, theme.foreground);
                assert!(
                    contrast(wash.fill, theme.muted) > 1.0,
                    "{name}: the {side} wash is the well"
                );
                for (label, ink, floor) in
                    [("words", theme.foreground, AA), ("sign", wash.ink, HUE_INK)]
                {
                    let ratio = contrast(ink, wash.fill);
                    assert!(
                        ratio >= floor,
                        "{name}: an {side} line's {label} are {ratio:.2} on its wash"
                    );
                }
            }
        }
    }

    /// The middle ink step has to read, and has to be *in the middle*.
    ///
    /// Both halves are the whole of what it is for. A completion row spends the
    /// two ends of the ramp on saying which characters matched a query, and
    /// this is the third value the description beside that name is drawn in —
    /// so a step landing on either end would make the description
    /// indistinguishable from one half of the name, which is the state it
    /// exists to prevent. And it is small text on a floating card, on the
    /// reading surface, and on the selected fill under that fill's own ink, so
    /// it owes the same legibility every other ink here does on each.
    #[test]
    fn the_middle_ink_reads_and_stays_between_the_two_it_divides() {
        use crate::middle_ink;

        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            let middle = middle_ink(theme.foreground, theme.muted_foreground);

            let ratio = contrast(middle, theme.popover);
            assert!(
                ratio >= AA,
                "{name}: the middle ink on a floating card is {ratio:.2}, under {AA}"
            );

            let (prose, meta) = (
                contrast(theme.foreground, theme.popover),
                contrast(theme.muted_foreground, theme.popover),
            );
            assert!(
                ratio < prose && ratio > meta,
                "{name}: the middle ink is not between prose ({prose:.2}) and meta ({meta:.2}), it is {ratio:.2}"
            );

            let on_surface = contrast(middle, theme.background);
            assert!(
                on_surface >= AA,
                "{name}: the middle ink on the reading surface is {on_surface:.2}, under {AA}"
            );

            // On the keys' highlight in a popup the step is taken under that
            // fill's own ink.
            let picked = middle_ink(theme.accent_foreground, theme.muted_foreground);
            let on_picked = contrast(picked, theme.accent);
            assert!(
                on_picked >= AA,
                "{name}: the middle ink on the highlight is {on_picked:.2}, under {AA}"
            );
        }
    }

    /// A floating surface has to be told from the card it falls on: by its
    /// lift on the light palette, and on the dark one, whose surfaces are near
    /// black and show no shadow, by its edge, which the library draws round
    /// every floating surface.
    #[test]
    fn a_floating_surface_stands_off_what_it_floats_on() {
        fn under(surface: Hsla, alpha: f32) -> Hsla {
            let s = gpui::Rgba::from(surface);
            gpui::Rgba {
                r: s.r * (1. - alpha),
                g: s.g * (1. - alpha),
                b: s.b * (1. - alpha),
                a: 1.,
            }
            .into()
        }

        let light = installed(ThemeMode::Light);
        let alpha = crate::tokens::lift_alpha(false);
        let ratio = contrast(under(light.popover, alpha), light.popover);
        assert!(
            ratio >= SHADOW,
            "light: the lift is {ratio:.2} against the card it falls on"
        );

        let dark = installed(ThemeMode::Dark);
        let ratio = contrast(dark.border, dark.popover);
        assert!(
            ratio >= SHADOW,
            "dark: a floating surface's edge is {ratio:.2} against it"
        );
    }

    /// The tight shadow is the card's whole outline, so composited onto the
    /// page under it, it has to be a difference a reader can see.
    #[test]
    fn the_composer_lift_outlines_the_card_on_both_palettes() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            let (edge, soft) =
                composer_shades(mode == ThemeMode::Dark, theme.foreground, theme.border);
            let ratio = contrast(over(edge, theme.background), theme.background);
            assert!(
                ratio >= SHADOW,
                "{name}: the card's edge is {ratio:.2} on the page"
            );
            assert!(
                soft.a < edge.a,
                "{name}: the soft shadow outweighs the edge"
            );
        }
    }

    /// Tempering a hue for ink has to cost saturation and *not* contrast.
    ///
    /// That is the whole point of pulling it toward the meta ink rather than
    /// toward the foreground: the complaint it answers is glare, and a fix that
    /// bought calm by making the mark harder to read would be trading the wrong
    /// thing away.
    #[test]
    fn a_tempered_hue_loses_saturation_and_keeps_its_contrast() {
        for (name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            let theme = installed(mode);
            let ink = temper(theme.blue, theme.muted_foreground);

            assert!(
                ink.s < theme.blue.s * 0.85,
                "{name}: tempering took almost no saturation out ({:.2} from {:.2})",
                ink.s,
                theme.blue.s
            );
            for (surface, fill) in [("surface", theme.background), ("well", theme.muted)] {
                let (before, after) = (contrast(theme.blue, fill), contrast(ink, fill));
                assert!(
                    after >= AA,
                    "{name}: tempered ink on the {surface} is {after:.2}, under {AA}"
                );
                assert!(
                    after >= before * 0.95,
                    "{name}: tempering cost contrast on the {surface} ({before:.2} to {after:.2})"
                );
            }
        }
    }
}
