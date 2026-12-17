use super::key_cap_for;
use gpui::{Context, IntoElement, KeyBinding, Render, TestAppContext, Window, div};

gpui::actions!(parts_test, [Go]);

struct Empty;

impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The key shown for an action is the one bound to it now: rebound, the new
/// key shows, so a control never names a key that no longer does anything.
#[gpui::test]
fn a_key_cap_follows_a_rebinding(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| cx.bind_keys([KeyBinding::new("ctrl-g", Go, Some("Here"))]));
    let (_, cx) = cx.add_window_view(|_, _| Empty);
    let key = cx.update(|window, _| {
        key_cap_for(&Go, Some("Here"), window).map(|k| k.keystroke().key.clone())
    });
    assert_eq!(key.as_deref(), Some("g"));
    cx.update(|_, cx| {
        cx.clear_key_bindings();
        cx.bind_keys([KeyBinding::new("ctrl-j", Go, Some("Here"))]);
    });
    let key = cx.update(|window, _| {
        key_cap_for(&Go, Some("Here"), window).map(|k| k.keystroke().key.clone())
    });
    assert_eq!(key.as_deref(), Some("j"));
}

/// A floating surface is drawn as the library's popover is, fill, ink,
/// corner and lift, in both modes, while the library still draws popups of
/// its own beside it.
#[gpui::test]
fn a_floating_surface_matches_the_library_popover(cx: &mut gpui::TestAppContext) {
    cx.update(gpui_component::init);
    use super::FloatingSurface as _;
    use gpui::Styled as _;
    cx.update(|cx| {
        crate::init(cx);
        for mode in [crate::Mode::Light, crate::Mode::Dark] {
            crate::set_mode(mode, None, cx);
            let mut ours = div().floating_surface(cx);
            let mut theirs = gpui_component::ThemeStyled::popover_style(div(), cx);
            assert_eq!(
                format!("{:?}", ours.style()),
                format!("{:?}", theirs.style()),
                "{mode:?}"
            );
        }
    });
}

mod badge {
    use gpui::{
        AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    };

    /// A badge and a small tag, drawn by us and by the library side by side.
    struct Pairs;

    impl Render for Pairs {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            use crate::Layout as _;
            use gpui_component::Sizable as _;
            window.set_rem_size(px(16.));
            let p = crate::Paint::palette(&**cx);
            let tint = crate::Tint {
                fill: p.secondary,
                ink: p.secondary_foreground,
            };
            let edge = crate::badge_edge(tint);
            let theirs_badge = gpui_component::tag::Tag::custom(tint.fill, tint.ink, edge)
                .text_size(crate::tokens::MICRO_TEXT)
                .font_medium()
                .px_1p5()
                .py_0()
                .child("Needs review");
            let cell = |key: &'static str, child: AnyElement| {
                div()
                    .flex_none()
                    .debug_selector(move || key.into())
                    .child(child)
            };
            div()
                .flex()
                .items_start()
                .child(cell(
                    "ours badge",
                    crate::badge("Needs review", tint).into_any_element(),
                ))
                .child(cell("theirs badge", theirs_badge.into_any_element()))
                .child(cell(
                    "ours tag",
                    crate::outlined_tag(tint.fill, tint.ink, edge)
                        .child("3 of 5")
                        .into_any_element(),
                ))
                .child(cell(
                    "theirs tag",
                    gpui_component::tag::Tag::custom(tint.fill, tint.ink, edge)
                        .small()
                        .child("3 of 5")
                        .into_any_element(),
                ))
        }
    }

    /// A badge and a small tag take the room the library's tag took.
    #[gpui::test]
    fn a_badge_takes_the_room_the_library_tag_took(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(crate::init);
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pairs);
        cx.run_until_parked();
        for (ours, theirs) in [("ours badge", "theirs badge"), ("ours tag", "theirs tag")] {
            let ours = cx.debug_bounds(ours).expect("drawn").size;
            let theirs = cx.debug_bounds(theirs).expect("drawn").size;
            assert_eq!(ours, theirs);
            assert!(ours.height > px(0.) && ours.width > px(0.));
        }
    }
}

