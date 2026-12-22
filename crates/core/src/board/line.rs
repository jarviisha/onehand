//! What a row of a board says under its title, and the one thing it offers
//! a person, worked out each time from where its issue stands.

use super::model::{Column, Entry};
use super::{Board, MovesOn, Starts, Work};

/// What a row says of where its issue stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// In a person's column since this time, in seconds.
    Since(u64),
    /// In a column that starts on a press, not started.
    WaitingForStart,
    /// In a column that starts on entry, waiting for a place on the team.
    WaitingForTeam,
    /// Its start is on its way.
    Starting,
    /// Its task works here: the row says what the task says.
    Task,
    /// Its run here ended done, and a person moves it on.
    DoneHere,
    /// Its run here ended done, and the column it moves on to is full.
    WaitingForRoom(String),
    /// A start asked for it never landed.
    DidNotStart,
    /// Not started, and its column cannot start it, for this reason.
    CannotStart(String),
    /// Not started, as no person accepted its issue to run, for this
    /// reason.
    NotAccepted(String),
}

/// The one thing a row offers about its issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryAct {
    Start,
    /// Queue it: accept its issue to run as it reads now.
    Queue,
    /// Move it to the column with this id, or to Done with none.
    MoveTo(Option<String>),
}

impl Line {
    /// The words a row says, but for [`Line::Since`], whose age the page
    /// draws, and [`Line::Task`], whose words are its task's.
    pub fn words(&self) -> String {
        match self {
            Line::Since(_) | Line::Task => String::new(),
            Line::WaitingForStart => "Waiting for Start".into(),
            Line::WaitingForTeam => "Waiting for a team place".into(),
            Line::Starting => "Starting".into(),
            Line::DoneHere => "Done here".into(),
            Line::WaitingForRoom(column) => format!("Waiting for room in {column}"),
            Line::DidNotStart => "Did not start".into(),
            Line::CannotStart(why) => why.clone(),
            Line::NotAccepted(why) => format!("Not accepted: {why}"),
        }
    }

    /// What a row on this line says, of its `own` words and its work's `read`:
    /// the work's where it has the issue, or other work holds it, which no
    /// acceptance is about; else its own.
    pub fn or_its_works<T>(&self, own: Option<T>, read: Option<T>) -> Option<T> {
        match self {
            Line::Task => read,
            Line::NotAccepted(_) => read.or(own),
            Line::Since(_)
            | Line::WaitingForStart
            | Line::WaitingForTeam
            | Line::Starting
            | Line::DoneHere
            | Line::WaitingForRoom(_)
            | Line::DidNotStart
            | Line::CannotStart(_) => own,
        }
    }
}

/// What the row of `issue` on `board` says and offers: `run_here` says
/// whether the run its entry asked for is one of its task's (no task kept,
/// or a next run refused, and it is not), `working` whether that task works,
/// `starting` whether a start of it is on its way, `start` why its column
/// cannot start it, when it cannot, and `not_accepted` why its issue is not
/// accepted to run, when it is not.
pub fn line(board: &Board, issue: u64, facts: &Facts) -> (Line, Option<EntryAct>) {
    let Facts {
        run_here,
        working,
        starting,
        ..
    } = *facts;
    let start = facts.start.as_deref();
    let Some((at, entry)) = board.at(issue) else {
        return (Line::Task, None);
    };
    let column = &board.columns[at];
    let next = board.columns.get(at + 1);
    // Waiting in To do, or for the board to start it where it stands, no
    // task yet: the board takes it on only once a person accepted it. A
    // press's Start needs no acceptance, so waiting for one says so.
    let waits = at == 0
        || (matches!(column.work, Work::Workflow { .. })
            && column.starts == Starts::OnEntry
            && entry.run.is_none());
    if let Some(why) = (facts.not_accepted.as_ref()).filter(|_| waits && !starting) {
        if entry.task.is_none() {
            return (Line::NotAccepted(why.clone()), Some(EntryAct::Queue));
        }
    }
    match column.work {
        Work::Person => (waits_to_leave(column, next, entry, facts), None),
        Work::Workflow { .. } => {
            if starting {
                return (Line::Starting, None);
            }
            if entry.done {
                return done_here(column, next);
            }
            match (&entry.run, run_here || working, start) {
                (Some(_), true, _) => (Line::Task, None),
                (Some(_), false, _) => (Line::DidNotStart, Some(EntryAct::Start)),
                // Its task works, carried in from a column before: the row
                // says what the task says.
                (None, true, _) => (Line::Task, None),
                // Waiting would never end: it says why instead.
                (None, false, Some(why)) => (Line::CannotStart(why.into()), None),
                (None, false, None) => match column.starts {
                    Starts::OnPress => (Line::WaitingForStart, Some(EntryAct::Start)),
                    Starts::OnEntry => (Line::WaitingForTeam, None),
                },
            }
        }
    }
}

/// What the front end knows of an entry beside the board, as [`line`]
/// takes it.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub run_here: bool,
    pub working: bool,
    pub starting: bool,
    /// Why its column cannot start it, when it cannot.
    pub start: Option<String>,
    /// Why its issue is not accepted to run, when it is not.
    pub not_accepted: Option<String>,
}

/// How many entries of `board` wait on a person: those whose line offers
/// an act (a Start, or a move on), given what `facts` knows of each, but
/// those its To do counts already. The board's own waits, not a run's: a
/// run waiting on an approval or a card is counted where tasks are.
pub fn waiting(board: &Board, facts: impl Fn(&Column, &Entry) -> Facts) -> usize {
    let todo = board.todo();
    (board.columns.iter())
        .flat_map(|column| column.entries.iter().map(move |entry| (column, entry)))
        .filter(|(_, entry)| !todo.contains(&entry.issue))
        .filter(|(column, entry)| {
            let (_, act) = line(board, entry.issue, &facts(column, entry));
            act.is_some()
        })
        .count()
}

/// What a row in a person's `column` says: what keeps it from the column
/// `next`, where a column moving on by itself sends it, else since when it
/// stands there.
fn waits_to_leave(column: &Column, next: Option<&Column>, entry: &Entry, facts: &Facts) -> Line {
    let accepted = entry.task.is_some() || facts.not_accepted.is_none();
    let goes = column.moves_on == MovesOn::ByItself && accepted && !facts.working;
    match next.filter(|_| goes) {
        Some(next) if (next.limit).is_some_and(|limit| next.entries.len() >= limit as usize) => {
            Line::WaitingForRoom(next.name.clone())
        }
        Some(next)
            if matches!(next.work, Work::Workflow { .. }) && next.starts == Starts::OnEntry =>
        {
            Line::WaitingForTeam
        }
        Some(_) | None => Line::Since(entry.since),
    }
}

/// What a row done in `column` says, `next` the column it moves on to.
fn done_here(column: &Column, next: Option<&Column>) -> (Line, Option<EntryAct>) {
    match column.moves_on {
        MovesOn::ByPerson => (
            Line::DoneHere,
            Some(EntryAct::MoveTo(next.map(|c| c.id.clone()))),
        ),
        MovesOn::ByItself => match next {
            Some(next) => (Line::WaitingForRoom(next.name.clone()), None),
            None => (Line::DoneHere, None),
        },
    }
}

#[cfg(test)]
mod tests;
