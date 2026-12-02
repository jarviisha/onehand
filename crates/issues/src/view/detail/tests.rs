//! The issue's state picker and the menu of states it opens.

use super::*;
use onehand_core::issues::{ClosedAs, OpenAs, State};

/// The menu's words, a separator as `—`.
fn words(rows: &[StateRow]) -> Vec<&'static str> {
    rows.iter()
        .map(|row| match row {
            StateRow::Pick { state, .. } => state.words(),
            StateRow::Separator => "—",
        })
        .collect()
}

#[test]
fn the_menu_offers_the_six_states_in_order_parted_once_between_open_and_closed() {
    assert_eq!(
        words(&state_rows(State::Open(OpenAs::New))),
        [
            "New",
            "Ready",
            "In progress",
            "In review",
            "—",
            "Done",
            "Dropped"
        ]
    );
}

#[test]
fn the_menu_marks_the_current_state_alone() {
    for now in State::ALL {
        let marked: Vec<State> = state_rows(now)
            .into_iter()
            .filter_map(|row| match row {
                StateRow::Pick {
                    state,
                    marked: true,
                } => Some(state),
                StateRow::Pick { marked: false, .. } | StateRow::Separator => None,
            })
            .collect();
        assert_eq!(marked, [now]);
    }
    assert_eq!(
        words(&state_rows(State::Closed(ClosedAs::Dropped))),
        words(&state_rows(State::Open(OpenAs::New)))
    );
}
