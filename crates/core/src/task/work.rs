//! What a task's work stands at, and what to do about it next.
//!
//! A task is read as a [`Work`]; what it waits on, and the one thing to
//! press, is [`next_action`], decided here so the Tasks page and an issue's
//! view cannot decide it twice. Nothing is stored: every line is worked out
//! from the task and its runs.

use super::{Group, PrAsk, Task, Working};
use crate::board::line::Line;
use crate::connector::{CheckState, Connector, PrState, PullRequest};
use crate::issues::standing::Standing;
use crate::workflow::{Failure, Outcome, Run, StepKind, Stop};

pub mod list;
mod next;
mod review;

pub use next::{next_action, Mark, Next, WorkFilter};
pub use review::{last_lines, Checked, UnderReview, Waits, ANSWER_CHANGED, ANSWER_LINES};

/// A step, as where it stands in its run's workflow: *Verify · step 3 of 6*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepAt {
    pub label: String,
    /// From 1.
    pub at: usize,
    pub of: usize,
}

/// How a task stands, as the next action is decided from: the task groups
/// and every [`Outcome`], with waiting told apart into its two kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stand {
    Running,
    /// Running, at the step that waits for the forge's status checks.
    StatusChecks,
    /// Waiting for its place, behind the task named, when it is known.
    Queued {
        behind: Option<String>,
    },
    /// Waiting at an approval step, which would start the step named next.
    Approval {
        next: Option<String>,
    },
    /// Waiting on a card the agent parked.
    Card,
    /// Ran out of time at `step` and waits to be extended or stopped; `said`
    /// is how long it worked against which timeout.
    OutOfTime {
        step: String,
        said: String,
    },
    /// Its agent stopped, its session went, or a restart cut it off.
    Resumable(String),
    /// Ended where it could not get past a step: too many misses. What
    /// happened and what the step's last visit ended on.
    Exhausted {
        said: String,
        last: Option<String>,
    },
    /// Out of time: where, and how long it worked against which timeout.
    TimedOut(String),
    Failed {
        why: String,
        kind: Failure,
    },
    Done,
    /// Stopped, taken over or let go by a person.
    ByPerson,
}

/// Where a run is about its pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrStep {
    /// Its workflow has no pull request step.
    Absent,
    /// It has not reached it yet.
    NotYet,
    Reached,
}

/// A task, as what to do about it is decided from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub group: Group,
    /// The step it is at, or where it stopped; `None` once done.
    pub step: Option<StepAt>,
    /// When its open step visit started, in seconds past the epoch.
    since: Option<u64>,
    pub branch: Option<String>,
    /// Its latest run works on a worktree of its own, still on disk, which a
    /// person may remove once the work is merged.
    pub worktree: bool,
    /// The connector the branch goes to; `None` where no forge serves the
    /// project, whose work stays on the branch.
    pub forge: Option<String>,
    pull_request: PrStep,
    /// It opened a pull request on a forge, which can be read.
    opened_pull_request: bool,
    /// The number of the pull request its last run recorded opening or
    /// taking up, said as opened until the forge is read.
    opened: Option<u64>,
    stand: Stand,
    /// The timeout a retry with current settings would run with differs
    /// from the one its last run ran with. Told by the app, which knows
    /// Settings; `false` until it does.
    pub timeout_moved: bool,
    /// What the card it waits on is about, told by the app, which holds its
    /// session; `None` until it does.
    pub card: Option<crate::chat::CardAbout>,
    /// What it waits for while it runs, a place on its board's team or room
    /// at its step, in words; told by the app, `None` until it does.
    pub waits_for: Option<String>,
}

impl Work {
    /// `task`, given what the app says it is doing and, when it is queued,
    /// the title of the task holding its place.
    pub fn of(task: &Task, working: Option<Working>, behind: Option<String>) -> Self {
        let run = task.runs.last();
        let stand = stand(task, run, working, behind);
        let step = run.filter(|_| stand != Stand::Done).and_then(|run| {
            let spec = run.current()?;
            Some(StepAt {
                label: spec.label.clone(),
                at: run.step + 1,
                of: run.template.steps.len(),
            })
        });
        let since = run
            .filter(|run| !run.over() && working.is_some())
            .and_then(|run| run.visits().last())
            .filter(|visit| visit.ended_at.is_none())
            .map(|visit| visit.started_at);
        Self {
            timeout_moved: false,
            card: None,
            waits_for: None,
            group: task.group(working),
            step,
            since,
            branch: task.setup.branch.clone(),
            worktree: !task.worktree_removed
                && run.is_some_and(|run| run.template.place == crate::workflow::Place::Worktree),
            forge: task.setup.forge.clone(),
            pull_request: run.map_or(PrStep::Absent, pr_step),
            opened_pull_request: task.pull_request_ask().is_some(),
            opened: run.and_then(|run| Some(run.pull_request.as_ref()?.number)),
            stand,
        }
    }

