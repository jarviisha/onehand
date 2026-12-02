//! The issue's state badge and the menu of states it opens.

use super::*;
use onehand_core::issues::{ClosedAs, OpenAs, State};

#[test]
fn the_menu_offers_the_six_states_in_order_in_their_words() {
    let words: Vec<&str> = state_rows(State::Open(OpenAs::New))
        .iter()
        .map(|(state, _)| state.words())
        .collect();
    assert_eq!(
        words,
        [
            "New",
            "Ready",
            "In progress",
            "In review",
            "Done",
            "Dropped"
        ]
    );
}

#[test]
fn the_menu_marks_the_current_state_alone() {
    for now in State::ALL {
        let marked: Vec<State> = state_rows(now)
            .iter()
            .filter(|(_, marked)| *marked)
            .map(|(state, _)| *state)
            .collect();
        assert_eq!(marked, [now]);
    }
    let rows = state_rows(State::Closed(ClosedAs::Dropped));
    assert_eq!(rows.map(|(state, _)| state), State::ALL);
}
