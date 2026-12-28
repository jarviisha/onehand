//! What an issue's work reads as: the one line that says where it stands,
//! the one thing to press and the others, the mark a row carries and the
//! filters it is found under. Decided here from the work, the board's row and
//! the issue around them, so a list, a detail, a board and a tool never each
//! work it out.

use super::{Act, Around, Delivered, Held, PrSeen, Stand, Work};
use crate::board::line::Line;
use crate::connector::{PrState, PullRequest};
use crate::issues::pulls::Lookup;
use crate::issues::standing::Standing;
use crate::task::Group;
use crate::workflow::Failure;

/// What a list of issues marks on an issue's row about the work on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Its task works it.
    AtWork,
    /// Its task waits for its place before it can work.
    Queued,
    /// It waits on a person: its task does, or ended where one should look,
    /// or its board does.
    NeedsPerson,
    /// The session holding it, at this standing, needs a person.
    Session(Standing),
}

/// What open issues are narrowed to by the work on them. Each is in exactly
/// one of the first four; the last two cut across those.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkFilter {
    NotQueued,
    /// Its task waits for its place, or its board is to start it.
    WaitingToStart,
    /// Work holds it, running or at rest.
    AtWork,
    /// Free, with something delivered.
    Delivered,
    NeedsYou,
    /// The work holding it ended unfinished, not by a person's Stop.
    Failed,
}

impl WorkFilter {
    /// Every filter, in the order offered.
    pub const ALL: [WorkFilter; 6] = [
        WorkFilter::NotQueued,
        WorkFilter::WaitingToStart,
        WorkFilter::AtWork,
        WorkFilter::Delivered,
        WorkFilter::NeedsYou,
        WorkFilter::Failed,
    ];

    pub fn words(self) -> &'static str {
        match self {
            WorkFilter::NotQueued => "Not queued",
            WorkFilter::WaitingToStart => "Waiting to start",
            WorkFilter::AtWork => "At work",
            WorkFilter::Delivered => "Delivered",
            WorkFilter::NeedsYou => "Needs you",
            WorkFilter::Failed => "Failed",
        }
    }
}

/// What an issue waits on, and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    /// The one sentence; `None` when there is nothing to say.
    pub said: Option<String>,
    pub primary: Option<Act>,
    /// In the order drawn, after the primary one.
    pub secondary: Vec<Act>,
    pub mark: Option<Mark>,
    /// Which of the four that part the open issues it is in.
    at: WorkFilter,
    /// The line asks for a person, or its forge and it disagree.
    needs_you: bool,
    failed: bool,
    /// The acts offered that refuse, and why.
    refusals: Vec<(Act, &'static str)>,
}

impl Next {
    /// Why `act`, offered, refuses a press; `None` when it goes.
    pub fn refused(&self, act: Act) -> Option<&'static str> {
        (self.refusals.iter().find(|(a, _)| *a == act)).map(|(_, why)| *why)
    }

    /// Whether an open issue reading so is found under `filter`.
    pub fn passes(&self, filter: WorkFilter) -> bool {
        match filter {
            WorkFilter::NotQueued
            | WorkFilter::WaitingToStart
            | WorkFilter::AtWork
            | WorkFilter::Delivered => self.at == filter,
            WorkFilter::NeedsYou => self.needs_you,
            WorkFilter::Failed => self.failed,
        }
    }

    /// Whether the line itself asks for a person, which its ink says.
    pub fn asks(&self) -> bool {
        match self.mark {
            Some(Mark::NeedsPerson | Mark::Session(_)) => true,
            Some(Mark::AtWork | Mark::Queued) | None => false,
        }
    }

    fn marked(mut self, mark: Option<Mark>) -> Self {
        self.mark = mark;
        self
    }

    fn at(mut self, at: WorkFilter) -> Self {
        self.at = at;
        self
    }
}

