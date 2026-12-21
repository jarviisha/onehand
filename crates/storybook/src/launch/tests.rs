use super::Place;
use crate::frame::{Part, View};
use crate::matrix::{Band, Column, Focus};
use onehand_ui::Mode;

/// Every view, part, palette and narrowing a run writes down, the next run
/// reads back the same.
#[test]
fn a_written_place_reads_back_whole() {
    for view in View::ALL {
        for part in Part::ALL {
            for (mode, band, zoom, case, outlines) in [
                (Mode::Light, None, None, None, false),
                (
                    Mode::Dark,
                    Some(Band::Narrow),
                    Some(150),
                    Some(Column::Unbroken),
                    true,
                ),
            ] {
                let place = Place {
                    view,
                    part,
                    focus: Focus { band, zoom, case },
                    mode,
                    outlines,
                };
                let read = Place::default().over(place.written().lines());
                assert_eq!(read, place);
            }
        }
    }
}

/// What `make` passes lands, what it leaves empty keeps the place it had, and
/// a word the storybook does not know changes nothing.
#[test]
fn arguments_lay_over_the_place() {
    let start = Place::default().over(["view=layouts", "zoom=150"]);
    let place = start.over([
        "view=matrix",
        "part=tree_row",
        "mode=",
        "width=narrow",
        "case=busy",
        "outlines=on",
        "zoom=125",
        "colour=red",
        "loose",
    ]);
    assert_eq!(place.view, View::Matrix);
    assert_eq!(place.part, Part::TreeRow);
    assert_eq!(place.mode, Mode::Light);
    assert_eq!(place.focus.band, Some(Band::Narrow));
    assert_eq!(place.focus.case, Some(Column::AtWork));
    assert_eq!(place.focus.zoom, Some(150));
    assert!(place.outlines);
}
