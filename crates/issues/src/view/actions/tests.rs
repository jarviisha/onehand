//! What the ⋯ menu holds.

use super::*;
use onehand_core::issues::standing::Standing;
use onehand_core::task::work::Held;

/// What is offered on an open issue held as `held`, with no work in hand.
fn offered(held: Held) -> Next {
    next_action(
        None,
        Around {
            open: true,
            in_review: false,
            held,
            pr: PrSeen::Unread,
            now: 0,
            changed: false,
        },
    )
}

fn said(rows: &[MoreRow]) -> Vec<String> {
    rows.iter()
        .map(|row| row.said(false).unwrap_or_else(|| "—".into()))
        .collect()
}

#[test]
fn an_open_issues_more_menu_holds_no_close_issue() {
    let rows = more_rows(
        &[Act::WorkOnIssue, Act::Edit],
        &offered(Held::Free),
        None,
        Some(&Ok(())),
        None,
        true,
        Some("GitHub"),
    );
    assert_eq!(
        said(&rows),
        [
            "Work on issue…",
            "Edit",
            "Add to Backlog",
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
    let rows = more_rows(&[], &free, None, None, None, false, Some("GitHub"));
    assert_eq!(said(&rows), ["Open on GitHub", "Copy link"]);
    // With no forge, nothing parts the rows at all.
    let rows = more_rows(&[Act::Edit], &free, None, None, None, false, None);
    assert_eq!(rows, [MoreRow::Act(Act::Edit)]);
}

#[test]
fn hand_on_refuses_in_the_menu_while_the_holding_task_is_at_work() {
    let at_work = offered(Held::Task { at_work: true });
    let rows = more_rows(&at_work.secondary, &at_work, None, None, None, false, None);
    assert!(rows.contains(&MoreRow::Refused(
        Act::HandOn,
        "It is at work: Stop it first"
    )));
    let at_rest = offered(Held::Task { at_work: false });
    let rows = more_rows(&at_rest.secondary, &at_rest, None, None, None, false, None);
    assert_eq!(said(&rows), ["Hand on", "Edit"]);
    assert!(rows.contains(&MoreRow::Act(Act::HandOn)));
    let waits = MoreRow::Act(Act::HandOn).said(true);
    assert_eq!(
        waits.as_deref(),
        Some("Hand on: the board may start it next")
    );
}

#[test]
fn a_free_issue_offers_start_task_after_working_on_it() {
    let free = offered(Held::Free);
    let rows = more_rows(&free.secondary, &free, None, None, None, false, None);
    assert_eq!(said(&rows), ["Work on issue…", "Start task…", "Edit"]);
}

/// *Queue* has the button while offered; refused, it stands in ⋯ with its
/// reason, before *Add to Backlog*.
#[test]
fn a_refused_queue_stands_in_the_more_menu_with_its_reason() {
    let free = offered(Held::Free);
    let refused = Err("It is in review".to_string());
    let rows = more_rows(&[], &free, Some(&refused), Some(&Ok(())), None, false, None);
    assert_eq!(
        rows,
        [
            MoreRow::QueueRefused("It is in review".into()),
            MoreRow::AddToBoard
        ]
    );
    let rows = more_rows(&[], &free, Some(&Ok(())), Some(&Ok(())), None, false, None);
    assert_eq!(rows, [MoreRow::AddToBoard], "offered, it is a button");
}

/// *Finish work* says in ⋯ what it does to the issue, and why it refuses
/// while its session works.
#[test]
fn finish_work_stands_in_the_more_menu() {
    let stopped = offered(Held::Session(Some(Standing::Stopped)));
    let rows = more_rows(
        &stopped.secondary[1..],
        &stopped,
        None,
        None,
        None,
        false,
        None,
    );
    assert_eq!(
        said(&rows),
        [
            "Finish work: mark it In review and free it",
            "Hand on",
            "Edit"
        ]
    );
    let working = offered(Held::Session(Some(Standing::Working)));
    let rows = more_rows(&working.secondary, &working, None, None, None, false, None);
    let refused = MoreRow::Refused(Act::FinishWork, "Its session is still working");
    assert!(rows.contains(&refused));
}
