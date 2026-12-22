//! What the ⋯ menu holds.

use super::*;
use onehand_core::issues::standing::Standing;
use onehand_core::task::work::{Around, Held, PrSeen, next_action};

/// What is offered on an open issue held as `held`, with no work in hand.
fn offered(held: Held) -> Next {
    next_action(
        None,
        Around {
            held,
            ..Around::alone(PrSeen::Unread, 0)
        },
    )
}

fn said(rows: &[MoreRow]) -> Vec<String> {
    rows.iter()
        .map(|row| row.said(false).unwrap_or_else(|| "—".into()))
        .collect()
}

#[test]
fn the_more_menu_parts_the_forges_rows_from_the_issues() {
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
    assert_eq!(said(&rows), ["Hand on", "Edit", "Close issue"]);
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
    assert_eq!(
        said(&rows),
        ["Work on issue…", "Start task…", "Edit", "Close issue"]
    );
}

/// *Queue* stands in ⋯ before *Add to Backlog* wherever it has no button:
/// refused, with its reason, or offered while another act has the button.
#[test]
fn a_queue_with_no_button_stands_in_the_more_menu_with_its_reason() {
    let free = offered(Held::Free);
    let refused = Err("It is being worked".to_string());
    let rows = more_rows(&[], &free, Some(&refused), Some(&Ok(())), None, false, None);
    assert_eq!(
        rows,
        [
            MoreRow::QueueRefused("It is being worked".into()),
            MoreRow::AddToBoard
        ]
    );
    let rows = more_rows(&[], &free, Some(&Ok(())), Some(&Ok(())), None, false, None);
    assert_eq!(rows, [MoreRow::Queue, MoreRow::AddToBoard]);
    let rows = more_rows(&[], &free, None, Some(&Ok(())), None, false, None);
    assert_eq!(rows, [MoreRow::AddToBoard], "it has the button");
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
            "Finish work: keep its result and free the issue",
            "Hand on",
            "Edit",
            "Close issue"
        ]
    );
    let working = offered(Held::Session(Some(Standing::Working)));
    let rows = more_rows(&working.secondary, &working, None, None, None, false, None);
    let refused = MoreRow::Refused(Act::FinishWork, "Its session is still working");
    assert!(rows.contains(&refused));
}