/// What an issue reads as, `work` being the task that holds it or whose
/// result it stands on, given what is around it. The first that fits is the
/// line:
///
/// 1. closed, its work still going, which someone may need to stop;
/// 2. closed: settled, so nothing;
/// 3. held: the holder is what is happening, whatever came before;
/// 4. free, its board to start it: a start is what comes next;
/// 5. free, with something delivered;
/// 6. on its board, not accepted to run;
/// 7. nothing.
///
/// So work that is over speaks only while it holds the issue or is what was
/// last delivered, and an old failure never covers newer work.
///
/// Free and open, *Work on issue…* and *Start task…* are offered after what
/// the line asks. Held, neither is, since either would be refused; *Hand on*
/// is, refusing while the holder is at work, a task's with *Stop* at hand. So
/// does *Close issue*, which lets the hold go too. **The issue being closed
/// never hides what an active run needs.**
pub fn next_action(work: Option<&Work>, around: Around<'_>) -> Next {
    let mut next = match around.held {
        Held::Session(standing) => by_session(standing, around.open, around.closed_on),
        Held::Task { .. } => match work {
            Some(work) => by_task(work, around),
            None => row(None, None, &[]).at(WorkFilter::AtWork),
        },
        Held::Free => match work.filter(|_| !around.open) {
            Some(work) => by_task(work, around),
            None => free(work, around),
        },
    };
    // What was delivered stands while newer work is on its way or could not
    // start: its pull request stays at hand under that work's own line.
    let coming = around.held != Held::Free || next.at == WorkFilter::WaitingToStart;
    let kept = coming && around.open && around.delivered.is_some_and(|done| done.pull.is_some());
    let offered = |act| next.primary == Some(act) || next.secondary.contains(&act);
    if kept && !offered(Act::OpenPullRequest) {
        next.secondary.push(Act::OpenPullRequest);
    }
    // The issue reads otherwise than the text its holding task started
    // from: once that task is not at work, it is retried on what it reads.
    if around.open && around.changed && around.held == (Held::Task { at_work: false }) {
        next.secondary.insert(0, Act::RetryWithText);
    }
    // Never a second agent beside a task at work.
    if around.open && around.held == Held::Free && work.is_none_or(|work| !work.active()) {
        next.secondary.extend([Act::WorkOnIssue, Act::StartTask]);
    }
    match around.held {
        Held::Free => {}
        Held::Task { at_work } => {
            let offered = next.primary == Some(Act::Stop) || next.secondary.contains(&Act::Stop);
            if at_work && !offered {
                next.secondary.push(Act::Stop);
            }
            next.secondary.push(Act::HandOn);
        }
        Held::Session(_) => next.secondary.push(Act::HandOn),
    }
    next.secondary.push(Act::Edit);
    let turn = match around.open {
        true => Act::CloseIssue,
        false => Act::ReopenIssue,
    };
    if next.primary != Some(turn) {
        next.secondary.push(turn);
    }
    if let Some(why) = around.held.at_work() {
        next.refusals.extend([(Act::HandOn, why), (turn, why)]);
    }
    next.needs_you = next.asks() || around.conflicted;
    next
}

/// What an issue a session holds says and offers, by where that session
/// stands. One on its way has nothing to show or finish yet, and one that
/// names no conversation nothing to open.
fn by_session(standing: Option<Standing>, open: bool, closed_on: Option<&str>) -> Next {
    let at = WorkFilter::AtWork;
    let Some(standing) = standing else {
        return row(open.then(|| "A session holds it".into()), None, &[]).at(at);
    };
    let way = match standing {
        Standing::Starting => None,
        Standing::Failed | Standing::Waiting | Standing::Working | Standing::Stopped => {
            Some(Act::OpenWorkingSession)
        }
        Standing::Closed => Some(Act::ResumeSession),
    };
    let said = match (open, standing.unfinished()) {
        (true, _) => Some(standing.said().to_string()),
        (false, Some(_)) => Some(still_active(closed_on)),
        (false, None) => None,
    };
    let asks = standing.needs_person() && said.is_some();
    let mut next =
        (row(said, None, way.as_slice()).at(at)).marked(asks.then_some(Mark::Session(standing)));
    next.failed = open && standing == Standing::Failed;
    if open && way.is_some() {
        next.secondary.push(Act::FinishWork);
        (next.refusals).extend(standing.unfinished().map(|why| (Act::FinishWork, why)));
    }
    next
}

/// What a closed issue says while its work goes on, `on` the forge that has
/// it closed, if one does.
fn still_active(on: Option<&str>) -> String {
    let on = on.map_or_else(String::new, |forge| format!(" on {forge}"));
    format!("Closed{on}, its work still runs")
}

