use super::{Band, Column, Focus, applies};
use crate::frame::Part;
use crate::frame::View;
use crate::sample::{NARROW, WIDE};
use crate::tests::{bounds, shown, wheel};
use gpui::{Pixels, TestAppContext, px};
use onehand_ui::tokens::SCROLLBAR_W;

/// How far two edges may differ and still be the same: layout rounds to the
/// pixel's fractions.
const SLACK: Pixels = px(0.5);

const ROWS: [Part; 5] = [
    Part::NamedRow,
    Part::LeadRow,
    Part::FoldRow,
    Part::PickRow,
    Part::TreeRow,
];

/// The cell `part` draws in `column`, or the words standing in for it where
/// the part has no such case: either way, what holds the cell's place.
fn place(part: Part, column: Column, band: &str, zoom: u32) -> String {
    match applies(part, column) {
        true => format!("cell-{}-{column:?}-{band}-{zoom}", part.label()),
        false => format!("none-{}-{column:?}-{band}-{zoom}", part.label()),
    }
}

#[test]
fn applies_only_where_the_part_takes_actions() {
    for part in Part::ALL {
        for column in [Column::Short, Column::Words, Column::Unbroken] {
            assert!(applies(part, column), "{part:?} {column:?}");
        }
        let acts = matches!(part, Part::NamedRow | Part::LeadRow | Part::PageHead);
        for column in [Column::Refusing, Column::AtWork] {
            assert_eq!(applies(part, column), acts, "{part:?} {column:?}");
        }
    }
}

#[test]
fn each_part_is_strained_at_the_widths_its_place_in_the_app_takes() {
    use crate::sample::{DOCK_NARROWEST, DOCK_WIDE, PAGE_NARROWEST};
    use onehand_ui::tokens::PAGE_WIDE;
    for part in ROWS {
        assert_eq!(super::widths(part), (WIDE, NARROW), "{part:?}");
    }
    assert_eq!(super::widths(Part::PageHead), (PAGE_WIDE, PAGE_NARROWEST));
    assert_eq!(super::widths(Part::TabChip), (DOCK_WIDE, DOCK_NARROWEST));
}

/// A cell's width is set outside its zoom, so 150% gets the same pixels as
/// 100% (fewer rems, harder strain), and nothing beside it squeezes it.
#[gpui::test]
fn a_cell_keeps_its_width_under_zoom(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Matrix, Part::NamedRow, 1280., 800., cx);
    let rem = cx.update(|window, _| window.rem_size());
    for (band, expected) in [("narrow", rem * NARROW.0), ("wide", rem * WIDE.0)] {
        for zoom in [100, 150] {
            let cell = format!("cell-named_row-Unbroken-{band}-{zoom}");
            let drawn = bounds(cx, cell.clone())
                .unwrap_or_else(|| panic!("no cell {cell}"))
                .size
                .width;
            assert!(
                (drawn - expected).abs() <= SLACK,
                "{band} at {zoom}%: {drawn:?}, not {expected:?}"
            );
        }
    }
}

/// Each column holds one width in every case, so a case's cells stand over
/// the next case's, and the width's name over its cells; a case the part
/// does not have holds its column's place.
#[gpui::test]
fn a_column_keeps_one_axis_down_the_cases(cx: &mut TestAppContext) {
    let (storybook, cx) = shown(View::Matrix, Part::NamedRow, 1600., 4000., cx);
    for part in [Part::NamedRow, Part::TabChip] {
        storybook.update(cx, |storybook, cx| storybook.show(View::Matrix, part, cx));
        cx.run_until_parked();
        for band in ["wide", "narrow"] {
            let axis = bounds(cx, place(part, Column::Short, band, 100))
                .expect("no first cell")
                .origin
                .x;
            for column in Column::ALL {
                let head = bounds(cx, format!("head-{column:?}-{band}"))
                    .unwrap_or_else(|| panic!("no head over {column:?} {band}"));
                assert!(
                    (head.origin.x - axis).abs() <= SLACK,
                    "{part:?} {column:?}: the {band} head at {:?}, the column at {axis:?}",
                    head.origin.x
                );
                for zoom in [100, 150] {
                    let cell = bounds(cx, place(part, column, band, zoom)).unwrap_or_else(|| {
                        panic!("no place for {part:?} {column:?} {band} {zoom}")
                    });
                    assert!(
                        (cell.origin.x - axis).abs() <= SLACK,
                        "{part:?} {column:?} {band} {zoom}%: at {:?}, the column at {axis:?}",
                        cell.origin.x
                    );
                }
            }
        }
    }
}