mod key_cap {
    use gpui::{
        AnyElement, Context, InteractiveElement as _, IntoElement, Keystroke, ParentElement as _,
        Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    };

    const STROKES: &[&str] = &[
        "a",
        "ctrl-a",
        "alt-shift-x",
        "cmd-k",
        "ctrl-alt-shift-cmd-z",
        "enter",
        "escape",
        "backspace",
        "delete",
        "pagedown",
        "pageup",
        "left",
        "right",
        "up",
        "down",
        "space",
        "tab",
        "f12",
        "ctrl--",
        "shift-=",
        "home",
    ];

    /// A key reads as the library's key cap read it, on this platform.
    #[test]
    fn a_key_reads_as_the_library_cap_read_it() {
        for stroke in STROKES {
            let stroke = Keystroke::parse(stroke).expect("a keystroke");
            assert_eq!(
                super::super::key_label(&stroke),
                gpui_component::kbd::Kbd::format(&stroke),
                "{stroke:?}"
            );
        }
    }

    /// A cap and a bare key, drawn by us and by the library side by side.
    struct Pairs;

    impl Render for Pairs {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            window.set_rem_size(px(16.));
            let stroke = || Keystroke::parse("ctrl-shift-p").expect("a keystroke");
            let cell = |key: &'static str, child: AnyElement| {
                div()
                    .flex_none()
                    .debug_selector(move || key.into())
                    .child(child)
            };
            div()
                .flex()
                .items_start()
                .child(cell(
                    "ours cap",
                    crate::key_cap(stroke()).px_2().into_any_element(),
                ))
                .child(cell(
                    "theirs cap",
                    gpui_component::kbd::Kbd::new(stroke())
                        .px_2()
                        .into_any_element(),
                ))
                .child(cell(
                    "ours short",
                    crate::key_cap(Keystroke::parse("a").expect("a keystroke")).into_any_element(),
                ))
                .child(cell(
                    "theirs short",
                    gpui_component::kbd::Kbd::new(Keystroke::parse("a").expect("a keystroke"))
                        .into_any_element(),
                ))
                .child(cell(
                    "ours bare",
                    crate::key_cap(stroke()).bare().into_any_element(),
                ))
                .child(cell(
                    "theirs bare",
                    gpui_component::kbd::Kbd::new(stroke())
                        .appearance(false)
                        .into_any_element(),
                ))
        }
    }

    /// A cap takes the room the library's took, bare or capped, and fills
    /// with the muted fill the library's cap read.
    #[gpui::test]
    fn a_key_cap_takes_the_room_the_library_cap_took(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(|cx| {
            crate::init(cx);
            for mode in [crate::Mode::Light, crate::Mode::Dark] {
                crate::set_mode(mode, None, cx);
                use gpui_component::ActiveTheme as _;
                assert_eq!(
                    crate::Paint::palette(&*cx).muted,
                    cx.theme().tokens.muted.color,
                    "{mode:?}"
                );
            }
        });
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pairs);
        cx.run_until_parked();
        for (ours, theirs) in [
            ("ours cap", "theirs cap"),
            ("ours short", "theirs short"),
            ("ours bare", "theirs bare"),
        ] {
            let ours = cx.debug_bounds(ours).expect("drawn").size;
            let theirs = cx.debug_bounds(theirs).expect("drawn").size;
            assert_eq!(ours, theirs);
            assert!(ours.width > px(0.));
        }
    }
}

mod waiting {
    use gpui::{
        AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    };

    /// The waiting mark at each height, drawn by us and by the library.
    struct Pairs;

