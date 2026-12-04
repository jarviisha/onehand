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

/// Every sample in a band starts at the same height, whatever its column's
/// label wraps to, so rows can be compared across columns.
#[gpui::test]
fn samples_in_a_band_start_level(cx: &mut TestAppContext) {
    cx.update(setup);
    let mut built = None;
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        let storybook = cx.new(Storybook::new);
        built = Some(storybook.clone());
        storybook
    });
    let storybook = built.expect("the window was built without the storybook");
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.simulate_resize(size(px(1600.), px(1000.)));
    storybook.update(cx, |storybook, cx| {
        storybook.show(View::Matrix, Part::NamedRow, cx)
    });
    cx.run_until_parked();
    let top = |cx: &mut VisualTestContext, column: Column| {
        let selector = format!("cell-named_row-{column:?}-narrow-100-sample");
        let selector: &'static str = Box::leak(selector.into_boxed_str());
        cx.debug_bounds(selector)
            .unwrap_or_else(|| panic!("no sample {selector}"))
            .origin
            .y
    };
    let first = top(cx, Column::Short);
    for column in [
        Column::Words,
        Column::Unbroken,
        Column::Refusing,
        Column::AtWork,
    ] {
        let y = top(cx, column);
        assert!(
            (y - first).abs() <= SLACK,
            "{column:?} starts at {y:?}, not {first:?}"
        );
    }
}

#[test]
fn each_part_is_strained_at_the_widths_its_place_in_the_app_takes() {
    use crate::sample::{DOCK_NARROWEST, DOCK_WIDE, PAGE_NARROWEST};
    use onehand_ui::tokens::PAGE_WIDE;
    for part in [
        Part::NamedRow,
        Part::LeadRow,
        Part::FoldRow,
        Part::PickRow,
        Part::TreeRow,
    ] {
        assert_eq!(super::widths(part), (WIDE, NARROW), "{part:?}");
    }
    assert_eq!(super::widths(Part::PageHead), (PAGE_WIDE, PAGE_NARROWEST));
    assert_eq!(super::widths(Part::TabChip), (DOCK_WIDE, DOCK_NARROWEST));
}

/// Each column's name stands over its cell, to the last column: the frame's
/// edge around a cell must not push the cells away from their names.
#[gpui::test]
fn names_stand_over_their_cells(cx: &mut TestAppContext) {
    cx.update(setup);
    let mut built = None;
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        let storybook = cx.new(Storybook::new);
        built = Some(storybook.clone());
        storybook
    });
    let storybook = built.expect("the window was built without the storybook");
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.simulate_resize(size(px(1600.), px(1000.)));
    storybook.update(cx, |storybook, cx| {
        storybook.show(View::Matrix, Part::NamedRow, cx)
    });
    cx.run_until_parked();
    for column in [Column::Short, Column::AtWork] {
        let name = format!("name-{column:?}-narrow-100");
        let cell = format!("cell-named_row-{column:?}-narrow-100");
        let name: &'static str = Box::leak(name.into_boxed_str());
        let cell: &'static str = Box::leak(cell.into_boxed_str());
        let name = cx.debug_bounds(name).expect("no name").origin.x;
        let cell = cx.debug_bounds(cell).expect("no cell").origin.x;
        assert!(
            (name - cell).abs() <= SLACK,
            "{column:?}: name at {name:?}, cell at {cell:?}"
        );
    }
}
