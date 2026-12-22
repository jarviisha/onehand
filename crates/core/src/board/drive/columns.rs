//! What a person does to a board's columns and to where an issue stands:
//! a column added, edited, removed or moved; an issue added to the Backlog,
//! put back in it, or placed in a column or in Done; a run started on a
//! press.

use super::look::workflow_of;
use super::{BoardDrive, Effect};
use crate::board::model::Column;
use crate::board::{usable, Work};
use crate::project::{ProjectId, Toward};
use crate::workflow::Template;
use crate::Now;

/// What a press that asks for an issue to be worked came to, and what there
/// is to carry out of it, refused or not.
type Asked = (Result<(), String>, Vec<Effect>);

/// What a column no longer there is said as.
const GONE: &str = "That column is gone";

impl BoardDrive {
    /// Add `column`, with no issues, at place `at` of project `id`'s board:
    /// refused when `valid` refuses its work or the board would not keep.
    pub fn add_column(
        &mut self,
        id: &ProjectId,
        column: Column,
        at: usize,
        valid: &dyn Fn(&Work) -> Result<(), String>,
    ) -> Result<Vec<Effect>, String> {
        valid(&column.work)?;
        let column = Column {
            entries: Vec::new(),
            ..column
        };
        self.change(id, |board| Ok(board.with_column(at, column)))
    }

    /// Make column `column_id` of project `id`'s board what `edit` says, its
    /// issues kept. One that stops running a workflow forgets what each of
    /// its issues did there, refused while one of their tasks works
    /// (`working`).
    pub fn edit_column(
        &mut self,
        id: &ProjectId,
        column_id: &str,
        edit: Column,
        working: &dyn Fn(&str) -> bool,
        valid: &dyn Fn(&Work) -> Result<(), String>,
    ) -> Result<Vec<Effect>, String> {
        valid(&edit.work)?;
        let starting = self.starting.get(id).cloned().unwrap_or_default();
        self.change(id, |board| {
            let at = (board.columns.iter())
                .position(|c| c.id == column_id)
                .ok_or_else(|| GONE.to_string())?;
            let old = &board.columns[at];
            let mut entries = old.entries.clone();
            if workflow_of(old).is_some() && workflow_of(&edit).is_none() {
                if entries.iter().any(|e| starting.contains(&e.issue)) {
                    return Err("An issue there is starting: wait for it to start".to_string());
                }
                let works = |e: &crate::board::Entry| e.task.as_deref().is_some_and(working);
                if entries.iter().any(works) {
                    return Err("Stop what works there first".to_string());
                }
                for entry in &mut entries {
                    entry.run = None;
                    entry.done = false;
                }
            }
            let mut board = board.clone();
            board.columns[at] = Column { entries, ..edit };
            Ok(board)
        })
    }

    /// Take column `column_id` off project `id`'s board: refused while it
    /// holds issues.
    pub fn remove_column(
        &mut self,
        id: &ProjectId,
        column_id: &str,
    ) -> Result<Vec<Effect>, String> {
        self.change(id, |board| match board.column(column_id) {
            Some(column) if !column.entries.is_empty() => Err(match column.entries.len() {
                1 => "Move its issue out first".to_string(),
                n => format!("Move its {n} issues out first"),
            }),
            Some(_) => Ok(board.without_column(column_id)),
            None => Err(GONE.to_string()),
        })
    }

    /// Move column `column_id` of project `id`'s board one place up (left) or
    /// down.
    #[must_use = "its effects are to be carried"]
    pub fn move_column(&mut self, id: &ProjectId, column_id: &str, toward: Toward) -> Vec<Effect> {
        self.edit(id, false, |board| {
            board.map(|b| b.column_moved(column_id, toward))
        })
    }

