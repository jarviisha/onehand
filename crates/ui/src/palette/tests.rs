use super::{Mode, Paint as _, Palette, set_mode, set_mono_family};
use gpui::{App, TestAppContext};

/// The library theme's projection, which onehand's own palette has to agree
/// with while the library still draws parts.
fn projected(cx: &App) -> Palette {
    Palette::of(gpui_component::Theme::global(cx))
}

/// A palette switched while running shows in the very next read, so no part
/// of the window keeps the old one for a frame or for good.
#[gpui::test]
fn a_switch_shows_in_the_next_read(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        set_mode(Mode::Light, None, cx);
        let light = cx.palette().background;
        set_mode(Mode::Dark, None, cx);
        let dark = cx.palette().background;
        assert_ne!(light, dark);
        assert_eq!(dark, gpui_component::Theme::global(cx).background);
    });
}

/// The palette is onehand's own, and the library's theme written from it
/// agrees with it slot for slot in both modes, through a switch of mode and
/// of family, in either order.
#[gpui::test]
fn the_library_theme_agrees_with_the_palette(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        crate::install("Ui Family", "Mono Family", cx);
        for mode in [Mode::Dark, Mode::Light, Mode::Dark] {
            set_mode(mode, None, cx);
            assert_eq!(cx.palette(), projected(cx), "{mode:?}");
            assert_eq!(cx.palette().dark, mode == Mode::Dark);
            assert_eq!(cx.palette().font_family.as_ref(), "Ui Family");
            assert_eq!(cx.palette().mono_font_family.as_ref(), "Mono Family");

            set_mono_family("Other Mono", cx);
            assert_eq!(cx.palette(), projected(cx), "{mode:?}, family set");
            assert_eq!(cx.palette().mono_font_family.as_ref(), "Other Mono");
        }
    });
}

/// Installing again keeps the mode in force, as the library's theme does.
#[gpui::test]
fn installing_keeps_the_mode(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        set_mode(Mode::Dark, None, cx);
        crate::install("Ui Family", "Mono Family", cx);
        assert!(cx.palette().dark);
        set_mode(Mode::Dark, None, cx);
        assert_eq!(cx.palette(), projected(cx));
    });
}

/// Every name a query can capture is drawn as the library's theme draws it,
/// faces included, in both modes, a dotted name falling back as it does.
#[gpui::test]
fn code_is_coloured_as_the_library_colours_it(cx: &mut TestAppContext) {
    const NAMES: [&str; 41] = [
        "attribute",
        "boolean",
        "comment",
        "comment.doc",
        "constant",
        "constructor",
        "embedded",
        "emphasis",
        "emphasis.strong",
        "enum",
        "function",
        "hint",
        "keyword",
        "label",
        "link_text",
        "link_uri",
        "number",
        "operator",
        "predictive",
        "preproc",
        "primary",
        "property",
        "punctuation",
        "punctuation.bracket",
        "punctuation.delimiter",
        "punctuation.list_marker",
        "punctuation.special",
        "string",
        "string.escape",
        "string.regex",
        "string.special",
        "string.special.symbol",
        "tag",
        "tag.doctype",
        "text.code.span",
        "text.literal",
        "title",
        "type",
        "variable",
        "variable.special",
        "variant",
    ];
    let fallbacks = [
        "function.method.builtin",
        "keyword.modifier",
        "string.special.url",
        "nothing.at.all",
        "",
    ];
    cx.update(|cx| {
        crate::init(cx);
        for mode in [Mode::Dark, Mode::Light] {
            set_mode(mode, None, cx);
            let ours = cx.palette().syntax;
            let theirs = &gpui_component::Theme::global(cx).highlight_theme;
            for name in NAMES.iter().chain(&fallbacks) {
                assert_eq!(ours.style(name), theirs.style(name), "{mode:?} {name}");
            }
        }
    });
}
