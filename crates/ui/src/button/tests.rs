use super::{Action, action};
use crate::{Refuses as _, Short as _, tokens};
use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, TestAppContext,
    VisualTestContext, Window, div, px,
};
use std::cell::Cell;
use std::rc::Rc;

struct One {
    refused: bool,
    pressed: Rc<Cell<usize>>,
}

impl Render for One {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let pressed = self.pressed.clone();
        let button: Action = action("one")
            .short()
            .label("Go")
            .refuses(self.refused.then_some("Not now"))
            .on_click(move |_, _, _| pressed.set(pressed.get() + 1));
        div().child(div().debug_selector(|| "one".into()).child(button))
    }
}

fn press(refused: bool, cx: &mut TestAppContext) -> usize {
    let pressed = Rc::new(Cell::new(0));
    let view = One {
        refused,
        pressed: pressed.clone(),
    };
    cx.update(crate::init);
    let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| view);
    cx.run_until_parked();
    let at = cx.debug_bounds("one").expect("drawn").center();
    cx.simulate_click(at, gpui::Modifiers::none());
    pressed.get()
}

/// A refused action keeps its press from running, as a disabled one does.
#[gpui::test]
fn a_refused_action_does_not_run_its_press(cx: &mut TestAppContext) {
    assert_eq!(press(true, cx), 0);
}

/// The same action, not refused, runs it: the check above is not passing for
/// a click that missed.
#[gpui::test]
fn an_action_runs_its_press(cx: &mut TestAppContext) {
    assert_eq!(press(false, cx), 1);
}

/// A short action stands at the control height, the row of dense chrome.
#[gpui::test]
fn a_short_action_stands_at_the_control_height(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| One {
        refused: false,
        pressed: Rc::default(),
    });
    cx.run_until_parked();
    let height = cx.debug_bounds("one").expect("drawn").size.height;
    assert_eq!(height, tokens::CONTROL_H.to_pixels(px(16.)));
}

/// A removing button's words take the danger ink, on the secondary fill.
#[gpui::test]
fn a_removing_action_words_take_the_danger_ink(cx: &mut gpui::TestAppContext) {
    use gpui::Styled as _;
    cx.update(crate::init);
    cx.update(|cx| {
        let mut button = crate::action("remove").label("Remove…").removes(cx);
        assert_eq!(
            button.style().text.color,
            Some(crate::status_ink(cx).danger)
        );
    });
}

/// Each variant's colours at every step agree with what the library's button
/// drew from the same palette, in both modes.
mod looks {
    use super::super::look::{Colors, Step, Variant};
    use crate::Paint as _;
    use crate::palette::{Mode, set_mode};
    use gpui::{Hsla, TestAppContext};
    use gpui_component::{ActiveTheme as _, Colorize as _};

    type Want = (Hsla, Hsla, Hsla);

    /// The library's colours for `variant` at rest, hovered, pressed, chosen
    /// and refusing, from its own theme.
    fn library(variant: Variant, own: (Hsla, Hsla, Hsla, Hsla), cx: &gpui::App) -> [Want; 5] {
        let t = cx.theme();
        let off = t.muted_foreground.opacity(0.5);
        let clear = t.transparent;
        let (fill, ink, hover, active) = own;
        let steps = |bgs: [Hsla; 4], edge: Hsla, fgs: [Hsla; 4], refusing: (Hsla, Hsla)| {
            [
                (bgs[0], edge, fgs[0]),
                (bgs[1], edge, fgs[1]),
                (bgs[2], edge, fgs[2]),
                (bgs[3], edge, fgs[3]),
                (refusing.0, refusing.1, off),
            ]
        };
        match variant {
            Variant::Plain => steps(
                [t.button, t.button_hover, t.button_active, t.button_active],
                t.input,
                [t.button_foreground; 4],
                (t.input_background().opacity(0.5), t.input.opacity(0.5)),
            ),
            Variant::Primary => steps(
                [
                    t.button_primary,
                    t.button_primary_hover,
                    t.button_primary_active,
                    t.button_primary_active,
                ],
                t.primary,
                [t.button_primary_foreground; 4],
                (
                    t.button_primary.opacity(0.15),
                    t.button_primary.opacity(0.15),
                ),
            ),
            Variant::Secondary => steps(
                [
                    t.button_secondary,
                    t.button_secondary_hover,
                    t.button_secondary_active,
                    t.button_secondary_active,
                ],
                t.border,
                [t.button_secondary_foreground; 4],
                (
                    t.button_secondary.opacity(1.5),
                    t.button_secondary.opacity(1.5),
                ),
            ),
            Variant::Danger => steps(
                [
                    t.button_danger,
                    t.button_danger_hover,
                    t.button_danger_active,
                    t.button_danger_active,
                ],
                t.button_danger,
                [t.button_danger_foreground; 4],
                (t.button_danger.opacity(0.15), t.button_danger.opacity(0.15)),
            ),
            Variant::Ghost => steps(
                [
                    clear,
                    match t.mode.is_dark() {
                        true => t.accent.opacity(0.5),
                        false => t.accent,
                    },
                    t.button_active,
                    t.secondary_active,
                ],
                clear,
                [
                    t.secondary_foreground,
                    t.accent_foreground,
                    t.secondary_foreground,
                    t.secondary_foreground,
                ],
                (clear, clear),
            ),
            Variant::Link => steps(
                [clear; 4],
                clear,
                [t.link, t.link_hover, t.link_active, t.link_active],
                (clear, clear),
            ),
            Variant::Text => steps(
                [clear; 4],
                clear,
                [
                    t.foreground.opacity(0.9),
                    t.foreground,
                    t.foreground.opacity(0.7),
                    t.foreground.opacity(0.7),
                ],
                (clear, clear),
            ),
            Variant::Own(_) => steps(
                [fill.mix_oklab(clear, 0.2), hover, active, active],
                fill,
                [ink; 4],
                (fill.opacity(0.15), fill.opacity(0.15)),
            ),
        }
    }

