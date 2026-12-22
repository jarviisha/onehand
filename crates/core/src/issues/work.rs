//! The work done on an issue, worked out from the tasks that name it.
//!
//! A project's issues are drawn by two views; both read the same answer from
//! here, so neither decides which task is the one in hand.

use super::standing::{Live, Standing};
use super::{Hold, Holder};
use crate::project::file::issues_file;
use crate::task::work::{Held, Work};
use crate::task::{Group, PrAsk, Task, Working};
use std::collections::BTreeMap;
use std::path::Path;

/// How many earlier tasks an issue lists; the rest are only counted.
pub const EARLIER_SHOWN: usize = 20;

/// One task's work on an issue.
#[derive(Debug, Clone, PartialEq)]
pub struct Worked {
    pub task: String,
    /// The id of its last run.
    pub run: String,
    /// The title of the brief it works on.
    pub title: String,
    /// The body of the brief it works on, as the brief keeps an issue's.
    pub body: String,
    pub workflow: String,
    pub work: Work,
    pub pull_request: Option<PrAsk>,
    /// The pull request its last run kept when it opened or took one up:
    /// an address to open before the forge has been asked.
    pub kept: Option<crate::workflow::PrOpened>,
    /// When it last moved, in seconds past the epoch.
    pub moved: u64,
}

/// All the work on one issue.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnIssue {
    /// The task holding the issue, when it is among the issue's tasks; none
    /// while a session holds it; otherwise, with no hold or one of a task
    /// not among them, the task last moved.
    pub in_hand: Option<Worked>,
    /// The others, newest first, at most [`EARLIER_SHOWN`].
    pub earlier: Vec<Worked>,
    /// How many more there were than are listed.
    pub earlier_left_out: usize,
}

/// What a list of issues marks on an issue's row about the work on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Its task works it.
    AtWork,
    /// Its task waits for its place before it can work.
    Queued,
    /// Its task waits on a person, or ended where one should look.
    NeedsPerson,
    /// The session holding it, at this standing, needs a person.
    Session(Standing),
}

/// The mark on the row of an issue, `open` or closed: the session's holding
/// it while that one needs a person, else its tasks' (`work`), if any.
pub fn row_mark(open: bool, held: Held, work: Option<&OnIssue>) -> Option<Mark> {
    match held {
        Held::Session(Some(standing)) if open && standing.needs_person() => {
            Some(Mark::Session(standing))
        }
        Held::Free | Held::Task { .. } | Held::Session(_) => work?.mark(open),
    }
}

impl OnIssue {
    /// What holds the issue, from `hold` as its file keeps it: a task's hold
    /// is at work while that task, in hand, is queued, running or waiting,
    /// and a session stands where `live` says.
    pub fn held(&self, hold: Option<&Hold>, live: &Live) -> Held {
        match hold.map(|hold| &hold.by) {
            None => Held::Free,
            Some(by @ (Holder::Starting { .. } | Holder::Session { .. })) => {
                Held::Session(by.standing(live))
            }
            Some(Holder::Task { task, .. }) => Held::Task {
                at_work: (self.in_hand.as_ref())
                    .is_some_and(|worked| &worked.task == task && worked.work.active()),
            },
        }
    }

    /// Whether an issue reading `title` and `body` now reads otherwise than
    /// the brief the task holding it (`hold`) works on: never for a hold of
    /// a session, or of a task not in hand.
    pub fn changed_since_started(&self, hold: Option<&Hold>, title: &str, body: &str) -> bool {
        let Some(Holder::Task { task, .. }) = hold.map(|hold| &hold.by) else {
            return false;
        };
        (self.in_hand.as_ref())
            .filter(|worked| &worked.task == task)
            .is_some_and(|worked| worked.title != title || worked.body != body.trim())
    }

    /// The mark on the row of an issue, `open` or closed, by its work in
    /// hand: none for an issue no task works, for work that is history, and
    /// for a closed issue whose work is over, which its view draws quieter.
    pub fn mark(&self, open: bool) -> Option<Mark> {
        let work = &self.in_hand.as_ref()?.work;
        if !open && !work.active() {
            return None;
        }
        match work.group {
            Group::Running => Some(Mark::AtWork),
            Group::Queued => Some(Mark::Queued),
            Group::Waiting | Group::Ended => Some(Mark::NeedsPerson),
            Group::Finished => None,
        }
    }
}

pub type ByNumber = BTreeMap<u64, OnIssue>;

/// The workflows a task started on an issue may run, of `templates`: those
/// a board would run, on a worktree of their own, so it never takes over a
/// checkout a person works in; the one an issue is worked with by default
/// first, the rest in the order given.
pub fn start_offers<'a>(
    templates: impl IntoIterator<Item = &'a crate::workflow::Template>,
) -> Vec<&'a crate::workflow::Template> {
    let mut offered: Vec<_> = (templates.into_iter())
        .filter(|template| crate::board::usable(Some(template)).is_ok())
        .collect();
    offered.sort_by_key(|template| template.id != crate::control::calls::ISSUE_WORKFLOW);
    offered
}

