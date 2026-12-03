//! A picked row's meta line: its parts parted by one middle dot each, and
//! every quieter ink taken once under the pick's fill.

use super::{PartInk, ink_of, pick_row, separated};
use gpui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
    rems,
};

#[test]
fn pick_row_parts_are_joined_by_a_middot() {
    assert_eq!(separated(&["a", "b", "c"]), ["a", "·", "b", "·", "c"]);
    assert_eq!(separated(&["a"]), ["a"]);
    assert!(separated::<&str>(&[]).is_empty());
}

#[gpui::test]
fn a_picked_row_quietens_its_parts_once(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(|cx| {
        let picked_muted = crate::row_muted(true, cx);
        let label = crate::label_tint("bug", cx).ink;
        let warning = crate::status_ink(cx).warning;
        assert_eq!(ink_of(PartInk::Facts, true, cx), picked_muted);
        assert_eq!(ink_of(PartInk::Own(label), true, cx), picked_muted);
        assert_eq!(ink_of(PartInk::Own(label), false, cx), label);
        assert_eq!(ink_of(PartInk::Warning, true, cx), warning);
        assert_eq!(
            ink_of(PartInk::Facts, false, cx),
            gpui_component::ActiveTheme::theme(cx).muted_foreground
        );
    });
}

struct Picked;

impl Render for Picked {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        div().w(rems(20.)).child(
            pick_row("one", true, "word ".repeat(40))
                .part("#12", PartInk::Facts)
                .part("2h", PartInk::Facts),
        )
    }
}

/// The title stands over its meta line, both inside the row.
#[gpui::test]
fn a_pick_row_stands_its_title_over_its_meta(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|_, _| Picked);
    cx.run_until_parked();
    let row = cx.debug_bounds("one").expect("row");
    let title = cx.debug_bounds("one-title").expect("title");
    let meta = cx.debug_bounds("one-meta").expect("meta");
    assert!(title.bottom() <= meta.top() && meta.bottom() <= row.bottom());
}

struct Narrow(f32);

impl Render for Narrow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let label = crate::label_tint("bug", cx).ink;
        div().w(rems(self.0)).child(
            pick_row("narrow", false, "a title")
                .part("#123", PartInk::Facts)
                .part(
                    "a label long enough to want the whole line",
                    PartInk::Own(label),
                )
                .part("2h", PartInk::Facts),
        )
    }
}

/// Where the meta line runs short, a thing's own words (a label) give way;
/// its number and its time stay whole.
#[gpui::test]
fn a_pick_rows_facts_stay_whole_where_a_label_gives_way(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (view, cx) = cx.add_window_view(|_, _| Narrow(60.));
    cx.run_until_parked();
    let whole = |cx: &mut gpui::VisualTestContext| {
        ["narrow-part-0", "narrow-part-2"]
            .map(|mark| cx.debug_bounds(mark).expect("part").size.width)
    };
    let wide = whole(cx);
    view.update(cx, |view, cx| {
        view.0 = 12.;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(whole(cx), wide);
}
