use super::{ADD_SHOWN, Pick, picks};
use onehand_core::board::{Board, Entry};
use onehand_core::issues::Issues;

/// Open issues numbered `1..=n`, each titled by its number.
fn open(n: u64) -> Issues {
    let issues: Vec<_> = (1..=n)
        .map(|i| serde_json::json!({"number": i, "title": format!("Issue {i}")}))
        .collect();
    serde_json::from_value(serde_json::json!({"next": n + 1, "issues": issues})).unwrap()
}

fn numbers(picks: &[Pick]) -> Vec<u64> {
    (picks.iter())
        .filter_map(|pick| match pick {
            Pick::Issue(n, _) => Some(*n),
            Pick::More(_) | Pick::Nothing => None,
        })
        .collect()
}

fn board() -> Board {
    Board::made("w".into(), 2, &[], 0)
}

#[test]
fn the_menu_lists_the_addable_issues_in_order() {
    let rows = picks(&open(3), None, &board());
    assert_eq!(numbers(&rows), [3, 2, 1]);
    assert_eq!(rows.len(), 3, "nothing said under them");
}

#[test]
fn the_menu_says_how_many_it_leaves_out() {
    let rows = picks(&open(ADD_SHOWN as u64 + 7), None, &board());
    assert_eq!(numbers(&rows).len(), ADD_SHOWN);
    assert_eq!(
        rows.last().and_then(Pick::words).as_deref(),
        Some("7 more not shown; add them from the issue")
    );
}

#[test]
fn the_menu_says_when_there_is_none() {
    let rows = picks(&open(0), None, &board());
    assert_eq!(rows, [Pick::Nothing]);
    assert_eq!(rows[0].words().as_deref(), Some("No open issue to add"));
}

#[test]
fn an_issue_on_the_board_is_not_offered() {
    let mut on = board();
    on.columns[0].entries.push(Entry {
        issue: 2,
        ..Entry::default()
    });
    on.backlog.push(Entry {
        issue: 3,
        ..Entry::default()
    });
    assert_eq!(numbers(&picks(&open(3), None, &on)), [1]);
}
