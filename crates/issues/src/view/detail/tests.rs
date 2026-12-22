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
fn the_menu_offers_what_a_person_marks_and_where_the_issue_stands() {
    let offered = |now| words(&state_rows(now, Held::Free));
    let marked = ["New", "Ready", "—", "Done", "Dropped"];
    assert_eq!(offered(State::Open(OpenAs::New)), marked);
    assert_eq!(offered(State::Closed(ClosedAs::Dropped)), marked);
    assert_eq!(
        offered(State::Open(OpenAs::InProgress)),
        ["New", "Ready", "In progress", "—", "Done", "Dropped"]
    );
    assert_eq!(
        offered(State::Open(OpenAs::InReview)),
        ["New", "Ready", "In review", "—", "Done", "Dropped"]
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
    // A session at work refuses as a task does, one at rest does not.
    use onehand_core::issues::standing::Standing;
    let session = |standing| refused(Held::Session(Some(standing)));
    assert_eq!(
        session(Standing::Working)[0],
        ("New", "Its session is still working")
    );
    assert_eq!(session(Standing::Waiting).len(), 4);
    assert!(session(Standing::Stopped).is_empty());
}
