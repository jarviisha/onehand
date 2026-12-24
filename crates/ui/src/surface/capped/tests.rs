//! A capped box in a list, as the conversation holds one: who a scroll moves,
//! and where the box stands as rows arrive.

use super::capped;
use crate::RowScroll;
use gpui::{
    AnyWindowHandle, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ListAlignment, ListState, ParentElement as _, Pixels, Point, Render, ScrollDelta, ScrollHandle,
    ScrollWheelEvent, StatefulInteractiveElement as _, Styled as _, TestAppContext, TouchPhase,
    VisualTestContext, Window, div, list, point, px, size,
};

const CEILING: Pixels = px(100.);
const ROW: Pixels = px(30.);

/// How far apart the box sets them: every row but the first is this taller.
const GAP: Pixels = px(8.);

/// A list whose second item is a box of `rows` rows, the last of them
/// holding a line that goes on to the side.
struct Page {
    list: ListState,
    scroll: RowScroll,
    side: ScrollHandle,
    rows: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (scroll, side, rows) = (self.scroll.clone(), self.side.clone(), self.rows);
        div().w(px(200.)).h(px(300.)).child(
            list(self.list.clone(), move |ix, _, _| match ix {
                1 => {
                    let wide = || {
                        div()
                            .relative()
                            .child(
                                div()
                                    .id("wide")
                                    .w_full()
                                    .h(ROW)
                                    .overflow_hidden()
                                    .track_scroll(&side)
                                    .child(div().w(px(900.)).h(ROW)),
                            )
                            .child(crate::scroll_mask_sideways("wide-mask", &side))
                    };
                    let rows = scroll.show(rows, |ix| match ix + 1 == rows {
                        true => wide(),
                        false => div().h(ROW),
                    });
                    div()
                        .debug_selector(|| "box".into())
                        .child(capped("box", rows, CEILING))
                        .into_any_element()
                }
                _ => div().h(px(50.)).into_any_element(),
            })
            .size_full(),
        )
    }
}

struct Drawn<'a> {
    page: Entity<Page>,
    cx: &'a mut VisualTestContext,
}

fn open(cx: &mut TestAppContext, rows: usize, follows: bool) -> Drawn<'_> {
    cx.update(crate::init);
    let mut page = None;
    let window: AnyWindowHandle = crate::add_root_window(cx, |_, cx| {
        let made = cx.new(|_| Page {
            list: ListState::new(40, ListAlignment::Top, px(500.)),
            scroll: RowScroll::new(follows),
            side: ScrollHandle::new(),
            rows,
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
    /// A touchpad's or a finger's event over the box's middle.
    fn swipe(&mut self, x: f32, y: f32, touch_phase: TouchPhase) {
        self.scroll(ScrollDelta::Pixels(point(px(x), px(y))), touch_phase);
    }

    /// A notch of a mouse wheel, of `lines`.
    fn notch(&mut self, lines: f32) {
        self.scroll(ScrollDelta::Lines(point(0., lines)), TouchPhase::Moved);
    }

    fn scroll(&mut self, delta: ScrollDelta, touch_phase: TouchPhase) {
        let position = self.middle();
        self.cx.simulate_event(ScrollWheelEvent {
            position,
            delta,
            touch_phase,
            ..Default::default()
        });
        self.cx.run_until_parked();
    }

    fn middle(&mut self) -> Point<Pixels> {
        let at = self.cx.debug_bounds("box").expect("drawn");
        point(at.center().x, at.bottom() - px(10.))
    }

    fn inside(&mut self) -> Pixels {
        self.page
            .read_with(self.cx, |page, _| page.scroll.handle.offset().y)
    }

    fn aside(&mut self) -> Pixels {
        self.page.read_with(self.cx, |page, _| page.side.offset().x)
    }

    /// Whether the list has moved.
    fn page_moved(&mut self) -> bool {
        self.page.read_with(self.cx, |page, _| {
            let top = page.list.logical_scroll_top();
            top.item_ix > 0 || top.offset_in_item > px(0.)
        })
    }

    fn rows(&mut self, rows: usize) {
        self.page.update(self.cx, |page, cx| {
            page.rows = rows;
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    /// The end of the box, with `rows` in it.
    fn end(rows: usize) -> Pixels {
        CEILING + GAP - (ROW + GAP) * rows as f32
    }
}

#[gpui::test]
fn it_stands_no_taller_than_its_ceiling(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 10, false);
    let tall = drawn.cx.debug_bounds("box").expect("drawn").size.height;
    assert_eq!(tall, CEILING);
    drawn.rows(2);
    let short = drawn.cx.debug_bounds("box").expect("drawn").size.height;
    assert_eq!(short, ROW * 2. + GAP, "no taller than its rows");
}

#[gpui::test]
fn it_fades_at_an_edge_only_while_more_lies_past_it(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 10, false);
    let edges = |drawn: &mut Drawn| {
        ["capped-above", "capped-below"].map(|edge| drawn.cx.debug_bounds(edge).is_some())
    };
    assert_eq!(edges(&mut drawn), [false, true], "at its top");
    drawn.notch(-1.);
    assert_eq!(edges(&mut drawn), [true, true]);
    drawn.notch(-40.);
    assert_eq!(edges(&mut drawn), [true, false], "at its end");
    drawn.rows(2);
    assert_eq!(edges(&mut drawn), [false, false], "all of it in sight");
}

#[gpui::test]
fn a_wheel_at_its_end_moves_the_page_with_the_next_notch(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 4, false);
    drawn.notch(-40.);
    assert_eq!(drawn.inside(), Drawn::end(4));
    assert!(!drawn.page_moved(), "the notch that reached the end");
    drawn.notch(-1.);
    assert!(drawn.page_moved());
}

#[gpui::test]
fn a_gesture_stays_with_the_box_it_began_in(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 4, false);
    drawn.swipe(0., -10., TouchPhase::Started);
    drawn.swipe(0., -400., TouchPhase::Moved);
    drawn.swipe(0., -80., TouchPhase::Moved);
    drawn.swipe(0., -80., TouchPhase::Ended);
    assert_eq!(drawn.inside(), Drawn::end(4));
    assert!(!drawn.page_moved(), "reaching the end stops it");
    drawn.swipe(0., -20., TouchPhase::Started);
    assert!(drawn.page_moved(), "a new gesture moves the page");
}

#[gpui::test]
fn a_scroll_the_app_makes_goes_on_past_the_end(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 4, false);
    for _ in 0..4 {
        // As each tick of a selection dragged past an edge does.
        drawn.cx.update(|_, cx| crate::surface::gesture::end(cx));
        drawn.swipe(0., -20., TouchPhase::Moved);
    }
    assert_eq!(drawn.inside(), Drawn::end(4));
    assert!(drawn.page_moved());
}

#[gpui::test]
fn a_gesture_begun_over_the_page_is_not_caught(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 10, false);
    let position = point(px(20.), px(10.));
    drawn.cx.simulate_event(ScrollWheelEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-10.))),
        touch_phase: TouchPhase::Started,
        ..Default::default()
    });
    drawn.cx.run_until_parked();
    drawn.swipe(0., -10., TouchPhase::Moved);
    assert_eq!(drawn.inside(), px(0.));
    assert!(drawn.page_moved());
}

