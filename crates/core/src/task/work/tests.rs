use super::*;
use crate::workflow::{Brief, Place, Setup, StepSpec, Template, Transition, Visit};
use std::path::PathBuf;

pub(super) fn step(id: &str, kind: StepKind) -> StepSpec {
    StepSpec {
        limit: None,
        id: id.into(),
        label: {
            let mut label = id.to_string();
            label[..1].make_ascii_uppercase();
            label
        },
        kind,
    }
}

pub(super) fn agent() -> StepKind {
    StepKind::Agent {
        prompt: "do it".into(),
        gates: Vec::new(),
        keep_answer: true,
        permissions: None,
        plan: None,
        mode: None,
        options: std::collections::BTreeMap::new(),
        agent: None,
    }
}

/// Plan, approve, implement, verify, push, a pull request, its checks.
pub(super) fn forge_flow() -> Template {
    let mut template = Template::blank("Issue");
    template.steps = vec![
        step("plan", agent()),
        step("approve", StepKind::Approval { of: "plan".into() }),
        step("implement", agent()),
        step(
            "verify",
            StepKind::Command {
                command: Some("make test".into()),
                on_fail: "implement".into(),
                timeout: None,
            },
        ),
        step("push", StepKind::Push),
        step("pr", StepKind::PullRequest),
        step(
            "checks",
            StepKind::StatusChecks {
                on_fail: "implement".into(),
                wait: "1h".into(),
            },
        ),
    ];
    template
}

/// Implement and verify, the branch being the result.
pub(super) fn branch_flow() -> Template {
    let mut template = forge_flow();
    template.steps.truncate(4);
    template
}

pub(super) fn task(id: &str, template: Template, forge: Option<&str>) -> Task {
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
            dir: PathBuf::from("/repo-wt"),
            branch: Some("onehand/local-1".into()),
            agent: None,
            check: None,
            permissions: None,
            plan: None,
            mode: None,
            forge: forge.map(str::to_string),
            into: None,
        },
    )
}

/// `task`'s run moved to step `at`, with an open visit there begun at `since`.
pub(super) fn at(mut task: Task, at: usize, since: u64) -> Task {
    let run = task.runs.last_mut().unwrap();
    let id = run.template.steps[at].id.clone();
    run.step = at;
    run.visits.push(Visit {
        id: run.visits.len() as u32 + 1,
        step: id.clone(),
        started_at: since,
        ended_at: None,
        start: None,
        end: None,
        output: None,
        why: None,
        command: None,
        ran_with: None,
    });
    run.history.push(Transition {
        at: since,
        from: String::new(),
        to: id,
        why: String::new(),
    });
    task
}

pub(super) fn ended(mut task: Task, outcome: Outcome, why: Option<&str>) -> Task {
    let run = task.runs.last_mut().unwrap();
    if let Some(visit) = run.visits.last_mut() {
        visit.ended_at = Some(visit.started_at + 1);
        visit.why = why.map(str::to_string);
    }
    run.outcome = Some(outcome);
    task
}

fn open() -> Around<'static> {
    Around::alone(PrSeen::Unread, 1_000)
}

fn closed() -> Around<'static> {
    Around {
        open: false,
        ..open()
    }
}

pub(super) fn pr(state: PrState, draft: bool) -> PullRequest {
    PullRequest {
        title: String::new(),
        url: "https://forge/pr/7".into(),
        number: 7,
        state,
        draft,
        approved: false,
        head: "abc".into(),
        conflicting: false,
        checks: Vec::new(),
    }
}

fn next_of(task: &Task, working: Option<Working>, around: Around<'_>) -> Next {
    next_action(Some(&Work::of(task, working, None)), around)
}

/// What `next` offers, but for its last: closing the issue, or opening it
/// again, which is always there and has a test of its own.
fn acts(next: &Next) -> (Option<Act>, Vec<Act>) {
    let mut others = next.secondary.clone();
    if matches!(others.last(), Some(Act::CloseIssue | Act::ReopenIssue)) {
        others.pop();
    }
    (next.primary, others)
}

#[test]
fn a_closed_issue_with_no_run_offers_no_start() {
    let next = next_action(None, closed());
    assert_eq!(acts(&next), (None, vec![Act::Edit]));
}

#[test]
fn running_says_the_step_and_how_long_and_needs_nobody() {
    let task = at(task("1", forge_flow(), Some("GitHub")), 2, 880);
    let work = Work::of(&task, Some(Working::Running), None);
    assert_eq!(
        work.step,
        Some(StepAt {
            label: "Implement".into(),
            at: 3,
            of: 7
        })
    );
    let next = next_action(Some(&work), open());
    assert_eq!(
        next.said.as_deref(),
        Some("Working on Implement, started 2m ago")
    );
    assert_eq!(
        acts(&next),
        (None, vec![Act::OpenSession, Act::Stop, Act::Edit])
    );
}

#[test]
fn waiting_on_status_checks_waits_on_the_forge_not_on_a_person() {
    let task = at(task("1", forge_flow(), Some("GitHub")), 6, 900);
    let next = next_of(&task, Some(Working::Running), open());
    assert_eq!(
        next.said.as_deref(),
        Some("Waiting for the forge's checks, not for you")
    );
    assert_eq!(
        acts(&next),
        (None, vec![Act::OpenPullRequest, Act::Stop, Act::Edit])
    );
}

#[test]
fn queued_names_the_task_holding_its_place() {
    let task = task("1", forge_flow(), None);
    let work = Work::of(&task, Some(Working::Queued), Some("Fix login".into()));
    let next = next_action(Some(&work), open());
    assert_eq!(
        next.said.as_deref(),
        Some("Waiting for its place, held by \u{201c}Fix login\u{201d}")
    );
    assert_eq!(acts(&next), (None, vec![Act::ShowTask, Act::Edit]));
}

#[test]
fn an_approval_is_reviewed_and_says_what_approving_starts() {
    let task = at(task("1", forge_flow(), None), 1, 900);
    let work = Work::of(&task, Some(Working::Waiting), None);
    let next = next_action(Some(&work), open());
    assert_eq!(next.said.as_deref(), Some("Approving starts Implement"));
    assert_eq!(
        acts(&next),
        (Some(Act::Review), vec![Act::OpenSession, Act::Edit])
    );
}

#[test]
fn a_card_is_answered_in_the_session() {
    let task = at(task("1", forge_flow(), None), 2, 900);
    let mut work = Work::of(&task, Some(Working::Waiting), None);
    let next = next_action(Some(&work), open());
    assert_eq!(
        acts(&next),
        (Some(Act::AnswerInSession), vec![Act::Stop, Act::Edit])
    );
    assert_eq!(
        next.said.as_deref(),
        Some("The agent asks something in its session")
    );
    // Told what the card is about, it says so.
    work.card = Some(crate::chat::CardAbout::Asks("Which database?".into()));
    let next = next_action(Some(&work), open());
    assert_eq!(next.said.as_deref(), Some("Asks: Which database?"));
}

