//! Every task this process keeps, and the place each works in: what a start
//! asks for, what waits behind whom, and what happens when a run ends.
//!
//! **Decided here, carried out elsewhere.** A [`TasksDrive`] takes the
//! front end's commands as methods (a request for a place, a run that ended,
//! a Stop on a queued task, a dismiss, a retry) and is told what the world
//! found ([`Input`]); it answers with what to do ([`Effect`]). It reads no
//! disk and keeps no timer: where a place is, a write landing and a turn
//! being over all come back as inputs.
//!
//! **One task works in a place at a time.** Every start goes through
//! [`TasksDrive::request`]: a free place starts the task at once, a taken one
//! queues it, first in first out, and the place passes on only once the work
//! has stopped: a run that ended while its session's turn still goes holds
//! its place until that turn is over, or for [`DRAIN_LIMIT`] at most. Its
//! last mark is pinned first, and then the next task waiting starts in the
//! window it was asked from.
//!
//! **onehand changes no checkout somebody works in**: a change of its own asks
//! here first ([`TasksDrive::begin_change`]), and until it is over the place
//! starts no task and its sessions send no prompt.
//!
//! **What a window is is the front end's** (`W`): the drive only keeps the
//! one each queued task was asked from, to start it there.
//!
//! The runs themselves are their own drives ([`super::drive::RunDrive`]),
//! held beside this one; [`link`] joins them.

use super::queue::Queue;
use super::rooms::{Room, RoomKey, Rooms};
use super::work::Act;
use super::{history, Task, Working};
use crate::git::worktree::removal;
use crate::workflow::{Run, Template, WithCurrent};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

mod begin;
mod change;
mod cleanup;
mod ending;
pub mod link;
mod off_screen;
mod place;

pub use begin::{Begin, Retry, Start, SESSION_NOT_STARTED};
pub use change::{Begun, Seat};
pub use cleanup::{Asked, Judging};
pub use off_screen::OffScreen;

/// How long a cancelled turn is waited for before its place is given up
/// anyway: a turn that never ends would hold the place for good.
pub const DRAIN_LIMIT: Duration = Duration::from_secs(30);

/// Where a task asked for its place landed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placed {
    /// It holds the place and is being driven.
    Started,
    /// It waits behind another, as said.
    Queued(String),
    /// It was not taken, and why.
    Refused(String),
}

/// What the world found, as the drive is told it.
#[derive(Debug, Clone, PartialEq)]
pub enum Input<W> {
    /// Where task `task`, asked for from `window`, would work: `place`, and
    /// whether that window is still open to start it in.
    PlaceFound {
        task: String,
        place: PathBuf,
        window: W,
        window_open: bool,
    },
    /// What [`Effect::Cut`] came to for `start`.
    Cut {
        start: OffScreen<W>,
        made: Result<crate::task::Worktree, String>,
    },
    /// Task `task`, holding its place, was driven in its window: begun, or
    /// refused there for `why` (its run's end is
    /// [`TasksDrive::not_started`]'s).
    Driven {
        task: String,
        started: Result<(), String>,
    },
    /// Task `task` could not be driven in the window it was to start in:
    /// that window has gone.
    NotDriven(String),
    /// The turn task `task`'s run left going is over, its session went, or
    /// [`DRAIN_LIMIT`] ran out.
    Drained(String),
    /// What was deferred for task `task`: its work has stopped, and its
    /// marks from the `from`th boundary on are still to be pinned.
    Free { task: String, from: usize },
    /// Task `task`'s last marks landed on this commit, or did not.
    Pinned {
        task: String,
        from: usize,
        pinned: Result<String, String>,
    },
    /// A task's write landed, or why it did not.
    Saved(Result<(), String>),
    /// Task `task`'s write of its dismissal landed, or why it did not.
    Dismissed {
        task: String,
        written: Result<(), String>,
    },
    /// What the removal `asked` was judged to come to, on what was found of
    /// its worktree (the facts name its folder); `None` when its window went
    /// before what uses the folder could be read.
    Judged {
        asked: Judging<W>,
        judged: Option<(Box<removal::Facts>, removal::Judged)>,
    },
    /// What removing task `task`'s worktree at `folder`, and `branch`, from
    /// `window`, came to.
    WorktreeRemoved {
        task: String,
        window: W,
        folder: PathBuf,
        branch: Option<String>,
        removed: Result<removal::Removed, String>,
    },
}

