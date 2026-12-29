//! A badge at its size, cut in a narrow row, and readable on every fill a row
//! stands on.

use super::{BadgeTone, Look, badge, count_badge, label_badge, label_ink};
use crate::Layout as _;
use gpui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px, rems,
};

struct Row {
    width: f32,
    gives_way: bool,
}

impl Render for Row {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let one = badge("Needs a longer answer than this", BadgeTone::Neutral);
        div()
            .w(rems(self.width))
            .h_flex()
            .child(match self.gives_way {
                true => one.gives_way("one"),
                false => one,
            })
    }
}

fn drawn(
    width: f32,
    gives_way: bool,
    rem: f32,
    cx: &mut TestAppContext,
) -> gpui::Size<gpui::Pixels> {
    cx.update(crate::init);
    let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(move |window, _| {
        window.set_rem_size(px(rem));
        Row { width, gives_way }
    });
    cx.run_until_parked();
    cx.debug_bounds("badge").expect("drawn").size
}

/// Out of room, a badge that gives way is cut inside its row at one height,
/// and one that does not keeps its words.
#[gpui::test]
fn a_badge_that_gives_way_is_cut_inside_its_row(cx: &mut TestAppContext) {
    for rem in [16., 24.] {
        let whole = drawn(40., false, rem, cx);
        assert_eq!(drawn(40., true, rem, cx), whole, "room enough at {rem}");
        assert_eq!(drawn(6., false, rem, cx), whole, "its own width at {rem}");
        let cut = drawn(6., true, rem, cx);
        assert_eq!(cut.width, px(6. * rem));
        assert_eq!(cut.height, whole.height);
    }
}

/// A label is coloured by its kind, and one that only files the issue is as
/// neutral as a plain tag.
#[gpui::test]
fn a_label_takes_its_kinds_hue(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        let of = |look: Look| look.colors(cx);
        let filed = label_badge("bug");
        assert_eq!(of(filed.look), of(Look::Tone(BadgeTone::Neutral)));
        assert!(label_ink("bug", cx).is_none());
        let blocked = label_badge("blocked");
        assert_eq!(Some(of(blocked.look).1), label_ink("blocked", cx));
        assert_eq!(of(blocked.look), of(Look::Tone(BadgeTone::Info)));
        assert_ne!(
            of(count_badge("3", true).look).1,
            of(count_badge("3", false).look).1
        );
    });
}