#[test]
fn a_run_its_agent_or_a_restart_cut_off_resumes() {
    for task in [
        ended(
            at(task("1", forge_flow(), None), 2, 900),
            Outcome::Stopped(Stop::LinkLost),
            None,
        ),
        ended(
            at(task("1", forge_flow(), None), 2, 900),
            Outcome::Stopped(Stop::Closed),
            None,
        ),
        // Cut off: no outcome, nothing driving it.
        at(task("1", forge_flow(), None), 2, 900),
    ] {
        let next = next_of(&task, None, open());
        assert_eq!(
            acts(&next),
            (
                Some(Act::Resume),
                vec![Act::Retry, Act::WorkOnIssue, Act::StartTask, Act::Edit]
            )
        );
    }
}

#[test]
fn an_exhausted_or_timed_out_run_says_where_and_what_its_last_visit_ended_on() {
    let mut task = ended(
        at(task("1", forge_flow(), None), 3, 900),
        Outcome::Exhausted {
            step: "verify".into(),
            unanswered: false,
        },
        Some("Workflow stopped: too many misses at the Verify step"),
    );
    // What the visit kept, not why it ended, which the outcome says already.
    task.runs
        .last_mut()
        .unwrap()
        .visits
        .last_mut()
        .unwrap()
        .output = Some("running 3 tests\nmake test failed\n".into());
    let next = next_of(&task, None, open());
    assert_eq!(
        next.said.as_deref(),
        Some("Too many misses at Verify: make test failed")
    );
    assert_eq!(
        acts(&next),
        (
            Some(Act::Retry),
            vec![Act::ShowTask, Act::WorkOnIssue, Act::StartTask, Act::Edit]
        )
    );
    let mut task = ended(
        at(self::task("1", forge_flow(), None), 2, 900),
        Outcome::Stopped(Stop::TimedOut),
        None,
    );
    task.runs[0].spent_secs = 45 * 60;
    let timed_out = next_of(&task, None, open());
    assert_eq!(
        timed_out.said.as_deref(),
        Some("Timed out at Implement after 45m, against its timeout of 45m")
    );
    assert_eq!(
        acts(&timed_out),
        (
            Some(Act::Retry),
            vec![Act::ShowTask, Act::WorkOnIssue, Act::StartTask, Act::Edit]
        ),
        "Retry keeps the timeout"
    );
    // With the timeout on offer changed since, the second way is offered.
    let mut work = Work::of(&task, None, None);
    work.timeout_moved = true;
    assert_eq!(
        acts(&next_action(Some(&work), open())),
        (
            Some(Act::Retry),
            vec![
                Act::RetryCurrent,
                Act::ShowTask,
                Act::WorkOnIssue,
                Act::StartTask,
                Act::Edit
            ]
        )
    );
}

/// A failed run is offered the way out its failure fits: a configuration
/// failure is changed where the configuration is, the rest retried.
#[test]
fn a_failed_run_says_why_and_offers_the_way_out_that_fits() {
    let failed = |kind: Option<crate::workflow::Failure>| {
        let mut task = ended(
            at(task("1", forge_flow(), None), 0, 900),
            Outcome::Failed("the agent `x` is no longer configured".into()),
            None,
        );
        task.runs[0].failure = kind;
        next_of(&task, None, open())
    };
    let next = failed(Some(crate::workflow::Failure::Configuration));
    assert_eq!(
        next.said.as_deref(),
        Some("the agent `x` is no longer configured")
    );
    assert_eq!(
        acts(&next),
        (
            Some(Act::RetryCurrent),
            vec![
                Act::Retry,
                Act::ShowTask,
                Act::WorkOnIssue,
                Act::StartTask,
                Act::Edit
            ]
        )
    );
    for kind in [
        Some(crate::workflow::Failure::Forge),
        Some(crate::workflow::Failure::Other),
        None,
    ] {
        assert_eq!(
            acts(&failed(kind)),
            (
                Some(Act::Retry),
                vec![Act::ShowTask, Act::WorkOnIssue, Act::StartTask, Act::Edit]
            ),
            "{kind:?}"
        );
    }
}

#[test]
fn a_done_run_with_its_pull_request_open_is_reviewed_on_the_forge() {
    let task = ended(
        at(task("1", forge_flow(), Some("GitHub")), 6, 900),
        Outcome::Done,
        None,
    );
    let open_pr = pr(PrState::Open, true);
    let next = next_of(
        &task,
        None,
        Around {
            pr: PrSeen::Read(Some(&open_pr)),
            ..open()
        },
    );
    assert_eq!(next.said.as_deref(), Some("Review #7 on GitHub, a draft"));
    assert_eq!(
        acts(&next),
        (
            Some(Act::OpenPullRequest),
            vec![
                Act::MergePull,
                Act::ClosePull,
                Act::ShowTask,
                Act::WorkOnIssue,
                Act::StartTask,
                Act::Edit
            ]
        )
    );
}

#[test]
fn a_merged_pull_request_offers_closing_the_issue() {
    let task = ended(
        at(task("1", forge_flow(), Some("GitHub")), 6, 900),
        Outcome::Done,
        None,
    );
    let merged = pr(PrState::Merged, false);
    let next = next_of(
        &task,
        None,
        Around {
            pr: PrSeen::Read(Some(&merged)),
            ..open()
        },
    );
    assert_eq!(next.said.as_deref(), Some("#7 merged"));
    assert_eq!(
        acts(&next),
        (
            Some(Act::CloseIssue),
            vec![Act::ShowTask, Act::WorkOnIssue, Act::StartTask, Act::Edit]
        )
    );
}

#[test]
fn a_merged_worktree_run_offers_removing_its_worktree() {
    let mut flow = forge_flow();
    flow.place = Place::Worktree;
    let task = ended(
        at(task("1", flow, Some("GitHub")), 6, 900),
        Outcome::Done,
        None,
    );
    let merged = pr(PrState::Merged, false);
    let around = |pr| Around { pr, ..open() };
    let next = next_of(&task, None, around(PrSeen::Read(Some(&merged))));
    assert_eq!(
        acts(&next),
        (
            Some(Act::CloseIssue),
            vec![
                Act::RemoveWorktree,
                Act::ShowTask,
                Act::WorkOnIssue,
                Act::StartTask,
                Act::Edit
            ]
        )
    );
    // Open, it is not offered: the work is not merged.
    let open_pr = pr(PrState::Open, false);
    let next = next_of(&task, None, around(PrSeen::Read(Some(&open_pr))));
    assert!(!acts(&next).1.contains(&Act::RemoveWorktree));
    // Removed once, it is never offered again.
    let mut removed = task.clone();
    removed.worktree_removed = true;
    let next = next_of(&removed, None, around(PrSeen::Read(Some(&merged))));
    assert!(!acts(&next).1.contains(&Act::RemoveWorktree));
    let work = Work::of(&removed, None, None);
    assert!(!work.removal_offered(Some(&merged)));
    assert!(Work::of(&task, None, None).removal_offered(Some(&merged)));
    assert!(!Work::of(&task, None, None).removal_offered(None));
}