/// What a person, or the log, is told; the words for each and where they go
/// are the front end's, unless the drive says them (`said`).
#[derive(Debug, Clone, PartialEq)]
pub enum Signal<W> {
    /// A task asked for its place from `window` waits behind another.
    Queued { window: W, said: String },
    /// A Resume pressed in `window` was refused, for `why`.
    NotResumed { window: W, why: String },
    /// A check asked for from `window` ended in `project`: passed or not.
    CheckEnded {
        window: W,
        project: String,
        passed: bool,
    },
    /// A schedule's task ended with nobody necessarily watching: the
    /// schedule's `name`, and how it ended.
    ScheduleEnded { name: String, said: String },
    /// A board's task ended: task `task` worked issue `issue` of `project`,
    /// and its last run, `run` (none before it had one), ended as `outcome`.
    /// What that comes to is the board's.
    BoardEnded {
        project: crate::project::ProjectId,
        issue: u64,
        task: String,
        run: Option<String>,
        outcome: Option<crate::workflow::Outcome>,
    },
    /// Run `run` of task `task`, started on `issue`, went to work: no start
    /// that failed any more. What that owes the issue is the link's.
    IssueBegan {
        issue: super::IssueRef,
        task: String,
        run: String,
    },
    /// Task `task`, started on `issue` by whoever started it, which
    /// `finishes` it or not, let its last run `run` go, ended as `outcome`,
    /// taken over in the conversation `session` if so, having opened `pull`
    /// if it did. What that owes the issue is the link's.
    IssueEnded {
        issue: super::IssueRef,
        task: String,
        run: String,
        outcome: crate::workflow::Outcome,
        finishes: bool,
        session: Option<String>,
        pull: Option<crate::workflow::PrOpened>,
    },
    /// A person asked for a new run on `issue`, and was refused before the
    /// issue was taken for it. What that owes the issue is the link's.
    IssueAskedAgain { issue: super::IssueRef },
    /// Task `task`, started on `issue`, was dismissed, written: whatever
    /// hold of its own the issue keeps is to go.
    IssueLetGo {
        issue: super::IssueRef,
        task: String,
    },
    /// A dismiss asked for from `window` was not kept, for `why`, and the
    /// task is as it was.
    DismissFailed { window: W, why: String },
    /// A worktree's removal, confirmed in `window`, was refused as things
    /// stand now, for every reason in `why`.
    NotRemoved { window: W, why: Vec<String> },
    /// The worktree at `folder` was removed, from `window`, and `branch`
    /// with it unless deleting it failed (`kept`, why).
    Removed {
        window: W,
        folder: PathBuf,
        branch: Option<String>,
        kept: Option<String>,
    },
    /// Removing a worktree, from `window`, failed, for `why`.
    RemoveFailed { window: W, why: String },
    /// A task's file could not be written; said once until a write lands.
    SaveFailed(String),
    /// A task's last mark could not be pinned.
    PinFailed(String),
}

