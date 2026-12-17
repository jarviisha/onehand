use super::*;
use crate::Paint as _;
use gpui::{Context, Element as _, Render, TestAppContext, VisualTestContext, accesskit, div};

/// The ring.
struct Pair;

impl Render for Pair {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let ink = cx.palette().foreground;
        div().flex().items_start().text_size(px(13.)).child(
            div()
                .flex_none()
                .debug_selector(|| "ours".into())
                .child(progress_ring("ours-ring", 40., ink, "Spent")),
        )
    }
}

/// The ring takes the room gpui-component's small ring took, 12px square.
#[gpui::test]
fn a_ring_takes_the_room_the_library_ring_took(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pair);
    cx.run_until_parked();
    let ours = cx.debug_bounds("ours").expect("drawn").size;
    assert_eq!(ours, gpui::size(px(12.), px(12.)));
}

/// A screen reader hears a progress indicator by its name, at its percent
/// out of 0 to 100.
#[gpui::test]
fn a_screen_reader_hears_the_ring_by_name_and_percent(cx: &mut TestAppContext) {
    let window = cx.add_empty_window();
    window.update(|_, _| {
        let mut node = accesskit::Node::new(Role::ProgressIndicator);
        named("ring".into(), "Spent".into(), 40.)
            .into_element()
            .write_a11y_info(&mut node);
        assert_eq!(node.role(), Role::ProgressIndicator);
        assert_eq!(node.label(), Some("Spent"));
        assert_eq!(node.numeric_value(), Some(40.));
        assert_eq!(node.min_numeric_value(), Some(0.));
        assert_eq!(node.max_numeric_value(), Some(100.));
    });
}

/// The move curve is gpui-component 0.8.0's `cubic-bezier(0.2, 0, 0, 1)`: at each
/// tenth as gpui-component's easing gave it, within 1e-3, and never falling.
#[test]
fn the_ring_eases_on_the_library_move_curve() {
    const MOVE: [f32; 11] = [
        0.0, 0.15624997, 0.5, 0.6880669, 0.8022837, 0.8778336, 0.92907244, 0.96331847, 0.9848621,
        0.996459, 1.0,
    ];
    for (n, want) in MOVE.iter().enumerate() {
        let done = n as f32 / 10.;
        assert!((settle(done) - want).abs() < 1e-3, "{done}");
    }
    for n in 0..100 {
        let (done, next) = (n as f32 / 100., (n + 1) as f32 / 100.);
        assert!(settle(next) >= settle(done), "it never falls: {done}");
    }
}

/// A new value is reached in the ease time, from wherever the ring showed
/// when it changed; at once when motion is reduced.
#[test]
fn a_new_value_is_eased_to_from_where_the_ring_was() {
    let start = Instant::now();
    let mut easing = Easing::at_rest(10., start);
    assert_eq!(easing.shown(start), (10., false));

    easing.aim(90., start, false);
    let (half, moving) = easing.shown(start + EASE_TIME / 2);
    assert!(moving && half > 50. && half < 90., "{half}");
    assert_eq!(easing.shown(start + EASE_TIME), (90., false));

    let midway = start + EASE_TIME / 2;
    easing.aim(20., midway, false);
    assert_eq!(easing.shown(midway).0, half);
    assert_eq!(easing.shown(midway + EASE_TIME), (20., false));

    easing.aim(70., midway, true);
    assert_eq!(easing.shown(midway), (70., false));
}