/// However the holding task's run ended, its pull request merged: closing
/// comes first, its own way out after it; never while a run is active.
#[test]
fn a_held_issue_whose_pull_request_merged_offers_closing_after_any_end() {
    let merged = pr(PrState::Merged, false);
    let at_rest = |pr| Around {
        held: Held::Task { at_work: false },
        pr,
        ..open()
    };
    let failed = ended(
        at(task("1", forge_flow(), Some("GitHub")), 6, 900),
        Outcome::Failed("checks failed".into()),
        None,
    );
    let next = next_of(&failed, None, at_rest(PrSeen::Read(Some(&merged))));
    assert_eq!(next.primary, Some(Act::CloseIssue));
    assert_eq!(next.secondary.first(), Some(&Act::Retry));
    assert!(!next.secondary.contains(&Act::CloseIssue), "said once");
    let stopped = ended(
        at(task("2", forge_flow(), Some("GitHub")), 6, 900),
        Outcome::Stopped(Stop::ByPerson),
        None,
    );
    let next = next_of(&stopped, None, at_rest(PrSeen::Read(Some(&merged))));
    assert_eq!(next.primary, Some(Act::CloseIssue));
    // Not while the pull request is anything but merged.
    let open_pr = pr(PrState::Open, false);
    let shut = pr(PrState::Closed, false);
    for seen in [
        PrSeen::Read(Some(&open_pr)),
        PrSeen::Read(Some(&shut)),
        PrSeen::Read(None),
        PrSeen::Unread,
        PrSeen::Failed("gh: no network"),
    ] {
        let next = next_of(&failed, None, at_rest(seen));
        assert_eq!(next.primary, Some(Act::Retry), "{seen:?}");
    }
    let running = at(task("3", forge_flow(), Some("GitHub")), 6, 900);
    let working = Around {
        held: Held::Task { at_work: true },
        ..at_rest(PrSeen::Read(Some(&merged)))
    };
    let next = next_of(&running, Some(Working::Running), working);
    assert_ne!(next.primary, Some(Act::CloseIssue));
}

#[test]
fn a_pull_request_closed_unmerged_is_opened_and_closes_nothing() {
    let task = ended(
        at(task("1", forge_flow(), Some("GitHub")), 6, 900),
        Outcome::Done,
        None,
    );
    let shut = pr(PrState::Closed, false);
    let around = Around {
        pr: PrSeen::Read(Some(&shut)),
        ..open()
    };
    let next = next_of(&task, None, around);
    assert_eq!(next.said.as_deref(), Some("#7 was closed without merging"));
    assert_eq!(
        acts(&next),
        (
            Some(Act::OpenPullRequest),
            vec![Act::ShowTask, Act::WorkOnIssue, Act::StartTask, Act::Edit]
        )
    );
}

#[test]
fn a_workflow_with_no_pull_request_step_ends_on_its_branch() {
    let task = ended(
        at(task("1", branch_flow(), Some("GitHub")), 3, 900),
        Outcome::Done,
        None,
    );
    let work = Work::of(&task, None, None);
    assert_eq!(work.pull_request, PrStep::Absent);
    // Never "could not be read": no pull request is the expected end.
    let next = next_action(
        Some(&work),
        Around {
            pr: PrSeen::Failed("offline"),
            ..open()
        },
    );
    assert_eq!(next.said.as_deref(), Some("Finished, no pull request"));
    assert_eq!(
        acts(&next),
        (
            Some(Act::OpenBranch),
            vec![Act::ShowTask, Act::WorkOnIssue, Act::StartTask, Act::Edit]
        )
    );
}

#[test]
fn a_done_run_where_no_forge_serves_is_looked_at_on_its_branch() {
    let task = ended(
        at(task("1", forge_flow(), None), 6, 900),
        Outcome::Done,
        None,
    );
    let next = next_of(&task, None, open());
    assert_eq!(next.said.as_deref(), Some("Finished, no pull request"));
    assert_eq!(
        acts(&next),
        (
            None,
            vec![Act::ShowTask, Act::WorkOnIssue, Act::StartTask, Act::Edit]
        )
    );
}

#[test]
fn a_pull_request_that_could_not_be_read_is_said_and_refreshed() {
    let task = ended(
        at(task("1", forge_flow(), Some("GitHub")), 6, 900),
        Outcome::Done,
        None,
    );
    let next = next_of(
        &task,
        None,
        Around {
            pr: PrSeen::Failed("gh: no network"),
            ..open()
        },
    );
    assert_eq!(
        next.said.as_deref(),
        Some("The pull request could not be read: gh: no network")
    );
    assert_eq!(
        acts(&next),
        (
            Some(Act::Refresh),
            vec![Act::ShowTask, Act::WorkOnIssue, Act::StartTask, Act::Edit]
        )
    );
}

#[test]
fn a_run_ended_by_a_person_is_no_fault_to_fix() {
    let stopped = ended(
        at(task("1", forge_flow(), None), 2, 900),
        Outcome::Stopped(Stop::ByPerson),
        None,
    );
    let taken = ended(
        at(task("1", forge_flow(), None), 2, 900),
        Outcome::Stopped(Stop::TakenOver),
        None,
    );
    let mut dismissed = ended(
        at(task("1", forge_flow(), None), 2, 900),
        Outcome::Failed("boom".into()),
        None,
    );
    dismissed.dismissed = true;
    for task in [stopped, taken, dismissed] {
        let next = next_of(&task, None, open());
        assert_eq!(next.said, None);
        assert_eq!(
            acts(&next),
            (None, vec![Act::WorkOnIssue, Act::StartTask, Act::Edit])
        );
    }
}

#[test]
fn an_issue_whose_task_is_over_still_offers_a_session_on_it() {
    let stopped = ended(
        at(task("1", forge_flow(), None), 2, 900),
        Outcome::Stopped(Stop::ByPerson),
        None,
    );
    let merged_task = ended(
        at(task("2", forge_flow(), Some("GitHub")), 6, 900),
        Outcome::Done,
        None,
    );
    let merged = pr(PrState::Merged, false);
    let merged_around = Around {
        pr: PrSeen::Read(Some(&merged)),
        ..open()
    };
    let next = next_of(&stopped, None, open());
    assert_eq!(
        acts(&next),
        (None, vec![Act::WorkOnIssue, Act::StartTask, Act::Edit])
    );
    let next = next_of(&merged_task, None, merged_around);
    assert!(next.secondary.contains(&Act::WorkOnIssue));
    // Never a second agent beside a task at work.
    let running = at(task("3", forge_flow(), None), 2, 900);
    let next = next_of(&running, Some(Working::Running), open());
    assert!(!next.secondary.contains(&Act::WorkOnIssue));
}

#[test]
fn an_ended_task_on_a_closed_issue_says_nothing() {
    for outcome in [
        Outcome::Exhausted {
            step: "verify".into(),
            unanswered: false,
        },
        Outcome::Done,
    ] {
        let task = ended(at(task("1", forge_flow(), None), 3, 900), outcome, None);
        let next = next_of(&task, None, closed());
        assert_eq!((next.said.as_deref(), next.mark), (None, None));
        assert_eq!(acts(&next), (None, vec![Act::ShowTask, Act::Edit]));
    }
}