/// What to do, in the order given.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect<W> {
    /// Write this task, in order with every other write, and report
    /// [`Input::Saved`]. Recorded: every write is of the whole task, so the
    /// next one holds what a failed one missed.
    Save(Box<Task>),
    /// Write this task, dismissed, and report [`Input::Dismissed`]. Recorded:
    /// a dismissal not written is put back.
    SaveDismissed(Box<Task>),
    /// Remove task `0`'s file, after every write sent before it, so a write
    /// still queued cannot bring it back. Not answered: the writer logs.
    Remove(String),
    /// Drop the marks task `id` pinned, in its work at `dir` or, once that is
    /// gone, in `repo`. Not answered: a mark left behind is only a ref.
    DropMarks {
        dir: PathBuf,
        repo: PathBuf,
        id: String,
    },
    /// Find the place task `task`'s work at `dir` is in, and report
    /// [`Input::PlaceFound`] with `window`. Dropped late: a read.
    FindPlace {
        task: String,
        dir: PathBuf,
        window: W,
    },
    /// Drive task `task`, which holds its place, in `window`; report
    /// [`Input::Driven`] when it was, [`Input::NotDriven`] when that window
    /// has gone, and [`TasksDrive::not_started`] when it cannot start there.
    Drive { task: String, window: W },
    /// Report [`Input::Drained`] once task `task`'s session's turn is over,
    /// the session goes, or `limit` runs out, whichever is first. Dropped
    /// late: only the first counts.
    WatchDrain { task: String, limit: Duration },
    /// Pin task `task`'s marks `refs`, from its `from`th boundary, in the
    /// work at `dir`, and report [`Input::Pinned`]. Awaited: the place is
    /// let go only once it lands.
    Pin {
        task: String,
        dir: PathBuf,
        refs: Vec<String>,
        from: usize,
    },
    /// Cut a worktree of the start's repository for it, named for its
    /// title, and report [`Input::Cut`]. Recorded: a worktree cut is where
    /// the task works, whatever the drive did since.
    Cut(OffScreen<W>),
    /// Keep the project the start works in, in its window, without putting
    /// it on screen, then its task: carried through [`link::keep`] with that
    /// window's workspace, at once.
    Keep(OffScreen<W>),
    /// Report this input once the call being handled is over.
    Defer(Input<W>),
    /// Where task `task`'s request landed, for whoever asked to be told.
    Told { task: String, placed: Placed },
    /// Read what uses the worktree the removal works in (its top found
    /// first), then judge it, off the UI loop, and report [`Input::Judged`]
    /// with it. Recorded: the press waits until it lands.
    JudgeRemoval(Judging<W>),
    /// Ask the person in `window` whether to remove task `task`'s worktree,
    /// as `facts` and `judged` say; a yes is
    /// [`TasksDrive::remove_worktree`], confirmed. Not answered.
    ConfirmRemoval {
        task: String,
        facts: Box<removal::Facts>,
        judged: removal::Judged,
        window: W,
    },
    /// Remove the worktree at `folder` from `repo`, then `branch`, and report
    /// [`Input::WorktreeRemoved`]. Recorded, whatever became of `window`:
    /// what was removed is kept with the task.
    RemoveWorktree {
        task: String,
        repo: PathBuf,
        folder: PathBuf,
        branch: Option<String>,
        window: W,
    },
    /// Close sessions `uids`, in `window`: every session of a finished
    /// schedule's or board's task, let go.
    CloseSession { uids: Vec<u64>, window: W },
    /// Tell task `task`'s run it has room at the full step it waits before:
    /// its [`crate::task::drive::Input::RoomGiven`].
    GiveRoom { task: String },
    /// A task held room at a step of a workflow in the repository at `repo`
    /// and no longer does, whatever it was started by: what starts there
    /// when room is free, as a board's To do, may look again.
    RoomFreed { repo: PathBuf },
    /// Tell this.
    Signal(Signal<W>),
    /// What the tasks show changed: draw them again.
    Refresh,
}

/// A dismissal waiting for its write: the window it was asked from.
#[derive(Debug)]
struct Dismissing<W> {
    window: W,
}

