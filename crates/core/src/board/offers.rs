//! What a row of a board offers a person about its issue, in its menu's
//! order, each with why it refuses when it does: the issue itself first,
//! then the one thing its line offers, then the moves, then putting it back
//! in the Backlog and taking it off the board.

use super::line::EntryAct;
use super::Board;

/// What the front end knows of where a row's issue stands beside the board:
/// whether its task works, whether its start is on its way, and why a start
/// of it would be refused (its column's workflow gone or not able to run).
#[derive(Debug, Clone, Default)]
pub struct Standing {
    pub working: bool,
    pub starting: bool,
    pub start: Option<String>,
    /// Why *Queue* is refused, by its issue, when it is.
    pub queue: Option<String>,
}

/// One thing a row offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Show the issue itself: never refused.
    ShowIssue,
    Start,
    /// Accept its issue to run as it reads now.
    Queue,
    /// Move the issue to the column with id `column`, named `name`, or to
    /// Done with none; `back` when that column comes just before its own.
    MoveTo {
        column: Option<String>,
        name: String,
        back: bool,
    },
    /// One place up, or down, in its column.
    Up,
    Down,
    /// Into the Backlog, its task kept.
    Back,
    /// Off the board, its task kept as history.
    Remove,
}

impl Offer {
    /// What a row's menu says of it.
    pub fn words(&self) -> String {
        match self {
            Offer::ShowIssue => "Show issue".into(),
            Offer::Start => "Start".into(),
            Offer::Queue => "Queue".into(),
            Offer::MoveTo { column: None, .. } => "Move to Done".into(),
            Offer::MoveTo {
                column: Some(_),
                name,
                back: true,
            } => format!("Move back to {name}"),
            Offer::MoveTo {
                column: Some(_),
                name,
                back: false,
            } => format!("Move to {name}"),
            Offer::Up => "Move up".into(),
            Offer::Down => "Move down".into(),
            Offer::Back => "Back to Backlog".into(),
            Offer::Remove => "Remove from board".into(),
        }
    }
}

/// What the row of `issue` on `board` offers: its issue first, then on a
/// column's row its line's `act`, its moves and its ways back to the
/// Backlog and off the board; on a Backlog row the move into the first
/// column, its moves within the Backlog and its way off; on a Done row its
/// ways back and off. Each with why it refuses: everything but the issue
/// while its task works or its start is on its way, a start its column
/// cannot make, a move into a full column, and a move past its list's end.
pub fn offers(
    board: &Board,
    issue: u64,
    act: Option<&EntryAct>,
    standing: &Standing,
) -> Vec<(Offer, Option<String>)> {
    let to = |index: Option<usize>, back: bool| -> Offer {
        match index.and_then(|i| board.columns.get(i)) {
            Some(column) => Offer::MoveTo {
                column: Some(column.id.clone()),
                name: column.name.clone(),
                back,
            },
            None => Offer::MoveTo {
                column: None,
                name: "Done".into(),
                back: false,
            },
        }
    };
    let mut wanted = vec![Offer::ShowIssue];
    let at = board.at(issue).map(|(at, _)| at);
    match at {
        Some(at) => wanted.extend(moves(board, at, act, to)),
        None if board.in_backlog(issue) => {
            if !board.columns.is_empty() {
                wanted.push(to(Some(0), false));
            }
            wanted.extend([Offer::Up, Offer::Down, Offer::Remove]);
        }
        None if board.done().iter().any(|e| e.issue == issue) => {
            wanted.extend([Offer::Back, Offer::Remove]);
        }
        None => {}
    }
    // Where it stands in its list, and the list's last place.
    let entries = match at {
        Some(at) => &board.columns[at].entries[..],
        None => board.backlog(),
    };
    let place = entries.iter().position(|e| e.issue == issue).unwrap_or(0);
    let last = entries.len().saturating_sub(1);
    wanted
        .into_iter()
        .map(|offer| {
            let why = match &offer {
                Offer::ShowIssue => None,
                Offer::Start
                | Offer::Queue
                | Offer::MoveTo { .. }
                | Offer::Up
                | Offer::Down
                | Offer::Back
                | Offer::Remove
                    if standing.starting =>
                {
                    Some("It is starting: wait for it to start".to_string())
                }
                Offer::Start
                | Offer::Queue
                | Offer::MoveTo { .. }
                | Offer::Up
                | Offer::Down
                | Offer::Back
                | Offer::Remove
                    if standing.working =>
                {
                    Some("It is at work: Stop it first".to_string())
                }
                Offer::Start => standing.start.clone(),
                Offer::Queue => standing.queue.clone(),
                Offer::MoveTo {
                    column: Some(id),
                    name,
                    ..
                } => board.column(id).and_then(|c| {
                    let others = c.entries.iter().filter(|e| e.issue != issue).count();
                    c.limit
                        .is_some_and(|limit| others >= limit as usize)
                        .then(|| format!("{name} is full"))
                }),
                Offer::MoveTo { column: None, .. } | Offer::Back | Offer::Remove => None,
                Offer::Up => (place == 0).then(|| "It is at the top already".to_string()),
                Offer::Down => (place >= last).then(|| "It is at the bottom already".to_string()),
            };
            (offer, why)
        })
        .collect()
}

/// What a row in column `at` offers to move it, its line's `act` first,
/// each once.
fn moves(
    board: &Board,
    at: usize,
    act: Option<&EntryAct>,
    to: impl Fn(Option<usize>, bool) -> Offer,
) -> Vec<Offer> {
    let mut wanted: Vec<Offer> = Vec::new();
    match act {
        Some(EntryAct::Start) => wanted.push(Offer::Start),
        Some(EntryAct::Queue) => wanted.push(Offer::Queue),
        Some(EntryAct::MoveTo(column)) => {
            let index = column
                .as_ref()
                .and_then(|id| board.columns.iter().position(|c| &c.id == id));
            wanted.push(to(index, index.is_some_and(|i| i + 1 == at)));
        }
        None => {}
    }
    wanted.push(to(Some(at + 1), false));
    if let Some(before) = at.checked_sub(1) {
        wanted.push(to(Some(before), true));
    }
    wanted.push(to(None, false));
    for other in 0..board.columns.len() {
        if other != at && other + 1 != at && other != at + 1 {
            wanted.push(to(Some(other), false));
        }
    }
    wanted.extend([Offer::Up, Offer::Down, Offer::Back, Offer::Remove]);
    let mut seen = Vec::new();
    wanted.retain(|offer| {
        let key = offer.words();
        let fresh = !seen.contains(&key);
        seen.push(key);
        fresh
    });
    wanted
}

#[cfg(test)]
mod tests;