    /// Put `issue` of project `id`'s board in column `to`, just before
    /// `before` when it stands there, or in Done with none: refused while its
    /// task works (`working`) and when the column is full. What moves there
    /// is looked at again, and what enters Done is said once read.
    pub fn place(
        &mut self,
        id: &ProjectId,
        issue: u64,
        to: Option<&str>,
        before: Option<u64>,
        working: bool,
        now: Now,
    ) -> Result<Vec<Effect>, String> {
        if working {
            return Err("It is at work: Stop it first".to_string());
        }
        if self.starting.get(id).is_some_and(|s| s.contains(&issue)) {
            return Err("It is starting: wait for it to start".to_string());
        }
        let left = to.is_some() && self.in_done(id, issue);
        let mut task = None;
        let mut accepted = false;
        let mut fx = self.change(id, |board| match to {
            None => {
                let done = board.to_done(issue, now.secs);
                task = done.done().first().and_then(|entry| entry.task.clone());
                Ok(done)
            }
            Some(to) => {
                let at = (board.columns.iter())
                    .position(|c| c.id == to)
                    .ok_or_else(|| GONE.to_string())?;
                // Entering To do or a column that runs it, with no task, it
                // is accepted: a reorder or a task's move accepts nothing.
                let from = (board.at(issue).map(|(from, e)| (Some(from), e))).or_else(|| {
                    (board.backlog().iter().chain(board.done()))
                        .find(|e| e.issue == issue)
                        .map(|e| (None, e))
                });
                accepted = (at == 0 || workflow_of(&board.columns[at]).is_some())
                    && from.is_none_or(|(from, e)| from != Some(at) && e.task.is_none());
                let column = &board.columns[at];
                let others = column.entries.iter().filter(|e| e.issue != issue).count();
                if column.limit.is_some_and(|limit| others >= limit as usize) {
                    return Err(format!("{} is full", column.name));
                }
                Ok(board.placed(issue, at, before, now.secs))
            }
        })?;
        if to.is_none() {
            (self.entered.entry(id.clone()).or_default()).insert(issue, task);
        }
        if left {
            self.left_done(id, issue);
        }
        if left || accepted {
            fx.push(keep_open(id, issue));
        }
        if accepted {
            fx.push(accept(id, issue, None, false));
        }
        fx.push(Effect::ReadIssues { id: id.clone() });
        Ok(fx)
    }

    /// Queue `issue` of project `id` to run, accepted as a person saw it
    /// (`seen`): put last in To do from off the board (refused with `can`'s
    /// reason when it may not go on one), from the Backlog, or from Done, with
    /// no task there so its work starts afresh; accepted where
    /// it waits with no task; else refused as [`Board::queue_refused`] says.
    /// The board is looked at again.
    #[must_use = "its effects are to be carried, refused or not"]
    pub fn queue(
        &mut self,
        id: &ProjectId,
        issue: u64,
        can: Result<(), String>,
        seen: Option<(String, String)>,
        now: Now,
    ) -> Asked {
        asked(id, issue, self.queued(id, issue, can, seen, now))
    }

    fn queued(
        &mut self,
        id: &ProjectId,
        issue: u64,
        can: Result<(), String>,
        seen: Option<(String, String)>,
        now: Now,
    ) -> Result<Vec<Effect>, String> {
        if let Some(why) = self.boards.refuses(id) {
            return Err(why);
        }
        let board = self.boards.board(id).ok_or("There is no board here")?;
        if board.columns.is_empty() {
            return Err("The board has no column".to_string());
        }
        if let Some(why) = board.queue_refused(issue) {
            return Err(why);
        }
        let left = self.in_done(id, issue);
        let mut fx = match board.at(issue) {
            Some(_) => Vec::new(),
            None => {
                let done = board.done().iter().any(|e| e.issue == issue);
                if done || !board.on_entry(issue) {
                    can?;
                }
                self.change(id, |board| {
                    let todo = &board.columns[0];
                    if todo
                        .limit
                        .is_some_and(|limit| todo.entries.len() >= limit as usize)
                    {
                        return Err(format!("{} is full", todo.name));
                    }
                    let from = match done {
                        true => board.removed(issue),
                        false => board.clone(),
                    };
                    Ok(from.placed(issue, 0, None, now.secs))
                })?
            }
        };
        if left {
            self.left_done(id, issue);
        }
        fx.push(accept(id, issue, seen, true));
        fx.push(Effect::ReadIssues { id: id.clone() });
        Ok(fx)
    }

    /// Add `issue` last to project `id`'s Backlog, the one way an issue
    /// enters it: refused with `can`'s reason (whether the issue may go on a
    /// board at all), when it is on the board already, and when the project
    /// has no board. The board is looked at again.
    pub fn add(
        &mut self,
        id: &ProjectId,
        issue: u64,
        can: Result<(), String>,
        now: Now,
    ) -> Result<Vec<Effect>, String> {
        match self.boards.board(id) {
            Some(board) if board.on_entry(issue) => {
                return Err(format!("#{issue} is already on the board"));
            }
            None if !self.boards.kept(id) => return Err("There is no board here".into()),
            // One that cannot be read is refused below, saying why.
            Some(_) | None => {}
        }
        can?;
        let mut fx = self.change(id, |board| Ok(board.added(issue, now.secs)))?;
        fx.push(Effect::ReadIssues { id: id.clone() });
        Ok(fx)
    }

    /// Put `issue` of project `id`'s board back in its Backlog, just before
    /// `before` when it stands there, else last, its task kept: refused while
    /// its task works (`working`) or its start is on its way. The board is
    /// looked at again.
    pub fn back(
        &mut self,
        id: &ProjectId,
        issue: u64,
        before: Option<u64>,
        working: bool,
        now: Now,
    ) -> Result<Vec<Effect>, String> {
        if working {
            return Err("It is at work: Stop it first".to_string());
        }
        if self.starting.get(id).is_some_and(|s| s.contains(&issue)) {
            return Err("It is starting: wait for it to start".to_string());
        }
        let left = self.in_done(id, issue);
        let mut fx = self.change(id, |board| Ok(board.backed(issue, before, now.secs)))?;
        if left {
            self.left_done(id, issue);
            fx.push(keep_open(id, issue));
        }
        fx.push(Effect::ReadIssues { id: id.clone() });
        Ok(fx)
    }

