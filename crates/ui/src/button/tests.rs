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

/// Each variant's colours at every step agree with what gpui-component's button
/// drew from the same palette, in both modes.
mod looks {
    use super::super::look::{Colors, Step, Variant};
    use crate::Paint as _;
    use crate::palette::{Mode, set_mode};
    use gpui::{Hsla, TestAppContext};

    /// `ours` within 2e-3 a channel of a frozen `r,g,b,a`.
    fn near(ours: Hsla, frozen: &str) -> bool {
        let ours = ours.to_rgb();
        let frozen: Vec<f32> = frozen.split(',').map(|n| n.parse().unwrap()).collect();
        [ours.r, ours.g, ours.b, ours.a]
            .iter()
            .zip(&frozen)
            .all(|(a, b)| (a - b).abs() < 2e-3)
    }

    /// Every variant's fill, edge and ink at rest, hovered, pressed, chosen
    /// and refusing, in both modes, as gpui-component's buttons coloured them:
    /// taken while ours agreed within 2e-3 a channel.
    #[gpui::test]
    fn every_variant_takes_the_table_colours(cx: &mut TestAppContext) {
        let mut frozen = include_str!("frozen.txt").lines();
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
                for (name, variant) in [
                    ("plain", Variant::Plain),
                    ("primary", Variant::Primary),
                    ("secondary", Variant::Secondary),
                    ("danger", Variant::Danger),
                    ("ghost", Variant::Ghost),
                    ("link", Variant::Link),
                    ("text", Variant::Text),
                    ("own", Variant::Own(colors)),
                ] {
                    let ours: [Step; 5] = [
                        variant.rest(&p),
                        variant.hovered(&p),
                        variant.pressed(&p),
                        variant.chosen(&p),
                        variant.refusing(&p),
                    ];
                    for (i, ours) in ours.iter().enumerate() {
                        let line = frozen.next().expect("a frozen line a step");
                        let (head, inks) = line.split_once(": ").expect("a head");
                        assert_eq!(head, format!("{mode:?} {name} {i}"));
                        let inks: Vec<&str> = inks.split(' ').collect();
                        assert!(
                            near(ours.bg, inks[0])
                                && near(ours.border, inks[1])
                                && near(ours.fg, inks[2]),
                            "{line}: ours {:?} {:?} {:?}",
                            ours.bg,
                            ours.border,
                            ours.fg
                        );
                    }
                }
            }
        });
        assert!(frozen.next().is_none());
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

/// A button takes the room gpui-component's button took, at each size, with
/// words and as an icon alone, as a frozen table holds it.
mod room {
    use super::super::{Action, action};
    use crate::Icon;
    use gpui::{
        Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, Window, div, px,
    };

    #[derive(Clone, Copy, Debug)]
    enum Step {
        XSmall,
        Small,
        Medium,
    }

    struct One {
        step: Step,
        words: bool,
        link: bool,
    }

    impl Render for One {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            window.set_rem_size(px(16.));
            let ours: Action = action("ours").icon(Icon::Plus);
            let ours = match self.words {
                true => ours.label("Run it"),
                false => ours,
            };
            let ours = match self.link {
                true => ours.link().dropdown_caret(true),
                false => ours.dropdown_caret(self.words),
            };
            let ours = match self.step {
                Step::XSmall => ours.xsmall_step(),
                Step::Small => ours.small_step(),
                Step::Medium => ours,
            };
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(div().debug_selector(|| "ours".into()).child(ours))
        }
    }

    /// Width and height at each step, with words, alone, and as a link,
    /// as gpui-component's button took them.
    #[gpui::test]
    fn a_button_takes_the_table_room(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let room = [
            (Step::XSmall, [(86., 20.), (20., 20.), (76., 15.)]),
            (Step::Small, [(105., 24.), (24., 24.), (87., 17.5)]),
            (Step::Medium, [(121., 32.), (32., 32.), (99., 17.5)]),
        ];
        for (step, sizes) in room {
            for ((words, link), (w, h)) in [(true, false), (false, false), (true, true)]
                .into_iter()
                .zip(sizes)
            {
                let (_, cx): (_, &mut VisualTestContext) =
                    cx.add_window_view(move |_, _| One { step, words, link });
                cx.run_until_parked();
                let ours = cx.debug_bounds("ours").expect("ours drawn").size;
                assert_eq!(
                    ours,
                    gpui::size(px(w), px(h)),
                    "{step:?}, words {words}, link {link}"
                );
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
        press_key(cx, "tab");
        cx.update(|window, cx| window.focus_next(cx));
        assert!(ring_shows(cx));
        press_key(cx, "enter");
        press_key(cx, "space");
        assert_eq!(presses.get(), 2);
    }

    /// Focus the app moved after a press of the pointer, as a dialog does on
    /// opening, shows no ring until a key is pressed.
    #[gpui::test]
    fn focus_moved_without_the_keyboard_shows_no_ring(cx: &mut TestAppContext) {
        let (cx, _, _) = harness(false, false, cx);
        cx.simulate_click(point(px(150.), px(150.)), Modifiers::none());
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| assert!(window.focused(cx).is_some()));
        assert!(!ring_shows(cx));
        press_key(cx, "tab");
        assert!(ring_shows(cx));
    }

    /// A popup's row the keyboard reaches shows no ring beside its list's
    /// own fill.
    #[gpui::test]
    fn a_popup_row_shows_no_ring(cx: &mut TestAppContext) {
        struct Listed;
        impl Render for Listed {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().child(action("row").label("Go").popup_row())
            }
        }
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| Listed);
        press_key(cx, "tab");
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| assert!(window.focused(cx).is_some()));
        assert!(!ring_shows(cx));
    }

    /// Its ring takes the button's own box, edge and all, so nothing that
    /// cuts flush against the button cuts the ring.
    #[gpui::test]
    fn the_ring_stays_inside_the_button(cx: &mut TestAppContext) {
        struct Edged;
        impl Render for Edged {
            fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                window.set_rem_size(px(16.));
                div().p_4().child(
                    action("edged")
                        .secondary()
                        .label("Go")
                        .border_1()
                        .debug_selector(|| "edged".into()),
                )
            }
        }
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| Edged);
        press_key(cx, "tab");
        cx.update(|window, cx| window.focus_next(cx));
        assert!(ring_shows(cx));
        assert_eq!(cx.debug_bounds("focus-ring"), cx.debug_bounds("edged"));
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
