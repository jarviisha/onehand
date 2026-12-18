use crate::frame::{Part, Storybook, View};
use crate::setup;
use gpui::{
    AppContext as _, Entity, IntoElement as _, TestAppContext, VisualTestContext, point, px, size,
};
use onehand_ui::Mode;

/// The storybook in a window `width` by `height`, showing `view`.
pub(crate) fn shown(
    view: View,
    part: Part,
    width: f32,
    height: f32,
    cx: &mut TestAppContext,
) -> (Entity<Storybook>, &mut VisualTestContext) {
    cx.update(setup);
    let mut built = None;
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        let storybook = cx.new(Storybook::new);
        built = Some(storybook.clone());
        storybook
    });
    let storybook = built.expect("the window was built without the storybook");
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.simulate_resize(size(px(width), px(height)));
    storybook.update(cx, |storybook, cx| storybook.show(view, part, cx));
    cx.run_until_parked();
    (storybook, cx)
}

/// Every view, with every part the matrix offers, in both palettes and at
/// each zoom a page is drawn at, outlined at the second, through
/// layout, prepaint and paint: a mistake that only shows when an element is
/// laid out or painted (a zoom's rem override, a cell's bounds) panics here,
/// where only building the elements would not reach it.
#[gpui::test]
fn every_view_draws_in_both_palettes(cx: &mut TestAppContext) {
    cx.update(setup);
    let mut built = None;
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        let storybook = cx.new(Storybook::new);
        built = Some(storybook.clone());
        storybook
    });
    let storybook = built.expect("the window was built without the storybook");
    let cx = &mut VisualTestContext::from_window(window, cx);
    for mode in [Mode::Light, Mode::Dark] {
        cx.update(|window, cx| onehand_ui::set_mode(mode, Some(window), cx));
        for zoom in crate::matrix::ZOOMS {
            storybook.update(cx, |storybook, cx| {
                let mut focus = storybook.focus();
                focus.zoom = Some(zoom);
                storybook.set_focus(focus, cx);
                storybook.set_outlines(zoom != crate::matrix::ZOOMS[0], cx);
            });
            for view in View::ALL {
                for part in Part::ALL {
                    storybook.update(cx, |storybook, cx| storybook.show(view, part, cx));
                    let drawn = storybook.clone();
                    cx.draw(point(px(0.), px(0.)), size(px(1280.), px(800.)), |_, _| {
                        drawn.into_any_element()
                    });
                }
            }
        }
    }
}

/// The window opens in onehand's own palette, not `init`'s default: the
/// palette after setup is the one choosing Light puts in force.
#[gpui::test]
fn the_palette_is_in_force_from_the_start(cx: &mut TestAppContext) {
    use onehand_ui::Paint as _;
    cx.update(setup);
    let opened = cx.update(|cx| format!("{:?}", cx.palette()));
    cx.update(|cx| onehand_ui::set_mode(Mode::Light, None, cx));
    let light = cx.update(|cx| format!("{:?}", cx.palette()));
    assert_eq!(opened, light);
}

/// Every row keeps a tab stop of its own: one handle shared by all would ring
/// them all when one is focused, which the app never shows.
#[gpui::test]
fn each_row_has_a_focus_of_its_own(cx: &mut TestAppContext) {
    let handles = crate::frame::Handles::default();
    let (a, b, again) = cx.update(|cx| {
        (
            handles.of("rows-Plain-named_row", cx),
            handles.of("rows-Plain-lead_row", cx),
            handles.of("rows-Plain-named_row", cx),
        )
    });
    assert_ne!(a, b);
    assert_eq!(a, again);
}

/// Every dialog, the sheet and every toast the layers view opens, opened and drawn in turn: they
/// open only on a press, which drawing the view never makes, so a panic in
/// one would otherwise wait for the owner's click.
#[gpui::test]
fn every_layer_opens_and_draws(cx: &mut TestAppContext) {
    use crate::layers::{Layer, TOASTS, open, open_sheet};
    use onehand_ui::Overlays as _;
    cx.update(setup);
    let mut built = None;
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        let storybook = cx.new(Storybook::new);
        built = Some(storybook.clone());
        storybook
    });
    let storybook = built.expect("the window was built without the storybook");
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.run_until_parked();
    for layer in Layer::ALL {
        cx.update(|window, cx| open(layer, &storybook, window, cx));
        cx.run_until_parked();
        assert!(
            cx.update(|window, cx| window.has_dialog(cx)),
            "{layer:?} did not open"
        );
        cx.update(|window, cx| window.close_dialog(cx));
        cx.run_until_parked();
    }
    cx.update(open_sheet);
    cx.run_until_parked();
    assert!(
        cx.update(|window, cx| window.has_sheet(cx)),
        "the sheet did not open"
    );
    for (_, make) in TOASTS {
        cx.update(|window, cx| window.toast(make(), cx));
    }
    cx.run_until_parked();
    assert_eq!(cx.update(onehand_ui::toasts_shown), TOASTS.len());
}

/// Where the part marked `selector` was drawn in the last frame, if it was.
pub(crate) fn bounds(
    cx: &mut VisualTestContext,
    selector: impl Into<String>,
) -> Option<gpui::Bounds<gpui::Pixels>> {
    // The window keeps its selectors for the life of the test, so the leak
    // lasts no longer than the test does.
    let selector: &'static str = Box::leak(selector.into().into_boxed_str());
    cx.debug_bounds(selector)
}

/// A wheel turned at `at` by `by` pixels: a positive `y` scrolls up.
pub(crate) fn wheel(cx: &mut VisualTestContext, at: (f32, f32), by: (f32, f32)) {
    use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, TouchPhase};
    cx.simulate_event(ScrollWheelEvent {
        position: point(px(at.0), px(at.1)),
        delta: ScrollDelta::Pixels(point(px(by.0), px(by.1))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
}
