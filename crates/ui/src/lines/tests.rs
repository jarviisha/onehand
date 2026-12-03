use super::{Line, drawn};
use gpui::{Styled as _, TestAppContext};

/// Each line takes the meta size, and the ink of what it says: facts and
/// waiting in the muted ink, a problem in the danger ink.
#[gpui::test]
fn meta_lines_take_the_meta_size_and_their_inks(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(|cx| {
        let muted = gpui_component::ActiveTheme::theme(cx).muted_foreground;
        let danger = crate::status_ink(cx).danger;
        for (line, ink) in [
            (Line::Meta, muted),
            (Line::Waiting, muted),
            (Line::Problem, danger),
        ] {
            let mut div = drawn(line, "words", cx);
            let text = div.style().text.clone();
            assert_eq!(text.color, Some(ink), "{line:?}'s ink");
            assert_eq!(
                text.font_size,
                Some(gpui::rems(0.75).into()),
                "{line:?} at the meta size"
            );
        }
    });
}