#[test]
fn an_active_task_on_a_closed_issue_keeps_its_controls() {
    let task = at(task("1", forge_flow(), None), 2, 900);
    let next = next_of(&task, Some(Working::Waiting), closed());
    assert_eq!(next.said.as_deref(), Some("Closed, its work still runs"));
    assert_eq!(next.mark, Some(Mark::NeedsPerson));
    assert_eq!(
        acts(&next),
        (Some(Act::AnswerInSession), vec![Act::Stop, Act::Edit])
    );
    // Its forge has it closed: said, for its work and for a session's.
    let there = Around {
        closed_on: Some("GitHub"),
        ..closed()
    };
    let said = Some("Closed on GitHub, its work still runs".to_string());
    assert_eq!(next_of(&task, Some(Working::Waiting), there).said, said);
    let by_session = Around {
        held: Held::Session(Some(Standing::Working)),
        ..there
    };
    assert_eq!(next_action(None, by_session).said, said);
}

#[test]
fn a_run_sent_back_reports_the_earlier_step() {
    let task = at(at(task("1", forge_flow(), None), 3, 900), 2, 950);
    let work = Work::of(&task, Some(Working::Running), None);
    let step = work.step.unwrap();
    assert_eq!((step.label.as_str(), step.at, step.of), ("Implement", 3, 7));
}

#[test]
fn the_pull_request_step_counts_as_reached_once_visited() {
    let task = at(task("1", forge_flow(), Some("GitHub")), 4, 900);
    assert_eq!(
        Work::of(&task, Some(Working::Running), None).pull_request,
        PrStep::NotYet
    );
    let task = at(task, 5, 950);
    assert_eq!(
        Work::of(&task, Some(Working::Running), None).pull_request,
        PrStep::Reached
    );
}

#[test]
fn a_done_run_with_no_branch_is_never_left_reading_a_pull_request() {
    let mut task = ended(
        at(task("1", forge_flow(), Some("GitHub")), 6, 900),
        Outcome::Done,
        None,
    );
    task.runs.last_mut().unwrap().setup.branch = None;
    let mut work = Work::of(&task, None, None);
    work.branch = None;
    assert!(!work.has_pull_request());
    let next = next_action(Some(&work), open());
    assert_eq!(next.said.as_deref(), Some("Finished, no pull request"));
}

/// Before the forge is read, a pull request the run recorded is said as
/// opened, never as open, and offered to open.
#[test]
fn a_recorded_pull_request_is_said_opened_until_it_is_read() {
    let done = ended(
        at(opened(Some("b"), Some("GitHub"), true), 6, 900),
        Outcome::Done,
        None,
    );
    let next = next_action(Some(&Work::of(&done, None, None)), open());
    assert_eq!(next.said.as_deref(), Some("Pull request #1 opened"));
    assert_eq!(next.primary, Some(Act::OpenPullRequest));
    let mut unrecorded = done.clone();
    unrecorded.runs[0].pull_request = None;
    let next = next_action(Some(&Work::of(&unrecorded, None, None)), open());
    assert_eq!(next.said.as_deref(), Some("Finished, no pull request"));
    assert_eq!(next.primary, Some(Act::OpenBranch));
    // Its step ended with the forge having opened one nobody read back.
    unrecorded.runs[0].visits.push(Visit {
        why: Some(crate::workflow::FORGE_DONE.into()),
        ..at(task("2", forge_flow(), None), 5, 900).runs[0].visits[0].clone()
    });
    let next = next_action(Some(&Work::of(&unrecorded, None, None)), open());
    assert_eq!(
        next.said.as_deref(),
        Some("Pull request opened, not read yet")
    );
    assert_eq!(next.primary, None);
    // Nor does its success close the issue while nobody read which one.
    unrecorded.finishes = true;
    assert!(!unrecorded.closes_its_issue());
    let mut recorded = done;
    recorded.finishes = true;
    assert!(recorded.closes_its_issue());
}

/// A task whose run, driven by the engine, answered its plan and waits for
/// approval, with the plan's visit pinned from `m1` to `m2`.
fn plan_waiting() -> Task {
    use crate::workflow::{Facts, Mark};
    let mut task = task("1", forge_flow(), None);
    let run = task.runs.last_mut().unwrap();
    run.resume(0);
    run.pinned("m1", 0);
    let mark = Mark {
        head: "a".into(),
        digests: vec!["d0".into()],
    };
    run.measured(mark, 0);
    let facts = Facts {
        head: "a".into(),
        dirty: false,
        commits: 0,
        digest: "d0".into(),
    };
    run.turn_ended(&facts, "The plan.", 0);
    run.pinned("m2", 1);
    task
}

/// What waits for approval is read from the run, with the visit a press
/// carries, what each answer starts, and the plan's own span of the work.
#[test]
fn an_approval_says_what_is_reviewed_and_what_each_answer_starts() {
    let task = plan_waiting();
    let review = UnderReview::of(task.runs.last().unwrap()).expect("it waits for approval");
    assert_eq!(review.at, task.runs[0].approval_at().unwrap());
    assert_eq!(review.of, "Plan");
    assert_eq!(review.answer, "The plan.");
    assert_eq!(
        review.continue_said(),
        "Continue starts Implement: the agent works"
    );
    assert_eq!(review.revise_said(), "Plan runs again with your note");
    assert_eq!(review.span, Some(("m1".to_string(), "m2".to_string())));
    assert_eq!(
        review.check,
        Checked::NotRun,
        "no command ran since the plan started"
    );

    // A command that ran since the step under review began is what its
    // check says, failed as well as passed.
    let mut checked = task.clone();
    let failed = crate::workflow::CommandResult {
        passed: false,
        exit: Some(2),
        tail: "1 test failed".into(),
        commit: Some("a".into()),
        digest: None,
    };
    let at = checked.runs[0].visits.len() - 1;
    checked.runs[0].visits.insert(
        at,
        Visit {
            id: 99,
            step: "verify".into(),
            started_at: 1,
            ended_at: Some(2),
            start: None,
            end: None,
            output: None,
            why: None,
            command: Some(failed.clone()),
            ran_with: None,
        },
    );
    let review = UnderReview::of(&checked.runs[0]).unwrap();
    assert_eq!(review.check, Checked::Ran(failed));
    // One cut off while its command ran came out not at all.
    checked.runs[0].visits[at].command = None;
    checked.runs[0].visits[at].why = Some("interrupted".into());
    let review = UnderReview::of(&checked.runs[0]).unwrap();
    assert_eq!(review.check, Checked::NotRun);
    // One with no result kept came out not at all, whatever it says.
    checked.runs[0].visits[at].why = Some("the command failed".into());
    let review = UnderReview::of(&checked.runs[0]).unwrap();
    assert_eq!(review.check, Checked::NotRun);
}

