//! Tasks: the work onehand does on a person's behalf, kept as history.
//!
//! A task wraps the runs of one brief on one place; the runs themselves stay
//! the workflow engine's. The parts:
//! - [`queue`] says which task may work in a place, one at a time;
//! - [`marks`] pins the work at each step visit's start and end as a commit
//!   the repository keeps;
//! - [`files`] keeps every task, one file each, written in order;
//! - [`history`] says which finished tasks are old enough to let go;
//! - [`work`] says where an issue's work stands and what to do next.
//!
//! A [`Task`] keeps its id (its first run's), its brief and setup as well as
//! each run's, so a task called off before its run started still says what
//! it was, its runs, and whether it was dismissed. Its outcome, whether it
//! may be resumed and the group it is listed in are each worked out once
//! here, never per caller, and never stored, so the page and the rail count
//! cannot drift apart: the front end tells only what it alone knows (queued,
//! running or waiting), and otherwise a task not dismissed whose last run has
//! no outcome or one that needs attention is ended, everything else
//! finished.

pub mod drive;
pub mod files;
pub mod history;
mod launch;
pub mod marks;
pub mod queue;
pub mod rooms;
pub mod tasks;
pub mod work;

pub use launch::{
    cut_blocking, now_for, offered, on_agent, run_spec, target_dir, Launch, Starting, Worktree,
};

use crate::workflow::{
    ApprovalAt, Brief, Outcome, Run, Setup, StepKind, StepSpec, Stop, Template, WithCurrent,
};
use serde::{Deserialize, Serialize};

/// What a task runs: a workflow a person picked, or the project's check
/// command on its own, which needs no session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    #[default]
    Workflow,
    Check,
}

/// A person's answer to the approval task `task`'s run waits on, drawn from
/// what they read at `at`: what every press of *Continue* or *Revise…*
/// carries to the run, whichever window it is made in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub task: String,
    pub at: ApprovalAt,
}

/// A task as kept, beside what the app says it is doing.
pub type Tracked = (Task, Option<Working>);

/// What a task is doing right now, which only the app driving it knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Working {
    /// Waiting for its place.
    Queued,
    Running,
    /// Waiting on a person: an approval or a card.
    Waiting,
}

/// Where a task is listed, in the order a list of them reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Waiting on a person.
    Waiting,
    /// Over, and a person should look: cut off, or ended on something nobody
    /// chose.
    Ended,
    Running,
    Queued,
    /// History: done, stopped by a person, or let go.
    Finished,
}

/// The heading a task is listed under on a page of tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    NeedsAttention,
    Running,
    Queued,
    Finished,
}

impl Section {
    /// Its heading over a page of tasks, and the words a task's row says it
    /// stands by wherever tasks are listed.
    pub fn heading(self) -> &'static str {
        match self {
            Self::NeedsAttention => "Needs attention",
            Self::Running => "Running",
            Self::Queued => "Queued",
            Self::Finished => "Finished",
        }
    }
}

impl Group {
    /// Whether a person should act on a task listed here: one waiting on
    /// them, or one that ended on something nobody chose.
    pub fn needs_attention(self) -> bool {
        self.section() == Section::NeedsAttention
    }

    /// The heading a task in this group is listed under.
    pub fn section(self) -> Section {
        match self {
            Self::Waiting | Self::Ended => Section::NeedsAttention,
            Self::Running => Section::Running,
            Self::Queued => Section::Queued,
            Self::Finished => Section::Finished,
        }
    }
}

/// Sort `rows` as a list of tasks reads: by group, finished ones newest
/// first, every other group oldest first. `of` gives a row's group and its
/// task, if it has one; a row with none comes first in its group.
pub fn sort_listed<T>(rows: &mut [T], of: impl Fn(&T) -> (Group, Option<&Task>)) {
    rows.sort_by(|a, b| {
        let ((group, a), (other, b)) = (of(a), of(b));
        group.cmp(&other).then_with(|| match group {
            Group::Finished => b.map(Task::recency).cmp(&a.map(Task::recency)),
            Group::Waiting | Group::Ended | Group::Running | Group::Queued => {
                a.map(Task::created).cmp(&b.map(Task::created))
            }
        })
    });
}

