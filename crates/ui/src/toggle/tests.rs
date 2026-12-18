//! A switch's words: lettered at the chrome size, and flipping it.

use super::labelled_toggle;
use crate::Layout as _;
use crate::tokens;
use gpui::{
    Context, Entity, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, div,
};

const WORDS: &str = "Let programs on this machine control onehand";

struct Probe {
    on: bool,
    locked: bool,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        div()
            .v_flex()
            .items_start()
            .child(
                div()
                    .debug_selector(|| "words".into())
                    .text_size(tokens::CHROME_TEXT)
                    .child(WORDS),
            )
            .child(
                div().h_flex().child(
                    labelled_toggle(
                        "probe",
                        self.on,
                        WORDS,
                        self.locked,
                        move |on: &bool, _, cx| me.update(cx, |p, _| p.on = *on),
                        cx,
                    )
                    .debug_selector(|| "toggle".into()),
                ),
            )
    }
}

fn drawn(locked: bool, cx: &mut TestAppContext) -> (Entity<Probe>, &mut gpui::VisualTestContext) {
    cx.update(crate::init);
    cx.add_window_view(move |_, _| Probe { on: false, locked })
}

#[gpui::test]
fn a_switchs_words_take_the_chrome_size(cx: &mut TestAppContext) {
    let (_, cx) = drawn(false, cx);
    cx.run_until_parked();
    let words = cx.debug_bounds("words").expect("words drawn").size.width;
    let toggle = cx.debug_bounds("toggle").expect("toggle drawn").size.width;
    // The switch's track, 28px, and the gap after it. Lettered a step over
    // the chrome, the words alone ran about 25px wider than this.
    let off = (f32::from(toggle) - f32::from(words) - 28. - 8.).abs();
    assert!(
        off < 1.,
        "toggle {toggle:?} against words {words:?}: off by {off}"
    );
}

#[gpui::test]
fn a_switchs_words_flip_it_unless_it_is_locked(cx: &mut TestAppContext) {
    for locked in [false, true] {
        let (probe, cx) = drawn(locked, cx);
        cx.run_until_parked();
        let toggle = cx.debug_bounds("toggle").expect("toggle drawn");
        // Near the words' end, well past the track.
        let at = gpui::point(toggle.right() - gpui::px(4.), toggle.center().y);
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            probe.read_with(cx, |p, _| p.on),
            !locked,
            "locked: {locked}"
        );
    }
}

mod switch {
    use super::super::{Locked as _, heard, toggle};
    use crate::inert::inert;
    use gpui::{
        Context, Element as _, InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent,
        Keystroke, Modifiers, ParentElement as _, Render, StatefulInteractiveElement as _,
        Styled as _, TestAppContext, VisualTestContext, Window, accesskit, div, point, px,
    };
    use std::{cell::Cell, rc::Rc};

    /// A switch in a pressable parent, counting flips and parent presses.
    struct Harness {
        on: bool,
        locked: bool,
        flips: Rc<Cell<usize>>,
        parent: Rc<Cell<usize>>,
    }

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (flips, parent) = (self.flips.clone(), self.parent.clone());
            let on = self.on;
            div()
                .id("parent")
                .tab_group()
                .size(px(100.))
                .on_click(move |_, _, _| parent.set(parent.get() + 1))
                .child(
                    toggle("switch", on)
                        .locked(self.locked)
                        .on_click(move |now, _, _| {
                            assert_eq!(*now, !on);
                            flips.set(flips.get() + 1);
                        }),
                )
        }
    }

    fn harness(
        on: bool,
        locked: bool,
        cx: &mut TestAppContext,
    ) -> (&mut VisualTestContext, Rc<Cell<usize>>, Rc<Cell<usize>>) {
        cx.update(crate::init);
        let (flips, parent) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let (_, cx) = cx.add_window_view({
            let (flips, parent) = (flips.clone(), parent.clone());
            move |_, _| Harness {
                on,
                locked,
                flips,
                parent,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (cx, flips, parent)
    }

    fn press_key(cx: &mut VisualTestContext, key: &str) {
        let keystroke = Keystroke::parse(key).expect("a key");
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }

    /// A press flips it once, to the other state, and gives it focus.
    #[gpui::test]
    fn a_press_flips_a_switch_once_and_focuses_it(cx: &mut TestAppContext) {
        for on in [false, true] {
            let (cx, flips, _) = harness(on, false, cx);
            cx.simulate_click(point(px(10.), px(8.)), Modifiers::default());
            assert_eq!(flips.get(), 1, "on: {on}");
            cx.update(|window, cx| assert!(window.focused(cx).is_some()));
        }
    }

    /// Tab reaches it; Enter and Space each flip it.
    #[gpui::test]
    fn the_keyboard_reaches_a_switch_and_flips_it(cx: &mut TestAppContext) {
        let (cx, flips, _) = harness(false, false, cx);
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| assert!(window.focused(cx).is_some()));
        press_key(cx, "enter");
        press_key(cx, "space");
        assert_eq!(flips.get(), 2);
    }

    /// Locked, a press flips nothing, reaches nothing under it, and Tab
    /// passes it by.
    #[gpui::test]
    fn a_locked_switch_takes_no_press_and_no_focus(cx: &mut TestAppContext) {
        let (cx, flips, parent) = harness(false, true, cx);
        cx.simulate_click(point(px(10.), px(8.)), Modifiers::default());
        assert_eq!((flips.get(), parent.get()), (0, 0));
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| assert!(window.focused(cx).is_none()));
    }

    /// A screen reader hears a switch, on or off, by its name; locked, as
    /// unavailable.
    #[gpui::test]
    fn a_screen_reader_hears_a_switch_its_state_and_its_lock(cx: &mut TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|_, _| {
            for (on, locked) in [(true, false), (false, true)] {
                let mut node = accesskit::Node::new(accesskit::Role::Switch);
                inert(heard("s".into(), on, Some("Wi-Fi".into())), locked)
                    .into_element()
                    .write_a11y_info(&mut node);
                assert_eq!(node.role(), accesskit::Role::Switch);
                assert_eq!(node.label(), Some("Wi-Fi"));
                let toggled = match on {
                    true => accesskit::Toggled::True,
                    false => accesskit::Toggled::False,
                };
                assert_eq!(node.toggled(), Some(toggled));
                assert_eq!(node.is_disabled(), locked);
            }
        });
    }

    /// A switch is a 28 by 16 track, gpui-component's small switch's; the
    /// thumb, 12 across, rests at the track's start off and its end on.
    #[gpui::test]
    fn a_switch_is_its_track_and_its_thumb_rests_at_an_end(cx: &mut TestAppContext) {
        for (on, from_start) in [(false, 2.), (true, 14.)] {
            let (cx, _, _) = harness(on, false, cx);
            let track = cx.debug_bounds("switch-track").expect("drawn");
            let thumb = cx.debug_bounds("switch-thumb").expect("drawn");
            assert_eq!(track.size, gpui::size(px(28.), px(16.)), "on: {on}");
            assert_eq!(thumb.origin.x - track.origin.x, px(from_start), "on: {on}");
            assert_eq!(thumb.size.width, px(12.));
        }
    }
}