/// What a step does, in the words beside *Continue*.
#[test]
fn a_step_says_what_it_does() {
    let changes = StepKind::Agent {
        prompt: String::new(),
        gates: vec![crate::workflow::GateKind::CodeChanged],
        keep_answer: false,
        permissions: None,
        plan: None,
        mode: None,
        options: std::collections::BTreeMap::new(),
        agent: None,
    };
    assert_eq!(changes.does(), "the agent changes the code");
    let answers = StepKind::Agent {
        prompt: String::new(),
        gates: vec![crate::workflow::GateKind::Answered],
        keep_answer: true,
        permissions: None,
        plan: None,
        mode: None,
        options: std::collections::BTreeMap::new(),
        agent: None,
    };
    assert_eq!(answers.does(), "the agent answers");
    assert_eq!(
        StepKind::Command {
            command: None,
            on_fail: "x".into(),
            timeout: None,
        }
        .does(),
        "onehand runs the check command"
    );
    assert_eq!(
        StepKind::Command {
            command: Some("make package".into()),
            on_fail: "x".into(),
            timeout: None,
        }
        .does(),
        "onehand runs make package"
    );
    assert_eq!(
        StepKind::Push.does(),
        "onehand pushes the commit the check passed on"
    );
    assert_eq!(
        StepKind::PullRequest.does(),
        "onehand opens a draft pull request"
    );
}

/// An answer is drawn by its last lines, saying how many it left out.
#[test]
fn an_answer_is_cut_to_its_last_lines() {
    let long: String = (1..=70).map(|n| format!("line {n}\n")).collect();
    let (shown, left_out) = last_lines(&long, ANSWER_LINES);
    assert_eq!(left_out, 10);
    assert!(shown.starts_with("line 11\n"));
    assert_eq!(last_lines("short", ANSWER_LINES), ("short", 0));
}

/// A press goes only where it was read: a run waiting on another answer is
/// read again first, and one waiting on nobody takes no press.
#[test]
fn a_press_goes_only_where_it_was_read() {
    let at = |visit| crate::workflow::ApprovalAt {
        run: "r".into(),
        visit,
    };
    let waiting = |visit| UnderReview {
        at: at(visit),
        of: "Plan".into(),
        answer: String::new(),
        starts: None,
        span: None,
        check: Checked::NotRun,
    };
    assert_eq!(Waits::of(Some(&at(1)), Some(waiting(1))), Waits::There);
    assert_eq!(
        Waits::of(Some(&at(1)), Some(waiting(2))),
        Waits::Elsewhere(Box::new(waiting(2)))
    );
    assert_eq!(
        Waits::of(None, Some(waiting(1))),
        Waits::Elsewhere(Box::new(waiting(1)))
    );
    assert_eq!(Waits::of(Some(&at(1)), None), Waits::Nowhere);
}

/// A task whose run ran out of time in its first step's turn, having worked
/// `spent` seconds.
fn out_of_time(spent: u64) -> Task {
    let mut task = task("1", forge_flow(), None);
    let run = task.runs.last_mut().unwrap();
    run.resume(0);
    run.measured(
        crate::workflow::Mark {
            head: "a".into(),
            digests: vec!["d0".into()],
        },
        0,
    );
    run.spent_secs = spent;
    assert_eq!(run.ran_out(0), crate::workflow::Action::AwaitExtend);
    task
}

#[test]
fn a_run_out_of_time_stands_out_of_time_and_is_extended() {
    let task = out_of_time(45 * 60);
    let label = task.runs[0].template.steps[0].label.clone();
    let work = Work::of(&task, Some(Working::Waiting), None);
    assert_eq!(
        work.stand,
        Stand::OutOfTime {
            step: label.clone(),
            said: "It worked 45m of its 45m timeout.".into(),
        }
    );
    let next = next_action(Some(&work), open());
    assert_eq!(next.said, Some(format!("Out of time at {label}")));
    assert_eq!(
        acts(&next),
        (Some(Act::Extend), vec![Act::OpenSession, Act::Edit])
    );
}

/// After an extend, how long it worked is said against what it was given.
#[test]
fn out_of_time_counts_the_extension_in_what_it_was_given() {
    let mut task = out_of_time(90 * 60);
    task.runs.last_mut().unwrap().extended_secs = 45 * 60;
    assert_eq!(
        out_of_time_said(&task.runs[0]),
        "It worked 1h 30m of the 1h 30m it was given."
    );
}

fn pr_with(state: PrState, draft: bool, checks: &[CheckState]) -> PullRequest {
    PullRequest {
        number: 12,
        checks: checks
            .iter()
            .map(|&state| crate::connector::Check {
                name: "ci".into(),
                state,
                link: None,
            })
            .collect(),
        ..pr(state, draft)
    }
}

#[test]
fn a_pull_request_reads_as_one_line() {
    use CheckState::{Failed, Passed, Pending};
    let said =
        |state, draft, checks: &[CheckState]| pull_request_said(&pr_with(state, draft, checks));
    assert_eq!(said(PrState::Open, false, &[]), "#12 · open");
    assert_eq!(said(PrState::Open, true, &[]), "#12 · draft");
    assert_eq!(said(PrState::Merged, false, &[]), "#12 · merged");
    assert_eq!(
        said(PrState::Closed, false, &[]),
        "#12 · closed, not merged"
    );
    assert_eq!(said(PrState::Merged, false, &[Failed]), "#12 · merged");
    assert_eq!(
        said(PrState::Open, false, &[Passed, Passed]),
        "#12 · open · checks passing"
    );
    assert_eq!(
        said(PrState::Open, false, &[Passed, Pending]),
        "#12 · open · checks running"
    );
    assert_eq!(
        said(PrState::Open, false, &[Failed, Pending, Failed]),
        "#12 · open · 2 checks failing"
    );
    assert_eq!(
        said(PrState::Open, false, &[Failed]),
        "#12 · open · 1 check failing"
    );
    let conflicting = PullRequest {
        conflicting: true,
        ..pr_with(PrState::Open, false, &[])
    };
    assert_eq!(
        pull_request_said(&conflicting),
        "#12 · open · conflicts with its base"
    );
}

fn opened(branch: Option<&str>, forge: Option<&str>, did: bool) -> Task {
    let mut t = task_on_branch(branch, forge);
    if did {
        t.runs[0].pull_request = Some(crate::workflow::PrOpened {
            number: 1,
            url: String::new(),
            at: 0,
        });
    }
    t
}

fn task_on_branch(branch: Option<&str>, forge: Option<&str>) -> Task {
    let mut t = Task::new(
        "t1".into(),
        forge_flow(),
        Brief {
            title: "x".into(),
            body: String::new(),
            instructions: None,
            closes: None,
        },
        Setup {
            repo: PathBuf::from("/repo"),
            dir: PathBuf::from("/repo"),
            branch: branch.map(Into::into),
            agent: None,
            check: None,
            permissions: None,
            plan: None,
            mode: None,
            forge: forge.map(Into::into),
            into: None,
        },
    );
    t.id = "t1".into();
    t
}

#[test]
fn a_pull_request_is_asked_for_only_when_one_was_opened_on_a_forge() {
    assert!(opened(Some("b"), Some("Forge"), false)
        .pull_request_ask()
        .is_none());
    assert!(opened(Some("b"), None, true).pull_request_ask().is_none());
    assert!(opened(None, Some("Forge"), true)
        .pull_request_ask()
        .is_none());
    let ask = opened(Some("b"), Some("Forge"), true)
        .pull_request_ask()
        .unwrap();
    assert_eq!(
        (ask.task.as_str(), ask.branch.as_str(), ask.forge.as_str()),
        ("t1", "b", "Forge")
    );
}

