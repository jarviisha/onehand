use crate::frame::{Part, Storybook, View};
use crate::sample::VIEWS_W;
use crate::setup;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};

/// The storybook in a window `width` by `height`, showing `view`.
fn shown(
    view: View,
    part: Part,
    width: f32,
    height: f32,
    cx: &mut TestAppContext,
) -> (Entity<Storybook>, &mut VisualTestContext) {
    cx.update(setup);
    let mut built = None;
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        let storybook = cx.new(Storybook::new);
        built = Some(storybook.clone());
        storybook
    });
    let storybook = built.expect("the window was built without the storybook");
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.simulate_resize(size(px(width), px(height)));
    storybook.update(cx, |storybook, cx| storybook.show(view, part, cx));
    cx.run_until_parked();
    (storybook, cx)
}

/// A builder's section draws the states it has and leaves out the rest,
/// rather than saying over and over that it has none.
#[gpui::test]
fn rows_show_only_the_states_a_builder_has(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Rows, Part::NamedRow, 1600., 3000., cx);
    for (sample, drawn) in [
        ("rows-Plain-fold_row-sample", true),
        ("rows-Picked-pick_row-sample", true),
        ("rows-Picked-fold_row-sample", false),
        ("rows-Refusing-named_row-sample", true),
        ("rows-Refusing-tree_row-sample", false),
    ] {
        assert_eq!(cx.debug_bounds(sample).is_some(), drawn, "{sample}");
    }
}

/// In the narrowest window the rows' page still holds its samples whole.
#[gpui::test]
fn the_rows_page_fits_the_narrowest_window(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Rows, Part::NamedRow, 720., 480., cx);
    let rem = cx.update(|window, _| window.rem_size());
    let column = cx.debug_bounds("page-column").expect("no page column");
    assert!(
        column.origin.x >= rem * VIEWS_W.0,
        "the page starts at {:?}",
        column.origin.x
    );
    assert!(
        column.right() <= px(720.),
        "the page runs to {:?}",
        column.right()
    );
    let sample = cx
        .debug_bounds("rows-Plain-named_row-sample")
        .expect("no sample");
    assert!(
        sample.right() <= column.right(),
        "the sample runs to {:?}",
        sample.right()
    );
}

/// A grid wider than the window starts at its first column: centring it
/// would put the first columns out of the scroll's reach.
#[gpui::test]
fn the_matrix_starts_at_its_first_column(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Matrix, Part::PageHead, 720., 480., cx);
    let rem = cx.update(|window, _| window.rem_size());
    let first = cx
        .debug_bounds("cell-page_head-Short-wide-100")
        .expect("no first cell");
    assert!(
        first.origin.x >= rem * VIEWS_W.0,
        "the first column starts at {:?}, under the list",
        first.origin.x
    );
}

/// The rows' page stands in the middle of the room beside the list.
#[gpui::test]
fn the_rows_page_is_centred_beside_the_list(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Rows, Part::NamedRow, 1600., 1000., cx);
    let rem = cx.update(|window, _| window.rem_size());
    let column = cx.debug_bounds("page-column").expect("no page column");
    let room_left = rem * VIEWS_W.0;
    let left = column.origin.x - room_left;
    let right = px(1600.) - column.right();
    assert!(
        (left - right).abs() <= px(1.),
        "{left:?} on the left, {right:?} on the right"
    );
}