    fn near(a: Hsla, b: Hsla) -> bool {
        let (a, b) = (a.to_rgb(), b.to_rgb());
        [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
            .iter()
            .all(|d| d.abs() < 2e-3)
    }

    #[gpui::test]
    fn every_variant_takes_the_library_buttons_colours(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(|cx| {
            crate::init(cx);
            for mode in [Mode::Dark, Mode::Light] {
                set_mode(mode, None, cx);
                let p = cx.palette();
                let own = (p.blue, p.yellow, p.green, p.red);
                let colors = Colors::new(cx)
                    .color(own.0)
                    .foreground(own.1)
                    .hover(own.2)
                    .active(own.3);
                for variant in [
                    Variant::Plain,
                    Variant::Primary,
                    Variant::Secondary,
                    Variant::Danger,
                    Variant::Ghost,
                    Variant::Link,
                    Variant::Text,
                    Variant::Own(colors),
                ] {
                    let ours: [Step; 5] = [
                        variant.rest(&p),
                        variant.hovered(&p),
                        variant.pressed(&p),
                        variant.chosen(&p),
                        variant.refusing(&p),
                    ];
                    let theirs = library(variant, own, cx);
                    for (i, (ours, theirs)) in ours.iter().zip(theirs).enumerate() {
                        let ours = (ours.bg, ours.border, ours.fg);
                        assert!(
                            near(ours.0, theirs.0)
                                && near(ours.1, theirs.1)
                                && near(ours.2, theirs.2),
                            "{mode:?} {variant:?} step {i}: ours {ours:?}, library {theirs:?}"
                        );
                    }
                }
            }
        });
    }

    /// A link alone is underlined at rest.
    #[gpui::test]
    fn only_a_link_is_underlined(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            let p = cx.palette();
            for variant in [Variant::Plain, Variant::Ghost, Variant::Text, Variant::Link] {
                assert_eq!(variant.rest(&p).underline, variant == Variant::Link);
            }
        });
    }
}

/// A button takes the room the library's button took, at each size, with
/// words and as an icon alone.
mod room {
    use super::super::{Action, action};
    use crate::Icon;
    use gpui::{
        Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, Window, div, px,
    };
    use gpui_component::Sizable as _;
    use gpui_component::button::Button;

    #[derive(Clone, Copy, Debug)]
    enum Step {
        XSmall,
        Small,
        Medium,
    }

    struct Pair {
        step: Step,
        words: bool,
        link: bool,
    }