static HOLDS: crate::connector::fake::Fake = crate::connector::fake::Fake {
    pulls: &[("b", PrState::Open, "https://forge/pr/1")],
    ..crate::connector::fake::Fake::SERVING
};

/// Its address is what it is read by; a branch only while none is recorded.
#[test]
fn a_pull_request_is_read_at_its_address_and_by_its_branch_only_without_one() {
    let recorded = PrAsk {
        branch: "used again since".into(),
        url: Some("https://forge/pr/1".into()),
        ..opened(Some("b"), Some("Forge"), true)
            .pull_request_ask()
            .unwrap()
    };
    let read = |ask: &PrAsk| read_pull_request_blocking(&HOLDS, ask).map(|pr| pr.map(|pr| pr.url));
    let there = Ok(Some("https://forge/pr/1".to_string()));
    assert_eq!(read(&recorded), there);
    let on = |branch: &str| PrAsk {
        branch: branch.into(),
        url: None,
        ..recorded.clone()
    };
    assert_eq!(read(&on("b")), there);
    assert_eq!(read(&on("none")), Ok(None));
}

/// A task's detail shows a way out for an ended task, and for a done one
/// only when it opened a pull request; never for one still at work.
#[test]
fn a_way_out_is_shown_for_an_ended_task_and_a_done_one_with_a_pull_request() {
    let failed = ended(
        at(task("1", forge_flow(), Some("GitHub")), 3, 900),
        Outcome::Failed("boom".into()),
        None,
    );
    let way = way_out(&Work::of(&failed, None, None), PrSeen::Unread, 1_000).unwrap();
    assert_eq!(way.said.as_deref(), Some("boom"));
    assert_eq!((way.acts, way.primary), (Vec::new(), None));
    let busy = at(task("1", forge_flow(), Some("GitHub")), 2, 900);
    for working in [Working::Running, Working::Queued, Working::Waiting] {
        let work = Work::of(&busy, Some(working), None);
        assert_eq!(way_out(&work, PrSeen::Unread, 1_000), None, "{working:?}");
    }
    // Done, a pull request opened: the card is there while it is read, says
    // where it stands once read, and offers to read again when that failed.
    let done = ended(
        at(opened(Some("b"), Some("GitHub"), true), 6, 900),
        Outcome::Done,
        None,
    );
    let work = Work::of(&done, None, None);
    assert_eq!(work.group, Group::Finished);
    let reading = way_out(&work, PrSeen::Unread, 1_000).unwrap();
    assert_eq!(reading.said.as_deref(), Some("Pull request #1 opened"));
    let open_pr = pr(PrState::Open, false);
    let open = way_out(&work, PrSeen::Read(Some(&open_pr)), 1_000).unwrap();
    assert_eq!(open.said.as_deref(), Some("Review #7 on GitHub"));
    assert_eq!((open.acts, open.primary), (Vec::new(), None));
    let merged_pr = pr(PrState::Merged, false);
    let merged = way_out(&work, PrSeen::Read(Some(&merged_pr)), 1_000).unwrap();
    assert_eq!(merged.said.as_deref(), Some("#7 merged"));
    assert_eq!((merged.acts, merged.primary), (Vec::new(), None));
    let failed_read = way_out(&work, PrSeen::Failed("gh: no network"), 1_000).unwrap();
    assert_eq!(failed_read.acts, [Act::Refresh]);
    assert_eq!(failed_read.primary, Some(Act::Refresh));
    // Done without one: nothing.
    let plain = ended(
        at(opened(Some("b"), Some("GitHub"), false), 6, 900),
        Outcome::Done,
        None,
    );
    let work = Work::of(&plain, None, None);
    assert_eq!(work.group, Group::Finished);
    assert_eq!(way_out(&work, PrSeen::Unread, 1_000), None);
}

fn held(held: Held) -> Around<'static> {
    Around { held, ..open() }
}

#[test]
fn a_free_open_issue_offers_start_task_beside_working_on_it() {
    let next = next_action(None, open());
    assert_eq!(
        acts(&next),
        (None, vec![Act::WorkOnIssue, Act::StartTask, Act::Edit])
    );
    let stopped = ended(
        at(task("1", forge_flow(), None), 2, 900),
        Outcome::Stopped(Stop::ByPerson),
        None,
    );
    let next = next_of(&stopped, None, open());
    assert_eq!(
        acts(&next),
        (None, vec![Act::WorkOnIssue, Act::StartTask, Act::Edit])
    );
    // Closed, nothing is started on it.
    assert!(!next_action(None, closed())
        .secondary
        .contains(&Act::StartTask));
}

#[test]
fn a_held_issue_offers_hand_on_and_no_second_start() {
    let stopped = ended(
        at(task("1", forge_flow(), None), 2, 900),
        Outcome::Stopped(Stop::ByPerson),
        None,
    );
    let next = next_of(&stopped, None, held(Held::Task { at_work: false }));
    assert_eq!(
        acts(&next),
        (
            None,
            vec![Act::Retry, Act::ShowTask, Act::HandOn, Act::Edit]
        )
    );
    assert_eq!(next.said.as_deref(), Some("You stopped it at Implement"));
    assert_eq!(next.mark, None, "the person did it");
    assert_eq!(next.refused(Act::HandOn), None);
}

/// An issue that reads otherwise than its holding task's brief is retried
/// on its current text once that task is not at work; never while it is,
/// on a closed issue, or on one that reads as it did.
#[test]
fn a_changed_issue_offers_retry_with_current_text_once_its_task_rests() {
    let stopped = ended(
        at(task("1", forge_flow(), None), 2, 900),
        Outcome::Stopped(Stop::ByPerson),
        None,
    );
    let changed = |held: Held| Around {
        held,
        changed: true,
        ..open()
    };
    let next = next_of(&stopped, None, changed(Held::Task { at_work: false }));
    assert_eq!(
        acts(&next),
        (
            None,
            vec![
                Act::RetryWithText,
                Act::Retry,
                Act::ShowTask,
                Act::HandOn,
                Act::Edit
            ]
        )
    );
    let same = Around {
        changed: false,
        ..changed(Held::Task { at_work: false })
    };
    assert_eq!(
        acts(&next_of(&stopped, None, same)).1,
        [Act::Retry, Act::ShowTask, Act::HandOn, Act::Edit]
    );
    let running = at(task("1", forge_flow(), None), 2, 900);
    let busy = next_of(
        &running,
        Some(Working::Running),
        changed(Held::Task { at_work: true }),
    );
    assert!(!busy.secondary.contains(&Act::RetryWithText));
    let shut = Around {
        open: false,
        ..changed(Held::Task { at_work: false })
    };
    assert!(!next_of(&stopped, None, shut)
        .secondary
        .contains(&Act::RetryWithText));
}

#[test]
fn hand_on_while_its_task_is_at_work_is_refused_with_stop_at_hand() {
    let running = at(task("1", forge_flow(), None), 2, 900);
    let next = next_of(
        &running,
        Some(Working::Running),
        held(Held::Task { at_work: true }),
    );
    assert!(next.secondary.contains(&Act::HandOn));
    assert!(next.secondary.contains(&Act::Stop));
    assert_eq!(
        next.refused(Act::HandOn),
        Some("It is at work: Stop it first")
    );
    // Queued, Stop is put one press away.
    let next = next_of(
        &running,
        Some(Working::Queued),
        held(Held::Task { at_work: true }),
    );
    assert!(next.secondary.contains(&Act::Stop));
    assert!(next.refused(Act::HandOn).is_some());
}

