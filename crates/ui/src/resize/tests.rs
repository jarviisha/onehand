//! Splits against the library's, while both exist: the same panels, drags and
//! resizes leave the same sizes and the same count of finished drags. Then
//! what the library's own tests hold: a drag's sizes, a covered divider, a
//! hugging handle's line on its box's edge.

use super::{SplitState, edge_handle, h_resizable, split_panel, v_resizable};
use gpui::{
    AppContext as _, Axis, Context, Entity, InteractiveElement as _, IntoElement, Modifiers,
    MouseButton, ParentElement as _, Pixels, Point, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use gpui_base::ResizableState;
use std::cell::Cell;
use std::rc::Rc;

struct Two(SplitState);

impl Render for Two {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            h_resizable("two")
                .with_state(&self.0)
                .child(split_panel().size(px(120.)).child(div()))
                .child(split_panel().child(div())),
        )
    }
}

/// A split keeps its first panel at the size it was given across frames, and
/// says so through its state.
#[gpui::test]
fn a_split_keeps_its_sizes_across_renders(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| Two(SplitState::new(cx)));
    cx.run_until_parked();
    let first = cx.update(|_, cx| view.read(cx).0.sizes(cx).first().copied());
    assert_eq!(first, Some(px(120.)));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let again = cx.update(|_, cx| view.read(cx).0.sizes(cx).first().copied());
    assert_eq!(again, Some(px(120.)));
}

/// The panels a split is made of, as the app's callers make them.
#[derive(Clone, Copy, Debug)]
enum Case {
    /// Two panels with nothing set, side by side.
    Bare,
    /// The same, one over the other.
    Down,
    /// A list at its start width within a range, held from growing, beside
    /// a detail with a least width of its own.
    List,
    /// The rail: a fixed panel within a range beside one with nothing set.
    Rail,
}

#[derive(Clone)]
enum Kept {
    Ours(SplitState),
    Theirs(Entity<ResizableState>),
}

struct Harness {
    case: Case,
    kept: Kept,
    /// The split's length along its axis; the other way it is 300.
    length: Rc<Cell<Pixels>>,
    resized: Rc<Cell<usize>>,
}

impl Harness {
    fn sizes(&self, cx: &gpui::App) -> Vec<Pixels> {
        match &self.kept {
            Kept::Ours(state) => state.sizes(cx),
            Kept::Theirs(state) => state.read(cx).sizes().clone(),
        }
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let axis = match self.case {
            Case::Down => Axis::Vertical,
            _ => Axis::Horizontal,
        };
        let length = self.length.get();
        let frame = match axis {
            Axis::Horizontal => div().w(length).h(px(300.)),
            Axis::Vertical => div().h(length).w(px(300.)),
        };
        let resized = self.resized.clone();
        let split = match &self.kept {
            Kept::Ours(state) => {
                let group = match axis {
                    Axis::Horizontal => h_resizable("split"),
                    Axis::Vertical => v_resizable("split"),
                };
                let (first, second) = match self.case {
                    Case::Bare | Case::Down => (split_panel(), split_panel()),
                    Case::List => (
                        split_panel()
                            .size(px(240.))
                            .size_range(px(160.)..px(480.))
                            .flex_none(),
                        split_panel().size_range(px(200.)..Pixels::MAX),
                    ),
                    Case::Rail => (
                        split_panel()
                            .size(px(200.))
                            .size_range(px(150.)..px(400.))
                            .fixed(),
                        split_panel(),
                    ),
                };
                group
                    .with_state(state)
                    .child(first.child(div().size_full().debug_selector(|| "first".into())))
                    .child(second.child(div().size_full().debug_selector(|| "second".into())))
                    .on_resize(move |_, _, _| resized.set(resized.get() + 1))
                    .into_any_element()
            }
            Kept::Theirs(state) => {
                let group = match axis {
                    Axis::Horizontal => gpui_base::h_resizable("split"),
                    Axis::Vertical => gpui_base::v_resizable("split"),
                };
                let panel = gpui_base::resizable_panel;
                let (first, second) = match self.case {
                    Case::Bare | Case::Down => (panel(), panel()),
                    Case::List => (
                        panel()
                            .size(px(240.))
                            .size_range(px(160.)..px(480.))
                            .flex_none(),
                        panel().size_range(px(200.)..Pixels::MAX),
                    ),
                    Case::Rail => (
                        panel()
                            .size(px(200.))
                            .size_range(px(150.)..px(400.))
                            .fixed(),
                        panel(),
                    ),
                };
                group
                    .with_state(state)
                    .child(first.child(div().size_full().debug_selector(|| "first".into())))
                    .child(second.child(div().size_full().debug_selector(|| "second".into())))
                    .on_resize(move |_, _, _| resized.set(resized.get() + 1))
                    .into_any_element()
            }
        };
        frame.child(split)
    }
}