    impl Render for Pair {
        #[expect(
            clippy::disallowed_methods,
            reason = "the library's button, as the oracle"
        )]
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use gpui_component::button::ButtonVariants as _;
            window.set_rem_size(px(16.));
            let ours: Action = action("ours").icon(Icon::Plus);
            let theirs =
                Button::new("theirs").icon(gpui_component::Icon::from(crate::glyph(Icon::Plus)));
            let (ours, theirs) = match self.words {
                true => (ours.label("Run it"), theirs.label("Run it")),
                false => (ours, theirs),
            };
            let (ours, theirs) = match self.link {
                true => (
                    ours.link().dropdown_caret(true),
                    theirs.link().dropdown_caret(true),
                ),
                false => (
                    ours.dropdown_caret(self.words),
                    theirs.dropdown_caret(self.words),
                ),
            };
            let (ours, theirs) = match self.step {
                Step::XSmall => (ours.xsmall_step(), theirs.xsmall()),
                Step::Small => (ours.small_step(), theirs.small()),
                Step::Medium => (ours, theirs),
            };
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(div().debug_selector(|| "ours".into()).child(ours))
                .child(div().debug_selector(|| "theirs".into()).child(theirs))
        }
    }

    #[gpui::test]
    fn a_button_takes_the_library_buttons_room(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(crate::init);
        for step in [Step::XSmall, Step::Small, Step::Medium] {
            for (words, link) in [(true, false), (false, false), (true, true)] {
                let (_, cx): (_, &mut VisualTestContext) =
                    cx.add_window_view(move |_, _| Pair { step, words, link });
                cx.run_until_parked();
                let ours = cx.debug_bounds("ours").expect("ours drawn").size;
                let theirs = cx.debug_bounds("theirs").expect("theirs drawn").size;
                assert_eq!(ours, theirs, "{step:?}, words {words}, link {link}");
            }
        }
    }
}

/// What a button does: the keyboard presses it, a refusal or its work keeps
/// a press from it and from what is under it, and its ring shows for the
/// keyboard alone.
mod behaviour {
    use super::super::action;
    use crate::Refuses as _;
    use gpui::{
        Context, InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
        Modifiers, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
        TestAppContext, VisualTestContext, Window, div, point, px,
    };
    use std::{cell::Cell, rc::Rc};

    struct Harness {
        refused: bool,
        loading: bool,
        presses: Rc<Cell<usize>>,
        parent: Rc<Cell<usize>>,
    }

    impl Render for Harness {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            window.set_rem_size(px(16.));
            let (presses, parent) = (self.presses.clone(), self.parent.clone());
            div()
                .id("parent")
                .tab_group()
                .size(px(200.))
                .on_click(move |_, _, _| parent.set(parent.get() + 1))
                .child(
                    action("button")
                        .label("Go")
                        .loading(self.loading)
                        .refuses(self.refused.then_some("Not now"))
                        .on_click(move |_, _, _| presses.set(presses.get() + 1)),
                )
        }
    }

    fn harness(
        refused: bool,
        loading: bool,
        cx: &mut TestAppContext,
    ) -> (&mut VisualTestContext, Rc<Cell<usize>>, Rc<Cell<usize>>) {
        cx.update(crate::init);
        let (presses, parent) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let (_, cx) = cx.add_window_view({
            let (presses, parent) = (presses.clone(), parent.clone());
            move |_, _| Harness {
                refused,
                loading,
                presses,
                parent,
            }
        });
        cx.run_until_parked();
        (cx, presses, parent)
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

    fn ring_shows(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds("focus-ring").is_some()
    }

    /// A press runs it once and does not focus it, so no ring is left.
    #[gpui::test]
    fn a_press_runs_once_and_leaves_no_ring(cx: &mut TestAppContext) {
        let (cx, presses, parent) = harness(false, false, cx);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
        assert_eq!((presses.get(), parent.get()), (1, 1));
        cx.update(|window, cx| assert!(window.focused(cx).is_none()));
        assert!(!ring_shows(cx));
    }

    /// Tab reaches it and shows its ring; Enter and Space each press it.
    #[gpui::test]
    fn the_keyboard_reaches_a_button_and_presses_it(cx: &mut TestAppContext) {
        let (cx, presses, _) = harness(false, false, cx);
        cx.update(|window, cx| window.focus_next(cx));
        assert!(ring_shows(cx));
        press_key(cx, "enter");
        press_key(cx, "space");
        assert_eq!(presses.get(), 2);
    }

    /// Refusing, a press runs nothing, reaches nothing under it, and Tab
    /// passes it by.
    #[gpui::test]
    fn a_refusing_button_takes_no_press_and_no_focus(cx: &mut TestAppContext) {
        let (cx, presses, parent) = harness(true, false, cx);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
        assert_eq!((presses.get(), parent.get()), (0, 0));
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| assert!(window.focused(cx).is_none()));
    }

    /// Loading, a press runs nothing and reaches nothing under it, and the
    /// keyboard still reaches it.
    #[gpui::test]
    fn a_loading_button_takes_no_press_but_keeps_its_focus(cx: &mut TestAppContext) {
        let (cx, presses, parent) = harness(false, true, cx);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
        assert_eq!((presses.get(), parent.get()), (0, 0));
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| assert!(window.focused(cx).is_some()));
        press_key(cx, "enter");
        assert_eq!(presses.get(), 0);
    }
}