#[test]
fn a_sessions_hold_offers_what_its_standing_allows() {
    use Standing as S;
    let (open_it, resume, finish) = (Act::OpenWorkingSession, Act::ResumeSession, Act::FinishWork);
    let busy = Some("Its session is still working");
    for (standing, said, offered, refused) in [
        (S::Starting, "A session is starting on it", vec![], None),
        (S::Failed, "Its session failed", vec![open_it, finish], None),
        (
            S::Waiting,
            "Its session needs you",
            vec![open_it, finish],
            busy,
        ),
        (
            S::Working,
            "A session is working on it",
            vec![open_it, finish],
            busy,
        ),
        (
            S::Stopped,
            "Its session has stopped",
            vec![open_it, finish],
            None,
        ),
        (
            S::Closed,
            "Its session is closed",
            vec![resume, finish],
            None,
        ),
    ] {
        let next = next_action(None, held(Held::Session(Some(standing))));
        assert_eq!(next.said.as_deref(), Some(said));
        let all = [offered, vec![Act::HandOn, Act::Edit]].concat();
        assert_eq!(acts(&next), (None, all), "{standing:?}");
        assert_eq!(next.refused(finish), refused, "{standing:?}");
        let at_work = match standing {
            S::Starting => busy,
            S::Failed | S::Waiting | S::Working | S::Stopped | S::Closed => refused,
        };
        assert_eq!(next.refused(Act::HandOn), at_work, "{standing:?}");
    }
    // One that names no conversation has nothing to open, or to finish.
    let next = next_action(None, held(Held::Session(None)));
    assert_eq!(next.said.as_deref(), Some("A session holds it"));
    assert_eq!(acts(&next), (None, vec![Act::HandOn, Act::Edit]));
    assert_eq!(next.refused(Act::HandOn), None, "never stuck");
}

/// Closing and opening again are always offered, last, and refuse while what
/// holds the issue is at work, as *Hand on* does.
#[test]
fn closing_or_reopening_is_offered_last_and_refused_while_work_goes_on() {
    for (around, act) in [(open(), Act::CloseIssue), (closed(), Act::ReopenIssue)] {
        let next = next_action(None, around);
        assert_eq!(next.secondary.last(), Some(&act));
        assert_eq!(next.refused(act), None);
    }
    for around in [
        held(Held::Task { at_work: true }),
        held(Held::Session(Some(Standing::Waiting))),
        held(Held::Session(Some(Standing::Starting))),
    ] {
        let next = next_action(None, around);
        assert!(next.refused(Act::CloseIssue).is_some(), "{around:?}");
        assert_eq!(next.refused(Act::CloseIssue), next.refused(Act::HandOn));
    }
    for around in [
        held(Held::Task { at_work: false }),
        held(Held::Session(Some(Standing::Stopped))),
    ] {
        assert_eq!(next_action(None, around).refused(Act::CloseIssue), None);
    }
}

/// What an issue free of work says of its board: a start that is coming, one
/// a person is to press, one that cannot be, and one nobody accepted.
#[test]
fn a_free_issue_says_what_its_board_waits_for() {
    use WorkFilter as F;
    for (line, said, primary, at, needs_you) in [
        (
            Line::WaitingForTeam,
            Some("Waiting for a team place"),
            Some(Act::ShowOnBoard),
            F::WaitingToStart,
            false,
        ),
        (
            Line::WaitingForStart,
            Some("Waiting for Start"),
            Some(Act::StartOnBoard),
            F::WaitingToStart,
            true,
        ),
        (
            Line::DidNotStart,
            Some("Did not start"),
            Some(Act::StartOnBoard),
            F::WaitingToStart,
            true,
        ),
        (
            Line::CannotStart("No workflow here".into()),
            Some("No workflow here"),
            Some(Act::ShowOnBoard),
            F::WaitingToStart,
            true,
        ),
        (
            Line::NotAccepted("Queue to run".into()),
            Some("Not accepted: Queue to run"),
            None,
            F::NotQueued,
            true,
        ),
        (
            Line::WaitingForRoom("Review".into()),
            Some("Waiting for room in Review"),
            Some(Act::ShowOnBoard),
            F::WaitingToStart,
            false,
        ),
        (Line::Since(3), None, None, F::NotQueued, false),
    ] {
        let around = Around {
            board: Some(&line),
            ..open()
        };
        let next = next_action(None, around);
        assert_eq!(next.said.as_deref(), said, "{line:?}");
        assert_eq!(next.primary, primary, "{line:?}");
        assert!(next.passes(at), "{line:?}");
        assert_eq!(next.passes(F::NeedsYou), needs_you, "{line:?}");
        // Closed, though still on its board, it waits for nothing there.
        let around = Around {
            board: Some(&line),
            ..closed()
        };
        let next = next_action(None, around);
        assert_eq!((next.said, next.primary), (None, None), "{line:?}");
    }
}

/// Work on its way, or that could not start, says its own line and keeps the
/// pull request delivered before it at hand; queued behind a full column, an
/// issue waits rather than reads as delivered.
#[test]
fn a_start_says_its_own_line_and_keeps_the_earlier_pull_request() {
    let delivered = Some(Delivered {
        pull: Some(7),
        ..Delivered::default()
    });
    for line in [
        Line::WaitingForTeam,
        Line::DidNotStart,
        Line::CannotStart("No workflow here".into()),
        Line::WaitingForRoom("Work".into()),
    ] {
        let around = Around {
            board: Some(&line),
            delivered,
            queued: true,
            ..open()
        };
        let next = next_action(None, around);
        assert_eq!(next.said, Some(line.words()), "{line:?}");
        assert!(next.secondary.contains(&Act::OpenPullRequest), "{line:?}");
    }
    let end = Outcome::Failed("The agent did not come up".into());
    let failed = ended(task("1", forge_flow(), Some("GitHub")), end, None);
    let around = Around {
        held: Held::Task { at_work: false },
        delivered,
        ..open()
    };
    let next = next_action(Some(&Work::of(&failed, None, None)), around);
    assert_eq!(next.said.as_deref(), Some("The agent did not come up"));
    assert_eq!(next.primary, Some(Act::Retry));
    assert!(next.secondary.contains(&Act::OpenPullRequest));
}