/// One piece of work and every run of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    /// Its first run's id.
    pub(crate) id: String,
    /// Kept beside the runs, so a task called off before it ran still says
    /// what it was asked and where.
    pub(crate) brief: Brief,
    pub(crate) setup: Setup,
    /// Oldest first.
    pub(crate) runs: Vec<Run>,
    /// A person let it go: it is history, never offered again.
    #[serde(default)]
    pub(crate) dismissed: bool,
    /// A person removed its worktree and branch after its pull request
    /// merged: nothing of its work is left on disk to remove again.
    #[serde(default)]
    pub(crate) worktree_removed: bool,
    #[serde(default)]
    pub(crate) source: Source,
    /// What started it, when that was not a person: kept on the task, so it
    /// still says so after the schedule is renamed or deleted.
    #[serde(default)]
    pub(crate) origin: Option<Origin>,
    /// The issue it was started on, apart from what started it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) issue: Option<IssueRef>,
    /// What its sessions' agent may use of onehand's tools, copied from what
    /// started it, so a Retry or a Resume is never given more.
    #[serde(default)]
    pub(crate) grant: Grant,
    /// A person asked for its issue to close as done when a run of it ends
    /// done: kept on the task, so a Retry, a Resume and a next run carry it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) finishes: bool,
}

/// An issue of a project, by the project's own number for it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IssueRef {
    pub project: crate::project::ProjectId,
    pub number: u64,
}

/// What it takes to read a task's pull request: where the branch was pushed
/// from and the forge it went to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrAsk {
    pub task: String,
    pub run: String,
    pub repo: std::path::PathBuf,
    pub branch: String,
    pub forge: String,
}

/// What the forge said of the pull request a [`PrAsk`] named, held with the
/// task and run it was asked for: once the task is on another run, the
/// answer is not that run's, and a late answer for an earlier ask is
/// dropped.
#[derive(Debug, Clone)]
pub struct PrRead {
    /// The task and its run.
    pub key: (String, String),
    /// `None` while the read is on its way.
    pub read: Option<Result<Option<crate::connector::PullRequest>, String>>,
}

impl PrRead {
    /// A read of what `ask` names, on its way.
    pub fn asked(ask: &PrAsk) -> Self {
        Self {
            key: (ask.task.clone(), ask.run.clone()),
            read: None,
        }
    }

    /// Whether this read still stands for `ask`: the same task on the same
    /// run.
    pub fn stands_for(&self, ask: &PrAsk) -> bool {
        self.key.0 == ask.task && self.key.1 == ask.run
    }

    /// Take the answer for `key` if it is this read's, else drop it; says
    /// whether it was taken.
    pub fn land(
        &mut self,
        key: &(String, String),
        read: Result<Option<crate::connector::PullRequest>, String>,
    ) -> bool {
        if self.key != *key {
            return false;
        }
        self.read = Some(read);
        true
    }

    /// What core's rules are told of it.
    pub fn seen(&self) -> work::PrSeen<'_> {
        match &self.read {
            None => work::PrSeen::Unread,
            Some(Ok(pr)) => work::PrSeen::Read(pr.as_ref()),
            Some(Err(why)) => work::PrSeen::Failed(why),
        }
    }
}

/// What started a task, when it was not a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// A schedule, by its id and its name when it fired.
    Schedule { id: String, name: String },
    /// One of onehand's tools, called by an agent or a program.
    Tool,
    /// A project's board, pulling issue `issue` of the project's own issues
    /// from its To do.
    Board {
        project: crate::project::ProjectId,
        issue: u64,
    },
}

/// The tools a task's sessions may use, and the labels an issue they write
/// gets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub labels: Vec<String>,
}

