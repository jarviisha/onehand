//! A page box that lists: its empty line, its rows and its cut, in order;
//! and a box's title, which gives way before its control.

use super::list_box;
use crate::Cut;
use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px, rems,
};

struct Boxed {
    rows: usize,
    cut: Cut,
}

impl Render for Boxed {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let rows = (0..self.rows).map(|i| {
            div()
                .debug_selector(move || format!("row-{i}"))
                .child(format!("row {i}"))
                .into_any_element()
        });
        div().w(rems(30.)).child(
            list_box("Things")
                .count(self.rows)
                .rows(rows)
                .empty("No things yet")
                .cut(self.cut.clone()),
        )
    }
}

fn drawn(rows: usize, cut: Cut, cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(move |_, _| Boxed {
        rows,
        cut: cut.clone(),
    });
    cx.run_until_parked();
    cx
}

#[gpui::test]
fn a_list_box_with_no_rows_says_its_empty_words(cx: &mut TestAppContext) {
    let cx = drawn(0, Cut::more(0), cx);
    assert!(cx.debug_bounds("Things-empty").is_some());
    assert!(cx.debug_bounds("Things-cut").is_none());
}

#[gpui::test]
fn a_list_box_draws_rows_then_its_cut(cx: &mut TestAppContext) {
    let cx = drawn(3, Cut::more(2), cx);
    assert!(cx.debug_bounds("Things-empty").is_none());
    let last = cx.debug_bounds("row-2").expect("last row");
    let cut = cx.debug_bounds("Things-cut").expect("cut");
    assert!(cut.top() >= last.bottom(), "{cut:?} under {last:?}");
}

#[gpui::test]
fn an_earlier_cut_stands_above_the_rows(cx: &mut TestAppContext) {
    let cx = drawn(3, Cut::earlier(2).above(), cx);
    let first = cx.debug_bounds("row-0").expect("first row");
    let cut = cx.debug_bounds("Things-cut").expect("cut");
    assert!(cut.bottom() <= first.top(), "{cut:?} over {first:?}");
}

#[gpui::test]
fn a_list_box_at_its_cap_draws_no_cut(cx: &mut TestAppContext) {
    let cx = drawn(3, Cut::more(0), cx);
    assert!(cx.debug_bounds("Things-cut").is_none());
}

struct Waiting;

impl Render for Waiting {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        div().w(rems(30.)).child(
            list_box("Things")
                .empty("No things yet")
                .waiting(crate::waiting_line("Reading the things…", cx))
                .note("1 older thing was removed"),
        )
    }
}

/// While its content is on its way it says so, and not that it is empty;
/// its note stands under it either way.
#[gpui::test]
fn a_waiting_list_box_says_it_waits_not_that_it_is_empty(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| Waiting);
    cx.run_until_parked();
    assert!(cx.debug_bounds("Things-waiting").is_some());
    assert!(cx.debug_bounds("Things-empty").is_none());
    assert!(cx.debug_bounds("Things-note").is_some());
}

struct Failed;

impl Render for Failed {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let row = div()
            .debug_selector(|| "row-0".into())
            .child("kept")
            .into_any_element();
        div().w(rems(30.)).child(
            list_box("Things")
                .failed("The things could not be read: gone")
                .rows([row]),
        )
    }
}

/// A read that failed says so over what it still lists.
#[gpui::test]
fn a_failed_read_stands_over_the_rows(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| Failed);
    cx.run_until_parked();
    let failed = cx.debug_bounds("Things-failed").expect("failed line");
    let row = cx.debug_bounds("row-0").expect("row");
    assert!(failed.bottom() <= row.top(), "{failed:?} over {row:?}");
}

/// A form with nothing in its way draws no box and no bar.
#[gpui::test]
fn problems_draw_nothing_when_there_are_none(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| {
        assert!(super::problems(Vec::<String>::new(), cx).is_none());
        assert!(super::problems_bar(Vec::<String>::new(), cx).is_none());
        assert!(super::problems(["Name it first"], cx).is_some());
        assert!(super::problems_bar(["Name it first"], cx).is_some());
    });
}

