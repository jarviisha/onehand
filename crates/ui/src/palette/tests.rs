use super::{Mode, Paint as _, set_mode, set_mono_family};
use gpui::TestAppContext;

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
    });
}

/// The families installed stay through a switch of mode, and a mono family
/// set stays through the next switch, in either order.
#[gpui::test]
fn a_switch_keeps_the_families(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        crate::install("Ui Family", "Mono Family", cx);
        for mode in [Mode::Dark, Mode::Light, Mode::Dark] {
            set_mode(mode, None, cx);
            assert_eq!(cx.palette().dark, mode == Mode::Dark);
            assert_eq!(cx.palette().font_family.as_ref(), "Ui Family");
            assert_eq!(cx.palette().mono_font_family.as_ref(), "Mono Family");

            set_mono_family("Other Mono", cx);
            assert_eq!(cx.palette().mono_font_family.as_ref(), "Other Mono");
            crate::install("Ui Family", "Mono Family", cx);
        }
    });
}

/// Installing again keeps the mode in force and draws at once with the
/// palette just installed for it.
#[gpui::test]
fn installing_keeps_the_mode(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        set_mode(Mode::Dark, None, cx);
        crate::install("Ui Family", "Mono Family", cx);
        assert!(cx.palette().dark);
        assert_eq!(cx.palette(), super::setup::kept(Mode::Dark, cx));
        assert_eq!(cx.palette().mono_font_family.as_ref(), "Mono Family");
    });
}

/// A face as the frozen table writes it: ink as `#rrggbbaa`, then the
/// weight and the slant when set, or `-` for no face at all.
fn face(style: Option<gpui::HighlightStyle>) -> String {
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

/// Every name a query can capture is drawn in its frozen face, in both
/// modes, a dotted name falling back to the name before its last dot. The
/// table was the library's theme, taken while the two agreed exactly.
#[gpui::test]
fn code_is_coloured_as_the_table_says(cx: &mut TestAppContext) {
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
    let drawn = cx.update(|cx| {
        crate::init(cx);
        let mut lines = Vec::new();
        for name in NAMES.iter().chain(&fallbacks) {
            let mut faces = Vec::new();
            for mode in [Mode::Dark, Mode::Light] {
                set_mode(mode, None, cx);
                faces.push(face(cx.palette().syntax.style(name)));
            }
            lines.push(format!("{name:?} {} | {}", faces[0], faces[1]));
        }
        lines
    });
    for (drawn, frozen) in drawn.iter().zip(FACES.lines()) {
        assert_eq!(drawn, frozen.trim());
    }
    assert_eq!(drawn.len(), FACES.lines().count());
}

/// Each captured name's face on the dark page, then on the light one.
const FACES: &str = "\
    \"attribute\" #7faef9ff | #957931ff
    \"boolean\" #cc9e00ff | #c5060bff
    \"comment\" #9d9d9dff | #007fffff
    \"comment.doc\" #9d9d9dff | #007fffff
    \"constant\" #cc9e00ff | #c5060bff
    \"constructor\" #cba6f7ff | #0433ffff
    \"embedded\" #cacccaff | #333333ff
    \"emphasis\" none italic | none italic
    \"emphasis.strong\" none w700 | none w700
    \"enum\" - | -
    \"function\" #b3c5f3ff | #0000a2ff
    \"hint\" - | -
    \"keyword\" #87b1f6ff | #0433ffff
    \"label\" - | -
    \"link_text\" #419cffff normal | #0000a2ff normal
    \"link_uri\" #7faef9ff italic | #6a7293ff italic
    \"number\" #cc9e00ff | #0433ffff
    \"operator\" - | -
    \"predictive\" - | -
    \"preproc\" - | -
    \"primary\" - | -
    \"property\" #bcc4e0ff | #333333ff
    \"punctuation\" - | -
    \"punctuation.bracket\" - | -
    \"punctuation.delimiter\" - | -
    \"punctuation.list_marker\" - | -
    \"punctuation.special\" - | -
    \"string\" #a3e09fff | #036a07ff
    \"string.escape\" #68dc7cff | #036a07ff
    \"string.regex\" #68dc7cff | #036a07ff
    \"string.special\" #a3e09fff | #d21f07ff
    \"string.special.symbol\" #a3e09fff | #d21f07ff
    \"tag\" #419cffff | #0433ffff
    \"tag.doctype\" #419cffff | #0433ffff
    \"text.code.span\" #a3e09fff | #6f42c1ff
    \"text.literal\" #a3e09fff | #6f42c1ff
    \"title\" #cc9e00ff w600 | #0433ffff
    \"type\" #cba6f7ff | #6f42c1ff
    \"variable\" - | #333333ff
    \"variable.special\" #419cffff | #c5060bff
    \"variant\" - | -
    \"function.method.builtin\" #b3c5f3ff | #0000a2ff
    \"keyword.modifier\" #87b1f6ff | #0433ffff
    \"string.special.url\" #a3e09fff | #036a07ff
    \"nothing.at.all\" - | -
    \"\" - | -
";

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