/// Every row builder's grid, both widths and both zooms, fits a wide
/// window without scrolling sideways.
#[gpui::test]
fn a_row_fits_a_wide_window_whole(cx: &mut TestAppContext) {
    let (storybook, cx) = shown(View::Matrix, Part::NamedRow, 1600., 1000., cx);
    for part in ROWS {
        storybook.update(cx, |storybook, cx| storybook.show(View::Matrix, part, cx));
        cx.run_until_parked();
        let last = bounds(cx, place(part, Column::AtWork, "narrow", 150))
            .unwrap_or_else(|| panic!("no last place for {part:?}"));
        assert!(
            last.right() <= px(1600.) - SCROLLBAR_W,
            "{part:?} runs to {:?}",
            last.right()
        );
    }
}

/// Narrowed to a width, a zoom and a case, the grid draws those cells and
/// no others; a page's head narrowed to its widest then fits a wide window.
#[gpui::test]
fn the_bar_narrows_the_grid(cx: &mut TestAppContext) {
    let (storybook, cx) = shown(View::Matrix, Part::NamedRow, 1600., 1000., cx);
    let focus = Focus {
        band: Some(Band::Wide),
        zoom: Some(150),
        case: Some(Column::Unbroken),
    };
    storybook.update(cx, |storybook, cx| storybook.set_focus(focus, cx));
    cx.run_until_parked();
    assert!(bounds(cx, "cell-named_row-Unbroken-wide-150").is_some());
    for gone in [
        "cell-named_row-Unbroken-narrow-150",
        "cell-named_row-Unbroken-wide-100",
        "cell-named_row-Short-wide-150",
    ] {
        assert!(bounds(cx, gone).is_none(), "{gone} is still drawn");
    }
    let focus = Focus {
        band: Some(Band::Wide),
        ..Focus::default()
    };
    storybook.update(cx, |storybook, cx| {
        storybook.set_focus(focus, cx);
        storybook.show(View::Matrix, Part::PageHead, cx);
    });
    cx.run_until_parked();
    let last = bounds(cx, "cell-page_head-AtWork-wide-150").expect("no last cell");
    assert!(
        last.right() <= px(1600.) - SCROLLBAR_W,
        "the head's widest runs to {:?}",
        last.right()
    );
}

/// A grid wider than the window starts at its first column, and scrolls
/// sideways so its last can be reached.
#[gpui::test]
fn a_grid_wider_than_the_window_scrolls_sideways(cx: &mut TestAppContext) {
    use crate::sample::VIEWS_W;
    let (_, cx) = shown(View::Matrix, Part::PageHead, 1280., 800., cx);
    let rem = cx.update(|window, _| window.rem_size());
    let first = bounds(cx, "cell-page_head-Short-wide-100").expect("no first cell");
    assert!(
        first.origin.x >= rem * VIEWS_W.0,
        "the first column starts at {:?}, under the list",
        first.origin.x
    );
    let last = "cell-page_head-Short-narrow-100";
    let before = bounds(cx, last).expect("no last cell").origin.x;
    wheel(cx, (640., 400.), (-800., 0.));
    let after = bounds(cx, last).expect("no last cell").origin.x;
    assert!(
        before - after >= px(400.),
        "the grid did not scroll sideways: {before:?} then {after:?}"
    );
}

/// The bar naming the part stays where it is while the grid scrolls under
/// it.
#[gpui::test]
fn the_bar_stays_while_the_grid_scrolls(cx: &mut TestAppContext) {
    let (_, cx) = shown(View::Matrix, Part::NamedRow, 1600., 600., cx);
    let bar = bounds(cx, "matrix-part").expect("no bar").origin.y;
    let cell = "cell-named_row-Short-wide-100";
    let before = bounds(cx, cell).expect("no cell").origin.y;
    wheel(cx, (900., 400.), (0., -300.));
    let after = bounds(cx, cell).expect("no cell").origin.y;
    assert!(before - after >= px(200.), "the grid did not scroll");
    let moved = bounds(cx, "matrix-part").expect("no bar").origin.y;
    assert!(
        (moved - bar).abs() <= SLACK,
        "the bar moved from {bar:?} to {moved:?}"
    );
}