    /// Whether *Remove worktree…* is offered for it, given its pull request
    /// as read: its worktree is left on disk until a person asks, and is
    /// offered only once the work it holds is merged and it is done.
    pub fn removal_offered(&self, pr: Option<&PullRequest>) -> bool {
        self.worktree
            && self.stand == Stand::Done
            && self.has_pull_request()
            && pr.is_some_and(|pr| pr.state == PrState::Merged)
    }

    /// Whether it should have a pull request to read: a forge serves its
    /// project and the run has reached its pull request step, or waits on
    /// its status checks.
    pub(crate) fn has_pull_request(&self) -> bool {
        self.forge.is_some()
            && self.branch.is_some()
            && (self.pull_request == PrStep::Reached || self.stand == Stand::StatusChecks)
    }

    /// Whether it is running, queued or waiting, rather than over.
    pub fn active(&self) -> bool {
        match self.group {
            Group::Running | Group::Queued | Group::Waiting => true,
            Group::Ended | Group::Finished => false,
        }
    }
}

/// The pull request `ask` names, as `forge` has it now: at its address, or
/// with none recorded, the one from its branch. Blocking, so off the UI
/// thread.
pub fn read_pull_request_blocking(
    forge: &dyn Connector,
    ask: &PrAsk,
) -> Result<Option<PullRequest>, String> {
    match &ask.url {
        Some(url) => forge.pull_request_at_blocking(&ask.repo, url),
        None => forge.pull_request_for_blocking(&ask.repo, &ask.branch),
    }
}

/// A pull request as one line: its number and state, then what stands in
/// its way. Checks are said only while it is open; a failing one wins over
/// a running one, and a conflict comes last.
pub fn pull_request_said(pr: &PullRequest) -> String {
    let mut said = format!("#{} · ", pr.number);
    match (pr.state, pr.draft) {
        (PrState::Merged, _) => return said + "merged",
        (PrState::Closed, _) => return said + "closed, not merged",
        (PrState::Open, true) => said += "draft",
        (PrState::Open, false) => said += "open",
    }
    let failing = pr
        .checks
        .iter()
        .filter(|c| c.state == CheckState::Failed)
        .count();
    if failing > 0 {
        said += &format!(
            " · {failing} check{} failing",
            if failing == 1 { "" } else { "s" }
        );
    } else if pr.checks.iter().any(|c| c.state == CheckState::Pending) {
        said += " · checks running";
    } else if !pr.checks.is_empty() {
        said += " · checks passing";
    }
    if pr.conflicting {
        said += " · conflicts with its base";
    }
    said
}

