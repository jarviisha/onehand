//! A scrolling box on gpui-component's own layouts, where gpui-component's box
//! left them: where it and what stands around it land, before and after a
//! wheel, and whether a wheel at its end reaches what holds it.

use crate::Layout as _;
use crate::Scrolls as _;
use gpui::{
    AnyElement, Bounds, Context, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Render, ScrollDelta, ScrollHandle, ScrollWheelEvent, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};

fn scrolling(d: gpui::Div) -> AnyElement {
    d.scroll_y_with_bar()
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
    /// Held under a most of its own, scrolling the rest.
    OwnMost,
    /// A flex item given way to its siblings.
    FlexItem,
    /// Its own padding inside the bar's reach.
    Padded,
    /// Inside a box that scrolls too.
    Nested,
}

struct View {
    case: Case,
    outer: ScrollHandle,
}

impl Render for View {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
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
            Case::OwnMost => div()
                .v_flex()
                .w(px(200.))
                .child(
                    div().child(scrolling(
                        div()
                            .max_h(px(100.))
                            .child(plain(100.))
                            .child(row("last", 50.)),
                    )),
                )
                .child(row("footer", 10.))
                .into_any_element(),
            Case::FlexItem => div()
                .v_flex()
                .w(px(100.))
                .h(px(100.))
                .child(row("header", 20.))
                .child(scrolling(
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

fn seen(cx: &mut TestAppContext, case: Case, wheels: &[f32]) -> Seen {
    let outer = ScrollHandle::new();
    let (_, vcx) = cx.add_window_view({
        let outer = outer.clone();
        move |_, _| View { case, outer }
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

/// A run as the frozen table writes it: the case, each probe's box or `-`,
/// and where what holds the box stands.
fn line(case: Case, (boxes, outer): &Seen) -> String {
    let n = |p: Pixels| format!("{:?}", p / px(1.));
    let boxes: Vec<String> = boxes
        .iter()
        .map(|b| {
            b.map_or("-".into(), |b| {
                format!(
                    "{},{},{},{}",
                    n(b.origin.x),
                    n(b.origin.y),
                    n(b.size.width),
                    n(b.size.height)
                )
            })
        })
        .collect();
    format!("{case:?}: {} | {}", boxes.join(" "), n(*outer))
}

/// Each case's run as gpui-component's scrolling box left it, taken while
/// ours agreed exactly.
const SEEN: &str = "\
    AutoHeight: - - 0.0,100.0,200.0,10.0 | 0.0
    MaxHeight: - 0.0,100.0,200.0,50.0 0.0,90.0,200.0,10.0 - 0.0,50.0,200.0,50.0 0.0,90.0,200.0,10.0 | 0.0
    FlexItem: 0.0,0.0,100.0,20.0 0.0,20.0,100.0,50.0 0.0,80.0,100.0,20.0 0.0,0.0,100.0,20.0 0.0,-30.0,100.0,50.0 0.0,80.0,100.0,20.0 | 0.0
    Padded: - 10.0,10.0,80.0,30.0 - - 10.0,-30.0,80.0,30.0 - | 0.0
    Nested: - 0.0,0.0,100.0,50.0 - - 0.0,-40.0,100.0,50.0 - - 0.0,-140.0,100.0,50.0 - - 0.0,-140.0,100.0,50.0 - | 0.0
";

/// `case` run on our box, as the frozen table says.
fn alike(cx: &mut TestAppContext, case: Case, wheels: &[f32]) -> Seen {
    let ours = seen(cx, case, wheels);
    let head = format!("{case:?}:");
    let frozen = SEEN.lines().map(str::trim).find(|l| l.starts_with(&head));
    assert_eq!(Some(line(case, &ours).as_str()), frozen);
    ours
}

#[gpui::test]
fn it_lays_out_and_scrolls_as_the_table_says(cx: &mut TestAppContext) {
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

/// The most a box is given of its own holds it and not what it scrolls.
#[gpui::test]
fn a_box_with_a_most_of_its_own_scrolls_the_rest(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (all, _) = seen(cx, Case::OwnMost, &[-500.]);
    assert_eq!(all[2].unwrap().top(), px(100.), "held under it");
    assert_eq!(all[4].unwrap().top(), px(50.), "to the end of its content");
}