/// Every open issue is found under exactly one of the first four filters, and
/// one that failed needs a person.
#[test]
fn every_open_issue_is_in_one_of_the_first_four_filters() {
    let flow = || at(task("1", forge_flow(), Some("GitHub")), 2, 900);
    let end = |outcome| ended(flow(), outcome, None);
    let mut dismissed = end(Outcome::Failed("no".into()));
    dismissed.dismissed = true;
    let works = [
        (flow(), Some(Working::Running)),
        (flow(), Some(Working::Queued)),
        (flow(), Some(Working::Waiting)),
        (flow(), None),
        (end(Outcome::Failed("no".into())), None),
        (end(Outcome::Stopped(Stop::ByPerson)), None),
        (end(Outcome::Stopped(Stop::TimedOut)), None),
        (end(Outcome::Stopped(Stop::LinkLost)), None),
        (end(Outcome::Done), None),
        (dismissed, None),
    ]
    .map(|(task, working)| Work::of(&task, working, None));
    let lines = [
        Line::Since(1),
        Line::WaitingForStart,
        Line::WaitingForTeam,
        Line::Starting,
        Line::Task,
        Line::DoneHere,
        Line::WaitingForRoom("Review".into()),
        Line::DidNotStart,
        Line::CannotStart("no".into()),
        Line::NotAccepted("no".into()),
    ];
    let mut read = Vec::new();
    for work in &works {
        let at_work = work.active();
        read.push(next_action(Some(work), held(Held::Task { at_work })));
    }
    for standing in [
        None,
        Some(Standing::Starting),
        Some(Standing::Failed),
        Some(Standing::Waiting),
        Some(Standing::Working),
        Some(Standing::Stopped),
        Some(Standing::Closed),
    ] {
        read.push(next_action(None, held(Held::Session(standing))));
        for pull in [None, Some(4)] {
            let around = Around {
                delivered: Some(Delivered {
                    pull,
                    session: standing,
                    ..Delivered::default()
                }),
                ..open()
            };
            read.push(next_action(None, around));
        }
    }
    for line in &lines {
        let around = Around {
            board: Some(line),
            ..open()
        };
        read.push(next_action(None, around));
        let around = Around {
            conflicted: true,
            ..around
        };
        let next = next_action(None, around);
        assert!(
            next.passes(WorkFilter::NeedsYou),
            "a conflict is a person's"
        );
        read.push(next);
    }
    for next in read {
        let parts = WorkFilter::ALL[..4].iter().filter(|f| next.passes(**f));
        assert_eq!(parts.count(), 1, "{next:?}");
        if next.passes(WorkFilter::Failed) {
            assert!(next.passes(WorkFilter::NeedsYou), "{next:?}");
        }
    }
}

/// What an open, free issue standing on #7 reads as, its pull request `pr`.
fn stands_on(done: Delivered<'_>, pr: PrSeen<'_>) -> Next {
    let around = Around {
        delivered: Some(done),
        pr,
        ..open()
    };
    next_action(None, around)
}

#[test]
fn a_delivered_pull_request_says_where_it_stands_on_its_forge() {
    let done = Delivered {
        pull: Some(7),
        session: Some(Standing::Stopped),
        forge: Some("Forge"),
        closes: Some(false),
        ..Delivered::default()
    };
    let read = pr(PrState::Open, false);
    let approved = PullRequest {
        approved: true,
        ..read.clone()
    };
    let conflicting = PullRequest {
        conflicting: true,
        ..approved.clone()
    };
    let checked = |state| PullRequest {
        approved: true,
        number: 7,
        ..pr_with(PrState::Open, false, &[CheckState::Passed, state])
    };
    let (failing, pending) = (checked(CheckState::Failed), checked(CheckState::Pending));
    let merged = pr(PrState::Merged, false);
    let said = |done, pr| {
        let next = stands_on(done, pr);
        (next.said.unwrap(), next.primary.unwrap())
    };
    let open_it = Act::OpenPullRequest;
    for (seen, words, act) in [
        (PrSeen::Unread, "Pull request #7 opened", open_it),
        (PrSeen::Read(Some(&read)), "Review #7 on Forge", open_it),
        (PrSeen::Read(Some(&approved)), "Merge #7 on Forge", open_it),
        (
            PrSeen::Read(Some(&conflicting)),
            "Review #7 on Forge",
            open_it,
        ),
        (PrSeen::Read(Some(&failing)), "Review #7 on Forge", open_it),
        (PrSeen::Read(Some(&pending)), "Review #7 on Forge", open_it),
        (
            PrSeen::Stale(&read, 1_000 - 300, "offline"),
            "Review #7 on Forge, as of 5m ago: offline",
            Act::Refresh,
        ),
        (PrSeen::Read(Some(&merged)), "#7 merged", Act::CloseIssue),
    ] {
        assert_eq!(said(done, seen), (words.to_string(), act));
    }
    let linked = Delivered {
        closes: None,
        still_open: true,
        ..done
    };
    assert_eq!(
        said(linked, PrSeen::Read(Some(&merged))),
        ("#7 merged, still open on Forge".into(), Act::CloseIssue)
    );
}

#[test]
fn whether_a_merge_closes_is_offered_only_where_it_is_onehands_to_do() {
    let done = |closes| Delivered {
        pull: Some(7),
        closes,
        ..Delivered::default()
    };
    let read = pr(PrState::Open, false);
    let merged = pr(PrState::Merged, false);
    let offers = |done, pr| {
        let next = stands_on(done, pr);
        [Act::LinkPull, Act::CloseWhenMerged, Act::KeepWhenMerged]
            .map(|act| next.secondary.contains(&act))
    };
    let seen = PrSeen::Read(Some(&read));
    assert_eq!(offers(done(Some(false)), seen), [true, true, false]);
    assert_eq!(offers(done(Some(true)), seen), [true, false, true]);
    assert_eq!(offers(done(None), seen), [true, false, false], "linked");
    let settled = PrSeen::Read(Some(&merged));
    assert_eq!(offers(done(Some(false)), settled), [true, false, false]);
    let bare = Delivered {
        closes: Some(false),
        ..Delivered::default()
    };
    assert_eq!(offers(bare, PrSeen::Unread), [true, false, false]);
    // Newer work on its way: what it stands on is not to be changed.
    let around = Around {
        delivered: Some(done(Some(false))),
        held: Held::Session(Some(Standing::Working)),
        ..open()
    };
    let next = next_action(None, around);
    assert!(!next.secondary.contains(&Act::LinkPull));
}

#[test]
fn what_a_lookup_left_is_said_until_one_is_linked() {
    use crate::issues::pulls::Lookup;
    let several = Lookup::Offered(vec![pr(PrState::Open, false); 2]);
    let one = Lookup::Offered(vec![pr(PrState::Open, false)]);
    let failed = Lookup::Failed("offline".into());
    let done = |looked, pull| Delivered {
        pull,
        looked: Some(looked),
        ..Delivered::default()
    };
    let next = stands_on(done(&several, None), PrSeen::Unread);
    assert_eq!(next.said.as_deref(), Some("Finished: 2 pull requests fit"));
    assert_eq!(next.primary, Some(Act::LinkPull));
    let next = stands_on(done(&one, None), PrSeen::Unread);
    let asked = format!(
        "Finished: is #{} its pull request?",
        pr(PrState::Open, false).number
    );
    assert_eq!(next.said, Some(asked));
    assert_eq!(next.primary, Some(Act::LinkPull));
    let next = stands_on(done(&several, Some(7)), PrSeen::Unread);
    assert_eq!(next.said.as_deref(), Some("Pull request #7 opened"));
    assert!(next.secondary.contains(&Act::LinkPull));
    let next = stands_on(done(&failed, None), PrSeen::Unread);
    let said = next.said.unwrap();
    assert_eq!(
        said,
        "Finished, looking for its pull request failed: offline"
    );
}