/// What marks a part's pieces in its cell, after the cell's key, or after
/// the key and the part's name for a row: the marks the builders give their
/// pieces, and the storybook's own on a tree row's name and an issue's tabs,
/// whose builders give none.
const MARKS: [&str; 12] = [
    "",
    "-title",
    "-line-0",
    "-slot",
    "-answer-0",
    "-meta",
    "-part-0",
    "-detail",
    "-name",
    "-tab-0",
    "-tab-1",
    "-tab-2",
];

/// A page's head marks its pieces by the same names wherever it stands, so
/// these are read with the grid narrowed to one cell.
const PAGE_HEAD_MARKS: [&str; 3] = ["page-head", "page-head-title", "page-head-actions"];

/// The pieces that leave their cell today: findings in their builders, left
/// for the owner to decide. A fixed one fails the test until it is taken off,
/// so the list only shrinks with the fix it names.
const KNOWN: [&str; 4] = [
    "cell-named_row-Refusing-narrow-150-named_row-slot",
    "cell-named_row-AtWork-narrow-150-named_row-slot",
    "cell-lead_row-Refusing-narrow-150-lead_row-slot",
    "cell-lead_row-AtWork-narrow-150-lead_row-slot",
];

/// Every piece of every part, in every case, width and zoom, stays inside its
/// cell: a cell cuts what runs past it, which hides an overflow from the eye
/// as often as it shows it.
#[gpui::test]
fn every_piece_stays_inside_its_cell(cx: &mut TestAppContext) {
    let (storybook, cx) = shown(View::Matrix, Part::NamedRow, 2000., 1000., cx);
    let mut out = Vec::new();
    for part in Part::ALL {
        for column in Column::ALL.into_iter().filter(|c| applies(part, *c)) {
            // An issue's tabs are named by onehand, in a word each, never by
            // a person: a long name is a case the app never draws there.
            if part == Part::TabChip && matches!(column, Column::Words | Column::Unbroken) {
                continue;
            }
            for band in [Band::Wide, Band::Narrow] {
                for zoom in [100, 150] {
                    let focus = Focus {
                        band: Some(band),
                        zoom: Some(zoom),
                        case: Some(column),
                    };
                    storybook.update(cx, |storybook, cx| {
                        storybook.show(View::Matrix, part, cx);
                        storybook.set_focus(focus, cx);
                    });
                    cx.run_until_parked();
                    let key = format!("cell-{}-{column:?}-{}-{zoom}", part.label(), band.key());
                    let cell = bounds(cx, key.clone()).unwrap_or_else(|| panic!("no {key}"));
                    let marks = MARKS
                        .iter()
                        .flat_map(|mark| {
                            [
                                format!("{key}{mark}"),
                                format!("{key}-{}{mark}", part.label()),
                            ]
                        })
                        .filter(|mark| mark != &key)
                        .chain(PAGE_HEAD_MARKS.iter().map(|mark| mark.to_string()));
                    let mut read = 0;
                    for mark in marks {
                        let Some(piece) = bounds(cx, mark.clone()) else {
                            continue;
                        };
                        read += 1;
                        if piece.origin.x < cell.origin.x - SLACK
                            || piece.right() > cell.right() + SLACK
                        {
                            out.push(mark);
                        }
                    }
                    assert!(
                        read > 0,
                        "{key}: no piece of it is marked, so nothing is read"
                    );
                }
            }
        }
    }
    let new: Vec<&String> = out
        .iter()
        .filter(|m| !KNOWN.contains(&m.as_str()))
        .collect();
    let fixed: Vec<&&str> = KNOWN
        .iter()
        .filter(|k| !out.iter().any(|m| m == *k))
        .collect();
    assert!(new.is_empty(), "these leave their cell: {new:#?}");
    assert!(
        fixed.is_empty(),
        "these stay inside now; take them off KNOWN: {fixed:#?}"
    );
}