fn none() -> Modifiers {
    Modifiers::default()
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    view: Entity<Harness>,
    axis: Axis,
}

impl Rig<'_> {
    fn draw(&mut self) {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
        self.cx.run_until_parked();
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn at(&self, along: Pixels) -> Point<Pixels> {
        match self.axis {
            Axis::Horizontal => point(along, px(150.)),
            Axis::Vertical => point(px(150.), along),
        }
    }

    /// The first divider dragged from just before it through `through`.
    fn drag(&mut self, through: &[Pixels]) {
        let end = self.press_through(through);
        self.cx
            .simulate_mouse_up(self.at(end), MouseButton::Left, none());
        self.draw();
    }

    /// The first divider pressed just before it and moved through `through`
    /// with the button still down; where it ends.
    fn press_through(&mut self, through: &[Pixels]) -> Pixels {
        let seam = self.sizes()[0];
        self.cx
            .simulate_mouse_down(self.at(seam - px(2.)), MouseButton::Left, none());
        self.draw();
        for &to in through {
            self.cx
                .simulate_mouse_move(self.at(to), Some(MouseButton::Left), none());
            self.draw();
        }
        *through.last().unwrap_or(&seam)
    }

    fn resize(&mut self, length: Pixels) {
        self.cx.update(|_, cx| {
            self.view.update(cx, |harness, cx| {
                harness.length.set(length);
                cx.notify();
            })
        });
        self.draw();
    }

    fn sizes(&mut self) -> Vec<Pixels> {
        self.cx.update(|_, cx| self.view.read(cx).sizes(cx))
    }

    /// The sizes held, then each panel's length as drawn.
    fn step(&mut self) -> Vec<Pixels> {
        let mut step = self.sizes();
        for part in ["first", "second"] {
            let drawn = self.cx.debug_bounds(part).expect("the panel is drawn");
            step.push(match self.axis {
                Axis::Horizontal => drawn.size.width,
                Axis::Vertical => drawn.size.height,
            });
        }
        step
    }

    fn resized(&mut self) -> usize {
        self.cx.update(|_, cx| self.view.read(cx).resized.get())
    }
}

fn rig(cx: &mut TestAppContext, case: Case, ours: bool) -> Rig<'_> {
    let (view, cx) = cx.add_window_view(|_, cx| Harness {
        case,
        kept: match ours {
            true => Kept::Ours(SplitState::new(cx)),
            false => Kept::Theirs(cx.new(|_| ResizableState::default())),
        },
        length: Rc::new(Cell::new(px(800.))),
        resized: Rc::default(),
    });
    let axis = match case {
        Case::Down => Axis::Vertical,
        _ => Axis::Horizontal,
    };
    let mut rig = Rig { cx, view, axis };
    rig.draw();
    rig
}

/// What a run leaves: the sizes after each step, and finished drags.
type Trace = (Vec<Vec<Pixels>>, usize);

fn both(cx: &mut TestAppContext, case: Case, play: impl Fn(&mut Rig) -> Vec<Vec<Pixels>>) {
    let [ours, theirs]: [Trace; 2] = [true, false].map(|ours| {
        let mut rig = rig(cx, case, ours);
        let steps = play(&mut rig);
        (steps, rig.resized())
    });
    let near = |a: &Trace, b: &Trace| {
        a.1 == b.1
            && a.0.len() == b.0.len()
            && a.0.iter().zip(&b.0).all(|(a, b)| {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(a, b)| (f32::from(*a) - f32::from(*b)).abs() < 0.01)
            })
    };
    assert!(
        near(&ours, &theirs),
        "{case:?}\nours   {ours:?}\ntheirs {theirs:?}"
    );
}

const CASES: [Case; 4] = [Case::Bare, Case::Down, Case::List, Case::Rail];

#[gpui::test]
fn a_split_lays_its_panels_out_as_the_librarys_does(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for case in CASES {
        both(cx, case, |rig| vec![rig.step()]);
    }
}

