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

/// A floating surface is drawn as the library's popover was: the popover
/// fill and ink, the control corner, and a lift of a 1px ring of thinned ink
/// over two tight black shadows, in both modes. The lift was the library's,
/// taken while the two agreed exactly.
#[gpui::test]
fn a_floating_surface_is_lifted_off_the_page(cx: &mut gpui::TestAppContext) {
    use super::FloatingSurface as _;
    use gpui::{Styled as _, px};
    cx.update(|cx| {
        crate::init(cx);
        for mode in [crate::Mode::Light, crate::Mode::Dark] {
            crate::set_mode(mode, None, cx);
            let p = crate::Paint::palette(&*cx);
            let layer = |color: gpui::Hsla, y: f32, blur: f32, spread: f32| gpui::BoxShadow {
                color,
                offset: gpui::point(px(0.), px(y)),
                blur_radius: px(blur),
                spread_radius: px(spread),
                inset: false,
            };
            let black = gpui::Hsla {
                h: 0.,
                s: 0.,
                l: 0.,
                a: 0.1,
            };
            let mut want = div()
                .bg(p.popover)
                .text_color(p.popover_foreground)
                .shadow(vec![
                    layer(p.foreground.opacity(0.1), 0., 0., 1.),
                    layer(black, 4., 3., -1.),
                    layer(black, 2., 2., -2.),
                ])
                .rounded(p.radius);
            let mut ours = div().floating_surface(cx);
            assert_eq!(
                format!("{:?}", ours.style()),
                format!("{:?}", want.style()),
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

    /// A badge and a small tag.
    struct Pairs;

    impl Render for Pairs {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            window.set_rem_size(px(16.));
            let p = crate::Paint::palette(&**cx);
            let tint = crate::Tint {
                fill: p.secondary,
                ink: p.secondary_foreground,
            };
            let edge = crate::badge_edge(tint);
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
                .child(cell(
                    "ours tag",
                    crate::outlined_tag(tint.fill, tint.ink, edge)
                        .child("3 of 5")
                        .into_any_element(),
                ))
        }
    }

    /// A badge and a small tag take the room the library's tag took.
    #[gpui::test]
    fn a_badge_takes_the_room_the_library_tag_took(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pairs);
        cx.run_until_parked();
        for (name, w, h) in [("ours badge", 94., 15.5), ("ours tag", 50., 18.5)] {
            let ours = cx.debug_bounds(name).expect("drawn").size;
            assert_eq!(ours, gpui::size(px(w), px(h)), "{name}");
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

    /// A key reads as the library's key cap read it, off macOS: macOS shows
    /// symbols of its own, which no machine here has read.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_key_reads_as_the_library_cap_read_it() {
        const LABELS: [&str; 21] = [
            "A",
            "Ctrl+A",
            "Alt+Shift+X",
            "Win+K",
            "Ctrl+Alt+Shift+Win+Z",
            "Enter",
            "Esc",
            "Backspace",
            "Delete",
            "Page Down",
            "Page Up",
            "Left",
            "Right",
            "Up",
            "Down",
            "Space",
            "Tab",
            "F12",
            "Ctrl+-",
            "Shift+=",
            "Home",
        ];
        for (stroke, label) in STROKES.iter().zip(LABELS) {
            let stroke = Keystroke::parse(stroke).expect("a keystroke");
            assert_eq!(super::super::key_label(&stroke), label, "{stroke:?}");
        }
    }

    /// A cap, a short one and a bare key.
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
                    "ours short",
                    crate::key_cap(Keystroke::parse("a").expect("a keystroke")).into_any_element(),
                ))
                .child(cell(
                    "ours bare",
                    crate::key_cap(stroke()).bare().into_any_element(),
                ))
        }
    }

    /// A cap takes the room the library's took, bare or capped.
    #[gpui::test]
    fn a_key_cap_takes_the_room_the_library_cap_took(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pairs);
        cx.run_until_parked();
        for (name, w, h) in [
            ("ours cap", 103., 16.),
            ("ours short", 20., 16.),
            ("ours bare", 116., 26.),
        ] {
            let ours = cx.debug_bounds(name).expect("drawn").size;
            assert_eq!(ours, gpui::size(px(w), px(h)), "{name}");
        }
    }
}

mod waiting {
    use gpui::{
        AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    };

    /// The waiting mark at each height.
    struct Pairs;

    impl Render for Pairs {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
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
                .child(cell(
                    "ours meta",
                    crate::spinner().beside_meta().into_any_element(),
                ))
                .child(cell(
                    "ours chrome",
                    crate::spinner().beside_chrome().into_any_element(),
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
        for (name, side) in [
            ("ours plain", 16.),
            ("ours meta", 12.),
            ("ours chrome", 14.),
        ] {
            let ours = cx.debug_bounds(name).expect("drawn").size;
            assert_eq!(ours, gpui::size(px(side), px(side)), "{name}");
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

    /// A prompt's bubble, each in a parent of its own, capped by the parent
    /// and by its own width.
    struct Pairs;

    impl Render for Pairs {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            window.set_rem_size(px(16.));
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
                .child(cell(
                    "ours full",
                    ours(rems(40.)).max_w_full().into_any_element(),
                ))
                .child(cell("ours narrow", ours(rems(8.)).into_any_element()))
        }
    }

    /// A prompt's bubble takes the room the library's muted bubble took,
    /// capped by its parent, by the caller, or by its own width.
    #[gpui::test]
    fn a_prompt_bubble_takes_the_room_the_library_bubble_took(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pairs);
        cx.run_until_parked();
        for (name, h) in [
            ("ours capped", 291.),
            ("ours full", 228.),
            ("ours narrow", 690.),
        ] {
            let ours = cx.debug_bounds(name).expect("drawn").size;
            assert_eq!(ours, gpui::size(px(300.), px(h)), "{name}");
        }
    }

    /// A prompt's bubble is as round as the library's, 10px on the control
    /// corner, in the muted fill it read.
    #[gpui::test]
    fn a_prompt_bubble_is_as_round_as_the_library_bubble(cx: &mut TestAppContext) {
        use crate::Paint as _;
        cx.update(crate::init);
        cx.update(|cx| {
            let palette = cx.palette();
            assert_eq!(palette.radius * super::super::BUBBLE_ROUNDING, px(10.));
            assert_eq!(palette.bubble_fill, palette.muted);
        });
    }
}
