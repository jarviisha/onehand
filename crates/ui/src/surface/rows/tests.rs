//! Which rows a box draws of many, and that the reader's row stands still
//! while the rest are put in and taken out around it.

use super::{DRAWN, RowScroll, STEP};
use gpui::{
    AnyWindowHandle, AppContext as _, Bounds, Context, Entity, InteractiveElement as _,
    IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels, Render, ScrollDelta,
    ScrollWheelEvent, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px, size,
};
use std::cell::Cell;
use std::rc::Rc;

/// Rows of heights that differ, so nothing holds by their all being alike.
fn height(row: usize) -> Pixels {
    px(20. + (row * 7 % 5) as f32 * 9.)
}

/// Rows at `places` in a box that `caps` them, or in one that scrolls by
/// itself.
struct Page {
    scroll: RowScroll,
    places: Vec<usize>,
    end: usize,
    caps: bool,
    tall: Pixels,
    wide: Pixels,
    /// A row that is taller than it was, or shorter.
    changed: Option<(usize, Pixels)>,
    /// The rows all this tall, where they are.
    alike: Option<Pixels>,
    /// How many presses a row took.
    pressed: Rc<Cell<usize>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.scroll.show_at(&self.places, self.end, |ix| {
            let place = self.places[ix];
            let height = match self.changed {
                Some((row, height)) if row == place => height,
                _ => match self.alike {
                    Some(height) => height,
                    None => height(place) * (300. / f32::from(self.wide)),
                },
            };
            div()
                .debug_selector(move || format!("row-{place}"))
                .h(height)
                .on_mouse_down(MouseButton::Left, {
                    let pressed = self.pressed.clone();
                    move |_, _, _| pressed.set(pressed.get() + 1)
                })
        });
        let page = div().w(self.wide).h(self.tall).flex().flex_col();
        match self.caps {
            true => page.child(crate::capped("box", rows, self.tall)),
            false => {
                page.child(rows.scrolled(div().id("box").min_h_0().p_3().overflow_y_scroll(), cx))
            }
        }
    }
}

struct Drawn<'a> {
    page: Entity<Page>,
    cx: &'a mut VisualTestContext,
}

fn open(cx: &mut TestAppContext, total: usize, follows: bool, caps: bool) -> Drawn<'_> {
    cx.update(crate::init);
    let mut page = None;
    let window: AnyWindowHandle = crate::add_root_window(cx, |_, cx| {
        let made = cx.new(|_| Page {
            scroll: RowScroll::new(follows),
            places: (0..total).collect(),
            end: total,
            caps,
            tall: px(200.),
            wide: px(300.),
            changed: None,
            alike: None,
            pressed: Rc::default(),
        });
        page = Some(made.clone());
        made
    });
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.simulate_resize(size(px(400.), px(400.)));
    cx.run_until_parked();
    Drawn {
        page: page.expect("built with the window"),
        cx,
    }
}

