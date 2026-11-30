//! A tall button's words are lettered at the chrome size, as a field's are.

use crate::{Tall as _, TallLabel as _, action, tokens};
use gpui::{
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div,
};
use gpui_component::StyledExt as _;

/// Words long enough that the button is wider than its least width.
const WORDS: &str = "Beside the repository, kept apart";

struct Probe;

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .v_flex()
            .items_start()
            .child(
                div()
                    .debug_selector(|| "words".into())
                    .text_size(tokens::CHROME_TEXT)
                    .child(WORDS),
            )
            .child(
                div().flex().child(
                    action("tall")
                        .debug_selector(|| "tall".into())
                        .tall()
                        .tall_label(WORDS),
                ),
            )
    }
}

#[gpui::test]
fn a_tall_buttons_words_take_the_chrome_size(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|_, _| Probe);
    cx.run_until_parked();
    let words = cx.debug_bounds("words").expect("words drawn").size.width;
    let tall = cx.debug_bounds("tall").expect("button drawn").size.width;
    // `Tall`'s inset and the library's 1px edge, a side each. Lettered at
    // the library's 14 the words alone ran 20px wider than this.
    let inset = gpui::px((12. + 1.) * 2.);
    let off = (f32::from(tall) - f32::from(words + inset)).abs();
    assert!(
        off < 1.,
        "button {tall:?} against words {words:?} and the inset: off by {off}"
    );
}
