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

/// What each role draws at each state, in both modes.
mod looks {
    use super::super::{Colors, Held, Step, Variant};
    use crate::Paint as _;
    use crate::palette::{Mode, set_mode};
    use gpui::{Hsla, TestAppContext};

    const ROLES: [(&str, Variant); 9] = [
        ("primary", Variant::Primary),
        ("secondary", Variant::Secondary),
        ("removes", Variant::Removes),
        ("danger", Variant::Danger),
        ("ghost", Variant::Ghost),
        ("quiet-muted", Variant::QuietMuted),
        ("quiet-warning", Variant::QuietWarning),
        ("link", Variant::Link),
        ("text", Variant::Text),
    ];

    /// `ours` within 2e-3 a channel of a frozen `r,g,b,a`.
    fn near(ours: Hsla, frozen: &str) -> bool {
        let ours = ours.to_rgb();
        let frozen: Vec<f32> = frozen.split(',').map(|n| n.parse().unwrap()).collect();
        [ours.r, ours.g, ours.b, ours.a]
            .iter()
            .zip(&frozen)
            .all(|(a, b)| (a - b).abs() < 2e-3)
    }

    /// A role's steps: at rest, hovered, pressed, held each way, refusing.
    fn steps(variant: Variant, p: &crate::Palette) -> [(&'static str, Step); 7] {
        [
            ("rest", variant.rest(p)),
            ("hovered", variant.hovered(p)),
            ("pressed", variant.pressed(p)),
            ("selected", variant.held(Held::Selected, p)),
            ("open", variant.held(Held::Open, p)),
            ("highlighted", variant.held(Held::Highlighted, p)),
            ("refusing", variant.refusing(None, p)),
        ]
    }

    /// Every role's fill and ink at every state, in both modes: a colour of a
    /// shared button moves only on purpose.
    #[gpui::test]
    fn every_role_takes_the_table_colours(cx: &mut TestAppContext) {
        let mut frozen = include_str!("frozen.txt").lines();
        cx.update(|cx| {
            crate::init(cx);
            for mode in [Mode::Dark, Mode::Light] {
                set_mode(mode, None, cx);
                let p = cx.palette();
                let own = Colors::new(cx)
                    .color(p.blue)
                    .foreground(p.yellow)
                    .hover(p.green)
                    .active(p.red);
                for (name, variant) in ROLES.into_iter().chain([("own", Variant::Own(own))]) {
                    for (state, ours) in steps(variant, &p) {
                        let line = frozen.next().expect("a frozen line a state");
                        let (head, inks) = line.split_once(": ").expect("a head");
                        assert_eq!(head, format!("{mode:?} {name} {state}"));
                        let (bg, fg) = inks.split_once(' ').expect("a fill and an ink");
                        assert!(near(ours.bg, bg) && near(ours.fg, fg), "{line}: {ours:?}");
                    }
                }
            }
        });
        assert!(frozen.next().is_none());
    }

    /// Pointed at, held and refusing each look like none of the others nor
    /// like rest, for every role that can stand so.
    #[gpui::test]
    fn each_state_is_told_apart(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            for mode in [Mode::Dark, Mode::Light] {
                set_mode(mode, None, cx);
                let p = cx.palette();
                for (name, variant) in ROLES {
                    let mut seen = vec![
                        ("rest", variant.rest(&p)),
                        ("hovered", variant.hovered(&p)),
                        ("refusing", variant.refusing(None, &p)),
                    ];
                    // A link is never held, and a tab's name, held, stands on
                    // its tab's fill.
                    if !variant.bare() {
                        assert_ne!(variant.pressed(&p), variant.rest(&p), "{mode:?} {name}");
                        assert_ne!(variant.pressed(&p), variant.hovered(&p), "{mode:?} {name}");
                        seen.push(("held", variant.held(Held::Selected, &p)));
                    }
                    for (i, (a, one)) in seen.iter().enumerate() {
                        for (b, other) in &seen[i + 1..] {
                            assert_ne!(one, other, "{mode:?} {name}: {a} is {b}");
                        }
                    }
                }
            }
        });
    }

    /// Held in more than one way, the choice in force is what shows.
    #[test]
    fn a_choice_shows_over_an_open_menu_and_a_highlight() {
        assert_eq!(Held::of(false, false, false), None);
        assert_eq!(Held::of(true, true, true), Some(Held::Selected));
        assert_eq!(Held::of(false, true, true), Some(Held::Open));
        assert_eq!(Held::of(false, false, true), Some(Held::Highlighted));
    }

    /// The way back starts its line alone, so it is no ghost.
    #[test]
    fn the_way_back_is_filled() {
        let back = crate::back_link("back", "Issues");
        assert_eq!(back.variant, Variant::Secondary);
    }

    /// A link alone is underlined at rest.
    #[gpui::test]
    fn only_a_link_is_underlined(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            let p = cx.palette();
            for (_, variant) in ROLES {
                assert_eq!(variant.rest(&p).underline, variant == Variant::Link);
            }
        });
    }
}