fn stand(
    task: &Task,
    run: Option<&Run>,
    working: Option<Working>,
    behind: Option<String>,
) -> Stand {
    let kind = run.and_then(Run::current).map(|step| &step.kind);
    match working {
        Some(Working::Queued) => Stand::Queued { behind },
        Some(Working::Running) => match kind {
            Some(StepKind::StatusChecks { .. }) => Stand::StatusChecks,
            Some(
                StepKind::Agent { .. }
                | StepKind::Review { .. }
                | StepKind::Command { .. }
                | StepKind::Approval { .. }
                | StepKind::Push
                | StepKind::PullRequest,
            )
            | None => Stand::Running,
        },
        // An approval step's open visit is an approval; anything else that
        // waits on a person is a card.
        Some(Working::Waiting) => match (run, kind) {
            (Some(run), _) if run.awaiting_extend() => Stand::OutOfTime {
                step: step_label(Some(run), None),
                said: out_of_time_said(run),
            },
            (Some(run), Some(StepKind::Approval { .. }))
                if run.visits().last().is_some_and(|v| v.ended_at.is_none()) =>
            {
                Stand::Approval {
                    next: run
                        .template
                        .steps
                        .get(run.step + 1)
                        .map(|step| step.label.clone()),
                }
            }
            _ => Stand::Card,
        },
        None if task.dismissed => Stand::ByPerson,
        None => match task.outcome() {
            None => Stand::Resumable("it was cut off".to_string()),
            Some(Outcome::Done) => Stand::Done,
            Some(Outcome::Stopped(stop)) => match stop {
                Stop::ByPerson | Stop::TakenOver => Stand::ByPerson,
                Stop::LinkLost | Stop::Closed => {
                    Stand::Resumable(stop.said().unwrap_or_default().to_string())
                }
                Stop::TimedOut => Stand::TimedOut(format!(
                    "Timed out at {} after {}, against its timeout of {}",
                    step_label(run, None),
                    worked(run.map_or(0, |run| run.spent_secs)),
                    run.map_or("", |run| run.template.timeout.as_str()),
                )),
            },
            Some(Outcome::Exhausted { step, unanswered }) => Stand::Exhausted {
                said: match (unanswered, step_label(run, Some(&step))) {
                    (true, step) => {
                        format!("{step} finished without an answer, and a retry does it again")
                    }
                    (false, step) => format!("Too many misses at {step}"),
                },
                last: last_why(run),
            },
            Some(Outcome::Failed(why)) => Stand::Failed {
                why,
                kind: run.and_then(Run::failed_on).unwrap_or(Failure::Other),
            },
        },
    }
}

/// How long a run worked, as a timeout is written: *45m*, *1h 30m*.
/// How long `run`, out of time, worked against which timeout.
pub fn out_of_time_said(run: &Run) -> String {
    let spent = worked(run.spent_secs);
    match run.extended_secs {
        0 => format!(
            "It worked {spent} of its {} timeout.",
            run.template.timeout_said()
        ),
        _ => format!("It worked {spent} of the {} it was given.", given_said(run)),
    }
}

/// The working time `run` was given: its timeout as written, or, once
/// extended, the timeout and its extensions together.
pub(crate) fn given_said(run: &Run) -> String {
    match (run.extended_secs, run.template.timeout_limit()) {
        (0, _) | (_, None) => run.template.timeout_said(),
        (extended, Some(limit)) => worked(limit.as_secs() + extended),
    }
}

pub(crate) fn worked(secs: u64) -> String {
    match (secs / 3600, secs % 3600 / 60) {
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

/// The label of step `id` in `run`'s workflow, or of the step it is at.
fn step_label(run: Option<&Run>, id: Option<&str>) -> String {
    let Some(run) = run else {
        return String::new();
    };
    let spec = match id {
        Some(id) => run.template.steps.iter().find(|step| step.id == id),
        None => run.current(),
    };
    spec.map_or_else(|| id.unwrap_or_default().to_string(), |s| s.label.clone())
}

/// What the run's last visit ended on: the last line of what it kept, a
/// failed command's output or an answer. Not why it ended, which is the
/// outcome already said.
fn last_why(run: Option<&Run>) -> Option<String> {
    let output = run?.visits().last()?.output.as_deref()?;
    let line = output
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())?;
    Some(line.to_string())
}

fn pr_step(run: &Run) -> PrStep {
    let Some(step) = run
        .template
        .steps
        .iter()
        .find(|step| step.kind == StepKind::PullRequest)
    else {
        return PrStep::Absent;
    };
    let reached = run.outcome == Some(Outcome::Done)
        || run.visits().iter().any(|visit| visit.step == step.id);
    match reached {
        true => PrStep::Reached,
        false => PrStep::NotYet,
    }
}

/// Something a person can do from an issue's view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    WorkOnIssue,
    /// Start a task on the issue, picking its workflow first.
    StartTask,
    /// Let the issue go from the work that holds it.
    HandOn,
    /// Show the session holding the issue, open in some window.
    OpenWorkingSession,
    /// Open again the conversation holding the issue, open in none.
    ResumeSession,
    /// Call a session's work finished: its result kept, the issue held by
    /// nobody.
    FinishWork,
    Edit,
    OpenSession,
    AnswerInSession,
    Review,
    /// Give a run that ran out of time its timeout again.
    Extend,
    Stop,
    ShowTask,
    Resume,
    Retry,
    /// Retry with what Settings say now, rather than what the last run ran
    /// with.
    RetryCurrent,
    /// Retry from the first step on what the issue reads now, rather than on
    /// the text its task started from.
    RetryWithText,
    /// Remove the worktree and its branch, once its pull request merged:
    /// judged first, and asked in a modal.
    RemoveWorktree,
    CloseIssue,
    ReopenIssue,
    /// Show the board the issue stands on.
    ShowOnBoard,
    /// Press the board's *Start* on it.
    StartOnBoard,
    OpenPullRequest,
    /// Merge what was delivered on its forge, asking first.
    MergePull,
    /// Close its pull request without merging, asking first.
    ClosePull,
    /// Name the pull request of what was delivered, or another in its place.
    LinkPull,
    /// Have the merge of what was delivered close the issue.
    CloseWhenMerged,
    /// Leave the issue open when what was delivered merges.
    KeepWhenMerged,
    OpenBranch,
    Refresh,
}

