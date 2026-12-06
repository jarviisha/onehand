use crate::frame::{Part, View};
use crate::tests::{bounds, shown, wheel};
use gpui::{TestAppContext, px};

/// Where the container holds both, the list stands beside its detail and
/// even its longest name is cut where the detail starts; where it does not,
/// the detail stands alone.
#[gpui::test]
fn a_list_stands_beside_its_detail_only_where_both_fit(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Layouts, Part::NamedRow, 1600., 3000., cx);
    let detail = bounds(cx, "layouts-detail-wide-detail").expect("no detail");
    let longest = bounds(cx, "layouts-detail-wide-2-title").expect("no long name in the list");
    assert!(
        longest.right() <= detail.origin.x + px(0.5),
        "the long name runs to {:?}, under the detail at {:?}",
        longest.right(),
        detail.origin.x
    );
    assert!(bounds(cx, "layouts-detail-narrow-list").is_none());
    assert!(bounds(cx, "layouts-detail-narrow-detail").is_some());
}

/// In the narrowest window a sample wider than the room is reached by
/// scrolling the page sideways, never cut off out of reach.
#[gpui::test]
fn a_wide_sample_is_reached_in_the_narrowest_window(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Layouts, Part::NamedRow, 720., 480., cx);
    let stage = "layouts-detail-wide";
    let before = bounds(cx, stage).expect("no wide sample");
    assert!(
        before.right() > px(720.),
        "the sample fits, so this tests nothing"
    );
    wheel(cx, (460., 300.), (-1000., 0.));
    let after = bounds(cx, stage).expect("no wide sample");
    assert!(
        after.right() <= px(720.),
        "the sample still ends at {:?}, out of reach",
        after.right()
    );
}
