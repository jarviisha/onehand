//! The issue's state picker and the menu of states it opens.

use super::*;
use onehand_core::issues::{ClosedAs, OpenAs, State};
use onehand_core::task::work::Held;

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
        words(&state_rows(State::Open(OpenAs::New), Held::Free)),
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
        let marked: Vec<State> = state_rows(now, Held::Free)
            .into_iter()
            .filter_map(|row| match row {
                StateRow::Pick {
                    state,
                    marked: true,
                    ..
                } => Some(state),
                StateRow::Pick { marked: false, .. } | StateRow::Separator => None,
            })
            .collect();
        assert_eq!(marked, [now]);
    }
    assert_eq!(
        words(&state_rows(State::Closed(ClosedAs::Dropped), Held::Free)),
        words(&state_rows(State::Open(OpenAs::New), Held::Free))
    );
}

#[test]
fn a_mark_that_would_let_a_working_hold_go_refuses_in_the_menu() {
    let refused = |held| -> Vec<(&'static str, &'static str)> {
        state_rows(State::Open(OpenAs::InProgress), held)
            .into_iter()
            .filter_map(|row| match row {
                StateRow::Pick {
                    state,
                    refused: Some(why),
                    ..
                } => Some((state.words(), why)),
                StateRow::Pick { refused: None, .. } | StateRow::Separator => None,
            })
            .collect()
    };
    let why = "It is at work: Stop it first";
    assert_eq!(
        refused(Held::Task { at_work: true }),
        [
            ("New", why),
            ("Ready", why),
            ("Done", why),
            ("Dropped", why)
        ]
    );
    assert!(refused(Held::Task { at_work: false }).is_empty());
    assert!(refused(Held::Session(None)).is_empty());
}