impl Act {
    /// What its button says.
    pub fn label(self) -> &'static str {
        match self {
            Self::WorkOnIssue => "Work on issue…",
            Self::StartTask => "Start task…",
            Self::HandOn => "Hand on",
            Self::OpenWorkingSession => "Open session",
            Self::ResumeSession => "Resume session",
            Self::FinishWork => "Finish work",
            Self::Edit => "Edit",
            Self::OpenSession => "Open session",
            Self::AnswerInSession => "Open session to answer",
            Self::Review => "Review…",
            Self::Extend => "Extend",
            Self::Stop => "Stop",
            Self::ShowTask => "Show task",
            Self::Resume => "Resume",
            Self::Retry => "Retry…",
            Self::RetryCurrent => "Retry with current settings…",
            Self::RetryWithText => "Retry with current text",
            Self::RemoveWorktree => "Remove worktree…",
            Self::CloseIssue => "Close issue",
            Self::ReopenIssue => "Reopen issue",
            Self::ShowOnBoard => "Show on board",
            Self::StartOnBoard => "Start",
            Self::OpenPullRequest => "Open pull request",
            Self::MergePull => "Merge…",
            Self::ClosePull => "Close pull request…",
            Self::LinkPull => "Link pull request…",
            Self::CloseWhenMerged => "Close issue when merged",
            Self::KeepWhenMerged => "Keep issue open when merged",
            Self::OpenBranch => "Open branch",
            Self::Refresh => "Refresh",
        }
    }
}

/// The pull request of an issue's work, as last read.
#[derive(Debug, Clone, Copy)]
pub enum PrSeen<'a> {
    /// Not read yet.
    Unread,
    /// Read: the one opened from the branch, if there is one.
    Read(Option<&'a PullRequest>),
    /// Read at this time, in seconds past the epoch; the reads since failed,
    /// the newest for this reason.
    Stale(&'a PullRequest, u64, &'a str),
    /// Never read: the last try failed, and why.
    Failed(&'a str),
}

impl<'a> PrSeen<'a> {
    /// What `known` says of a pull request.
    pub fn of(known: Option<&'a crate::issues::pulls::drive::Known>) -> Self {
        let Some(known) = known else {
            return Self::Unread;
        };
        match (&known.last, &known.failed) {
            (Some((pr, _)), None) => Self::Read(Some(pr)),
            (Some((pr, at)), Some(why)) => Self::Stale(pr, *at, why),
            (None, Some(why)) => Self::Failed(why),
            (None, None) if known.none => Self::Read(None),
            (None, None) => Self::Unread,
        }
    }

    /// The pull request as last read, if it was.
    pub fn pull(self) -> Option<&'a PullRequest> {
        match self {
            Self::Read(pr) => pr,
            Self::Stale(pr, ..) => Some(pr),
            Self::Unread | Self::Failed(_) => None,
        }
    }
}

/// What holds an issue, as what to offer on it is decided from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    Free,
    /// A task's run, its task at work (queued, running or waiting) or not.
    Task {
        at_work: bool,
    },
    /// A person's session, and where it stands: none for one that names no conversation to look for.
    Session(Option<Standing>),
}

impl Held {
    /// Why what holds it cannot be let go now, if it cannot: it is at work,
    /// a task or a session alike, and would go on holding nothing. A session
    /// that names no conversation cannot be told, and refuses nothing.
    pub fn at_work(self) -> Option<&'static str> {
        match self {
            Held::Task { at_work } => at_work.then_some(crate::issues::AT_WORK),
            Held::Session(standing) => standing.and_then(Standing::unfinished),
            Held::Free => None,
        }
    }
}

