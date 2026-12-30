use crate::frame::{Part, View};
use crate::sample::{VIEWS_W, WIDE};
use crate::tests::{bounds, shown, wheel};
use gpui::{TestAppContext, px, size};

/// How far two edges may differ and still be the same: layout rounds to the
/// pixel's fractions.
const SLACK: gpui::Pixels = px(0.5);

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

/// In the lowest window the list of views scrolls rather than squeezing its
/// rows: each keeps the height it has in a tall window, and the last part
/// the matrix offers is reached by the wheel.
#[gpui::test]
fn the_list_of_views_scrolls_in_the_lowest_window(cx: &mut TestAppContext) {
    // The matrix's list is the longest: its parts stand under the views.
    let (_, cx) = shown(View::Matrix, Part::NamedRow, 720., 480., cx);
    let low = bounds(cx, "view-Rows").expect("no first view");
    let last = bounds(cx, "part-tab_chip").expect("no last part");
    assert!(
        last.bottom() > px(480.),
        "the list fits the window, so it tests nothing"
    );
    assert!(
        (last.size.height - low.size.height).abs() <= SLACK,
        "the last row is {:?}, the first {:?}",
        last.size.height,
        low.size.height
    );
    wheel(cx, (80., 300.), (0., -2000.));
    let last = bounds(cx, "part-tab_chip").expect("no last part");
    assert!(
        last.bottom() <= px(480.),
        "the last part ends at {:?}, out of reach",
        last.bottom()
    );
    cx.simulate_resize(size(px(1600.), px(1000.)));
    cx.run_until_parked();
    let tall = bounds(cx, "view-Rows").expect("no first view");
    assert!(
        (tall.size.height - low.size.height).abs() <= SLACK,
        "a row is {:?} in a low window, {:?} in a tall one",
        low.size.height,
        tall.size.height
    );
}

/// The overview stands the row builders one under another at one
/// width and on one edge, all of them in view in a wide window.
#[gpui::test]
fn the_rows_stand_on_one_edge(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Rows, Part::NamedRow, 1600., 1000., cx);
    let rem = cx.update(|window, _| window.rem_size());
    let parts = [
        "named_row",
        "lead_row",
        "fold_row",
        "pick_row",
        "tree_row",
        "nav_row",
        "reading_line",
    ];
    let first = bounds(cx, "overview-named_row-sample").expect("no overview");
    for part in parts {
        let sample = bounds(cx, format!("overview-{part}-sample"))
            .unwrap_or_else(|| panic!("no overview of {part}"));
        assert!(
            (sample.origin.x - first.origin.x).abs() <= SLACK,
            "{part} starts at {:?}, not {:?}",
            sample.origin.x,
            first.origin.x
        );
        assert!(
            (sample.size.width - rem * WIDE.0).abs() <= SLACK,
            "{part} is {:?} wide",
            sample.size.width
        );
        assert!(
            sample.bottom() <= px(1000.),
            "{part} ends at {:?}, below the window",
            sample.bottom()
        );
    }
}

/// A builder's states stand side by side where the page has room, and one
/// under another where it has not.
#[gpui::test]
fn the_states_share_a_line_where_there_is_room(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Rows, Part::NamedRow, 1600., 3000., cx);
    let plain = bounds(cx, "rows-Plain-named_row-sample").expect("no default");
    let acts = bounds(cx, "rows-Acts-named_row-sample").expect("no menu state");
    assert!(
        (plain.origin.y - acts.origin.y).abs() <= SLACK && acts.origin.x > plain.right(),
        "the default at {:?}, the next state at {:?}",
        plain.origin,
        acts.origin
    );
    cx.simulate_resize(size(px(720.), px(3000.)));
    cx.run_until_parked();
    let plain = bounds(cx, "rows-Plain-named_row-sample").expect("no default");
    let acts = bounds(cx, "rows-Acts-named_row-sample").expect("no menu state");
    assert!(
        acts.origin.y >= plain.bottom() && (acts.origin.x - plain.origin.x).abs() <= SLACK,
        "narrow, the default at {:?}, the next state at {:?}",
        plain.origin,
        acts.origin
    );
}

/// In the narrowest window each overview row stands its label over its
/// sample, so the sample keeps its width and the page its room.
#[gpui::test]
fn the_overview_fits_the_narrowest_window(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Rows, Part::NamedRow, 720., 480., cx);
    let column = bounds(cx, "page-column").expect("no page column");
    for part in ["named_row", "tree_row"] {
        let sample = bounds(cx, format!("overview-{part}-sample")).expect("no overview");
        assert!(
            sample.right() <= column.right(),
            "{part} runs to {:?}, past the page at {:?}",
            sample.right(),
            column.right()
        );
    }
}

