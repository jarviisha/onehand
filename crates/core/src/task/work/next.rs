//! The next action on an issue's work: what it waits on, the one thing to
//! press and the others, decided from the work in hand and the issue around
//! it.

use super::{Act, Around, Held, PrSeen, Stand, Work};
use crate::connector::PrState;
use crate::issues::standing::Standing;
use crate::workflow::Failure;

/// What an issue waits on, and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    /// The one sentence; `None` when there is nothing to say.
    pub said: Option<String>,
    pub primary: Option<Act>,
    /// In the order drawn, after the primary one.
    pub secondary: Vec<Act>,
    /// The work is over and the issue closed: drawn quieter.
    pub muted: bool,
    /// The issue is closed while its work is still active, which is said.
    pub still_active: bool,
    /// The acts offered that refuse, and why.
    refusals: Vec<(Act, &'static str)>,
}

impl Next {
    /// Why `act`, offered, refuses a press; `None` when it goes.
    pub fn refused(&self, act: Act) -> Option<&'static str> {
        (self.refusals.iter().find(|(a, _)| *a == act)).map(|(_, why)| *why)
    }
}

/// What `work` waits on, given what is around it: the sentence, the one
/// primary action and the others, in their fixed order. `None` for an
/// issue, which no task works: a session on it, and what is done to the
/// issue itself.
///
/// What holds the issue decides the rest. Free and open, *Work on issue…* and
/// *Start task…* are offered, after a task's own acts, its primary staying
/// the primary. Held, neither is, since either would be refused; *Hand on*
/// is, refusing while the holder is at work, a task's with *Stop* at hand. Held
/// by a session, where that session stands is said, with the way to it and
/// *Finish work*, which refuses while it works.
///
/// **The issue's state never hides what an active run needs.**
pub fn next_action(work: Option<&Work>, around: Around<'_>) -> Next {
    let mut next = match (around.held, work) {
        (Held::Session(standing), _) => by_session(standing, around.open),
        // A closed issue is not worked; marking its state opens it again.
        (Held::Free, None) if around.open => row(None, None, &[Act::WorkOnIssue]),
        (Held::Free | Held::Task { .. }, None) => row(None, None, &[]),
        (Held::Free | Held::Task { .. }, Some(work)) => with_work(work, around),
    };
    // The issue reads otherwise than the text its holding task started
    // from: once that task is not at work, it is retried on what it reads.
    if around.open && around.changed && around.held == (Held::Task { at_work: false }) {
        next.secondary.insert(0, Act::RetryWithText);
    }
    let startable =
        around.open && around.held == Held::Free && work.is_none_or(|work| !work.active());
    if startable {
        next.secondary.push(Act::StartTask);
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
    (next.refusals).extend(around.held.at_work().map(|why| (Act::HandOn, why)));
    next.secondary.push(Act::Edit);
    next
}

/// What an issue a session holds says and offers, by where that session
/// stands. One on its way has nothing to show or finish yet, and one that
/// names no conversation nothing to open.
fn by_session(standing: Option<Standing>, open: bool) -> Next {
    let Some(standing) = standing else {
        return row(Some("A session holds it".into()), None, &[]);
    };
    let way = match standing {
        Standing::Starting => None,
        Standing::Failed | Standing::Waiting | Standing::Working | Standing::Stopped => {
            Some(Act::OpenWorkingSession)
        }
        Standing::Closed => Some(Act::ResumeSession),
    };
    let mut next = row(Some(standing.said().into()), None, way.as_slice());
    if open && way.is_some() {
        next.secondary.push(Act::FinishWork);
        (next.refusals).extend(standing.unfinished().map(|why| (Act::FinishWork, why)));
    }
    next
}

/// What the work in hand asks, on an issue no session holds.
fn with_work(work: &Work, around: Around<'_>) -> Next {
    let mut next = by_stand(work, around);
    // However the run ended, its pull request merged while the issue is *In
    // review* leaves closing the issue, a person's to do, as what comes next.
    let merged = matches!(around.pr, PrSeen::Read(Some(pr)) if pr.state == PrState::Merged);
    if around.open && around.in_review && merged && !work.active() {
        next.secondary.splice(0..0, next.primary.take());
        next.primary = Some(Act::MarkDone);
    }
    if !around.open {
        if work.active() {
            next.still_active = true;
        } else {
            next.primary = None;
            next.secondary = vec![Act::ShowTask];
            next.muted = true;
            // Closing it was what the row asked for.
            if work.stand == Stand::Done && work.forge.is_none() {
                next.said = Some("Look at the branch".into());
            }
        }
    }
    // Never a second agent beside a task at work.
    if !work.active() && around.held == Held::Free {
        next.secondary.push(Act::WorkOnIssue);
    }
    next
}

fn row(said: Option<String>, primary: Option<Act>, secondary: &[Act]) -> Next {
    Next {
        said,
        primary,
        secondary: secondary.to_vec(),
        muted: false,
        still_active: false,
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
        Stand::Done => done(work, around.pr),
    }
}

/// A done run: where its work ended up, which on a forge is its pull
/// request.
fn done(work: &Work, pr: PrSeen<'_>) -> Next {
    let Some(forge) = &work.forge else {
        return row(
            Some("Look at the branch; close the issue when satisfied".into()),
            None,
            &[Act::ShowTask],
        );
    };
    // No pull request step, or no branch to have opened one from: the
    // branch, or the work itself, is the result.
    if !work.has_pull_request() {
        return row(
            Some("The branch is the result".into()),
            Some(Act::OpenBranch),
            &[Act::ShowTask],
        );
    }
    match pr {
        // Its state is not claimed before it is read.
        PrSeen::Unread => match work.opened {
            Some(number) => row(
                Some(format!("Pull request #{number} opened")),
                Some(Act::OpenPullRequest),
                &[Act::ShowTask],
            ),
            None => row(
                Some("Reading the pull request…".into()),
                None,
                &[Act::ShowTask],
            ),
        },
        PrSeen::Failed(why) => row(
            Some(format!("The pull request could not be read: {why}")),
            Some(Act::Refresh),
            &[Act::ShowTask],
        ),
        PrSeen::Read(None) => row(
            Some(format!("No pull request on {forge} for the branch")),
            Some(Act::OpenBranch),
            &[Act::ShowTask],
        ),
        PrSeen::Read(Some(pr)) => match pr.state {
            PrState::Open => row(
                Some(format!("Review it on {forge}")),
                Some(Act::OpenPullRequest),
                &[],
            ),
            PrState::Merged if work.removal_offered(Some(pr)) => {
                row(None, None, &[Act::RemoveWorktree])
            }
            PrState::Merged => row(None, None, &[]),
            PrState::Closed => row(
                Some(
                    "The pull request was closed unmerged: reopen the pull request, not the issue"
                        .into(),
                ),
                Some(Act::OpenPullRequest),
                &[Act::ShowTask],
            ),
        },
    }
}