/// What the task holding the issue asks.
fn by_task(work: &Work, around: Around<'_>) -> Next {
    if !around.open && !work.active() {
        return row(None, None, &[Act::ShowTask]);
    }
    let mut next = match work.stand {
        // Halted by a person, who says what comes next: nothing asks.
        Stand::ByPerson => {
            let step = work.step.as_ref().map(|step| step.label.as_str());
            let said = match step.filter(|label| !label.is_empty()) {
                Some(step) => format!("You stopped it at {step}"),
                None => "You stopped it".into(),
            };
            row(Some(said), None, &[Act::Retry, Act::ShowTask])
        }
        Stand::Running
        | Stand::StatusChecks
        | Stand::Queued { .. }
        | Stand::Approval { .. }
        | Stand::Card
        | Stand::OutOfTime { .. }
        | Stand::Resumable(_)
        | Stand::Exhausted { .. }
        | Stand::TimedOut(_)
        | Stand::Failed { .. }
        | Stand::Done => by_stand(work, around),
    };
    let (mark, at) = match work.group {
        Group::Running => (Some(Mark::AtWork), WorkFilter::AtWork),
        Group::Queued => (Some(Mark::Queued), WorkFilter::WaitingToStart),
        Group::Waiting | Group::Ended => (Some(Mark::NeedsPerson), WorkFilter::AtWork),
        Group::Finished => (None, WorkFilter::AtWork),
    };
    next.failed = work.group == Group::Ended;
    if !around.open {
        next.said = Some(still_active(around.closed_on));
    }
    // However the run ended, its pull request merged: closing the issue, a
    // person's to do, is what comes next.
    let merged = (around.pr.pull()).is_some_and(|pr| pr.state == PrState::Merged);
    if merged && !work.active() && next.primary != Some(Act::CloseIssue) {
        next.secondary.splice(0..0, next.primary.take());
        next.primary = Some(Act::CloseIssue);
    }
    next.marked(mark).at(at)
}

/// What an open issue nothing holds reads as.
fn free(work: Option<&Work>, around: Around<'_>) -> Next {
    // Closed, it waits on no board.
    let board = around.board.filter(|_| around.open);
    if let Some(next) = board.and_then(waiting) {
        return next;
    }
    // Accepted, with no work begun on it yet: the next column is full.
    let coming = around.queued || around.delivered.is_none();
    if let Some(line @ Line::WaitingForRoom(_)) = board.filter(|_| coming) {
        return row(Some(line.words()), Some(Act::ShowOnBoard), &[]).at(WorkFilter::WaitingToStart);
    }
    if let Some(done) = around.delivered {
        let mut next = delivered(work, done, around.pr, around.now);
        next.secondary.extend(on_result(done, around.pr));
        return next.at(WorkFilter::Delivered);
    }
    match (board, work) {
        (Some(line @ Line::NotAccepted(_)), _) => {
            row(Some(line.words()), None, &[Act::ShowOnBoard]).marked(Some(Mark::NeedsPerson))
        }
        (_, Some(work)) => by_stand(work, around),
        (_, None) => row(None, None, &[]),
    }
}

/// What an issue waiting on its board to start reads as; none where the
/// board's row waits on no start.
fn waiting(line: &Line) -> Option<Next> {
    let (primary, others, asks): (Act, &[Act], bool) = match line {
        Line::WaitingForTeam | Line::Starting => (Act::ShowOnBoard, &[], false),
        Line::WaitingForStart | Line::DidNotStart => (Act::StartOnBoard, &[Act::ShowOnBoard], true),
        Line::CannotStart(_) => (Act::ShowOnBoard, &[], true),
        Line::Since(_)
        | Line::Task
        | Line::DoneHere
        | Line::WaitingForRoom(_)
        | Line::NotAccepted(_) => return None,
    };
    let next = row(Some(line.words()), Some(primary), others).at(WorkFilter::WaitingToStart);
    Some(next.marked(asks.then_some(Mark::NeedsPerson)))
}

fn row(said: Option<String>, primary: Option<Act>, secondary: &[Act]) -> Next {
    Next {
        said,
        primary,
        secondary: secondary.to_vec(),
        mark: None,
        at: WorkFilter::NotQueued,
        needs_you: false,
        failed: false,
        refusals: Vec::new(),
    }
}

