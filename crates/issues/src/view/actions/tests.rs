//! What the ⋯ menu holds.

use super::*;
use onehand_core::task::work::Held;

/// What is offered on an open issue held as `held`, with no work in hand.
fn offered(held: Held) -> Next {
    next_action(
        None,
        Around {
            open: true,
            in_review: false,
            session: false,
            held,
            pr: PrSeen::Unread,
            now: 0,
        },
    )
}

fn said(rows: &[MoreRow]) -> Vec<String> {
    rows.iter()
        .map(|row| row.said().unwrap_or_else(|| "—".into()))
        .collect()
}

#[test]
fn an_open_issues_more_menu_holds_no_close_issue() {
    let rows = more_rows(
        &[Act::WorkHere, Act::Edit],
        &offered(Held::Free),
        Some(&Ok(())),
        None,
        true,
        Some("GitHub"),
    );
    assert_eq!(
        said(&rows),
        [
            "Work here: a session on this checkout",
            "Edit",
            "Add to board",
            "Open in Issues",
            "—",
            "Open on GitHub",
            "Copy link"
        ]
    );
    assert!(!said(&rows).iter().any(|row| row.contains("Close")));
}

#[test]
fn the_more_menu_never_opens_on_a_separator() {
    let free = offered(Held::Free);
    let rows = more_rows(&[], &free, None, None, false, Some("GitHub"));
    assert_eq!(said(&rows), ["Open on GitHub", "Copy link"]);
    // With no forge, nothing parts the rows at all.
    let rows = more_rows(&[Act::Edit], &free, None, None, false, None);
    assert_eq!(rows, [MoreRow::Act(Act::Edit)]);
}

#[test]
fn hand_on_refuses_in_the_menu_while_the_holding_task_is_at_work() {
    let at_work = offered(Held::Task { at_work: true });
    let rows = more_rows(&at_work.secondary, &at_work, None, None, false, None);
    assert!(rows.contains(&MoreRow::Refused(
        Act::HandOn,
        "It is at work: Stop it first"
    )));
    let at_rest = offered(Held::Task { at_work: false });
    let rows = more_rows(&at_rest.secondary, &at_rest, None, None, false, None);
    assert_eq!(said(&rows), ["Hand on", "Edit"]);
    assert!(rows.contains(&MoreRow::Act(Act::HandOn)));
}

#[test]
fn a_free_issue_offers_start_task_after_work_here() {
    let free = offered(Held::Free);
    let rows = more_rows(&free.secondary, &free, None, None, false, None);
    assert_eq!(
        said(&rows),
        [
            "Work here: a session on this checkout",
            "Start task…",
            "Edit"
        ]
    );
}