impl Task {
    /// Its first run's id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// What it was asked, kept beside the runs.
    pub fn brief(&self) -> &Brief {
        &self.brief
    }

    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// Every run of it, oldest first.
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// Whether a person let it go.
    pub fn dismissed(&self) -> bool {
        self.dismissed
    }

    /// Whether its worktree and branch were removed after its pull request
    /// merged.
    pub fn worktree_removed(&self) -> bool {
        self.worktree_removed
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    /// What its sessions' agent may use of onehand's tools.
    pub fn grant(&self) -> &Grant {
        &self.grant
    }

    /// Whether a run of it ending done closes its issue as done.
    pub fn finishes(&self) -> bool {
        self.finishes
    }

    /// What started it, when that was not a person.
    pub fn origin(&self) -> Option<&Origin> {
        self.origin.as_ref()
    }

    /// The project and the issue a board pulled it for, when one did.
    pub fn board_issue(&self) -> Option<(&crate::project::ProjectId, u64)> {
        match &self.origin {
            Some(Origin::Board { project, issue }) => Some((project, *issue)),
            Some(Origin::Schedule { .. } | Origin::Tool) | None => None,
        }
    }

    /// The issue it was started on.
    pub fn issue(&self) -> Option<IssueRef> {
        self.issue.clone()
    }

    /// How a person names the issue it works: by the forge's reference
    /// when its brief closes one there, else by the project's own number.
    pub fn issue_named(&self) -> Option<String> {
        let issue = self.issue()?;
        Some((self.brief.closes.clone()).unwrap_or_else(|| format!("#{}", issue.number)))
    }

    /// The number of the pull request its last run recorded, once that run
    /// ended done: said as opened, its state unread.
    pub fn done_with_pull_request(&self) -> Option<u64> {
        let run = self
            .runs
            .last()
            .filter(|run| run.outcome == Some(Outcome::Done))?;
        Some(run.pull_request.as_ref()?.number)
    }

    /// What to read its pull request by: only for a task that opened one,
    /// on a branch a forge serves.
    pub fn pull_request_ask(&self) -> Option<PrAsk> {
        if !self.opened_pull_request() {
            return None;
        }
        Some(PrAsk {
            task: self.id.clone(),
            run: self.runs.last()?.id.clone(),
            repo: self.setup.repo.clone(),
            branch: self.setup.branch.clone()?,
            forge: self.setup.forge.clone()?,
        })
    }

    /// A task of `template` on `brief`, its one run not started.
    pub fn new(id: String, template: Template, brief: Brief, setup: Setup) -> Self {
        Self {
            runs: vec![Run::new(id.clone(), template, brief.clone(), setup.clone())],
            id,
            brief,
            setup,
            dismissed: false,
            worktree_removed: false,
            source: Source::Workflow,
            origin: None,
            issue: None,
            grant: Grant::default(),
            finishes: false,
        }
    }

    /// A task that runs the project's check `command` once: one command step
    /// that ends the run failed when it fails. Its template is made here,
    /// never saved, and needs no validating.
    pub fn check(id: String, command: String, setup: Setup) -> Self {
        let mut template = Template::blank("Check");
        template.steps.push(StepSpec {
            limit: None,
            id: "check".to_string(),
            label: "Check".to_string(),
            kind: StepKind::Command {
                command: Some(command.clone()),
                on_fail: String::new(),
                timeout: None,
            },
        });
        let brief = Brief {
            title: "Check".to_string(),
            body: command,
            instructions: None,
            closes: None,
        };
        Self {
            source: Source::Check,
            ..Self::new(id, template, brief, setup)
        }
    }

    /// The last run, taken off the task, when it never began: a task stopped
    /// before it ran a step keeps no empty run, and is over.
    pub(crate) fn take_unbegun(&mut self) -> Option<Run> {
        match self.runs.last().is_some_and(|run| !run.begun()) {
            true => self.runs.pop(),
            false => None,
        }
    }

    /// Where it is listed, given what the app says it is doing.
    pub fn group(&self, working: Option<Working>) -> Group {
        match working {
            Some(Working::Queued) => Group::Queued,
            Some(Working::Running) => Group::Running,
            Some(Working::Waiting) => Group::Waiting,
            None if !self.dismissed
                && self
                    .outcome()
                    .is_none_or(|outcome| outcome.needs_attention()) =>
            {
                Group::Ended
            }
            None => Group::Finished,
        }
    }

    /// When it was made: its id is the nanos it was made at.
    fn created(&self) -> u128 {
        self.id.parse().unwrap_or(0)
    }

    /// When it last moved, then when it was made. One stopped before it ran
    /// last moved when it was made.
    pub(crate) fn recency(&self) -> (u64, u128) {
        let moved = self
            .runs
            .iter()
            .filter_map(|run| run.history.last().map(|t| t.at))
            .max()
            .unwrap_or((self.created() / 1_000_000_000) as u64);
        (moved, self.created())
    }

    /// Run it again on `template`, as run `id`, from the first step its last
    /// run cannot carry over, or from step `from` when that is earlier. The
    /// new run, not started; `None` with no run to retry. A task let go and
    /// retried is live again: its new run may need a person like any other.
    /// A `note` is what a person asked to change, which the step it starts
    /// at is told as a revision is.
    pub(crate) fn retry(
        &mut self,
        id: String,
        template: Template,
        from: Option<&str>,
        note: Option<String>,
    ) -> Option<&Run> {
        let mut next = Run::retry_of(self.runs.last()?, id, template, from);
        next.revise = note;
        self.dismissed = false;
        self.runs.push(next);
        self.runs.last()
    }

    /// A next run, `id`, of `template` from its first step, for the board's
    /// column `column` it entered: on the same place as its last run (its
    /// project, folder, branch and forge), carrying nothing, with the agent,
    /// mode, check command and timeout a new task takes now (`current`),
    /// handed what that last run last answered. `None` with no run to go on
    /// from.
    pub(crate) fn next_run(
        &mut self,
        id: String,
        mut template: Template,
        current: &crate::workflow::Current,
        column: String,
    ) -> Option<&Run> {
        let last = self.runs.last()?;
        if let Some(timeout) = &current.timeout {
            template.timeout = timeout.clone();
        }
        let setup = Setup {
            agent: current.agent.clone(),
            mode: current.mode.clone(),
            check: current.check.clone(),
            permissions: current.permissions.or(last.setup.permissions),
            ..last.setup.clone()
        };
        let handover = last.last_answer().map(str::to_string);
        let mut next = Run::new(id, template, self.brief.clone(), setup);
        next.column = Some(column);
        next.handover = handover;
        self.dismissed = false;
        self.runs.push(next);
        self.runs.last()
    }

    /// Run it again as run `id` with what Settings say now, as `plan` worked
    /// it out from its last run: its own workflow at its newest version, the
    /// setup a new task of its kind takes, from the step `plan` starts at.
    pub(crate) fn retry_with(&mut self, id: String, plan: WithCurrent) -> Option<&Run> {
        let from = plan
            .template
            .steps
            .get(plan.start)
            .map(|step| step.id.clone());
        let mut next = Run::retry_of(self.runs.last()?, id, plan.template, from.as_deref());
        next.setup = plan.setup;
        self.dismissed = false;
        self.runs.push(next);
        self.runs.last()
    }

    /// Whether one of its runs opened, or took up, a pull request: one kept
    /// it, or a pull request step's visit ended with the forge having done
    /// it, when what it opened was not read back.
    pub fn opened_pull_request(&self) -> bool {
        self.runs.iter().any(|run| {
            run.pull_request.is_some()
                || run.visits().iter().any(|visit| {
                    visit.why.as_deref() == Some(crate::workflow::FORGE_DONE)
                        && run
                            .template
                            .steps
                            .iter()
                            .any(|step| step.id == visit.step && step.kind == StepKind::PullRequest)
                })
        })
    }

    /// Whether it opened a pull request no run recorded, as when it could not
    /// be read back: which one is not known here.
    pub fn pull_request_unread(&self) -> bool {
        self.opened_pull_request() && self.runs.iter().all(|run| run.pull_request.is_none())
    }

    /// Its last run ended a pull request step with the forge having opened
    /// one nobody read back.
    #[cfg(test)]
    pub(crate) fn open_unread_pull_request(&mut self) {
        let run = self.runs.last_mut().expect("a run");
        run.template.steps = vec![crate::workflow::StepSpec {
            id: "pr".into(),
            label: "PR".into(),
            limit: None,
            kind: StepKind::PullRequest,
        }];
        run.pull_request = None;
        run.visits = vec![crate::workflow::Visit {
            id: 1,
            step: "pr".into(),
            started_at: 1,
            ended_at: Some(2),
            start: None,
            end: None,
            output: None,
            why: Some(crate::workflow::FORGE_DONE.into()),
            command: None,
            ran_with: None,
        }];
    }

    /// Whether its success is to close its issue: chosen as it was started,
    /// but not where a pull request nobody read back waits to be reviewed.
    pub(crate) fn closes_its_issue(&self) -> bool {
        self.finishes && !self.pull_request_unread()
    }

    /// How it stands: its last run's outcome, `None` while that run has not
    /// ended, or stopped by a person when it was called off before any run.
    pub fn outcome(&self) -> Option<Outcome> {
        match self.runs.last() {
            Some(run) => run.outcome.clone(),
            None => Some(Outcome::Stopped(Stop::ByPerson)),
        }
    }

    /// Whether its session leaves the rail now that it ended: a schedule's
    /// or a board's task that is done was started by nobody's hand and has
    /// nothing left in it to look at, and its conversation is still reached
    /// from the project's past conversations. One that failed, was stopped
    /// or waits on a person keeps its session where it is, as does any task
    /// a person or a tool started.
    pub fn closes_session(&self) -> bool {
        let unwatched = match self.origin {
            Some(Origin::Schedule { .. } | Origin::Board { .. }) => true,
            Some(Origin::Tool) | None => false,
        };
        unwatched && matches!(self.outcome(), Some(Outcome::Done))
    }

    /// How it ended, as its line in a list; `None` while it has not. A check
    /// says whether it passed, any other task how its workflow, or its
    /// prompt, ended.
    pub fn ended_said(&self) -> Option<String> {
        let outcome = self.outcome()?;
        Some(match self.source {
            Source::Check => match outcome {
                Outcome::Done => "Check passed".to_string(),
                Outcome::Failed(why) => format!("Check failed: {why}"),
                Outcome::Exhausted { .. } => "Check failed".to_string(),
                Outcome::Stopped(stop) => match stop.said() {
                    Some(why) => {
                        let mut said = why.to_string();
                        said[..1].make_ascii_uppercase();
                        said
                    }
                    None => "Stopped".to_string(),
                },
            },
            Source::Workflow => match self.runs.last() {
                Some(run) => outcome.said_in(&run.template),
                None => outcome.said(),
            },
        })
    }

    /// Whether it may be picked up again where it was: not let go, and its
    /// last run cut off or ended by something that was not its own doing.
    pub fn resumable(&self) -> bool {
        !self.dismissed && self.outcome().is_none_or(|outcome| outcome.resumable())
    }
}

/// An id no other task of this process has: the time in nanoseconds, kept
/// above the last one minted, so a clock that stands still or steps back
/// never hands out an id twice. The id is also what a task's hold on an
/// issue names, so two tasks sharing one would share that hold.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    let mut last = LAST.load(Ordering::Relaxed);
    loop {
        let minted = now.max(last.saturating_add(1));
        match LAST.compare_exchange_weak(last, minted, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return minted.to_string(),
            Err(seen) => last = seen,
        }
    }
}

#[cfg(test)]
pub(crate) mod flows;
#[cfg(test)]
mod tests;