fn by_stand(work: &Work, around: Around<'_>) -> Next {
    let step = work
        .step
        .as_ref()
        .map(|step| step.label.as_str())
        .unwrap_or("");
    match &work.stand {
        Stand::Running if work.waits_for.is_some() => {
            row(work.waits_for.clone(), None, &[Act::OpenSession, Act::Stop])
        }
        Stand::Running => {
            let mut said = format!("Working on {step}");
            if let Some(since) = work.since {
                said.push_str(&format!(", started {}", crate::rel_time(around.now, since)));
            }
            row(Some(said), None, &[Act::OpenSession, Act::Stop])
        }
        Stand::StatusChecks => row(
            Some("Waiting for the forge's checks, not for you".into()),
            None,
            &[Act::OpenPullRequest, Act::Stop],
        ),
        Stand::Queued { behind } => row(
            Some(match behind {
                Some(title) => format!("Waiting for its place, held by \u{201c}{title}\u{201d}"),
                None => "Waiting for its place".into(),
            }),
            None,
            &[Act::ShowTask],
        ),
        Stand::Approval { next } => row(
            Some(match next {
                Some(next) => format!("Approving starts {next}"),
                None => "Approving ends the run".into(),
            }),
            Some(Act::Review),
            &[Act::OpenSession],
        ),
        Stand::OutOfTime { step, .. } => row(
            Some(format!("Out of time at {step}")),
            Some(Act::Extend),
            &[Act::OpenSession],
        ),
        Stand::Card => row(
            Some(match &work.card {
                Some(card) => card.said(),
                None => "The agent asks something in its session".into(),
            }),
            Some(Act::AnswerInSession),
            &[Act::Stop],
        ),
        Stand::Resumable(why) => row(
            Some(format!("It can go on where it was, with its marks: {why}")),
            Some(Act::Resume),
            &[Act::Retry],
        ),
        Stand::Exhausted { said, last } => row(
            Some(match last {
                Some(last) => format!("{said}: {last}"),
                None => said.clone(),
            }),
            Some(Act::Retry),
            &[Act::ShowTask],
        ),
        Stand::TimedOut(said) => {
            // Retry keeps the timeout; a changed one is the other way out.
            let others: &[Act] = match work.timeout_moved {
                true => &[Act::RetryCurrent, Act::ShowTask],
                false => &[Act::ShowTask],
            };
            row(Some(said.clone()), Some(Act::Retry), others)
        }
        Stand::Failed {
            why,
            kind: Failure::Configuration,
        } => row(
            Some(why.clone()),
            Some(Act::RetryCurrent),
            &[Act::Retry, Act::ShowTask],
        ),
        Stand::Failed {
            why,
            kind: Failure::Forge | Failure::Other,
        } => row(Some(why.clone()), Some(Act::Retry), &[Act::ShowTask]),
        Stand::ByPerson => row(None, None, &[]),
        Stand::Done => {
            let task = Delivered {
                pull: work.opened,
                ..Delivered::default()
            };
            delivered(Some(work), task, around.pr, around.now)
        }
    }
}