/// The overview's rows start their words on one axis, the row's inset in,
/// whether the row takes the keyboard or not; the fold
/// row past its chevron's column, as its note says.
#[gpui::test]
fn the_overview_titles_start_on_the_axis_or_say_why_not(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Rows, Part::NamedRow, 1600., 1000., cx);
    let rem = cx.update(|window, _| window.rem_size());
    let sample = bounds(cx, "overview-named_row-sample").expect("no overview");
    let axis = sample.origin.x + rem * 0.5;
    let mut start = |part: &str| {
        bounds(cx, format!("overview-{part}-title"))
            .unwrap_or_else(|| panic!("no title of {part}"))
            .origin
            .x
    };
    let named = start("named_row");
    for part in ["named_row", "lead_row", "pick_row"] {
        let x = start(part);
        assert!(
            (x - axis).abs() <= SLACK,
            "{part}'s words start at {x:?}, off the axis at {axis:?}"
        );
    }
    let fold = start("fold_row");
    assert!(
        (fold - (named + rem * 1.25)).abs() <= SLACK,
        "the fold row's words start at {fold:?}, the named row's at {named:?}"
    );
}

/// A tree row's close stands at the row's end, past its name's room, as the
/// shells list draws it, not against the name.
#[gpui::test]
fn a_tree_rows_close_stands_at_its_end(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Rows, Part::NamedRow, 1600., 3000., cx);
    let rem = cx.update(|window, _| window.rem_size());
    let sample = bounds(cx, "rows-Closes-tree_row-sample").expect("no close state");
    let close = bounds(cx, "rows-Closes-tree_row-close-slot").expect("no close");
    // The row's fill stands off the sample's end by its gutter and inset.
    assert!(
        sample.right() - close.right() <= rem * 1.,
        "the close ends at {:?}, the row at {:?}",
        close.right(),
        sample.right()
    );
}

/// Each Markdown sample stands inside its section, at both zooms and in the
/// narrowest window: a page only as wide as the sample leaves no room for the
/// section's edge and inset, and the sample runs out over the edge.
#[gpui::test]
fn a_markdown_sample_stays_inside_its_section(cx: &mut TestAppContext) {
    let (storybook, cx) = shown(View::Prose, Part::NamedRow, 1600., 3000., cx);
    for width in [1600., 720.] {
        cx.simulate_resize(size(px(width), px(3000.)));
        for zoom in crate::matrix::ZOOMS {
            storybook.update(cx, |storybook, cx| {
                let mut focus = storybook.focus();
                focus.zoom = Some(zoom);
                storybook.set_focus(focus, cx);
            });
            cx.run_until_parked();
            for (id, title) in crate::prose::titles().enumerate() {
                let room = bounds(cx, format!("section-{title}"))
                    .unwrap_or_else(|| panic!("no section {title}"));
                let sample = bounds(cx, format!("prose-{id}"))
                    .unwrap_or_else(|| panic!("no sample of {title}"));
                assert!(
                    sample.right() <= room.right() + SLACK,
                    "{title} at {zoom}% in {width}: runs to {:?}, its section's room ends at {:?}",
                    sample.right(),
                    room.right()
                );
            }
        }
    }
}

/// Headings grow with the page's zoom as the words under them do: their
/// sample is half as tall again at 150%.
#[gpui::test]
fn markdown_headings_follow_the_zoom(cx: &mut TestAppContext) {
    let (storybook, cx) = shown(View::Prose, Part::NamedRow, 1600., 3000., cx);
    let headings = crate::prose::titles()
        .position(|title| title == "Headings")
        .expect("no headings sample");
    let [whole, zoomed] = crate::matrix::ZOOMS.map(|zoom| {
        storybook.update(cx, |storybook, cx| {
            let mut focus = storybook.focus();
            focus.zoom = Some(zoom);
            storybook.set_focus(focus, cx);
        });
        cx.run_until_parked();
        let sample = bounds(cx, format!("prose-{headings}")).expect("no sample");
        sample.size.height
    });
    let grown = zoomed / whole;
    assert!(
        (grown - 1.5).abs() < 0.02,
        "the headings grew {grown} times"
    );
}