/// What the issue around the work allows.
#[derive(Debug, Clone, Copy)]
pub struct Around<'a> {
    /// The issue is open.
    pub open: bool,
    /// The forge that has it closed, as last read, if one has.
    pub closed_on: Option<&'a str>,
    pub held: Held,
    /// What the issue's row on its board says, while it stands in a column.
    pub board: Option<&'a Line>,
    /// What the work that last ended done on the issue came to.
    pub delivered: Option<Delivered<'a>>,
    /// A person accepted it to run and nothing has taken it since.
    pub queued: bool,
    /// It and its forge disagree, which a person settles.
    pub conflicted: bool,
    pub pr: PrSeen<'a>,
    /// Seconds past the epoch, for how long a step has worked.
    pub now: u64,
    /// The issue reads otherwise than the brief the task holding it works
    /// on.
    pub changed: bool,
}

/// What work that ended done delivered, a task's and a session's alike.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Delivered<'a> {
    /// The number of its pull request, if it has one.
    pub pull: Option<u64>,
    /// Where the session that did it stands; none for a task's.
    pub session: Option<Standing>,
    /// The forge its pull request is on, for work no task names one for.
    pub forge: Option<&'a str>,
    /// Whether the merge is to close the issue; none where that is not
    /// onehand's to do, the issue being its forge's to close.
    pub closes: Option<bool>,
    /// Merged, the issue was still open on its forge at the sync after.
    pub still_open: bool,
    /// What looking for its pull request left for a person.
    pub looked: Option<&'a crate::issues::pulls::Lookup>,
}

impl<'a> Around<'a> {
    /// A task looked at by itself, its pull request read as `pr`: no issue
    /// around it to hold it, close it or wait on a board.
    pub fn alone(pr: PrSeen<'a>, now: u64) -> Self {
        Self {
            open: true,
            closed_on: None,
            held: Held::Free,
            board: None,
            delivered: None,
            queued: false,
            conflicted: false,
            pr,
            now,
            changed: false,
        }
    }
}

/// What a task's own detail says as its way out: what its work waits on
/// and the acts its head does not already offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WayOut {
    pub said: Option<String>,
    /// In the order drawn, the one that fits first.
    pub acts: Vec<Act>,
    /// The act among them that holds the view's one primary.
    pub primary: Option<Act>,
}

/// The way out a task's detail shows for `work`, given its pull request as
/// read: one for a task that ended where a person is needed, and for a done
/// one that opened a pull request, which is where its work ended up. None
/// for a task still at work, for any other done one, and where there is
/// nothing to say and no pull request read to show.
pub fn way_out(work: &Work, pr: PrSeen<'_>, now: u64) -> Option<WayOut> {
    match work.group {
        Group::Ended => {}
        Group::Finished if work.opened_pull_request => {}
        Group::Finished | Group::Running | Group::Queued | Group::Waiting => return None,
    }
    let read = pr.pull().is_some();
    let next = next_action(Some(work), Around::alone(pr, now));
    if next.said.is_none() && !read {
        return None;
    }
    // The detail's head holds the task's own acts; the card adds only what
    // the head has no way to do.
    let acts: Vec<Act> = (next.primary.into_iter().chain(next.secondary))
        .filter(|act| match act {
            Act::RetryCurrent | Act::Refresh => true,
            Act::WorkOnIssue
            | Act::StartTask
            | Act::HandOn
            | Act::OpenWorkingSession
            | Act::ResumeSession
            | Act::FinishWork
            | Act::Edit
            | Act::OpenSession
            | Act::AnswerInSession
            | Act::Review
            | Act::Extend
            | Act::Stop
            | Act::ShowTask
            | Act::Resume
            | Act::Retry
            | Act::RetryWithText
            | Act::RemoveWorktree
            | Act::CloseIssue
            | Act::ReopenIssue
            | Act::ShowOnBoard
            | Act::StartOnBoard
            | Act::OpenPullRequest
            | Act::MergePull
            | Act::ClosePull
            | Act::LinkPull
            | Act::CloseWhenMerged
            | Act::KeepWhenMerged
            | Act::OpenBranch => false,
        })
        .collect();
    let primary = next.primary.filter(|act| acts.contains(act));
    Some(WayOut {
        said: next.said,
        acts,
        primary,
    })
}

#[cfg(test)]
mod tests;
