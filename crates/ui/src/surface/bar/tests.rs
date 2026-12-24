//! The bar as presses and drags on a region move its scroll: each play ends
//! where gpui-component's bar ended it, taken while the two agreed. Then the
//! figures gpui-component's own tests held: the thumb's place and its fade.

use super::{Axes, Element, Entrance, Handle, Mode, Showing, Thumb, wanted};
use gpui::{
    Bounds, Context, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Pixels, Point, Render, Size, Styled as _, TestAppContext, TouchDragEvent,
    TouchPhase, VisualTestContext, Window, div, point, px, size,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A region 100 square over `content`, counting its drags.
#[derive(Clone)]
struct Probe {
    offset: Rc<Cell<Point<Pixels>>>,
    content: Size<Pixels>,
    starts: Rc<Cell<usize>>,
    ends: Rc<Cell<usize>>,
}

impl Probe {
    fn new(content: Size<Pixels>) -> Self {
        Self {
            offset: Rc::default(),
            content,
            starts: Rc::default(),
            ends: Rc::default(),
        }
    }
}

impl Handle for Probe {
    fn viewport(&self) -> Bounds<Pixels> {
        Bounds::new(Point::default(), size(px(100.), px(100.)))
    }
    fn offset(&self) -> Point<Pixels> {
        self.offset.get()
    }
    fn set_offset(&self, offset: Point<Pixels>) {
        self.offset.set(offset)
    }
    fn content(&self) -> Size<Pixels> {
        self.content
    }
    fn drag_started(&self) {
        self.starts.set(self.starts.get() + 1)
    }
    fn drag_ended(&self) {
        self.ends.set(self.ends.get() + 1)
    }
}

struct Harness {
    probe: Probe,
    axes: Axes,
    always: bool,
    /// A box laid over part of the strip, as a menu would be.
    cover: Option<Bounds<Pixels>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bar = Element {
            id: "bar".into(),
            handle: Rc::new(self.probe.clone()),
            axes: self.axes,
            always: self.always,
            over_box: false,
            rest: crate::tokens::SCROLLBAR_THUMB,
            active: crate::tokens::SCROLLBAR_THUMB_ACTIVE,
            over_layout: false,
        };
        div()
            .relative()
            .size(px(100.))
            .child(bar)
            .children(self.cover.map(|c| {
                div()
                    .absolute()
                    .left(c.left())
                    .top(c.top())
                    .w(c.size.width)
                    .h(c.size.height)
                    .occlude()
            }))
    }
}

