//! A scrolling box against the library's, while both exist, on the library's
//! own layouts: where it and what stands around it land, before and after a
//! wheel, and whether a wheel at its end reaches what holds it.

use crate::Layout as _;
use crate::Scrolls as _;
use gpui::{
    AnyElement, Bounds, Context, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Render, ScrollDelta, ScrollHandle, ScrollWheelEvent, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Whose {
    Ours,
    Theirs,
}

fn scrolling(whose: Whose, d: gpui::Div) -> AnyElement {
    match whose {
        Whose::Ours => d.scroll_y_with_bar(),
        Whose::Theirs => {
            use gpui_component::scroll::ScrollableElement as _;
            d.overflow_y_scrollbar().into_any_element()
        }
    }
}

fn row(selector: &'static str, height: f32) -> gpui::Div {
    div()
        .h(px(height))
        .flex_shrink_0()
        .debug_selector(move || selector.to_string())
}

fn plain(height: f32) -> gpui::Div {
    div().h(px(height)).flex_shrink_0()
}

#[derive(Clone, Copy, Debug)]
enum Case {
    /// Grown to its content inside a parent of no height of its own.
    AutoHeight,
    /// Held under the parent's most, scrolling the rest.
    MaxHeight,
    /// A flex item given way to its siblings.
    FlexItem,
    /// Its own padding inside the bar's reach.
    Padded,
    /// Inside a box that scrolls too.
    Nested,
}

struct View {
    whose: Whose,
    case: Case,
    outer: ScrollHandle,
}

impl Render for View {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let w = self.whose;
        match self.case {
            Case::AutoHeight => div()
                .size_full()
                .child(
                    div()
                        .v_flex()
                        .w(px(200.))
                        .child(
                            div().v_flex().flex_1().overflow_hidden().child(
                                div().flex_1().overflow_hidden().child(scrolling(
                                    w,
                                    div()
                                        .v_flex()
                                        .size_full()
                                        .child(plain(50.))
                                        .child(plain(50.)),
                                )),
                            ),
                        )
                        .child(row("footer", 10.)),
                )
                .into_any_element(),
            Case::MaxHeight => div()
                .v_flex()
                .w(px(200.))
                .max_h(px(100.))
                .child(
                    div().v_flex().flex_1().overflow_hidden().child(
                        div().flex_1().overflow_hidden().child(scrolling(
                            w,
                            div()
                                .v_flex()
                                .size_full()
                                .child(plain(50.))
                                .child(plain(50.))
                                .child(row("last", 50.)),
                        )),
                    ),
                )
                .child(row("footer", 10.))
                .into_any_element(),
            Case::FlexItem => div()
                .v_flex()
                .w(px(100.))
                .h(px(100.))
                .child(row("header", 20.))
                .child(scrolling(
                    w,
                    div()
                        .v_flex()
                        .flex_1()
                        .child(row("last", 50.))
                        .children((0..5).map(|_| plain(50.))),
                ))
                .child(row("footer", 20.))
                .into_any_element(),
            Case::Padded => div()
                .w(px(100.))
                .h(px(100.))
                .child(scrolling(
                    w,
                    div()
                        .p(px(10.))
                        .child(row("last", 30.))
                        .children((0..5).map(|_| plain(50.))),
                ))
                .into_any_element(),
            Case::Nested => div()
                .id("outer")
                .w(px(100.))
                .h(px(100.))
                .overflow_y_scroll()
                .track_scroll(&self.outer)
                .child(
                    div().h(px(60.)).child(scrolling(
                        w,
                        div()
                            .size_full()
                            .child(row("last", 50.))
                            .children((0..3).map(|_| plain(50.))),
                    )),
                )
                .child(plain(400.))
                .into_any_element(),
        }
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
}

fn wheel(cx: &mut VisualTestContext, dy: f32) {
    cx.simulate_event(ScrollWheelEvent {
        position: point(px(10.), px(30.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        ..Default::default()
    });
    draw(cx);
}

/// What one run shows: each probe's bounds at rest, after each of `wheels`,
/// and where what holds the box has scrolled to.
type Seen = (Vec<Option<Bounds<Pixels>>>, Pixels);

fn seen(cx: &mut TestAppContext, whose: Whose, case: Case, wheels: &[f32]) -> Seen {
    let outer = ScrollHandle::new();
    let (_, vcx) = cx.add_window_view({
        let outer = outer.clone();
        move |_, _| View { whose, case, outer }
    });
    draw(vcx);
    let probe =
        |vcx: &mut VisualTestContext| ["header", "last", "footer"].map(|s| vcx.debug_bounds(s));
    let mut all: Vec<_> = probe(vcx).into();
    for dy in wheels {
        wheel(vcx, *dy);
        all.extend(probe(vcx));
    }
    (all, outer.offset().y)
}

fn alike(cx: &mut TestAppContext, case: Case, wheels: &[f32]) -> Seen {
    let ours = seen(cx, Whose::Ours, case, wheels);
    let theirs = seen(cx, Whose::Theirs, case, wheels);
    assert_eq!(ours, theirs, "{case:?}");
    ours
}

#[gpui::test]
fn it_lays_out_and_scrolls_as_the_librarys_does(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (auto, _) = alike(cx, Case::AutoHeight, &[]);
    assert_eq!(auto[2].unwrap().top(), px(100.), "grown to its content");

    let (most, _) = alike(cx, Case::MaxHeight, &[-50.]);
    assert_eq!(most[2].unwrap().top(), px(90.), "held under the most");
    assert!(
        most[4].unwrap().top() < most[1].unwrap().top(),
        "and scrolls"
    );

    let (flex, _) = alike(cx, Case::FlexItem, &[-50.]);
    assert_eq!(flex[2].unwrap().top(), px(80.), "gives way to its siblings");
    assert!(flex[4].unwrap().top() < flex[1].unwrap().top());

    let (padded, _) = alike(cx, Case::Padded, &[-40.]);
    assert_eq!(padded[1].unwrap().top(), px(10.), "its padding its own");
}

#[gpui::test]
fn it_keeps_the_wheel_even_at_its_end(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, outer) = alike(cx, Case::Nested, &[-40., -200., -40.]);
    assert_eq!(outer, px(0.), "what holds it never moves");
}