impl Drawn<'_> {
    fn notch(&mut self, y: f32) {
        self.notch_at(100., y);
    }

    /// The wheel, with the pointer `down` from the box's top.
    fn notch_at(&mut self, down: f32, y: f32) {
        self.cx.simulate_event(ScrollWheelEvent {
            position: point(px(100.), px(down)),
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            ..Default::default()
        });
        self.cx.run_until_parked();
    }

    fn total(&mut self, total: usize) {
        self.places((0..total).collect(), total);
    }

    fn places(&mut self, places: Vec<usize>, end: usize) {
        self.page.update(self.cx, |page, cx| {
            (page.places, page.end) = (places, end);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    /// Presses the control named `id`, which is in sight.
    fn press(&mut self, id: &'static str) {
        let at = self.cx.debug_bounds(id).expect("drawn").center();
        self.cx.simulate_click(at, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn row(&mut self, ix: usize) -> Option<Bounds<Pixels>> {
        // The selector outlives no test, and there are few of them.
        self.cx.debug_bounds(Box::leak(format!("row-{ix}").into()))
    }

    /// The first row and how many are drawn.
    fn window(&mut self) -> (usize, usize) {
        self.page.read_with(self.cx, |page, _| {
            let state = page.scroll.state.borrow();
            let laid = state.laid.as_ref().expect("drawn");
            let first = page.places.partition_point(|at| *at < laid.places[0]);
            (first, laid.places.len())
        })
    }

    /// How many of those were built.
    fn built(&mut self) -> usize {
        self.page.read_with(self.cx, |page, _| {
            let state = page.scroll.state.borrow();
            state.laid.as_ref().expect("drawn").built.len()
        })
    }

    /// The row at the box's top edge, and where it stands.
    fn top(&mut self) -> (usize, Pixels) {
        let (first, drawn) = self.window();
        (first..first + drawn)
            .find_map(|ix| {
                let at = self.row(ix)?;
                (at.bottom() > px(0.)).then_some((ix, at.top()))
            })
            .expect("a row in sight")
    }

    /// Whether the box has room to scroll on by `by`'s way.
    fn moves(&mut self, by: f32) -> bool {
        let (above, below) = self.page.read_with(self.cx, |page, _| page.scroll.edges());
        if by > 0. { above } else { below }
    }

    fn fresh(&mut self) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds("rows-new")
    }
}

/// Up from the end to the start and down again, in a scrolling box and in a
/// capped one: never more rows than the window's, and with each scroll the
/// rows move by it and by nothing else, whether or not the window moved.
#[gpui::test]
fn every_row_is_reached_and_the_readers_never_jumps(cx: &mut TestAppContext) {
    for caps in [true, false] {
        let mut drawn = open(cx, 380, true, caps);
        assert_eq!(drawn.window(), (180, DRAWN), "opened at its end");
        for by in [150., -150.] {
            let mut moves = 0;
            let mut still = 0;
            for _ in 0..400 {
                let (first, _) = drawn.window();
                let (row, at) = drawn.top();
                drawn.notch(by);
                let (now, count) = drawn.window();
                assert!(count == DRAWN, "{now}: {count} rows");
                moves += usize::from(now != first);
                let to = drawn.row(row).expect("in both windows").top();
                if (to - at).abs() < px(1.) {
                    still += 1;
                    if still > 2 {
                        break;
                    }
                    continue;
                }
                // A scroll is cut short at the very end alone.
                let ended = !drawn.moves(by);
                let by = px(by);
                assert!(
                    ((to - at) - by).abs() < px(1.) || (ended && (to - at) / by > 0.),
                    "row {row} went from {at:?} to {to:?}, {now} first"
                );
            }
            let (first, _) = drawn.window();
            assert_eq!(first, if by > 0. { 0 } else { 180 });
            assert!(moves >= 2, "{moves}: a window at a time");
        }
    }
}

/// The control at a cut end, pressed, moves the window toward that end and
/// leaves the reader's row where it was. It is met where the rows over it
/// went without a scroll: here the box grew taller.
#[gpui::test]
fn the_control_at_a_cut_end_moves_the_window(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 500, true, false);
    // To just past a box's height of the cut start, then a taller box.
    while drawn.row(300).is_none_or(|row| row.top() < px(-230.)) {
        drawn.notch(10.);
    }
    assert_eq!(drawn.window(), (300, DRAWN));
    drawn.page.update(drawn.cx, |page, cx| {
        page.tall = px(700.);
        cx.notify();
    });
    drawn.cx.simulate_resize(size(px(400.), px(800.)));
    drawn.cx.run_until_parked();
    let row = drawn.top();
    drawn.page.update(drawn.cx, |page, cx| {
        page.scroll.handle.set_offset(point(px(0.), px(0.)));
        // As if it had always stood there.
        page.scroll.state.borrow_mut().stood = point(px(0.), px(0.));
        page.scroll.state.borrow_mut().reading = None;
        cx.notify();
    });
    drawn.cx.run_until_parked();
    let at = drawn.row(300).expect("drawn").top();
    assert!(at > px(0.), "{row:?}: the control is over it");
    drawn.press("rows-earlier");
    assert_eq!(drawn.window(), (300 - STEP, DRAWN));
    assert_eq!(drawn.row(300).expect("drawn").top(), at);
}

/// What arrives while the reader is further up moves nothing and is counted;
/// pressing the count goes to it.
#[gpui::test]
fn rows_arriving_past_the_reader_are_counted(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 300, true, true);
    assert!(drawn.fresh().is_none());
    drawn.total(301);
    assert_eq!(drawn.window(), (101, DRAWN), "at the end, it follows");
    assert!(drawn.fresh().is_none());

    drawn.notch(300.);
    let read = drawn.top();
    assert!(drawn.fresh().is_none(), "nothing new yet");
    drawn.total(304);
    assert_eq!(drawn.top(), read);
    let count = |drawn: &mut Drawn| {
        drawn
            .page
            .read_with(drawn.cx, |page, _| page.scroll.state.borrow().seen)
    };
    assert_eq!(count(&mut drawn), Some(301), "three it has not seen");
    let fresh = drawn.fresh().expect("counted");

    drawn
        .cx
        .simulate_click(fresh.center(), Modifiers::default());
    drawn.cx.run_until_parked();
    let pressed = drawn.page.read_with(drawn.cx, |page, _| page.pressed.get());
    assert_eq!(pressed, 0, "the row under it is not pressed too");
    assert_eq!(drawn.window(), (104, DRAWN));
    assert!(drawn.fresh().is_none());
    drawn.total(305);
    assert_eq!(drawn.window(), (105, DRAWN), "and follows on");
}

/// A row that arrived in sight is not a new one, though the box stays where
/// the reader pressed something in it.
#[gpui::test]
fn a_row_that_arrived_in_sight_is_not_counted(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 2, true, true);
    drawn.page.update(drawn.cx, |page, _| page.scroll.stay());
    drawn.total(3);
    assert!(drawn.fresh().is_none(), "all of it in sight");
    drawn.total(12);
    assert!(drawn.fresh().is_some());
    let seen = drawn
        .page
        .read_with(drawn.cx, |page, _| page.scroll.state.borrow().seen);
    assert_eq!(seen, Some(3));
}