fn open(
    cx: &mut TestAppContext,
    content: Size<Pixels>,
    axes: Axes,
    always: bool,
    cover: Option<Bounds<Pixels>>,
) -> (&mut VisualTestContext, Probe) {
    let probe = Probe::new(content);
    let (_, cx) = cx.add_window_view({
        let probe = probe.clone();
        move |_, _| Harness {
            probe,
            axes,
            always,
            cover,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, probe)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// What a run of presses leaves: the offset, drags begun and ended.
type Outcome = (Point<Pixels>, usize, usize);

fn outcome(p: &Probe) -> Outcome {
    (p.offset.get(), p.starts.get(), p.ends.get())
}

/// `play` on the bar in a window of its own, and what it leaves.
fn played(
    cx: &mut TestAppContext,
    content: Size<Pixels>,
    axes: Axes,
    always: bool,
    cover: Option<Bounds<Pixels>>,
    play: impl Fn(&mut VisualTestContext),
) -> Outcome {
    let (vcx, probe) = open(cx, content, axes, always, cover);
    play(vcx);
    outcome(&probe)
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    let none = Modifiers::default();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    draw(cx);
    cx.simulate_mouse_move(to, Some(MouseButton::Left), none);
    draw(cx);
    cx.simulate_mouse_up(to, MouseButton::Left, none);
    draw(cx);
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.run_until_parked();
    draw(cx);
}

const TALL: Size<Pixels> = size(px(100.), px(500.));
const WIDE: Size<Pixels> = size(px(500.), px(100.));

#[gpui::test]
fn a_press_on_the_track_brings_the_thumb(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let ours = played(cx, TALL, Axes::Vertical, true, None, |cx| {
        click(cx, point(px(95.), px(80.)))
    });
    assert!(ours.0.y < px(0.) && ours.0.x == px(0.), "{ours:?}");
    assert_eq!(ours, (point(px(0.), px(-400.)), 0, 0));

    let ours = played(cx, WIDE, Axes::Horizontal, true, None, |cx| {
        click(cx, point(px(80.), px(95.)))
    });
    assert!(ours.0.x < px(0.) && ours.0.y == px(0.), "{ours:?}");
    assert_eq!(ours, (point(px(-400.), px(0.)), 0, 0));
}

#[gpui::test]
fn a_thumb_drags(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for (from, to, want) in [
        (
            point(px(95.), px(20.)),
            point(px(95.), px(70.)),
            (point(px(0.), px(-384.6154)), 1, 1),
        ),
        (
            point(px(95.), px(20.)),
            point(px(95.), px(99.)),
            (point(px(0.), px(-400.)), 1, 1),
        ),
        (
            point(px(95.), px(20.)),
            point(px(95.), px(-40.)),
            (point(px(0.), px(0.)), 1, 1),
        ),
    ] {
        let ours = played(cx, TALL, Axes::Vertical, true, None, |cx| {
            drag(cx, from, to)
        });
        assert_eq!((ours.1, ours.2), (1, 1), "one drag begun and ended");
        assert_eq!(ours, want, "{from:?} to {to:?}");
    }
}

/// A finger put on at `from`, moved through `through`, then lifted, or the
/// touch cancelled where it last was.
fn touch(cx: &mut VisualTestContext, from: Point<Pixels>, through: &[Point<Pixels>], lift: bool) {
    let event = |phase, position| TouchDragEvent {
        phase,
        start_position: from,
        position,
    };
    cx.simulate_event(event(TouchPhase::Started, from));
    draw(cx);
    let mut at = from;
    for &to in through {
        cx.simulate_event(event(TouchPhase::Moved, to));
        draw(cx);
        at = to;
    }
    let end = match lift {
        true => TouchPhase::Ended,
        false => TouchPhase::Cancelled,
    };
    cx.simulate_event(event(end, at));
    draw(cx);
}

#[gpui::test]
fn a_finger_drags_the_thumb(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let from = point(px(95.), px(20.));
    let through = [point(px(95.), px(45.)), point(px(95.), px(70.))];
    for lift in [true, false] {
        let ours = played(cx, TALL, Axes::Vertical, true, None, |cx| {
            touch(cx, from, &through, lift)
        });
        assert!(ours.0.y < px(0.), "{ours:?}");
        assert_eq!((ours.1, ours.2), (1, 1), "one drag begun and ended");
        assert_eq!(ours, (point(px(0.), px(-384.6154)), 1, 1), "lift {lift}");
    }

    // Hidden, or off the thumb, the finger is left to scroll the region.
    for (always, from) in [(false, from), (true, point(px(95.), px(80.)))] {
        let ours = played(cx, TALL, Axes::Vertical, always, None, |cx| {
            touch(cx, from, &through, true)
        });
        assert_eq!(ours, (Point::default(), 0, 0));
    }
}

#[gpui::test]
fn both_ways_the_bottom_bar_stops_short_of_the_side_one(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let content = size(px(500.), px(500.));
    let ours = played(cx, content, Axes::Both, true, None, |cx| {
        click(cx, point(px(80.), px(95.)));
        click(cx, point(px(95.), px(60.)));
    });
    assert!(ours.0.x < px(0.) && ours.0.y < px(0.), "{ours:?}");
    assert_eq!(ours, (point(px(-400.), px(-276.9231)), 0, 0));
}

#[gpui::test]
fn with_nothing_to_scroll_it_takes_no_press(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let ours = played(cx, size(px(100.), px(100.)), Axes::Both, true, None, |cx| {
        click(cx, point(px(95.), px(80.)))
    });
    assert_eq!(ours, (Point::default(), 0, 0));
}

#[gpui::test]
fn hidden_it_takes_no_press_and_the_pointer_on_its_strip_shows_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let ours = played(cx, TALL, Axes::Vertical, false, None, |cx| {
        click(cx, point(px(95.), px(80.)));
        drag(cx, point(px(95.), px(20.)), point(px(95.), px(70.)));
    });
    assert_eq!(ours, (Point::default(), 0, 0));

    let ours = played(cx, TALL, Axes::Vertical, false, None, |cx| {
        hover(cx, point(px(95.), px(50.)));
        click(cx, point(px(95.), px(80.)));
    });
    assert!(ours.0.y < px(0.), "{ours:?}");
    assert_eq!(ours, (point(px(0.), px(-400.)), 0, 0));
}

#[gpui::test]
fn over_its_box_the_pointer_shows_it_and_a_scroll_does_not(cx: &mut TestAppContext) {
    struct Over(Probe);
    impl Render for Over {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .relative()
                .size(px(100.))
                .child(crate::surface::bar::Element {
                    id: "bar".into(),
                    handle: Rc::new(self.0.clone()),
                    axes: Axes::Vertical,
                    always: false,
                    over_box: true,
                    rest: crate::tokens::SCROLLBAR_THUMB,
                    active: crate::tokens::SCROLLBAR_THUMB_ACTIVE,
                    over_layout: false,
                })
        }
    }
    cx.update(crate::init);
    let probe = Probe::new(TALL);
    let (_, cx) = cx.add_window_view({
        let probe = probe.clone();
        move |_, _| Over(probe)
    });
    draw(cx);
    let strip = point(px(95.), px(80.));
    probe.offset.set(point(px(0.), px(-40.)));
    draw(cx);
    click(cx, strip);
    assert_eq!(probe.offset.get().y, px(-40.), "scrolled, and not shown");

    hover(cx, point(px(20.), px(20.)));
    click(cx, strip);
    assert_eq!(
        probe.offset.get().y,
        px(-400.),
        "shown from anywhere over it"
    );
}

#[gpui::test]
fn a_press_on_a_box_over_the_strip_is_left_to_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cover = Some(Bounds::new(point(px(50.), px(60.)), size(px(50.), px(40.))));
    let ours = played(cx, TALL, Axes::Vertical, true, cover, |cx| {
        click(cx, point(px(95.), px(80.)))
    });
    assert_eq!(ours, (Point::default(), 0, 0));

    let ours = played(cx, TALL, Axes::Vertical, true, cover, |cx| {
        click(cx, point(px(95.), px(50.)))
    });
    assert!(
        ours.0.y < px(0.),
        "the strip left uncovered still takes a press"
    );
    assert_eq!(ours, (point(px(0.), px(-200.)), 0, 0));

    let hover_cover = Some(Bounds::new(point(px(50.), px(0.)), size(px(50.), px(50.))));
    let ours = played(cx, TALL, Axes::Vertical, false, hover_cover, |cx| {
        hover(cx, point(px(95.), px(20.)));
        click(cx, point(px(95.), px(80.)));
    });
    assert_eq!(
        ours,
        (Point::default(), 0, 0),
        "hovering the box shows no bar"
    );
}