    impl Render for Pairs {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use gpui_component::Sizable as _;
            use gpui_component::spinner::Spinner;
            window.set_rem_size(px(16.));
            let cell = |key: &'static str, child: AnyElement| {
                div()
                    .flex_none()
                    .debug_selector(move || key.into())
                    .child(child)
            };
            div()
                .flex()
                .items_start()
                .text_size(px(13.))
                .child(cell("ours plain", crate::spinner().into_any_element()))
                .child(cell("theirs plain", Spinner::new().into_any_element()))
                .child(cell(
                    "ours meta",
                    crate::spinner().beside_meta().into_any_element(),
                ))
                .child(cell(
                    "theirs meta",
                    Spinner::new().xsmall().into_any_element(),
                ))
                .child(cell(
                    "ours chrome",
                    crate::spinner().beside_chrome().into_any_element(),
                ))
                .child(cell(
                    "theirs chrome",
                    Spinner::new().small().into_any_element(),
                ))
        }
    }

    /// The waiting mark takes the room the library's spinner took at each
    /// height.
    #[gpui::test]
    fn a_waiting_mark_takes_the_room_the_library_spinner_took(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pairs);
        cx.run_until_parked();
        for name in ["plain", "meta", "chrome"] {
            let key = |side: &str| -> &'static str { format!("{side} {name}").leak() };
            let ours = cx.debug_bounds(key("ours")).expect("drawn").size;
            let theirs = cx.debug_bounds(key("theirs")).expect("drawn").size;
            assert_eq!(ours, theirs, "{name}");
        }
    }
}

mod bubble {
    use gpui::{
        AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, div, px, rems,
    };

    /// Long enough to wrap over many lines, so a width the bubble takes
    /// shows in the height of the fixed-width parent it sits in.
    const WORDS: &str = "Rename the storybook's views so each says what it shows, then run \
                         the tests and tell me which of them still fail and why. Then read \
                         each failure, find the change that broke it, and fix the cause, \
                         not the symptom, keeping every assertion that held before; say \
                         what you changed and what you could not check from here.";

    /// A prompt's bubble, drawn by us and by the library side by side, each
    /// in a parent of its own, capped by the parent and by its own width.
    struct Pairs;

    impl Render for Pairs {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use gpui_component::bubble::{Bubble, BubbleContent, BubbleVariant};
            window.set_rem_size(px(16.));
            let theirs = |max_w| {
                Bubble::new()
                    .with_variant(BubbleVariant::Muted)
                    .content(BubbleContent::new().max_w(max_w).text_size(rems(0.8125)))
                    .child(WORDS)
            };
            let ours = |max_w| crate::prompt_bubble(max_w, rems(0.8125)).child(WORDS);
            let cell = |key: &'static str, child: AnyElement| {
                div()
                    .w(px(300.))
                    .flex()
                    .flex_col()
                    .child(div().debug_selector(move || key.into()).child(child))
            };
            div()
                .flex()
                .items_start()
                .child(cell("ours capped", ours(rems(40.)).into_any_element()))
                .child(cell("theirs capped", theirs(rems(40.)).into_any_element()))
                .child(cell(
                    "ours full",
                    ours(rems(40.)).max_w_full().into_any_element(),
                ))
                .child(cell(
                    "theirs full",
                    theirs(rems(40.)).max_w_full().into_any_element(),
                ))
                .child(cell("ours narrow", ours(rems(8.)).into_any_element()))
                .child(cell("theirs narrow", theirs(rems(8.)).into_any_element()))
        }
    }

    /// A prompt's bubble takes the room the library's muted bubble took,
    /// capped by its parent, by the caller, or by its own width.
    #[gpui::test]
    fn a_prompt_bubble_takes_the_room_the_library_bubble_took(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(crate::init);
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pairs);
        cx.run_until_parked();
        for name in ["capped", "full", "narrow"] {
            let key = |side: &str| -> &'static str { format!("{side} {name}").leak() };
            let ours = cx.debug_bounds(key("ours")).expect("drawn").size;
            let theirs = cx.debug_bounds(key("theirs")).expect("drawn").size;
            assert_eq!(ours, theirs, "{name}");
        }
    }

    /// A prompt's bubble is as round as the library's, in the fill it read.
    #[gpui::test]
    fn a_prompt_bubble_is_as_round_as_the_library_bubble(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        use crate::Paint as _;
        use gpui_component::ActiveTheme as _;
        cx.update(crate::init);
        cx.update(|cx| {
            let palette = cx.palette();
            assert_eq!(
                palette.radius * super::super::BUBBLE_ROUNDING,
                cx.theme().radius_2xl()
            );
            assert_eq!(
                palette.bubble_fill,
                cx.theme().semantic_tokens().colors.muted
            );
        });
    }
}