/// A stretch of rows closing leaves a window that still holds rows.
#[gpui::test]
fn a_list_that_shrinks_keeps_a_whole_window(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 500, true, true);
    drawn.notch(40.);
    drawn.total(250);
    assert_eq!(drawn.window(), (50, DRAWN));
    drawn.total(3);
    assert_eq!(drawn.window(), (0, 3));
}

/// Rows that go and come back as a stretch of them closes by itself between
/// two steps leave the reader where they were, and none of them is new.
#[gpui::test]
fn a_stretch_that_closes_and_opens_keeps_the_readers_place(cx: &mut TestAppContext) {
    for caps in [true, false] {
        let mut drawn = open(cx, 400, true, caps);
        for _ in 0..20 {
            drawn.notch(130.);
        }
        let read = drawn.top();
        let (first, _) = drawn.window();
        assert!(first > 0 && read.0 > first);
        for end in [400, 401] {
            // One line stands for them all.
            drawn.places(vec![0], end);
            assert!(drawn.fresh().is_none());
            // Nothing can scroll now, whichever way the wheel goes on turning.
            drawn.notch_at(15., -40.);
            drawn.notch_at(15., 25.);
            drawn.places((0..end).collect(), end);
            let at = drawn.row(read.0).expect("back").top();
            assert!((at - read.1).abs() < px(1.), "{at:?} {read:?}");
            assert_eq!(drawn.fresh().is_some(), end == 401);
        }
    }
}

/// A stretch the reader opens or closes further down the list than they are
/// moves nothing over it, and opening one brings nothing new.
#[gpui::test]
fn opening_and_closing_a_stretch_leaves_its_line_in_place(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 290, true, false);
    // The line at 120, and what it holds after it.
    let closed: Vec<usize> = (0..=120).chain(271..290).collect();
    drawn.places(closed.clone(), 290);
    while drawn.row(120).is_none_or(|line| line.top() < px(20.)) {
        drawn.notch(30.);
    }
    let line = drawn.row(120).expect("drawn").top();
    for places in [
        (0..290).collect(),
        closed.clone(),
        (0..290).collect(),
        closed,
    ] {
        drawn.page.update(drawn.cx, |page, _| page.scroll.stay());
        drawn.places(places, 290);
        let at = drawn.row(120).expect("drawn").top();
        assert!((at - line).abs() < px(1.), "{at:?} {line:?}");
        assert!(drawn.fresh().is_none());
    }
}

