//! A project's board as it is kept: the Backlog a person adds issues to,
//! its columns, and Done, each holding its issues in the person's order.

use serde::{Deserialize, Serialize};

/// The version of the board file this build writes and reads.
pub const SCHEMA_VERSION: u32 = 4;

/// How many done issues a board keeps.
pub const DONE_KEPT: usize = crate::board::BOARD_SHOWN;

/// The most tasks a board's team may run at once.
pub const MOST_TEAM: u8 = 8;

/// The team a new board starts with.
pub(crate) const FIRST_TEAM: u8 = 2;

/// The id of To do, the column a person fills.
const TODO: &str = "todo";

/// The id of the column that runs the board's workflow.
const WORK: &str = "work";

/// A project's board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub schema_version: u32,
    /// How many of the board's tasks work at once, 1 to [`MOST_TEAM`].
    pub team: u8,
    /// The highest level the board's runs may run at; none reads as Manual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<crate::chat::Permissions>,
    /// Between the Backlog and Done, in order.
    pub columns: Vec<Column>,
    /// The issues a person added that no column holds, in their order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backlog: Vec<Entry>,
    /// What is done, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done: Vec<Entry>,
}

/// One column of a board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    /// Stable across a rename.
    pub id: String,
    pub name: String,
    pub work: Work,
    /// Read only when the column runs a workflow.
    pub starts: Starts,
    pub moves_on: MovesOn,
    /// How many issues the column holds at most; none for no limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// In the person's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<Entry>,
}

/// What a column does with the issues in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Work {
    /// A person works them and moves them on.
    Person,
    /// A run of the workflow with this id works each.
    Workflow { id: String },
}

/// When a column's run starts on an issue that entered it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Starts {
    OnEntry,
    OnPress,
}

/// How an issue ready to leave a column leaves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovesOn {
    ByItself,
    ByPerson,
}

/// One issue's place on a board.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub issue: u64,
    /// The task working the issue, once a column with work took it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// The run the board last asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// When it entered its column, in seconds.
    pub since: u64,
    /// Its run ended done in its column, which it may now leave.
    #[serde(default, skip_serializing_if = "is_false")]
    pub done: bool,
}

fn is_false(done: &bool) -> bool {
    !*done
}

impl Board {
    /// A board running `workflow` with a team of `team` and `todo` in To do,
    /// each entered at `since`.
    pub fn made(workflow: String, team: u8, todo: &[u64], since: u64) -> Board {
        let entry = |&issue: &u64| Entry {
            issue,
            since,
            ..Entry::default()
        };
        let team = team.clamp(1, MOST_TEAM);
        Board {
            schema_version: SCHEMA_VERSION,
            team,
            permissions: None,
            columns: vec![
                Column {
                    id: TODO.to_string(),
                    name: "To do".to_string(),
                    work: Work::Person,
                    starts: Starts::OnEntry,
                    moves_on: MovesOn::ByItself,
                    limit: None,
                    entries: todo.iter().map(entry).collect(),
                },
                Column {
                    id: WORK.to_string(),
                    name: "Work".to_string(),
                    work: Work::Workflow { id: workflow },
                    starts: Starts::OnEntry,
                    moves_on: MovesOn::ByItself,
                    // Room for a team at work and as many waiting to return.
                    limit: Some(u32::from(team) * 2),
                    entries: Vec::new(),
                },
            ],
            backlog: Vec::new(),
            done: Vec::new(),
        }
    }

    /// The id of the workflow of the board's first column that runs one.
    pub fn workflow(&self) -> &str {
        (self.columns.iter())
            .find_map(|column| match &column.work {
                Work::Workflow { id } => Some(id.as_str()),
                Work::Person => None,
            })
            .unwrap_or("")
    }

    /// The issues of the first column that no task works yet, first first.
    pub fn todo(&self) -> Vec<u64> {
        (self.columns.first().into_iter())
            .flat_map(|column| column.entries.iter())
            .filter(|entry| entry.task.is_none())
            .map(|entry| entry.issue)
            .collect()
    }

    /// The board with its first workflow column running `workflow` instead,
    /// all else kept.
    pub(crate) fn rebound(&self, workflow: String) -> Board {
        let mut board = self.clone();
        let first = (board.columns.iter_mut()).find(|column| matches_workflow(&column.work));
        if let Some(column) = first {
            column.work = Work::Workflow { id: workflow };
        }
        board
    }

    /// The board with a team of `team`, held within 1 to [`MOST_TEAM`].
    pub(crate) fn with_team(&self, team: u8) -> Board {
        Board {
            team: team.clamp(1, MOST_TEAM),
            ..self.clone()
        }
    }

    /// The level the board's runs may run at: Manual when none was chosen.
    pub fn runs_may(&self) -> crate::chat::Permissions {
        self.permissions.unwrap_or_default()
    }

    /// The board whose runs may run at `level`.
    pub(crate) fn with_permissions(&self, level: crate::chat::Permissions) -> Board {
        Board {
            permissions: Some(level),
            ..self.clone()
        }
    }

