//! How long a long scrolling region takes to draw while it is scrolled top to
//! bottom: the scroll machinery's timing, taken before and after it is
//! replaced. Ignored by default; run it alone with `--ignored --nocapture`.
//! It times the scrollbar and the scrolling element in a test window, not the
//! app's own rows, which are plain text here.

use crate::{Scrolls as _, scrollbar};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ListAlignment, ListState,
    ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, VisualTestContext, Window, div, list, px,
};
use std::time::{Duration, Instant};

/// Rows in the long list (the file tree's cap) and the long box (the
/// transcript's restored items).
const LIST_ROWS: usize = 600;
const BOX_ROWS: usize = 2000;
/// Steps a region is scrolled through, top to bottom.
const STEPS: usize = 200;
const ROW_H: f32 = 20.;

fn row(i: usize) -> AnyElement {
    div()
        .h(px(ROW_H))
        .child(format!("row {i}"))
        .into_any_element()
}

/// The three regions, one at a time.
#[derive(Clone, Copy)]
enum Region {
    List,
    BoxWithBar,
    BoxScrolls,
}

struct Long {
    region: Region,
    list: ListState,
    scroll: ScrollHandle,
}

impl Render for Long {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = || (0..BOX_ROWS).map(row);
        let body = match self.region {
            Region::List => div()
                .size_full()
                .relative()
                .child(list(self.list.clone(), |i, _, _| row(i)).size_full())
                .child(scrollbar(&self.list))
                .into_any_element(),
            Region::BoxWithBar => div()
                .size_full()
                .relative()
                .child(
                    div()
                        .id("box")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .children(rows()),
                )
                .child(scrollbar(&self.scroll))
                .into_any_element(),
            Region::BoxScrolls => div()
                .id("scrolls")
                .size_full()
                .children(rows())
                .scroll_y_with_bar(),
        };
        div().size(px(800.)).child(body)
    }
}

/// The median and the worst of `times`.
fn spread(mut times: Vec<Duration>) -> (Duration, Duration) {
    times.sort();
    (times[times.len() / 2], times[times.len() - 1])
}

fn time(region: Region, cx: &mut TestAppContext) -> (Duration, Duration) {
    cx.update(crate::init);
    let list = ListState::new(LIST_ROWS, ListAlignment::Top, px(200.));
    let scroll = ScrollHandle::new();
    let (view, cx): (_, &mut VisualTestContext) = cx.add_window_view({
        let (list, scroll) = (list.clone(), scroll.clone());
        move |_, _| Long {
            region,
            list,
            scroll,
        }
    });
    cx.run_until_parked();
    let rows = match region {
        Region::List => LIST_ROWS,
        _ => BOX_ROWS,
    };
    let step = rows as f32 * ROW_H / STEPS as f32;
    let mut times = Vec::with_capacity(STEPS);
    for n in 1..=STEPS {
        let at = Instant::now();
        cx.update(|window, cx| {
            match region {
                Region::List => list.scroll_by(px(step)),
                _ => scroll.set_offset(gpui::point(px(0.), px(-(step * n as f32)))),
            }
            view.update(cx, |_, cx| cx.notify());
            window.refresh();
        });
        times.push(at.elapsed());
    }
    spread(times)
}

fn report(name: &str, (median, worst): (Duration, Duration)) {
    println!("scroll timing {name}: median {median:?}, worst {worst:?} over {STEPS} frames");
}

#[gpui::test]
#[ignore = "a timing, run alone"]
fn a_long_list_scrolls(cx: &mut TestAppContext) {
    report("list 600 + scrollbar", time(Region::List, cx));
}

#[gpui::test]
#[ignore = "a timing, run alone"]
fn a_long_box_scrolls_with_its_bar(cx: &mut TestAppContext) {
    report("box 2000 + scrollbar", time(Region::BoxWithBar, cx));
}

#[gpui::test]
#[ignore = "a timing, run alone"]
fn a_long_box_scrolls(cx: &mut TestAppContext) {
    report("box 2000 scroll_y_with_bar", time(Region::BoxScrolls, cx));
}
