use super::{Mode, Paint as _, set_mode};
use gpui::TestAppContext;

/// A palette switched while running shows in the very next read, so no part
/// of the window keeps the old one for a frame or for good.
#[gpui::test]
fn a_switch_shows_in_the_next_read(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        set_mode(Mode::Light, None, cx);
        let light = cx.palette().background;
        set_mode(Mode::Dark, None, cx);
        let dark = cx.palette().background;
        assert_ne!(light, dark);
        assert_eq!(dark, gpui_component::Theme::global(cx).background);
    });
}
