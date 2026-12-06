use crate::frame::{Part, View};
use crate::tests::{bounds, shown};
use gpui::{TestAppContext, px};

/// Where the container holds both, the list stands beside its detail and
/// ends where the detail starts; where it does not, the detail stands alone.
#[gpui::test]
fn a_list_stands_beside_its_detail_only_where_both_fit(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Layouts, Part::NamedRow, 1600., 3000., cx);
    let list = bounds(cx, "layouts-detail-wide-list").expect("no list beside the detail");
    let detail = bounds(cx, "layouts-detail-wide-detail").expect("no detail");
    assert!(
        list.right() <= detail.origin.x + px(0.5),
        "the list runs to {:?}, under the detail at {:?}",
        list.right(),
        detail.origin.x
    );
    assert!(bounds(cx, "layouts-detail-narrow-list").is_none());
    assert!(bounds(cx, "layouts-detail-narrow-detail").is_some());
}