/// Every task in this process and the place each holds or waits for.
#[derive(Debug)]
pub struct TasksDrive<W> {
    /// Every task kept, unfinished or history, oldest first.
    tasks: Vec<Task>,
    queue: Queue,
    /// Room at the limited steps runs are at, and who waits for it.
    rooms: Rooms,
    /// Where each queued task was asked for, to start it there.
    asked_in: HashMap<String, W>,
    /// Tasks that ended while their session's turn was still going, by the
    /// boundary their marks are pinned to.
    draining: HashMap<String, usize>,
    dismissing: HashMap<String, Dismissing<W>>,
    /// How many finished tasks of each project were let go to keep the
    /// history bounded.
    // ponytail: counts since boot only; persist it if people ask.
    removed: HashMap<PathBuf, usize>,
    /// Tasks to be driven off screen the first time they are driven: ones a
    /// tool started, which must not move what the person is looking at.
    off_screen: HashSet<String>,
    /// A write failed and was said; nothing more is said until one lands.
    save_failed: bool,
    /// What a person pressed on each task that is still being done, so its
    /// button waits.
    acting: HashMap<String, Act>,
    /// The tasks a board holds, as its drive last told: never let go of as
    /// history, nor dismissed.
    held: HashSet<String>,
}

impl<W> Default for TasksDrive<W> {
    fn default() -> Self {
        Self {
            tasks: Vec::new(),
            queue: Queue::default(),
            rooms: Rooms::default(),
            asked_in: HashMap::new(),
            draining: HashMap::new(),
            dismissing: HashMap::new(),
            removed: HashMap::new(),
            off_screen: HashSet::new(),
            save_failed: false,
            acting: HashMap::new(),
            held: HashSet::new(),
        }
    }
}

