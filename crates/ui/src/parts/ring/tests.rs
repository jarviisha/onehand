use super::*;
use crate::Paint as _;
use gpui::{Context, Element as _, Render, TestAppContext, VisualTestContext, accesskit, div};

/// The ring, drawn by us and by the library side by side.
struct Pair;

impl Render for Pair {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_component::Sizable as _;
        window.set_rem_size(px(16.));
        let ink = cx.palette().foreground;
        div()
            .flex()
            .items_start()
            .text_size(px(13.))
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "ours".into())
                    .child(progress_ring("ours-ring", 40., ink, "Spent")),
            )
            .child(
                div().flex_none().debug_selector(|| "theirs".into()).child(
                    gpui_component::progress::ProgressCircle::new("theirs-ring")
                        .small()
                        .color(ink)
                        .value(40.),
                ),
            )
    }
}

/// The ring takes the room the library's small ring took.
#[gpui::test]
fn a_ring_takes_the_room_the_library_ring_took(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(crate::init);
    let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pair);
    cx.run_until_parked();
    let ours = cx.debug_bounds("ours").expect("drawn").size;
    let theirs = cx.debug_bounds("theirs").expect("drawn").size;
    assert_eq!(ours, theirs);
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

/// The move curve is the library's `cubic-bezier(0.2, 0, 0, 1)`.
#[test]
fn the_ring_eases_on_the_library_move_curve() {
    let theirs = gpui_base::Easing::cubic_bezier(0.2, 0., 0., 1.).expect("valid");
    for step in 0..=20 {
        let done = step as f32 / 20.;
        let (ours, theirs) = (settle(done), theirs.sample(done));
        assert!((ours - theirs).abs() < 1e-3, "{done}: {ours} vs {theirs}");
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
