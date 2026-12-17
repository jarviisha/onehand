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
    cx.update(gpui_component::init);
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
    cx.update(gpui_component::init);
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
    cx.update(gpui_component::init);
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
    cx.update(gpui_component::init);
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

/// What a window drew last: its fill and its machine type.
struct Drawn(std::rc::Rc<std::cell::Cell<(gpui::Hsla, gpui::SharedString)>>);

impl gpui::Render for Drawn {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        let p = cx.palette();
        self.0.set((p.background, p.mono_font_family.clone()));
        gpui::div()
    }
}

/// A switch of mode or of family draws every open window again, though no
/// view of its own was told: nothing waits for a hover to show it.
#[gpui::test]
fn a_switch_draws_the_open_windows_again(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let drawn = std::rc::Rc::new(std::cell::Cell::new(Default::default()));
    let seen = drawn.clone();
    cx.add_window(|_, _| Drawn(seen));
    cx.run_until_parked();
    cx.update(|cx| set_mode(Mode::Dark, None, cx));
    cx.run_until_parked();
    let dark = cx.update(|cx| cx.palette().background);
    assert_eq!(drawn.take().0, dark);
    cx.update(|cx| set_mono_family("Probe Mono", cx));
    cx.run_until_parked();
    assert_eq!(drawn.take().1, "Probe Mono");
}
