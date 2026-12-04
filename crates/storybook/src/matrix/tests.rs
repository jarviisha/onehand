use super::{Column, applies};
use crate::frame::{Part, Storybook, View};
use crate::sample::{NARROW, WIDE};
use crate::setup;
use gpui::{AppContext as _, Pixels, TestAppContext, VisualTestContext, px, size};

/// How far two edges may differ and still be the same: layout rounds to the
/// pixel's fractions.
const SLACK: Pixels = px(0.5);

#[test]
fn applies_only_where_the_part_takes_actions() {
    for part in Part::ALL {
        for column in [Column::Short, Column::Words, Column::Unbroken] {
            assert!(applies(part, column), "{part:?} {column:?}");
        }
        let acts = matches!(part, Part::NamedRow | Part::LeadRow | Part::PageHead);
        for column in [Column::Refusing, Column::AtWork] {
            assert_eq!(applies(part, column), acts, "{part:?} {column:?}");
        }
    }
}

/// A cell's width is set outside its zoom, so 150% gets the same pixels as
/// 100% (fewer rems, harder strain), and five columns never squeeze it.
#[gpui::test]
fn a_cell_keeps_its_width_under_zoom(cx: &mut TestAppContext) {
    cx.update(setup);
    let mut built = None;
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        let storybook = cx.new(Storybook::new);
        built = Some(storybook.clone());
        storybook
    });
    let storybook = built.expect("the window was built without the storybook");
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.simulate_resize(size(px(1280.), px(800.)));
    storybook.update(cx, |storybook, cx| {
        storybook.show(View::Matrix, Part::NamedRow, cx)
    });
    cx.run_until_parked();
    let rem = cx.update(|window, _| window.rem_size());
    let width = |cx: &mut VisualTestContext, band: &str, zoom: u32| {
        let selector = format!("cell-named_row-Unbroken-{band}-{zoom}");
        let selector: &'static str = Box::leak(selector.into_boxed_str());
        cx.debug_bounds(selector)
            .unwrap_or_else(|| panic!("no cell {selector}"))
            .size
            .width
    };
    for (band, expected) in [("narrow", rem * NARROW.0), ("wide", rem * WIDE.0)] {
        for zoom in [100, 150] {
            let drawn = width(cx, band, zoom);
            assert!(
                (drawn - expected).abs() <= SLACK,
                "{band} at {zoom}%: {drawn:?}, not {expected:?}"
            );
        }
    }
}

/// The wide band is wider than the window: the grid scrolls sideways, so its
/// last column can be reached.
#[gpui::test]
fn the_wide_band_scrolls_sideways(cx: &mut TestAppContext) {
    use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, TouchPhase, point};
    cx.update(setup);
    let mut built = None;
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        let storybook = cx.new(Storybook::new);
        built = Some(storybook.clone());
        storybook
    });
    let storybook = built.expect("the window was built without the storybook");
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.simulate_resize(size(px(1280.), px(800.)));
    storybook.update(cx, |storybook, cx| {
        storybook.show(View::Matrix, Part::NamedRow, cx)
    });
    cx.run_until_parked();
    let last = "cell-named_row-AtWork-wide-100";
    let before = cx.debug_bounds(last).expect("no last cell").origin.x;
    cx.simulate_event(ScrollWheelEvent {
        position: point(px(640.), px(400.)),
        delta: ScrollDelta::Pixels(point(px(-800.), px(0.))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    let after = cx.debug_bounds(last).expect("no last cell").origin.x;
    assert!(
        before - after >= px(400.),
        "the grid did not scroll sideways: {before:?} then {after:?}"
    );
}