/// The room a button takes at each size, with words, alone, giving way,
/// wrapping and at work.
mod room {
    use super::super::{Action, Size, action};
    use crate::{Icon, Layout as _, tokens};
    use gpui::{
        AnyElement, App, Bounds, Context, InteractiveElement as _, IntoElement, ParentElement as _,
        Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px, rems,
    };

    const LONG: &str = "Give this session's branch back to the workspace";

    struct Drawn<F>(F);

    impl<F: Fn(&App) -> AnyElement + 'static> Render for Drawn<F> {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            (self.0)(cx)
        }
    }

    /// `draw` in a window at `rem`.
    fn drawn(
        rem: f32,
        draw: impl Fn(&App) -> AnyElement + 'static,
        cx: &mut TestAppContext,
    ) -> &mut VisualTestContext {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(move |window, _| {
            window.set_rem_size(px(rem));
            Drawn(draw)
        });
        cx.run_until_parked();
        cx
    }

    fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(name)
            .unwrap_or_else(|| panic!("{name} drawn"))
    }

    /// `button`, marked, at the start of a row `width` wide.
    fn in_row(width: f32, button: Action) -> AnyElement {
        div()
            .w(rems(width))
            .h_flex()
            .child(button.debug_selector(|| "button".into()))
            .into_any_element()
    }

    /// Height and least width of each size, and the square of an icon alone.
    #[gpui::test]
    fn a_button_takes_its_sizes_room(cx: &mut TestAppContext) {
        for (size, height) in [(Size::Plate, 20.), (Size::Short, 24.), (Size::Tall, 28.)] {
            for words in [true, false] {
                let cx = drawn(
                    16.,
                    move |_| {
                        let button = action("sized").icon(Icon::Plus).sized(size);
                        in_row(20., if words { button.label("Go") } else { button })
                    },
                    cx,
                );
                let room = bounds(cx, "button").size;
                if !words {
                    assert_eq!(room, gpui::size(px(height), px(height)), "{size:?} alone");
                }
                assert_eq!(room.height, px(height), "{size:?}");
                assert!(room.width >= px(height), "{size:?}");
            }
        }
    }

    /// Work starting or ending moves nothing: each size and role, with an
    /// icon and without, keeps the box it had, and so does one cut or
    /// wrapped in a narrow row.
    #[gpui::test]
    fn busy_keeps_the_box(cx: &mut TestAppContext) {
        type Make = fn(Action) -> Action;
        let makes: [(&str, Make); 13] = [
            ("short", |b| b.label("Save")),
            ("short with an icon", |b| b.icon(Icon::Plus).label("Save")),
            ("short icon", |b| b.icon(Icon::Plus)),
            ("tall", |b| b.sized(Size::Tall).primary().label("Save")),
            ("tall icon", |b| b.sized(Size::Tall).icon(Icon::Plus)),
            ("one letter", |b| b.label("x")),
            ("cut", |b| b.label(LONG).gives_way()),
            ("cut with an icon", |b| {
                b.icon(Icon::Plus).label(LONG).gives_way()
            }),
            ("wrapped", |b| b.label(LONG).wraps()),
            ("caret", |b| b.label("Model").dropdown_caret(true)),
            ("cut with a caret", |b| {
                b.label(LONG).dropdown_caret(true).gives_way()
            }),
            ("plate", |b| b.icon(Icon::Plus).on_plate()),
            ("link", |b| b.link().label("Open")),
        ];
        for rem in [16., 24.] {
            for (name, make) in makes {
                let room = [false, true].map(|busy| {
                    let cx = drawn(
                        rem,
                        move |_| in_row(8., make(action("busy")).loading(busy)),
                        cx,
                    );
                    bounds(cx, "button")
                });
                assert_eq!(room[0], room[1], "{name} at {rem}");
            }
        }
    }

    /// Out of room, a button is cut to its icon and never past the press
    /// area its height gives it.
    #[gpui::test]
    fn a_button_that_gives_way_keeps_its_icon_and_press_area(cx: &mut TestAppContext) {
        for rem in [16., 24.] {
            let cx = drawn(
                rem,
                |_| in_row(0.5, action("cut").icon(Icon::Plus).label(LONG).gives_way()),
                cx,
            );
            let (button, icon) = (bounds(cx, "button"), bounds(cx, "icon"));
            assert!(button.size.width >= tokens::CONTROL_H.to_pixels(px(rem)));
            assert!(
                icon.left() >= button.left() && icon.right() <= button.right(),
                "at {rem}: {icon:?} in {button:?}"
            );
            assert_eq!(icon.size.width, px(0.75 * rem));
        }
    }

    /// Given the room, a button that gives way is as wide as one that does
    /// not, up to the most its caller allows.
    #[gpui::test]
    fn giving_way_costs_nothing_where_there_is_room(cx: &mut TestAppContext) {
        let width = |make: fn(Action) -> Action, cx: &mut TestAppContext| {
            let cx = drawn(16., move |_| in_row(60., make(action("b").label(LONG))), cx);
            bounds(cx, "button").size.width
        };
        let own = width(|b| b, cx);
        assert_eq!(width(|b| b.gives_way(), cx), own);
        assert_eq!(width(|b| b.gives_way_to(rems(10.)), cx), px(160.));
    }

    /// Asked for both, in either order, its words wrap and none is cut.
    #[gpui::test]
    fn wrapping_wins_over_cutting(cx: &mut TestAppContext) {
        let orders: [fn(Action) -> Action; 2] =
            [|b| b.wraps().gives_way(), |b| b.gives_way().wraps()];
        for make in orders {
            let cx = drawn(16., move |_| in_row(8., make(action("b").label(LONG))), cx);
            let button = bounds(cx, "button").size;
            assert!(button.width <= px(128.), "{button:?}");
            assert!(button.height > tokens::CONTROL_H.to_pixels(px(16.)) * 2.);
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

    /// Its ring takes the button's own box, whole where its words are cut, so
    /// nothing that cuts flush against the button cuts the ring.
    #[gpui::test]
    fn its_ring_is_whole_when_cut(cx: &mut TestAppContext) {
        struct Cut;
        impl Render for Cut {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().w(px(60.)).flex().overflow_hidden().child(
                    action("cut")
                        .label("Words past the row's end")
                        .gives_way()
                        .debug_selector(|| "cut".into()),
                )
            }
        }
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| Cut);
        press_key(cx, "tab");
        cx.update(|window, cx| window.focus_next(cx));
        assert!(ring_shows(cx));
        let cut = cx.debug_bounds("cut").expect("drawn");
        assert_eq!(cx.debug_bounds("focus-ring"), Some(cut));
        assert_eq!(cut.size.width, px(60.));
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