#[test]
fn the_thumb_maps_what_scrolls_onto_its_track() {
    let thumb = Thumb::new(px(20.), px(96.), px(80.), px(160.), px(0.));
    // gpui-component's figures, with its inset and least length: 4 and 48.
    assert_eq!(thumb.length, px(40.));
    assert_eq!(thumb.travel, px(48.));
    assert_eq!(thumb.offset(px(20.) + px(4.) + px(48.), px(0.)), px(-80.));
    assert_eq!(thumb.start(px(-80.)), px(20.) + px(4.) + px(48.));
    assert_eq!(thumb.start(px(0.)), px(24.));

    let barely = Thumb::new(px(20.), px(96.), px(80.), px(85.), px(0.));
    assert!(barely.travel > px(0.));
    assert_eq!(
        barely.offset(px(20.) + px(4.) + barely.travel, px(0.)),
        px(-5.)
    );

    let full = Thumb::new(px(0.), px(100.), px(100.), px(100.), px(0.));
    assert_eq!(
        full.offset(px(50.), px(0.)),
        px(0.),
        "a full track leaves it put"
    );
}

#[test]
fn it_shows_while_asked_and_goes_without_a_jump() {
    const ENTER: Duration = Duration::from_millis(300);
    const EXIT: Duration = Duration::from_millis(500);
    const IDLE: Duration = Duration::from_secs(2);
    let at = Instant::now();
    assert!(wanted(Mode::Always, false, false, None, at));
    assert!(wanted(Mode::Scrolling, false, true, None, at));
    assert!(wanted(Mode::Hover, true, false, None, at));
    assert!(!wanted(Mode::Scrolling, true, false, None, at));
    assert!(wanted(
        Mode::Hover,
        false,
        false,
        Some(at),
        at + IDLE - Duration::from_millis(1)
    ));
    assert!(
        !wanted(Mode::Hover, false, false, Some(at), at + IDLE),
        "strict at the hold"
    );

    let mut showing = Showing::hidden(at);
    showing.show(true, Entrance::Fade, ENTER, EXIT, at);
    let (opacity, position, moving) = showing.sample(at + ENTER / 2);
    assert!(moving && (opacity - 0.5).abs() < 1e-3, "fades in linearly");
    assert_eq!(position, 1., "a fade does not slide");
    assert_eq!(showing.sample(at + ENTER).0, 1.);

    let gone = at + ENTER + IDLE;
    showing.show(false, Entrance::Fade, ENTER, EXIT, gone);
    assert_eq!(showing.sample(gone).0, 1., "leaves from where it stood");
    let half = showing.sample(gone + EXIT / 2).0;
    assert!((half - (1. - 0.125)).abs() < 1e-3, "eases in going: {half}");
    assert_eq!(showing.sample(gone + EXIT).0, 0.);

    let mut slid = Showing::hidden(at);
    slid.show(true, Entrance::Slide, ENTER, EXIT, at);
    let (_, position, _) = slid.sample(at + ENTER / 2);
    assert!(
        (position - 0.875).abs() < 1e-3,
        "slides in easing out: {position}"
    );

    let mut still = Showing::hidden(at);
    still.show(true, Entrance::Fade, Duration::ZERO, Duration::ZERO, at);
    assert_eq!(still.sample(at).0, 1., "with no time to move, at once");
}