/// The box's thumb dragged to a cut end stops at it; the window moves once,
/// as the thumb is let go.
#[gpui::test]
fn a_held_thumb_moves_no_window(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 500, true, true);
    let bar = |y: f32| point(px(300. - 6.), px(y));
    drawn
        .cx
        .simulate_mouse_move(bar(180.), None, Modifiers::default());
    drawn.cx.run_until_parked();
    let left = gpui::MouseButton::Left;
    drawn
        .cx
        .simulate_mouse_down(bar(180.), left, Modifiers::default());
    for y in [120., 60., 6., 5., 4., 3.] {
        drawn
            .cx
            .simulate_mouse_move(bar(y), left, Modifiers::default());
        // A drag draws a frame by the clock, which stands still here.
        drawn.page.update(drawn.cx, |_, cx| cx.notify());
        drawn.cx.run_until_parked();
        assert_eq!(drawn.window(), (300, DRAWN), "{y}");
    }
    assert!(!drawn.moves(1.), "dragged to its top");
    drawn
        .cx
        .simulate_mouse_up(bar(3.), left, Modifiers::default());
    drawn.cx.run_until_parked();
    assert_eq!(drawn.window(), (300 - STEP, DRAWN));
}

/// A thumb whose release nobody heard, its box having left the screen, holds
/// the window only until the next wheel.
#[gpui::test]
fn a_thumb_never_let_go_is_free_at_the_next_wheel(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 500, true, true);
    drawn.page.update(drawn.cx, |page, _| {
        crate::surface::bar::Handle::drag_started(&page.scroll)
    });
    for _ in 0..60 {
        drawn.notch(150.);
    }
    assert!(drawn.window().0 < 300);
}

/// Rows that arrive in sight under the reader's place are seen, though the
/// row they had been at is gone for good.
#[gpui::test]
fn rows_in_sight_are_seen_where_the_readers_row_is_gone(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 60, true, false);
    drawn.notch(300.);
    drawn.places(vec![0], 60);
    drawn.places(vec![0, 60, 61], 62);
    assert!(drawn.fresh().is_none());
    drawn.places([0].into_iter().chain(60..75).collect(), 75);
    assert!(drawn.fresh().is_some());
    let seen = drawn
        .page
        .read_with(drawn.cx, |page, _| page.scroll.state.borrow().seen);
    assert_eq!(seen, Some(62));
}

/// A list is cut only past the most rows drawn, and one row past it is
/// already one that is said and can be shown.
#[gpui::test]
fn only_a_list_past_the_most_drawn_is_cut(cx: &mut TestAppContext) {
    let mut drawn = open(cx, DRAWN, true, false);
    let cut = |drawn: &mut Drawn| {
        ["rows-earlier", "rows-later"].map(|end| drawn.cx.debug_bounds(end).is_some())
    };
    assert_eq!(drawn.window(), (0, DRAWN));
    assert_eq!(cut(&mut drawn), [false, false]);
    drawn.total(DRAWN + 1);
    assert_eq!(drawn.window(), (1, DRAWN));
    assert_eq!(cut(&mut drawn), [true, false]);
}

/// Once each row's height is known, a frame builds those about to be seen and
/// no more; at another width all of them are measured again.
#[gpui::test]
fn only_the_rows_about_to_be_seen_are_built(cx: &mut TestAppContext) {
    for caps in [true, false] {
        let mut drawn = open(cx, 500, true, caps);
        assert_eq!(drawn.window(), (300, DRAWN));
        for by in [0., 60., 60., 2_000., -60.] {
            drawn.notch(by);
            drawn.total(500);
            let built = drawn.built();
            assert!((5..=45).contains(&built), "{caps} {by}: {built} built");
            let (row, _) = drawn.top();
            for in_sight in row..row + 4 {
                assert!(drawn.row(in_sight).is_some(), "{in_sight} is in sight");
            }
        }
        drawn.page.update(drawn.cx, |page, cx| {
            page.wide = px(180.);
            cx.notify();
        });
        drawn.cx.run_until_parked();
        drawn.total(500);
        assert!(drawn.built() <= 45);
        // Narrower, each row is taller, those standing empty with the rest.
        let (stand, real) = drawn.page.read_with(drawn.cx, |page, _| {
            let state = page.scroll.state.borrow();
            let laid = state.laid.as_ref().expect("drawn");
            let at = (0..DRAWN).find(|at| !laid.built.contains(at)).unwrap();
            let row = page.scroll.handle.bounds_for_item(laid.child(at)).unwrap();
            (
                row.size.height,
                height(laid.places[at]) * (300. / 180.) + px(8.),
            )
        });
        assert!((stand - real).abs() < px(1.), "{stand:?} {real:?}");
    }
}