#[gpui::test]
fn a_divider_drags_as_the_librarys_does(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for case in CASES {
        both(cx, case, |rig| {
            let seam = rig.sizes()[0];
            let mut steps = Vec::new();
            // Further, back past the least, and far past the most.
            for through in [
                vec![seam + px(10.), seam + px(60.)],
                vec![seam - px(10.), px(20.)],
                vec![seam + px(10.), px(780.)],
            ] {
                rig.drag(&through);
                steps.push(rig.step());
            }
            steps
        });
    }
}

#[gpui::test]
fn a_split_shares_a_new_length_out_as_the_librarys_does(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for case in CASES {
        both(cx, case, |rig| {
            let mut steps = Vec::new();
            for length in [px(1100.), px(500.), px(220.), px(900.)] {
                rig.resize(length);
                steps.push(rig.step());
            }
            // A drag after a resize, then a resize after the drag.
            let seam = rig.sizes()[0];
            rig.drag(&[seam + px(10.), seam + px(40.)]);
            steps.push(rig.step());
            rig.resize(px(1200.));
            steps.push(rig.step());
            steps
        });
    }
}

/// The library's own figures: 150 and 250 measured, a drag of the divider to
/// 220 leaves 220 and 180, and the drag is heard as finished once.
#[gpui::test]
fn dragging_the_divider_resizes_and_is_heard_once(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let mut rig = rig(cx, Case::Bare, true);
    rig.resize(px(400.));
    assert_eq!(rig.sizes(), vec![px(200.), px(200.)]);
    rig.drag(&[px(210.), px(220.)]);
    assert_eq!(rig.sizes(), vec![px(220.), px(180.)]);
    assert_eq!(rig.resized(), 1);

    // A press that does not move is no drag.
    rig.cx
        .simulate_click(point(px(219.), px(150.)), Modifiers::default());
    rig.draw();
    assert_eq!(rig.resized(), 1);
}

/// A move with no button pressed is a release the split never heard, as
/// when it was not drawn at the time: the drag ends there, heard once, and
/// later moves resize nothing.
#[gpui::test]
fn a_move_with_no_button_lets_go_of_a_divider(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let mut rig = rig(cx, Case::Bare, true);
    rig.resize(px(400.));
    rig.press_through(&[px(210.), px(220.)]);
    assert_eq!(rig.sizes(), vec![px(220.), px(180.)]);
    for to in [px(260.), px(300.)] {
        let at = rig.at(to);
        rig.cx.simulate_mouse_move(at, None, none());
        rig.draw();
    }
    assert_eq!(rig.sizes(), vec![px(220.), px(180.)]);
    assert_eq!(rig.resized(), 1);
    // GPUI's drag let go too: the next press drags at once, no click first.
    assert!(!rig.cx.update(|_, cx| cx.has_active_drag()));
    let end = rig.press_through(&[px(230.), px(240.)]);
    assert_eq!(rig.sizes(), vec![px(240.), px(160.)]);
    let at = rig.at(end);
    rig.cx.simulate_mouse_up(at, MouseButton::Left, none());
    rig.draw();
    assert_eq!(rig.resized(), 2);
}

struct Covered(SplitState);

impl Render for Covered {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .w(px(400.))
            .h(px(300.))
            .child(
                h_resizable("covered")
                    .with_state(&self.0)
                    .child(split_panel().child(div()))
                    .child(split_panel().child(div())),
            )
            .child(
                div()
                    .absolute()
                    .left(px(150.))
                    .top_0()
                    .w(px(100.))
                    .h(px(300.))
                    .occlude(),
            )
    }
}

/// A divider under something drawn over it takes no press.
#[gpui::test]
fn a_covered_divider_takes_no_drag(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| Covered(SplitState::new(cx)));
    cx.run_until_parked();
    let before = cx.update(|_, cx| view.read(cx).0.sizes(cx));
    let none = Modifiers::default();
    cx.simulate_mouse_down(point(px(199.), px(150.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(px(260.), px(150.)), Some(MouseButton::Left), none);
    cx.run_until_parked();
    cx.simulate_mouse_move(point(px(280.), px(150.)), Some(MouseButton::Left), none);
    cx.simulate_mouse_up(point(px(280.), px(150.)), MouseButton::Left, none);
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| view.read(cx).0.sizes(cx)), before);
}

/// A box with a handle on its leading edge, counting the times it is drawn.
struct Hugging(Axis, Rc<Cell<usize>>);