/// The work on each issue kept in `file`, from the tasks that name one of
/// its project's issues. `working` says what a task is doing, and is asked
/// only of those tasks, since telling it may cost the caller a look at a
/// live run; `held`, what holds issue `n`, if anything.
pub fn of_file<'a>(
    file: &Path,
    tasks: impl Iterator<Item = &'a Task>,
    working: impl Fn(&Task) -> Option<Working>,
    held: impl Fn(u64) -> Option<Holder>,
) -> ByNumber {
    let mut found: BTreeMap<u64, Vec<(&Task, Option<Working>)>> = BTreeMap::new();
    for task in tasks {
        if let Some(issue) = task.issue().filter(|i| issues_file(&i.project) == file) {
            found
                .entry(issue.number)
                .or_default()
                .push((task, working(task)));
        }
    }
    found
        .into_iter()
        .map(|(number, mut tasks)| {
            tasks.sort_by_key(|(task, _)| std::cmp::Reverse(task.recency()));
            // The holder first: a session's hold puts no task in hand.
            let session = match held(number) {
                Some(Holder::Task { task, .. }) => {
                    if let Some(at) = tasks.iter().position(|(t, _)| t.id == task) {
                        tasks[..=at].rotate_right(1);
                    }
                    false
                }
                Some(Holder::Starting { .. } | Holder::Session { .. }) => true,
                None => false,
            };
            let mut worked = tasks.into_iter().map(|(task, working)| Worked {
                task: task.id.clone(),
                run: task.runs.last().map(|r| r.id.clone()).unwrap_or_default(),
                title: task.brief.title.clone(),
                body: task.brief.body.clone(),
                workflow: task
                    .runs
                    .last()
                    .map(|r| r.template.name.clone())
                    .unwrap_or_default(),
                work: Work::of(task, working, None),
                pull_request: task.pull_request_ask(),
                kept: task.runs.last().and_then(|r| r.pull_request.clone()),
                moved: task.recency().0,
            });
            let in_hand = if session { None } else { worked.next() };
            let earlier: Vec<Worked> = worked.collect();
            let earlier_left_out = earlier.len().saturating_sub(EARLIER_SHOWN);
            let earlier = earlier.into_iter().take(EARLIER_SHOWN).collect();
            (
                number,
                OnIssue {
                    in_hand,
                    earlier,
                    earlier_left_out,
                },
            )
        })
        .collect()
}

/// Work on an issue made up for the tests of the views that draw it, which
/// cannot reach a task's runs to put one in a state.
#[cfg(any(test, feature = "test-support"))]
pub mod fixture {
    use super::*;
    use crate::workflow::{Brief, Outcome, PrOpened, Setup, StepKind, StepSpec, Template};
    use std::path::PathBuf;

    fn task(id: &str, kind: StepKind, label: &str, branch: &str, forge: &str) -> Task {
        let mut template = Template::blank("Issue");
        template.steps = vec![StepSpec {
            id: "step".into(),
            label: label.into(),
            limit: None,
            kind,
        }];
        Task::new(
            id.into(),
            template,
            Brief {
                title: format!("task {id}"),
                body: String::new(),
                instructions: None,
                closes: None,
            },
            Setup {
                repo: PathBuf::from("/repo"),
                dir: PathBuf::from("/repo"),
                branch: Some(branch.into()),
                agent: None,
                check: None,
                permissions: None,
                plan: None,
                mode: None,
                forge: Some(forge.into()),
            },
        )
    }

    fn worked(task: &Task, working: Option<Working>) -> Worked {
        Worked {
            task: task.id.clone(),
            run: task.runs[0].id.clone(),
            title: task.brief.title.clone(),
            body: task.brief.body.clone(),
            workflow: task.runs[0].template.name.clone(),
            work: Work::of(task, working, None),
            pull_request: task.pull_request_ask(),
            kept: task.runs[0].pull_request.clone(),
            moved: task.recency().0,
        }
    }

    fn planning(id: &str) -> Task {
        let agent = StepKind::Agent {
            prompt: "do it".into(),
            gates: Vec::new(),
            keep_answer: true,
            permissions: None,
            plan: None,
            mode: None,
            options: Default::default(),
            agent: None,
        };
        task(id, agent, "Plan", "b", "Forge")
    }

    /// A task `id` working at a step called *Plan*.
    pub fn running(id: &str) -> Worked {
        worked(&planning(id), Some(Working::Running))
    }

    /// A task `id` a person stopped at a step called *Plan*.
    pub fn stopped(id: &str) -> Worked {
        let mut task = planning(id);
        task.runs[0].outcome = Some(Outcome::Stopped(crate::workflow::Stop::ByPerson));
        worked(&task, None)
    }

    /// A task `id` that is done, its pull request opened from `branch` on the
    /// forge named `forge`.
    pub fn done(id: &str, branch: &str, forge: &str) -> Worked {
        worked(&done_task(id, branch, forge), None)
    }

    /// The task [`done`] is made from.
    pub fn done_task(id: &str, branch: &str, forge: &str) -> Task {
        let mut task = task(id, StepKind::PullRequest, "Open", branch, forge);
        task.runs[0].outcome = Some(Outcome::Done);
        task.runs[0].pull_request = Some(PrOpened {
            number: 1,
            url: "https://forge/kept/1".into(),
        });
        task
    }

    /// `task` working issue `issue`, its brief closing `closes` on its
    /// forge when there is one.
    pub fn on_issue(mut task: Task, issue: crate::task::IssueRef, closes: Option<&str>) -> Task {
        task.issue = Some(issue);
        task.brief.closes = closes.map(str::to_string);
        task
    }
}

#[cfg(test)]
mod tests;
