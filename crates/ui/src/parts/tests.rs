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