    /// Start `issue` of project `id`'s board in its column, on a press: past
    /// a full team, which caps only what the board starts by itself. A new
    /// task when no task works it or its task was never kept (`task_lost`),
    /// else a next run of its task; held for the write that names it.
    /// Refused while its task works (`working`).
    #[must_use = "its effects are to be carried, refused or not"]
    pub fn start(
        &mut self,
        id: &ProjectId,
        issue: u64,
        task_lost: bool,
        working: bool,
        ids: Vec<String>,
        template: Result<Template, String>,
    ) -> Asked {
        let started = self.started(id, issue, task_lost, working, ids, template);
        asked(id, issue, started)
    }

    fn started(
        &mut self,
        id: &ProjectId,
        issue: u64,
        task_lost: bool,
        working: bool,
        ids: Vec<String>,
        template: Result<Template, String>,
    ) -> Result<Vec<Effect>, String> {
        if working {
            return Err("It is at work: Stop it first".to_string());
        }
        let template = template?;
        usable(Some(&template))?;
        if self.starting.get(id).is_some_and(|s| s.contains(&issue)) {
            return Err("It is starting already".to_string());
        }
        let board = self.boards.board(id).ok_or("The board is gone")?;
        let (at, entry) = board.at(issue).ok_or("It is on no column")?;
        let column = &board.columns[at];
        workflow_of(column).ok_or("Its column runs no workflow")?;
        let fresh = ids.into_iter().next().ok_or("No id to start it with")?;
        let (begun, start) = match entry.task.clone().filter(|_| !task_lost) {
            Some(task) => (
                board.begun(issue, &task, &fresh),
                Effect::NextRun {
                    id: id.clone(),
                    issue,
                    task,
                    run: fresh,
                    template,
                    column: column.name.clone(),
                },
            ),
            None => (
                board.begun(issue, &fresh, &fresh),
                Effect::Start {
                    id: id.clone(),
                    issue,
                    task: fresh,
                    template,
                    column: column.name.clone(),
                    by_person: true,
                },
            ),
        };
        let mut fx = self.edit(id, false, |_| Some(begun));
        self.hold(id, vec![(issue, start)]);
        fx.push(self.say_held());
        // No accept: a person's start needs none, and one sent beside it
        // would find it held.
        Ok(fx)
    }

    /// Whether `issue` stands in Done on project `id`'s board.
    fn in_done(&self, id: &ProjectId, issue: u64) -> bool {
        (self.boards.board(id)).is_some_and(|b| b.done().iter().any(|e| e.issue == issue))
    }

    /// `issue` was taken back out of Done: one whose entering was not said
    /// yet never entered it.
    fn left_done(&mut self, id: &ProjectId, issue: u64) {
        if let Some(entered) = self.entered.get_mut(id) {
            entered.remove(&issue);
        }
    }

    /// Change project `id`'s board by `make`, refused when it refuses, when
    /// the board cannot be read, and when what it makes would not keep.
    fn change(
        &mut self,
        id: &ProjectId,
        make: impl FnOnce(&crate::board::Board) -> Result<crate::board::Board, String>,
    ) -> Result<Vec<Effect>, String> {
        if let Some(why) = self.boards.refuses(id) {
            return Err(why);
        }
        let board = self.boards.board(id).ok_or("The board is gone")?;
        let changed = make(board)?;
        changed.shape()?;
        let mut fx = self.edit(id, false, |_| Some(changed));
        fx.push(self.say_held());
        Ok(fx)
    }
}

/// What a person's press for `issue` of project `id` to be worked comes to,
/// `made` its effects or why it is refused: refused too, the asking alone
/// keeps the issue open past the merge of what was delivered.
fn asked(id: &ProjectId, issue: u64, made: Result<Vec<Effect>, String>) -> Asked {
    let mut fx = vec![keep_open(id, issue)];
    let answer = made.map(|more| fx.extend(more));
    (answer, fx)
}

fn keep_open(id: &ProjectId, issue: u64) -> Effect {
    Effect::KeepOpen {
        id: id.clone(),
        issue,
    }
}

/// Accept `issue` of project `id`, as `seen`.
fn accept(id: &ProjectId, issue: u64, seen: Option<(String, String)>, said: bool) -> Effect {
    Effect::Accept {
        id: id.clone(),
        issue,
        seen,
        said,
    }
}

#[cfg(test)]
mod tests;
