//! Which rows a box draws of many, and that the reader's row stands still
//! while the rest are put in and taken out around it.

use super::{DRAWN, RowScroll, STEP};
use gpui::{
    AnyWindowHandle, AppContext as _, Bounds, Context, Entity, InteractiveElement as _,
    IntoElement, Modifiers, ParentElement as _, Pixels, Render, ScrollDelta, ScrollWheelEvent,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext, Window, div,
    point, px, size,
};

/// Rows of heights that differ, so nothing holds by their all being alike.
fn height(row: usize) -> Pixels {
    px(20. + (row * 7 % 5) as f32 * 9.)
}

/// `total` rows in a box that `caps` them, or in one that scrolls by itself.
struct Page {
    scroll: RowScroll,
    total: usize,
    caps: bool,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.scroll.show(self.total, |ix| {
            div()
                .debug_selector(move || format!("row-{ix}"))
                .h(height(ix))
        });
        let page = div().w(px(300.)).h(px(200.)).flex().flex_col();
        match self.caps {
            true => page.child(crate::capped("box", rows, px(200.))),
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
            total,
            caps,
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
        self.cx.simulate_event(ScrollWheelEvent {
            position: point(px(100.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            ..Default::default()
        });
        self.cx.run_until_parked();
    }

    fn total(&mut self, total: usize) {
        self.page.update(self.cx, |page, cx| {
            page.total = total;
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn row(&mut self, ix: usize) -> Option<Bounds<Pixels>> {
        // The selector outlives no test, and there are few of them.
        self.cx.debug_bounds(Box::leak(format!("row-{ix}").into()))
    }

    /// The first row and how many are drawn.
    fn window(&mut self) -> (usize, usize) {
        let total = self.page.read_with(self.cx, |page, _| page.total);
        let drawn: Vec<usize> = (0..total).filter(|ix| self.row(*ix).is_some()).collect();
        assert!(drawn.windows(2).all(|two| two[1] == two[0] + 1));
        (drawn[0], drawn.len())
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
                let by = px(by);
                // At the very end a scroll is cut short, never past itself.
                assert!(
                    ((to - at) - by).abs() < px(1.) || (to - at).abs() < by.abs(),
                    "row {row} went from {at:?} to {to:?}, {now} first"
                );
            }
            let (first, _) = drawn.window();
            assert_eq!(first, if by > 0. { 0 } else { 180 });
            assert!(moves >= 2, "{moves}: a window at a time");
        }
    }
}

/// Pressed at the cut start, the control moves the window by its step and
/// leaves the row under it where it was.
#[gpui::test]
fn the_control_at_a_cut_end_moves_the_window(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 500, false, true);
    assert_eq!(drawn.window(), (0, DRAWN), "opened at its start");
    drawn.page.update(drawn.cx, |page, cx| {
        page.scroll.step(false, 500);
        cx.notify();
    });
    drawn.cx.run_until_parked();
    assert_eq!(drawn.window(), (STEP, DRAWN));
    let (row, at) = drawn.top();
    assert_eq!(
        row, STEP,
        "the rows it had are gone, the next in their place"
    );
    drawn.page.update(drawn.cx, |page, cx| {
        page.scroll.step(true, 500);
        // Asked twice before a frame, it moves once.
        page.scroll.step(true, 500);
        cx.notify();
    });
    drawn.cx.run_until_parked();
    assert_eq!(drawn.window(), (0, DRAWN));
    assert_eq!(drawn.row(row).expect("drawn").top(), at);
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
