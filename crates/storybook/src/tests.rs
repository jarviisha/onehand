use crate::frame::{Part, Storybook, View};
use crate::setup;
use gpui::{AppContext as _, IntoElement as _, TestAppContext, VisualTestContext, point, px, size};
use onehand_ui::Mode;

/// Every view, with every part the matrix offers, in both palettes, through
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

/// The window opens in onehand's own palette, not the library's default: the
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
