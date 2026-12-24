//! The mask on gpui-component's own cases, where gpui-component's mask left
//! them: a box scrolling down inside a scrolling box, and inside a list.

use super::Mask;
use gpui::{
    Context, InteractiveElement as _, IntoElement, ListAlignment, ListState, ParentElement as _,
    Pixels, Point, Render, ScrollDelta, ScrollHandle, ScrollWheelEvent,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext, Window, div,
    list, point, px,
};

fn mask(handle: &ScrollHandle) -> Mask {
    Mask {
        id: "mask".into(),
        handle: handle.clone(),
        axis: gpui::Axis::Vertical,
    }
}

/// A box 60 high over `inner`, its mask beside it, inside a box 100 high
/// that scrolls 400 more; or, `in_list`, as the first item of a list.
struct Nested {
    outer: ScrollHandle,
    inner: ScrollHandle,
    tall: Pixels,
    list: Option<ListState>,
}

impl Render for Nested {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (inner, tall) = (self.inner.clone(), self.tall);
        let boxed = move || {
            div()
                .relative()
                .w_full()
                .h(px(60.))
                .child(
                    div()
                        .id("inner")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&inner)
                        .child(div().w_full().h(tall)),
                )
                .child(mask(&inner))
        };
        match &self.list {
            Some(state) => div()
                .w(px(100.))
                .h(px(100.))
                .child(
                    list(state.clone(), move |ix, _, _| match ix {
                        0 => boxed().into_any_element(),
                        _ => div().w(px(100.)).h(px(40.)).into_any_element(),
                    })
                    .w_full()
                    .h_full(),
                )
                .into_any_element(),
            None => div()
                .id("outer")
                .w(px(100.))
                .h(px(100.))
                .overflow_y_scroll()
                .track_scroll(&self.outer)
                .child(boxed())
                .child(div().w_full().h(px(400.)))
                .into_any_element(),
        }
    }
}

struct Run {
    outer: ScrollHandle,
    inner: ScrollHandle,
    list: Option<ListState>,
}

fn open(cx: &mut TestAppContext, tall: Pixels, in_list: bool) -> (Run, &mut VisualTestContext) {
    let run = Run {
        outer: ScrollHandle::new(),
        inner: ScrollHandle::new(),
        list: in_list.then(|| ListState::new(10, ListAlignment::Top, px(1000.))),
    };
    let (_, vcx) = cx.add_window_view({
        let (outer, inner, list) = (run.outer.clone(), run.inner.clone(), run.list.clone());
        move |_, _| Nested {
            outer,
            inner,
            tall,
            list,
        }
    });
    vcx.run_until_parked();
    draw(vcx);
    (run, vcx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
}

fn wheel(cx: &mut VisualTestContext, dy: f32) {
    cx.simulate_event(ScrollWheelEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        ..Default::default()
    });
}

/// Where the inner box and what holds it stand after `play`.
fn after(
    cx: &mut TestAppContext,
    tall: Pixels,
    in_list: bool,
    play: impl Fn(&Run, &mut VisualTestContext),
) -> (Pixels, Pixels) {
    let (run, vcx) = open(cx, tall, in_list);
    play(&run, vcx);
    draw(vcx);
    let holder = match &run.list {
        // Down the list as item and offset in it, as one figure.
        Some(list) => {
            let top = list.logical_scroll_top();
            px(top.item_ix as f32 * -1000.) - top.offset_in_item
        }
        None => run.outer.offset().y,
    };
    (run.inner.offset().y, holder)
}

fn to_bottom(run: &Run, cx: &mut VisualTestContext) {
    run.inner.set_offset(Point::new(px(0.), px(-240.)));
    draw(cx);
}

#[gpui::test]
fn it_takes_the_wheel_while_its_box_has_room(cx: &mut TestAppContext) {
    let ours = after(cx, px(300.), false, |_, cx| wheel(cx, -40.));
    assert_eq!(ours, (px(-40.), px(0.)));
}

#[gpui::test]
fn at_the_end_it_hands_the_wheel_on(cx: &mut TestAppContext) {
    let ours = after(cx, px(300.), false, |run, cx| {
        to_bottom(run, cx);
        wheel(cx, -40.);
    });
    assert_eq!(ours, (px(-240.), px(-40.)));
}

#[gpui::test]
fn with_nothing_to_scroll_it_hands_the_wheel_on(cx: &mut TestAppContext) {
    let ours = after(cx, px(40.), false, |_, cx| wheel(cx, -40.));
    assert_eq!(ours, (px(0.), px(-40.)));
}

#[gpui::test]
fn a_box_past_its_end_until_it_lays_out_is_at_its_end(cx: &mut TestAppContext) {
    let ours = after(cx, px(300.), false, |run, cx| {
        to_bottom(run, cx);
        wheel(cx, -40.);
        wheel(cx, -40.);
    });
    assert_eq!(ours, (px(-240.), px(-80.)));
}

#[gpui::test]
fn in_a_list_it_takes_the_wheel_before_the_list_does(cx: &mut TestAppContext) {
    let ours = after(cx, px(300.), true, |_, cx| wheel(cx, -40.));
    assert_eq!(ours, (px(-40.), px(0.)));

    let ours = after(cx, px(300.), true, |run, cx| {
        to_bottom(run, cx);
        wheel(cx, -40.);
    });
    assert_eq!(ours, (px(-240.), px(-40.)));
}

#[gpui::test]
fn a_box_over_it_keeps_the_wheel_from_it(cx: &mut TestAppContext) {
    struct Covered(ScrollHandle);
    impl Render for Covered {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .relative()
                .w(px(100.))
                .h(px(60.))
                .child(
                    div()
                        .id("inner")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.0)
                        .child(div().w_full().h(px(300.))),
                )
                .child(mask(&self.0))
                .child(div().absolute().top_0().left_0().size_full().occlude())
        }
    }
    let handle = ScrollHandle::new();
    let (_, vcx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| Covered(handle)
    });
    draw(vcx);
    wheel(vcx, -40.);
    assert_eq!(handle.offset().y, px(0.));
}
