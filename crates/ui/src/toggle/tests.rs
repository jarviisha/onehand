//! A switch's words: lettered at the chrome size, and flipping it.

use super::labelled_toggle;
use crate::tokens;
use gpui::{
    Context, Entity, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, div,
};
use gpui_component::StyledExt as _;

const WORDS: &str = "Let programs on this machine control onehand";

struct Probe {
    on: bool,
    locked: bool,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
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
                div().h_flex().child(
                    labelled_toggle(
                        "probe",
                        self.on,
                        WORDS,
                        self.locked,
                        move |on: &bool, _, cx| me.update(cx, |p, _| p.on = *on),
                        cx,
                    )
                    .debug_selector(|| "toggle".into()),
                ),
            )
    }
}

fn drawn(locked: bool, cx: &mut TestAppContext) -> (Entity<Probe>, &mut gpui::VisualTestContext) {
    cx.update(gpui_component::init);
    cx.add_window_view(move |_, _| Probe { on: false, locked })
}

#[gpui::test]
fn a_switchs_words_take_the_chrome_size(cx: &mut TestAppContext) {
    let (_, cx) = drawn(false, cx);
    cx.run_until_parked();
    let words = cx.debug_bounds("words").expect("words drawn").size.width;
    let toggle = cx.debug_bounds("toggle").expect("toggle drawn").size.width;
    // The library's small track, 28px, and the gap after it. Lettered at the
    // library's 14 the words alone ran about 25px wider than this.
    let off = (f32::from(toggle) - f32::from(words) - 28. - 8.).abs();
    assert!(
        off < 1.,
        "toggle {toggle:?} against words {words:?}: off by {off}"
    );
}

#[gpui::test]
fn a_switchs_words_flip_it_unless_it_is_locked(cx: &mut TestAppContext) {
    for locked in [false, true] {
        let (probe, cx) = drawn(locked, cx);
        cx.run_until_parked();
        let toggle = cx.debug_bounds("toggle").expect("toggle drawn");
        // Near the words' end, well past the track.
        let at = gpui::point(toggle.right() - gpui::px(4.), toggle.center().y);
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            probe.read_with(cx, |p, _| p.on),
            !locked,
            "locked: {locked}"
        );
    }
}