/// Work that ended done, a task's or a session's in the same words: where
/// what it delivered stands, which on a forge is its pull request. `work` is
/// the task's, when a task did it.
fn delivered(work: Option<&Work>, done: Delivered<'_>, pr: PrSeen<'_>, now: u64) -> Next {
    let back = match (done.session, work) {
        (Some(Standing::Closed), _) => Some(Act::ResumeSession),
        (
            Some(
                Standing::Starting
                | Standing::Failed
                | Standing::Waiting
                | Standing::Working
                | Standing::Stopped,
            ),
            _,
        ) => Some(Act::OpenWorkingSession),
        (None, Some(_)) => Some(Act::ShowTask),
        (None, None) => None,
    };
    let back = back.as_slice();
    let on = (work.and_then(|work| work.forge.as_deref()).or(done.forge))
        .map(|forge| format!(" on {forge}"))
        .unwrap_or_default();
    // One that opens none is not waited on a forge for.
    let none = done.pull.is_none() && !work.is_some_and(Work::has_pull_request);
    let pr = if none { PrSeen::Unread } else { pr };
    match (pr, done.pull) {
        (PrSeen::Failed(why), _) => row(
            Some(format!("The pull request could not be read: {why}")),
            Some(Act::Refresh),
            back,
        ),
        // What was last read stands, and says when: nothing is concluded from
        // a read that failed.
        (PrSeen::Stale(pr, at, why), _) => {
            let mut next = delivered(work, done, PrSeen::Read(Some(pr)), now);
            let since = crate::rel_time(now, at);
            next.said = next
                .said
                .map(|said| format!("{said}, as of {since}: {why}"));
            next.secondary
                .splice(0..0, next.primary.replace(Act::Refresh));
            next
        }
        // Its state is not claimed before it is read.
        (PrSeen::Unread | PrSeen::Read(None), Some(number)) => row(
            Some(format!("Pull request #{number} opened")),
            Some(Act::OpenPullRequest),
            back,
        ),
        // Opened, and not read back when it was: its number is not known.
        (PrSeen::Unread, None) if work.is_some_and(|work| work.opened_pull_request) => {
            row(Some("Pull request opened, not read yet".into()), None, back)
        }
        (PrSeen::Unread | PrSeen::Read(None), None) if !offered(done).is_empty() => {
            let said = match offered(done) {
                [one] => format!("Finished: is #{} its pull request?", one.number),
                fit => format!("Finished: {} pull requests fit", fit.len()),
            };
            row(Some(said), Some(Act::LinkPull), back)
        }
        (PrSeen::Unread | PrSeen::Read(None), None) => {
            let said = Some(match done.looked {
                Some(Lookup::Failed(why)) => {
                    format!("Finished, looking for its pull request failed: {why}")
                }
                Some(Lookup::None | Lookup::One(_) | Lookup::Offered(_)) | None => {
                    "Finished, no pull request".into()
                }
            });
            let branch = work.is_some_and(|work| work.forge.is_some() && work.branch.is_some());
            match (branch, done.session) {
                (true, None) => row(said, Some(Act::OpenBranch), back),
                (_, Some(_)) => row(said, back.first().copied(), &[]),
                (false, None) => row(said, None, back),
            }
        }
        (PrSeen::Read(Some(pr)), _) => {
            let number = pr.number;
            match pr.state {
                PrState::Open => {
                    let draft = if pr.draft { ", a draft" } else { "" };
                    let does = if pr.mergeable() { "Merge" } else { "Review" };
                    let said = format!("{does} #{number}{on}{draft}");
                    let mut next = row(Some(said), Some(Act::OpenPullRequest), back);
                    next.secondary
                        .splice(0..0, [Act::MergePull, Act::ClosePull]);
                    next
                }
                PrState::Merged => {
                    let still = match done.still_open {
                        true => format!(", still open{on}"),
                        false => String::new(),
                    };
                    let said = Some(format!("#{number} merged{still}"));
                    let mut next = row(said, Some(Act::CloseIssue), back);
                    if work.is_some_and(|work| work.removal_offered(Some(pr))) {
                        next.secondary.insert(0, Act::RemoveWorktree);
                    }
                    next
                }
                PrState::Closed => row(
                    Some(format!("#{number} was closed without merging")),
                    Some(Act::OpenPullRequest),
                    back,
                ),
            }
        }
    }
}

/// The pull requests that may be what `done` delivered, for a person to
/// confirm or pick from.
fn offered(done: Delivered<'_>) -> &[PullRequest] {
    match done.looked.filter(|_| done.pull.is_none()) {
        Some(Lookup::Offered(found)) => found,
        Some(Lookup::None | Lookup::One(_) | Lookup::Failed(_)) | None => &[],
    }
}

/// What a person may change of the result an issue stands on: the pull
/// request it names and, of one not merged yet, whether its merge closes the
/// issue, where that is onehand's to do.
fn on_result(done: Delivered<'_>, pr: PrSeen<'_>) -> Vec<Act> {
    let merged = pr.pull().is_some_and(|pr| pr.state == PrState::Merged);
    let closes = done.closes.filter(|_| done.pull.is_some() && !merged);
    let link = offered(done).is_empty().then_some(Act::LinkPull);
    (link.into_iter())
        .chain(closes.map(|on| match on {
            true => Act::KeepWhenMerged,
            false => Act::CloseWhenMerged,
        }))
        .collect()
}
