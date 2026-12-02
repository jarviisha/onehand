//! What the ⋯ menu holds.

use super::*;

fn said(rows: &[MoreRow]) -> Vec<String> {
    rows.iter()
        .map(|row| row.said().unwrap_or_else(|| "—".into()))
        .collect()
}

#[test]
fn an_open_issues_more_menu_holds_no_close_issue() {
    let rows = more_rows(
        &[Act::WorkHere, Act::Edit],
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
    let rows = more_rows(&[], None, None, false, Some("GitHub"));
    assert_eq!(said(&rows), ["Open on GitHub", "Copy link"]);
    // With no forge, nothing parts the rows at all.
    let rows = more_rows(&[Act::Edit], None, None, false, None);
    assert_eq!(rows, [MoreRow::Act(Act::Edit)]);
}
