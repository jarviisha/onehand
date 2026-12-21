//! A tooltip's box at the room gpui-component 0.8.0's took, and how a
//! tooltip on gpui's own `.tooltip()` comes and goes: shown after its delay,
//! put away by a key, by a press until the pointer moves on, by its trigger
//! leaving the frame, and by a dialog or sheet coming over it.

use super::{Tip, tip, tooltip_guard};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyView, App, Context, InteractiveElement as _, IntoElement, KeyBinding, Modifiers,
    MouseButton, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, VisualTestContext, Window, actions, div, point, px, size,
};
use std::time::Duration;

actions!(tip_test, [Open]);

/// A box drawing `view` where it can be measured.
struct Holder(AnyView);

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_start()
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "held".into())
                    .child(self.0.clone()),
            )
            .key_context("Tips")
    }
}

fn measured(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut App) -> AnyView,
) -> gpui::Bounds<gpui::Pixels> {
    let (_, vcx) = cx.add_window_view(|window, cx| Holder(build(window, cx)));
    // Twice: a key is looked up in the frame drawn before.
    for _ in 0..2 {
        vcx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    vcx.debug_bounds("held").expect("drawn")
}

#[gpui::test]
fn a_tip_takes_the_librarys_room(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| cx.bind_keys([KeyBinding::new("ctrl-o", Open, Some("Tips"))]));

    let words = "Open the file under the pointer";
    let ours = measured(cx, |w, cx| Tip::new(words).build(w, cx));
    assert_eq!(ours.size, size(px(303.), px(52.5)), "words");

    let ours = measured(cx, |w, cx| {
        Tip::new(words).action(&Open, Some("Tips")).build(w, cx)
    });
    assert_eq!(ours.size, size(px(359.), px(52.5)), "words and a key");
    let bare = measured(cx, |w, cx| Tip::new(words).build(w, cx));
    assert!(ours.size.width > bare.size.width, "the key is drawn");

    let ours = measured(cx, |w, cx| {
        Tip::element(|_, _| div().w(px(120.)).h(px(40.))).build(w, cx)
    });
    assert_eq!(ours.size, size(px(162.), px(70.)), "drawn");
}

/// Long words wrap, an unbroken path too, rather than run past the window.
#[gpui::test]
fn a_long_plain_tip_wraps(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let short = measured(cx, |w, cx| Tip::new("Says").build(w, cx));
    for words in ["word ".repeat(60), "crates/".repeat(40)] {
        let long = measured(cx, |w, cx| Tip::new(words).build(w, cx));
        assert!(long.size.width < px(440.), "{long:?}");
        assert!(long.size.height > short.size.height, "{long:?}");
    }
}

/// A trigger with a tooltip; shown or not; a dialog over it or not.
struct Stage {
    shown: bool,
    layered: bool,
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let guard = tooltip_guard(self.layered, window, cx);
        div()
            .size_full()
            .relative()
            .when(self.shown, |d| {
                d.child(
                    div()
                        .id("trigger")
                        .w(px(40.))
                        .h(px(20.))
                        .tooltip(tip(|w, cx| Tip::new("Says what it does").build(w, cx))),
                )
            })
            .when(self.layered, |d| {
                d.child(div().absolute().inset_0().occlude())
            })
            .child(guard)
    }
}

fn stage(cx: &mut TestAppContext) -> (gpui::Entity<Stage>, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.update(super::put_tooltips_away);
    let (view, vcx) = cx.add_window_view(|_, _| Stage {
        shown: true,
        layered: false,
    });
    draw(vcx);
    (view, vcx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn rest_on(cx: &mut VisualTestContext, x: f32) {
    cx.simulate_mouse_move(point(px(x), px(10.)), None, Modifiers::default());
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    draw(cx);
}

fn showing(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("tooltip").is_some()
}

#[gpui::test]
fn it_shows_after_its_delay(cx: &mut TestAppContext) {
    let (_, cx) = stage(cx);
    cx.simulate_mouse_move(point(px(10.), px(10.)), None, Modifiers::default());
    draw(cx);
    assert!(!showing(cx), "not at once");
    cx.executor().advance_clock(Duration::from_millis(600));
    draw(cx);
    assert!(showing(cx));
}

#[gpui::test]
fn a_key_puts_it_away(cx: &mut TestAppContext) {
    let (_, cx) = stage(cx);
    rest_on(cx, 10.);
    assert!(showing(cx));
    cx.simulate_keystrokes("a");
    draw(cx);
    assert!(!showing(cx));
}

#[gpui::test]
fn a_press_puts_it_away_until_the_pointer_moves_on(cx: &mut TestAppContext) {
    let (_, cx) = stage(cx);
    rest_on(cx, 10.);
    assert!(showing(cx));
    cx.simulate_mouse_down(
        point(px(10.), px(10.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    assert!(!showing(cx), "the press");
    cx.simulate_mouse_up(
        point(px(10.), px(10.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    rest_on(cx, 11.);
    assert!(!showing(cx), "a tremble shows none");
    rest_on(cx, 100.);
    rest_on(cx, 20.);
    assert!(showing(cx), "left and back, it shows");
}

#[gpui::test]
fn a_trigger_leaving_the_frame_takes_it_away(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    rest_on(cx, 10.);
    assert!(showing(cx));
    view.update(cx, |s, cx| {
        s.shown = false;
        cx.notify();
    });
    draw(cx);
    assert!(!showing(cx));
}

#[gpui::test]
fn a_dialog_coming_over_it_takes_it_away(cx: &mut TestAppContext) {
    let (view, cx) = stage(cx);
    rest_on(cx, 10.);
    assert!(showing(cx));
    view.update(cx, |s, cx| {
        s.layered = true;
        cx.notify();
    });
    draw(cx);
    assert!(!showing(cx));
}

/// A press resting in one window keeps tips away there alone; a closed
/// window's state goes with it.
#[gpui::test]
fn a_press_keeps_tips_away_in_its_own_window(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let stage = |_: &mut Window, _: &mut Context<Stage>| Stage {
        shown: true,
        layered: false,
    };
    let one = cx.add_window(stage);
    let two = cx.add_window(stage);
    let one = VisualTestContext::from_window(one.into(), cx).into_mut();
    draw(one);
    one.simulate_mouse_down(
        point(px(10.), px(10.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    let kept_away = |window: &mut Window, cx: &mut gpui::App| {
        tip(|w, cx| Tip::new("Says").build(w, cx))(window, cx).entity_type()
            == std::any::TypeId::of::<super::Nothing>()
    };
    assert!(one.update(kept_away), "the window pressed in");
    let two_id = two.window_id();
    let mut two = VisualTestContext::from_window(two.into(), cx);
    assert!(!two.update(kept_away), "another window");
    two.update(|window, _| window.remove_window());
    two.run_until_parked();
    assert!(
        !cx.read(|cx| cx.global::<super::Overlays>().layered.contains_key(&two_id)),
        "a closed window forgotten"
    );
}