#[gpui::test]
fn sideways_moves_the_line_and_never_the_box_or_the_page(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 10, true);
    let end = drawn.inside();
    // Up as well as aside, where both the box and the page have room.
    drawn.swipe(-40., 9., TouchPhase::Started);
    assert_eq!(drawn.aside(), px(-40.));
    drawn.swipe(-2000., -90., TouchPhase::Moved);
    drawn.swipe(-40., -90., TouchPhase::Moved);
    assert_eq!(drawn.inside(), end);
    assert!(!drawn.page_moved(), "at the line's end too");
}

#[gpui::test]
fn sideways_over_a_box_with_nothing_to_the_side_moves_nothing(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 10, false);
    drawn.swipe(-40., -9., TouchPhase::Started);
    drawn.swipe(-40., -90., TouchPhase::Moved);
    assert_eq!((drawn.aside(), drawn.inside()), (px(0.), px(0.)));
    assert!(!drawn.page_moved());
}

#[gpui::test]
fn it_follows_what_arrives_only_while_at_its_end(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 6, true);
    assert_eq!(drawn.inside(), Drawn::end(6), "opened at its end");
    drawn.rows(8);
    assert_eq!(drawn.inside(), Drawn::end(8));

    drawn.notch(1.);
    let read = drawn.inside();
    assert!(read > Drawn::end(8));
    drawn.rows(12);
    assert_eq!(drawn.inside(), read, "a reader further up is left there");

    drawn.notch(-40.);
    drawn.rows(14);
    assert_eq!(
        drawn.inside(),
        Drawn::end(14),
        "back at the end, it follows"
    );
}

#[gpui::test]
fn it_stays_by_a_row_the_reader_opened(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 6, true);
    let read = drawn.inside();
    drawn.page.update(drawn.cx, |page, _| page.scroll.stay());
    drawn.rows(12);
    assert_eq!(drawn.inside(), read);
}

#[gpui::test]
fn one_opened_with_nothing_arriving_starts_at_its_top(cx: &mut TestAppContext) {
    let mut drawn = open(cx, 10, false);
    assert_eq!(drawn.inside(), px(0.));
    drawn.rows(12);
    assert_eq!(drawn.inside(), px(0.));
}