    /// The board with `todo` in To do, in that order: an issue already there
    /// keeps when it entered, a new one entered at `now`.
    pub(crate) fn with_todo(&self, todo: &[u64], now: u64) -> Board {
        let mut board = self.clone();
        if let Some(column) = board.columns.first_mut() {
            let since = |issue: u64| {
                (column.entries.iter())
                    .find(|entry| entry.issue == issue)
                    .map_or(now, |entry| entry.since)
            };
            let mut entries: Vec<Entry> = (todo.iter())
                .map(|&issue| Entry {
                    issue,
                    since: since(issue),
                    ..Entry::default()
                })
                .collect();
            // What a task works there stays, after the issues in order.
            entries.extend(column.entries.iter().filter(|e| e.task.is_some()).cloned());
            column.entries = entries;
        }
        board
    }

    /// Whether this build can keep the board: its version, and a shape it
    /// knows.
    pub(crate) fn shape(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "it was written as version {}, and this build of onehand reads version \
                 {SCHEMA_VERSION}",
                self.schema_version
            ));
        }
        self.any_shape()
    }
}

/// Where on a board an entry naming a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Work,
    Done,
}

impl Board {
    /// The entries of the board's first column that runs a workflow, first
    /// first: what a board of one workflow column draws.
    pub fn work(&self) -> &[Entry] {
        (self.columns.iter())
            .find(|column| matches_workflow(&column.work))
            .map_or(&[], |column| &column.entries)
    }

    /// What is done, newest first.
    pub fn done(&self) -> &[Entry] {
        &self.done
    }

    /// The Backlog, in the person's order.
    pub fn backlog(&self) -> &[Entry] {
        &self.backlog
    }

    /// Why `issue` cannot be queued where it stands: in Done, or past To do
    /// with a task or in a person's column. Off the board or in the Backlog
    /// it goes last in To do; waiting with no task in To do or a workflow
    /// column, it is accepted where it stands.
    pub fn queue_refused(&self, issue: u64) -> Option<String> {
        if self.done.iter().any(|e| e.issue == issue) {
            return Some("It is already done on the board".to_string());
        }
        let (at, entry) = self.at(issue)?;
        let waits = at == 0 || matches_workflow(&self.columns[at].work);
        (entry.task.is_some() || !waits)
            .then(|| format!("It is already past {}", self.columns[0].name))
    }

    /// Whether the board may start `issue` by itself while nothing holds it:
    /// it waits with no task in a column that starts what enters it, or
    /// that passes it on by itself to one.
    pub fn may_start(&self, issue: u64) -> bool {
        let Some((at, entry)) = self.at(issue) else {
            return false;
        };
        let passes = |c: &&Column| c.work == Work::Person && c.moves_on == MovesOn::ByItself;
        let stops = self.columns[at..].iter().find(|column| !passes(column));
        entry.task.is_none() && stops.is_some_and(|c| super::flow::starting(c).is_some())
    }

    /// Whether `issue` stands in the Backlog.
    pub(crate) fn in_backlog(&self, issue: u64) -> bool {
        self.backlog.iter().any(|e| e.issue == issue)
    }

    /// Whether the board holds task `task`: one of its columns names it. One
    /// in Done is the person's to take up again.
    pub fn holds(&self, task: &str) -> bool {
        self.names(task) == Some(Place::Work)
    }

    /// Where an entry naming `task` stands, if one does: in any column, or
    /// in Done.
    pub fn names(&self, task: &str) -> Option<Place> {
        let named = |entries: &[Entry]| entries.iter().any(|e| e.task.as_deref() == Some(task));
        let in_columns = self.columns.iter().any(|column| named(&column.entries));
        match (in_columns, named(&self.done)) {
            (true, _) => Some(Place::Work),
            (false, true) => Some(Place::Done),
            (false, false) => None,
        }
    }

    /// The board with its work column holding `work` and Done `done`
    /// (newest first, kept to [`DONE_KEPT`]), none of their issues left in
    /// To do: what tests build a board under way from.
    #[cfg(test)]
    pub(crate) fn holding(&self, work: Vec<Entry>, mut done: Vec<Entry>) -> Board {
        let mut board = self.clone();
        let named: Vec<u64> = work.iter().chain(&done).map(|e| e.issue).collect();
        if let Some(todo) = board.columns.first_mut() {
            todo.entries.retain(|e| !named.contains(&e.issue));
        }
        if let Some(column) = board.columns.get_mut(1) {
            column.entries = work;
        }
        done.truncate(DONE_KEPT);
        board.done = done;
        board
    }

    /// The board with `issue` on no entry: not in the Backlog, in no column
    /// and not in Done.
    pub(crate) fn removed(&self, issue: u64) -> Board {
        let mut board = self.clone();
        board.backlog.retain(|e| e.issue != issue);
        for column in &mut board.columns {
            column.entries.retain(|e| e.issue != issue);
        }
        board.done.retain(|e| e.issue != issue);
        board
    }
}

fn matches_workflow(work: &Work) -> bool {
    match work {
        Work::Workflow { .. } => true,
        Work::Person => false,
    }
}

mod edit;

#[cfg(test)]
mod tests;
