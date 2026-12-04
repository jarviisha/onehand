use crate::frame::{Part, Storybook, View};
use crate::setup;
use gpui::{
    AppContext as _, IntoElement as _, TestAppContext, VisualTestContext, point, px, size,
};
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