impl Render for Hugging {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.1.set(self.1.get() + 1);
        div()
            .relative()
            .debug_selector(|| "box".into())
            .w(px(200.))
            .h(px(100.))
            .child(edge_handle("edge", self.0))
    }
}

/// A handle hugging an edge draws its line on the box's outermost pixel.
#[gpui::test]
fn a_hugging_handle_draws_its_line_on_the_edge(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let (_, cx) = cx.add_window_view(|_, _| Hugging(axis, Rc::default()));
        cx.run_until_parked();
        let frame = cx.debug_bounds("box").expect("the box is drawn");
        let line = cx.debug_bounds("seam").expect("the line is drawn");
        let (edge, at, thick) = match axis {
            Axis::Horizontal => (frame.left(), line.left(), line.size.width),
            Axis::Vertical => (frame.top(), line.top(), line.size.height),
        };
        assert_eq!(edge, at, "{axis:?}");
        assert_eq!(thick, px(1.), "{axis:?}");
    }
}

/// A handle's line shows from the press until the button comes up, wherever
/// the pointer has gone meanwhile, and not while the pointer only rests on it.
#[gpui::test]
fn a_handle_draws_its_line_only_while_held(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| Hugging(Axis::Horizontal, Rc::default()));
    cx.run_until_parked();
    let held = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        let held = cx.debug_bounds("seam-held").is_some();
        assert_ne!(held, cx.debug_bounds("seam").is_some());
        held
    };
    let (on, away, none) = (
        point(px(2.), px(50.)),
        point(px(150.), px(50.)),
        Modifiers::default(),
    );
    cx.simulate_mouse_move(on, None, none);
    assert!(!held(cx), "hovered");
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    assert!(held(cx), "pressed");
    cx.simulate_mouse_move(away, Some(MouseButton::Left), none);
    assert!(held(cx), "dragged away");
    cx.simulate_mouse_up(away, MouseButton::Left, none);
    assert!(!held(cx), "let go away");

    // A release it never heard: the next move comes with no button pressed.
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    cx.simulate_mouse_move(away, Some(MouseButton::Left), none);
    assert!(held(cx), "dragged away again");
    cx.simulate_mouse_move(on, None, none);
    assert!(!held(cx), "a move with no button");
}

/// The pointer coming over a handle and leaving it changes nothing drawn, so
/// the window is not drawn again for it; a press is, and so is its release.
#[gpui::test]
fn a_handle_redraws_only_when_its_hold_changes(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let renders = Rc::new(Cell::new(0));
    let counted = renders.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Hugging(Axis::Horizontal, counted));
    let drawn = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        renders.get()
    };
    let rest = drawn(cx);
    let (on, away, none) = (
        point(px(2.), px(50.)),
        point(px(150.), px(50.)),
        Modifiers::default(),
    );
    for at in [on, away, on] {
        cx.simulate_mouse_move(at, None, none);
    }
    assert_eq!(drawn(cx), rest, "hovered and left");
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    let pressed = drawn(cx);
    assert!(pressed > rest, "pressed");
    cx.simulate_mouse_move(away, Some(MouseButton::Left), none);
    assert_eq!(drawn(cx), pressed, "dragged");
    cx.simulate_mouse_up(away, MouseButton::Left, none);
    assert!(drawn(cx) > pressed, "let go");
}

struct Widening {
    width: Pixels,
    state: SplitState,
}

impl Render for Widening {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(self.width).h(px(100.)).child(
            h_resizable("widening")
                .with_state(&self.state)
                .child(
                    split_panel()
                        .size(px(240.))
                        .child(div().size_full().debug_selector(|| "sidebar".into())),
                )
                .child(split_panel().child(div().size_full())),
        )
    }
}

/// A split whose state the caller holds settles on a new length without
/// waiting for the next input: the frame after the change draws what the
/// next one would.
#[gpui::test]
fn a_held_split_settles_on_the_same_frame(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| Widening {
        width: px(800.),
        state: SplitState::new(cx),
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
    view.update(cx, |view, cx| {
        view.width = px(1200.);
        cx.notify();
    });
    cx.run_until_parked();
    let settled = cx.debug_bounds("sidebar").expect("drawn").size.width;
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let next = cx.debug_bounds("sidebar").expect("drawn").size.width;
    assert_eq!(next, settled, "a settling frame is still owed");
}