/// A box `width` rems wide, titled `title`, a count and a control beside it.
struct Titled {
    title: String,
    width: f32,
}

impl Render for Titled {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let control = div()
            .debug_selector(|| "control".into())
            .w(rems(2.))
            .h(rems(1.))
            .into_any_element();
        div()
            .debug_selector(|| "box".into())
            .w(rems(self.width))
            .child(super::card_title(
                self.title.clone(),
                Some(3),
                Some(control),
                cx,
            ))
    }
}

#[gpui::test]
fn a_long_box_title_gives_way_before_its_control(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let at = |title: String, cx: &mut TestAppContext| {
        let (_, cx) = cx.add_window_view(move |_, _| Titled {
            title: title.clone(),
            width: 20.,
        });
        cx.run_until_parked();
        let mut part = |sel: &'static str| cx.debug_bounds(sel).expect(sel);
        (
            part("box"),
            part("card-title"),
            part("card-count"),
            part("control"),
        )
    };
    let (_, short, short_count, _) = at("Notes".into(), cx);
    for title in ["word ".repeat(40), "x".repeat(200)] {
        let (frame, named, count, control) = at(title, cx);
        assert!(control.right() <= frame.right(), "the control left the box");
        assert!(
            named.right() <= count.left(),
            "the title runs into the count"
        );
        assert!(
            count.right() <= control.left(),
            "the count runs into the control"
        );
        assert_eq!(count.size, short_count.size, "the count was squeezed");
        assert_eq!(
            named.size.height, short.size.height,
            "the title took a second line"
        );
    }
}

/// A list of two rows and every line it can say, at a `rem` of its own.
struct Aligned {
    focus: gpui::FocusHandle,
    scroll: gpui::ScrollHandle,
    rem: f32,
    unboxed: bool,
    scrolls: bool,
}

impl Render for Aligned {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(self.rem));
        let rows = ["one", "two"].map(|name| {
            crate::lead_row(format!("row-{name}"), &self.focus, name).into_any_element()
        });
        let mut list = list_box("Things")
            .failed("The things could not be read")
            .rows(rows)
            .cut(Cut::more(3))
            .control(div().debug_selector(|| "end".into()).child("All"))
            .note("1 older thing was removed");
        if self.unboxed {
            list = list.unboxed();
        }
        if self.scrolls {
            list = list.scrolls(1, &self.scroll);
        }
        div()
            .debug_selector(|| "around".into())
            .w(rems(30.))
            .child(list)
    }
}

/// Title, rows' words and lines start on one edge, boxed or not, scrolling
/// or not, at every zoom; and no row leaves what holds the list.
#[gpui::test]
fn a_list_and_its_title_stand_on_one_text_axis(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for rem in [16., 17.6, 20., 24.] {
        for (unboxed, scrolls) in [(false, false), (false, true), (true, false), (true, true)] {
            let (_, cx) = cx.add_window_view(|_, cx| Aligned {
                focus: cx.focus_handle(),
                scroll: gpui::ScrollHandle::new(),
                rem,
                unboxed,
                scrolls,
            });
            cx.run_until_parked();
            let at = format!("rem {rem}, unboxed {unboxed}, scrolls {scrolls}");
            let mut part = |sel: &'static str| cx.debug_bounds(sel).expect(sel);
            let title = part("card-title").left();
            for sel in [
                "row-one-title",
                "Things-failed",
                "Things-cut",
                "Things-note",
            ] {
                let off = (part(sel).left() - title).abs();
                assert!(off < px(1.), "{at}: {sel} stands {off:?} off the title");
            }
            let (around, row) = (part("around"), part("row-one"));
            // Drawn out as far on the right, short of a scrolling list's bar.
            if !scrolls {
                let (left, right) = (title - row.left(), row.right() - part("end").right());
                assert!(
                    (left - right).abs() < px(1.),
                    "{at}: {left:?} out on the left, {right:?} on the right"
                );
            }
            assert!(
                row.left() >= around.left() && row.right() <= around.right(),
                "{at}: {row:?} leaves {around:?}"
            );
        }
    }
}