/// Whatever changes height in the frame that decides which rows to build, no
/// row left standing empty is in sight once it has settled: a stretch opened
/// again in a box one line tall, a tall row closed over the ones after it or
/// scrolled into, and a box that grew.
#[gpui::test]
fn no_row_in_sight_stands_empty(cx: &mut TestAppContext) {
    fn check(drawn: &mut Drawn, what: &str) {
        let in_sight: Vec<usize> = drawn.page.read_with(drawn.cx, |page, _| {
            let state = page.scroll.state.borrow();
            let laid = state.laid.as_ref().expect("drawn");
            let handle = &page.scroll.handle;
            let (view, offset) = (handle.bounds(), handle.offset().y);
            let places = laid.places.iter().enumerate();
            places
                .filter(|(at, _)| {
                    let row = handle.bounds_for_item(laid.child(*at)).expect("laid out");
                    row.bottom() + offset > view.top() && row.top() + offset < view.bottom()
                })
                .map(|(_, place)| *place)
                .collect()
        });
        assert!(!in_sight.is_empty());
        for row in in_sight {
            assert!(drawn.row(row).is_some(), "{what}: {row} stands empty");
        }
    }
    let change = |drawn: &mut Drawn, change: &dyn Fn(&mut Page)| {
        drawn.page.update(drawn.cx, |page, cx| {
            change(page);
            cx.notify();
        });
        drawn.cx.run_until_parked();
    };

    let mut drawn = open(cx, 1, false, false);
    change(&mut drawn, &|page| page.tall = px(700.));
    drawn.cx.simulate_resize(size(px(400.), px(800.)));
    for rows in [30, 1, 30] {
        drawn.total(rows);
        check(&mut drawn, "opened again");
    }

    let mut drawn = open(cx, 100, false, false);
    change(&mut drawn, &|page| page.changed = Some((3, px(1300.))));
    for scrolled in [0., -1000.] {
        drawn.notch(scrolled);
        change(&mut drawn, &|page| page.changed = None);
        check(&mut drawn, "closed");
        change(&mut drawn, &|page| page.changed = Some((3, px(1300.))));
    }

    let mut drawn = open(cx, 100, false, false);
    drawn.notch(-300.);
    drawn.cx.simulate_resize(size(px(400.), px(1600.)));
    change(&mut drawn, &|page| page.tall = px(1500.));
    check(&mut drawn, "grown");

    // Rows of one line in a box at its ceiling, a tall one closed while it is
    // read: with little left under it, and from far down in it.
    for (row, total, into) in [(94, 95, 0.), (94, 100, 0.), (10, 100, 1500.)] {
        let mut drawn = open(cx, total, false, false);
        drawn.cx.simulate_resize(size(px(400.), px(600.)));
        change(&mut drawn, &|page| {
            page.tall = px(400.);
            page.alike = Some(px(20.));
            page.changed = Some((row, px(2000.)));
        });
        // To the row's top at the box's, then into it.
        while drawn.row(row).is_none_or(|at| at.top() > px(12.)) {
            drawn.notch(-20.);
        }
        drawn.notch(-into);
        change(&mut drawn, &|page| page.changed = None);
        check(&mut drawn, "closed as it is read");
    }

    // One closed far out of sight, and jumped back to: no taller than it is.
    let mut drawn = open(cx, 100, false, false);
    change(&mut drawn, &|page| {
        page.alike = Some(px(20.));
        page.changed = Some((3, px(150.)));
    });
    drawn.notch(-1500.);
    change(&mut drawn, &|page| page.changed = None);
    change(&mut drawn, &|page| {
        page.scroll.handle.set_offset(point(px(0.), px(0.)))
    });
    let [closed, next] = [3, 4].map(|row| drawn.row(row).expect("in sight").top());
    assert_eq!(next - closed, px(28.));
}