impl<W: Copy> TasksDrive<W> {
    /// Every task kept, oldest first.
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    /// Task `id` as it is kept.
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    fn task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|task| task.id == id)
    }

    /// Who holds each place, and who waits.
    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    /// How many finished tasks of the project at `repo` were let go since
    /// boot.
    pub fn removed(&self, repo: &std::path::Path) -> usize {
        self.removed.get(repo).copied().unwrap_or(0)
    }

    /// What task `id` does as its place says: queued, or holding its place.
    /// A run holding it may be waiting on a person, which is its own drive's
    /// to say.
    pub fn working(&self, id: &str) -> Option<Working> {
        match (self.queue.queued(id), self.queue.holds(id)) {
            (true, _) => Some(Working::Queued),
            (false, true) => Some(Working::Running),
            (false, false) => None,
        }
    }

    /// Task `task`'s run arrived at a limited step, `key`, which `limit` runs
    /// may hold at once: it is given room now, or waits in turn.
    pub fn ask_room(&mut self, task: &str, key: RoomKey, limit: u32) -> Vec<Effect<W>> {
        give_room(self.rooms.ask(task, key, limit))
    }

    /// Task `task`'s run left the step it held room at: whoever waits there
    /// next is given it.
    pub fn leave_room(&mut self, task: &str) -> Vec<Effect<W>> {
        give_room(self.rooms.leave(task))
    }

    /// The step task `task`'s run waits for room at, by its id, while it waits.
    pub fn waits_for_room(&self, task: &str) -> Option<&str> {
        self.rooms.waits(task).map(|key| key.step.as_str())
    }

    /// How many tasks hold room at `key`, and how many wait for it.
    pub(crate) fn room_at(&self, key: &RoomKey) -> (usize, usize) {
        self.rooms.at(key)
    }

    /// The room at `template`'s step at `at`, for runs in `repo`; none when
    /// the step is not limited.
    pub fn room(&self, repo: &Path, template: &Template, at: usize) -> Option<Room> {
        let limit = template.limit_at(at)?;
        let (holding, waiting) = self.room_at(&RoomKey::at(repo, template, at)?);
        Some(Room {
            limit,
            holding,
            waiting,
        })
    }

    /// Whether task `id` is running or waiting for its place.
    pub fn busy(&self, id: &str) -> bool {
        self.working(id).is_some()
    }

    /// The last run of task `id`, to drive, while the task may be picked up:
    /// not dismissed, and its run not ended on its own outcome.
    pub fn resumable_run(&self, id: &str) -> Option<Run> {
        self.task(id)
            .filter(|task| task.resumable())?
            .runs
            .last()
            .cloned()
    }

    /// The tasks the boards hold now, as their drive says.
    pub fn set_held(&mut self, held: HashSet<String>) {
        self.held = held;
    }

    /// The tasks read at boot, `read`, joined by those added while they were
    /// read, the boards holding `held`, which the cap applied at once passes
    /// over. Oldest first, as everything that looks for the newest task of an
    /// issue reads them: what was read is older than anything added meanwhile,
    /// and a task added then may have been written in time to be read too.
    pub fn loaded(&mut self, read: Vec<Task>, held: HashSet<String>) -> Vec<Effect<W>> {
        self.held = held;
        let added = std::mem::replace(&mut self.tasks, read);
        self.tasks
            .retain(|task| added.iter().all(|a| a.id != task.id));
        self.tasks.extend(added);
        let mut fx = self.enforce_cap();
        fx.push(Effect::Refresh);
        fx
    }

    /// Keep `task`, new, and write it.
    pub fn add(&mut self, task: Task) -> Vec<Effect<W>> {
        let fx = vec![Effect::Save(Box::new(task.clone()))];
        self.tasks.push(task);
        fx
    }

    /// Drive task `id` off screen the first time it is driven.
    pub fn drive_off_screen(&mut self, id: &str) {
        self.off_screen.insert(id.to_string());
    }

    /// Whether task `id` is to be driven off screen this time, which only its
    /// first drive is: a Resume or Retry a person presses later shows as
    /// theirs.
    fn take_off_screen(&mut self, id: &str) -> bool {
        self.off_screen.remove(id)
    }

    /// Something the world found: what to do about it.
    pub fn handle(&mut self, input: Input<W>) -> Vec<Effect<W>> {
        let mut fx = Vec::new();
        match input {
            Input::PlaceFound {
                task,
                place,
                window,
                window_open,
            } => self.place_found(task, place, window, window_open, &mut fx),
            Input::Cut { start, made } => fx.push(self.cut(start, made)),
            Input::Driven { task, started } => fx.push(Effect::Told {
                task,
                placed: match started {
                    Ok(()) => Placed::Started,
                    Err(why) => Placed::Refused(why),
                },
            }),
            Input::NotDriven(task) => {
                fx.push(Effect::Told {
                    task: task.clone(),
                    placed: Placed::Refused("the window closed".to_string()),
                });
                self.release(&task, &mut fx);
            }
            Input::Drained(task) => {
                if let Some(from) = self.draining.remove(&task) {
                    self.free(task, from, &mut fx);
                }
            }
            Input::Free { task, from } => self.free(task, from, &mut fx),
            Input::Pinned { task, from, pinned } => {
                match pinned {
                    Ok(commit) => {
                        if let Some(t) = self.task_mut(&task) {
                            if let Some(run) = t.runs.last_mut() {
                                run.pinned(&commit, from);
                            }
                            fx.push(Effect::Save(Box::new(t.clone())));
                        }
                    }
                    Err(why) => fx.push(Effect::Signal(Signal::PinFailed(why))),
                }
                self.let_go(&task, &mut fx);
            }
            Input::Saved(Ok(())) => self.save_failed = false,
            Input::Saved(Err(why)) => {
                if !std::mem::replace(&mut self.save_failed, true) {
                    fx.push(Effect::Signal(Signal::SaveFailed(why)));
                }
            }
            Input::Dismissed { task, written } => self.dismissed(task, written, &mut fx),
            Input::Judged { asked, judged } => self.judged(asked, judged, &mut fx),
            Input::WorktreeRemoved {
                task,
                window,
                folder,
                branch,
                removed,
            } => self.worktree_gone(task, window, folder, branch, removed, &mut fx),
        }
        fx
    }

    /// A person let task `id` go, from `window`: kept as history and never
    /// offered again, once that is written. A task at work is left alone.
    pub fn dismiss(&mut self, id: &str, window: W) -> Vec<Effect<W>> {
        if self.busy(id) {
            return Vec::new();
        }
        if self.held.contains(id) {
            let why = "It is on its board; remove it from the board first".to_string();
            return vec![Effect::Signal(Signal::DismissFailed { window, why })];
        }
        let Some(task) = self.task_mut(id) else {
            return Vec::new();
        };
        task.dismissed = true;
        let task = Box::new(task.clone());
        self.dismissing
            .insert(id.to_string(), Dismissing { window });
        vec![Effect::SaveDismissed(task), Effect::Refresh]
    }

    fn dismissed(&mut self, id: String, written: Result<(), String>, fx: &mut Vec<Effect<W>>) {
        let Some(Dismissing { window }) = self.dismissing.remove(&id) else {
            return;
        };
        match written {
            Ok(()) => {
                // Retried before that was written, it works the issue again.
                let gone = self.task(&id).filter(|_| !self.busy(&id));
                if let Some(issue) = gone.and_then(Task::issue) {
                    let task = id.clone();
                    fx.push(Effect::Signal(Signal::IssueLetGo { issue, task }));
                }
                fx.extend(self.enforce_cap());
            }
            // Not kept, so not let go: the task goes back to where it was.
            Err(why) => {
                if let Some(task) = self.task_mut(&id) {
                    task.dismissed = false;
                }
                fx.push(Effect::Signal(Signal::DismissFailed { window, why }));
            }
        }
        fx.push(Effect::Refresh);
    }

    /// Give task `id` a new run `run_id` of `template`, from step `from`
    /// when that is earlier than where it would start, carrying `note` as a
    /// revision, asking for its place from `window`. Whether there was one
    /// to give: none while the task is at work.
    #[must_use]
    pub fn retry(
        &mut self,
        id: &str,
        run_id: String,
        template: Template,
        from: Option<&str>,
        note: Option<String>,
        window: W,
    ) -> (bool, Vec<Effect<W>>) {
        self.renew(id, window, |task| {
            task.retry(run_id, template, from, note).is_some()
        })
    }

    /// Give task `id` a new run `run_id` with what Settings say now, as
    /// `plan` worked it out; as [`Self::retry`].
    #[must_use]
    pub fn retry_with(
        &mut self,
        id: &str,
        run_id: String,
        plan: WithCurrent,
        window: W,
    ) -> (bool, Vec<Effect<W>>) {
        self.renew(id, window, |task| task.retry_with(run_id, plan).is_some())
    }

    /// Give task `id` a new run `run_id` of its last run's workflow on
    /// `brief`, what its issue reads now, from the first step: nothing an
    /// earlier step answered on the old text is carried over. As
    /// [`Self::retry`].
    #[must_use]
    pub fn retry_with_brief(
        &mut self,
        id: &str,
        run_id: String,
        brief: crate::workflow::Brief,
        window: W,
    ) -> (bool, Vec<Effect<W>>) {
        self.renew(id, window, |task| {
            let Some(template) = task.runs.last().map(|run| run.template.clone()) else {
                return false;
            };
            let first = template.steps.first().map(|step| step.id.clone());
            if task
                .retry(run_id, template, first.as_deref(), None)
                .is_none()
            {
                return false;
            }
            // The new run works on the text it was given, as the task is
            // named by it from here on.
            if let Some(run) = task.runs.last_mut() {
                run.brief = brief.clone();
            }
            task.brief = brief;
            true
        })
    }

    /// Why task `id` can have no next run now, if it cannot: gone, its
    /// worktree removed, or at work. Read alone, so a caller can ask it
    /// before it takes anything for that run.
    pub fn next_run_refused(&self, id: &str) -> Option<String> {
        let Some(task) = self.task(id) else {
            return Some("The task is gone".to_string());
        };
        if task.worktree_removed {
            return Some("Its worktree was removed".to_string());
        }
        self.busy(id).then(|| "It is at work".to_string())
    }

    /// A person asked for a next run of task `id`: why there can be none now,
    /// if there cannot, its issue told all the same, since nothing will be
    /// taken that would tell it.
    #[must_use = "its effects are to be carried, refused or not"]
    pub fn ask_next_run(&self, id: &str) -> (Option<String>, Vec<Effect<W>>) {
        let refused = self.next_run_refused(id);
        let issue = (refused.as_ref()).and_then(|_| self.task(id)?.issue.clone());
        let told = issue.map(|issue| Effect::Signal(Signal::IssueAskedAgain { issue }));
        (refused, told.into_iter().collect())
    }

    /// A next run `run` of `template` on task `id`, for the board's column
    /// `column` it entered, with `current` settings: written, driven off
    /// screen, and asking for its place from `window`. Refused on a task at
    /// work and on one whose worktree was removed.
    pub fn next_run(
        &mut self,
        id: &str,
        run: String,
        template: Template,
        current: crate::workflow::Current,
        column: String,
        window: W,
    ) -> Result<Vec<Effect<W>>, String> {
        if let Some(why) = self.next_run_refused(id) {
            return Err(why);
        }
        // Before its place is asked for, which may drive it at once.
        self.drive_off_screen(id);
        let (made, fx) = self.renew(id, window, |task| {
            task.next_run(run, template, &current, column).is_some()
        });
        match made {
            true => Ok(fx),
            false => {
                self.off_screen.remove(id);
                Err("It has no run to go on from".to_string())
            }
        }
    }

    /// Carry task `id` on from where its last run stopped, from `window`,
    /// unless its preflight `refused` it.
    #[must_use]
    pub fn resume(&mut self, id: &str, refused: Option<String>, window: W) -> Vec<Effect<W>> {
        match refused {
            Some(why) => vec![Effect::Signal(Signal::NotResumed { window, why })],
            None => self.request(id, window),
        }
    }

    /// Make task `id` a new run with `make`, unless it works: written, then
    /// asking for its place from `window`.
    fn renew(
        &mut self,
        id: &str,
        window: W,
        make: impl FnOnce(&mut Task) -> bool,
    ) -> (bool, Vec<Effect<W>>) {
        if self.busy(id) {
            return (false, Vec::new());
        }
        let Some(task) = self.task_mut(id) else {
            return (false, Vec::new());
        };
        if !make(task) {
            return (false, Vec::new());
        }
        let mut fx = vec![Effect::Save(Box::new(task.clone()))];
        fx.extend(self.request(id, window));
        (true, fx)
    }

    /// Let go of the finished tasks past what each project keeps: their
    /// files, then the marks they pinned.
    fn enforce_cap(&mut self) -> Vec<Effect<W>> {
        let listed: Vec<(&Task, super::Group)> = self
            .tasks
            .iter()
            .map(|task| (task, task.group(self.working(&task.id))))
            .collect();
        let gone = history::over_cap(&listed, &self.held);
        let mut fx = Vec::new();
        if gone.is_empty() {
            return fx;
        }
        let mut dropped = Vec::new();
        let removed = &mut self.removed;
        self.tasks.retain(|task| {
            if !gone.contains(&task.id) {
                return true;
            }
            fx.push(Effect::Remove(task.id.clone()));
            *removed.entry(task.setup.repo.clone()).or_default() += 1;
            dropped.push(Effect::DropMarks {
                dir: task.setup.dir.clone(),
                repo: task.setup.repo.clone(),
                id: task.id.clone(),
            });
            false
        });
        fx.extend(dropped);
        fx
    }
}

/// The runs given room, told so; a redraw when any were, since a task that
/// waited no longer does; and where room freed, if a hold was let go.
fn give_room<W>((freed, given): (Option<RoomKey>, Vec<String>)) -> Vec<Effect<W>> {
    let mut fx: Vec<Effect<W>> = given
        .into_iter()
        .map(|task| Effect::GiveRoom { task })
        .collect();
    if !fx.is_empty() {
        fx.push(Effect::Refresh);
    }
    if let Some(key) = freed {
        fx.push(Effect::RoomFreed { repo: key.repo });
    }
    fx
}

#[cfg(test)]
mod tests;
