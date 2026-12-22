//! What the view asks about the work on an issue and does with the answer:
//! the next action follows the task in hand, its pull request is read once
//! for the task and run in hand, and a task's act goes to the shell.

use super::super::actions::Pressed;
use super::super::detail::{Doing, IssueTab};
use super::super::{IssuesView, conversation_of, work::PrRead};
use crate::{IssuesEvent, OnBoard};
use gpui::{Entity, TestAppContext, VisualTestContext};
use onehand_core::connector::fake::Fake;
use onehand_core::connector::{Connector, PrState};
use onehand_core::issues::standing::{Live, Standing};
use onehand_core::issues::work::{ByNumber, OnIssue, Worked, fixture};
use onehand_core::task::work::{Act, Next};
use onehand_core::workbench::KeptIssues;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub(crate) type Told = Rc<RefCell<Vec<IssuesEvent>>>;

pub(crate) struct Rig {
    pub(crate) view: Entity<IssuesView>,
    pub(crate) project: PathBuf,
    pub(crate) told: Told,
}

pub(crate) const TWO_OPEN: &str = r#"{"next": 3, "issues": [
    {"number": 1, "title": "one"}, {"number": 2, "title": "two"}]}"#;
pub(crate) const FIRST_CLOSED: &str = r#"{"next": 3, "issues": [
    {"number": 1, "title": "one", "open": false}, {"number": 2, "title": "two"}]}"#;

fn on(worked: Worked) -> OnIssue {
    OnIssue {
        in_hand: Some(worked),
        ..OnIssue::default()
    }
}

/// A view on a project keeping `issues`, which `work` answers for.
fn rig(
    name: &str,
    issues: &str,
    work: ByNumber,
    connectors: &'static [&'static dyn Connector],
    cx: &mut TestAppContext,
) -> Rig {
    rig_on(name, issues, work, None, connectors, cx)
}

/// A board holding `issues`, read.
pub(crate) fn board_of(issues: &[u64]) -> Option<OnBoard> {
    Some(OnBoard {
        issues: issues.iter().copied().collect(),
        may_start: issues.iter().copied().collect(),
        unqueued: Default::default(),
        refused: None,
    })
}

/// [`rig`], its project's board holding `board` when it has one.
pub(crate) fn rig_on(
    name: &str,
    issues: &str,
    work: ByNumber,
    board: Option<OnBoard>,
    connectors: &'static [&'static dyn Connector],
    cx: &mut TestAppContext,
) -> Rig {
    cx.executor().allow_parking();
    let dir =
        std::env::temp_dir().join(format!("onehand-issues-work-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let file = dir.join("issues.json");
    std::fs::write(&file, issues).unwrap();
    let told: Told = Rc::default();
    let sink = told.clone();
    let view = cx.update(|cx| {
        IssuesView::new(
            connectors,
            Rc::new(|_, _, _| {}),
            Rc::new(move |event, _, _| sink.borrow_mut().push(event)),
            Rc::new(move |_, _| work.clone()),
            Rc::new(move |_, _| board.clone()),
            false,
            cx,
        )
    });
    view.update(cx, |view, cx| {
        let kept = KeptIssues {
            file,
            home: project.clone(),
        };
        view.set_files([(project.clone(), kept)].into(), cx);
        view.set_root(&project, cx);
        let file = view.state_for(&project, cx).unwrap().file.clone();
        file.update(cx, |file, cx| file.load_if_stale(cx));
    });
    settle(cx, |_| true);
    Rig {
        view,
        project,
        told,
    }
}

/// Run the app until `done`, which a read on a thread of its own may take
/// longer than any fixed wait to make true.
fn settle(cx: &mut TestAppContext, done: impl Fn(&TestAppContext) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "the read never landed");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Pick issue `number` and draw what the detail asks about its work.
fn select(rig: &Rig, number: u64, cx: &mut TestAppContext) -> Doing {
    rig.view.update(cx, |view, cx| {
        view.show_issue(number, cx);
        let (work, pr) = view.work_on(&rig.project, number, cx);
        let issue = view
            .issues_of(&rig.project, cx)
            .unwrap()
            .get(number)
            .unwrap()
            .clone();
        Doing {
            next: view.next_of(&issue, Some(&work)),
            finished: issue.finished().map(|f| (f.by.clone(), f.pull.clone())),
            work,
            work_focus: Vec::new(),
            pr,
            session: conversation_of(&issue),
            holder: issue.held().map(|hold| hold.by.clone()),
            page: false,
            publishing: false,
            templates: Vec::new(),
            project: "project".into(),
            tab: IssueTab::Description,
            nav: None,
            board: view.board_offer(&rig.project, number, cx),
            board_starts: false,
            queue: None,
        }
    })
}

fn next_of(rig: &Rig, number: u64, cx: &mut TestAppContext) -> Next {
    select(rig, number, cx).next
}

fn pr_read(rig: &Rig, cx: &mut TestAppContext) -> Option<PrRead> {
    rig.view.read_with(cx, |view, _| view.pr.clone())
}

fn read_landed(rig: &Rig, cx: &mut TestAppContext) {
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, _| {
            view.pr.as_ref().is_some_and(|r| r.read.is_some())
        })
    });
}

fn press(rig: &Rig, act: Act, doing: &Doing, cx: &mut VisualTestContext) {
    let pressed = Pressed::of(act, 1, doing);
    cx.update(|window, app| {
        rig.view
            .update(app, |view, cx| pressed.run(view, window, cx))
    });
    cx.run_until_parked();
}

static OPEN_PR: Fake = Fake {
    pulls: &[("b1", PrState::Open, "https://forge/pr/1")],
    ..Fake::SERVING
};
static OPEN_PR_ON: [&dyn Connector; 1] = [&OPEN_PR];

// Each test that counts or fails reads has a forge of its own: tests run side
// by side, and one forge shared by two would count the other's reads.
static OPEN_PR_UNREAD: Fake = Fake {
    pulls: &[("b1", PrState::Open, "https://forge/pr/1")],
    ..Fake::SERVING
};
static OPEN_PR_UNREAD_ON: [&dyn Connector; 1] = [&OPEN_PR_UNREAD];

#[gpui::test]
fn an_issue_with_a_task_at_work_offers_what_the_task_needs(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::running("t1")))].into();
    let rig = rig("running", TWO_OPEN, work, &[], cx);
    let next = next_of(&rig, 1, cx);
    assert!(next.said.unwrap().starts_with("Working on"));
    assert_eq!(
        next.secondary,
        [Act::OpenSession, Act::Stop, Act::Edit, Act::CloseIssue]
    );
}

#[gpui::test]
fn an_issue_whose_task_was_stopped_can_still_be_worked_on(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::stopped("t1")))].into();
    let rig = rig("stopped", TWO_OPEN, work, &[], cx);
    let next = next_of(&rig, 1, cx);
    assert_eq!(next.primary, None);
    assert_eq!(
        next.secondary,
        [Act::WorkOnIssue, Act::StartTask, Act::Edit, Act::CloseIssue]
    );
}

#[gpui::test]
fn a_done_task_reads_its_pull_request_once_when_the_issue_is_opened(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::done("t1", "b1", "Forge")))].into();
    let rig = rig("once", TWO_OPEN, work, &OPEN_PR_ON, cx);
    select(&rig, 1, cx);
    read_landed(&rig, cx);
    assert_eq!(OPEN_PR.pull_request_reads(), 1);
    assert_eq!(next_of(&rig, 1, cx).primary, Some(Act::OpenPullRequest));
    select(&rig, 1, cx);
    cx.run_until_parked();
    assert_eq!(OPEN_PR.pull_request_reads(), 1);
    // A second read started but not yet run would leave none kept.
    assert!(
        pr_read(&rig, cx).is_some_and(|read| read.read.is_some()),
        "the read was asked for again"
    );
}

static OPEN_PR_AGAIN: Fake = Fake {
    pulls: &[("b1", PrState::Open, "https://forge/pr/1")],
    ..Fake::SERVING
};
static OPEN_PR_AGAIN_ON: [&dyn Connector; 1] = [&OPEN_PR_AGAIN];

#[gpui::test]
fn opening_an_issue_again_after_another_reads_its_pull_request_again(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::done("t1", "b1", "Forge")))].into();
    let rig = rig("again", TWO_OPEN, work, &OPEN_PR_AGAIN_ON, cx);
    select(&rig, 1, cx);
    read_landed(&rig, cx);
    assert_eq!(OPEN_PR_AGAIN.pull_request_reads(), 1);
    // The second issue has no task, so nothing of its own is read.
    select(&rig, 2, cx);
    select(&rig, 1, cx);
    settle(cx, |_| OPEN_PR_AGAIN.pull_request_reads() == 2);
}

static TWO_PRS: Fake = Fake {
    pulls: &[
        ("b1", PrState::Open, "https://forge/pr/1"),
        ("b2", PrState::Open, "https://forge/pr/2"),
    ],
    ..Fake::SERVING
};
static TWO_PRS_ON: [&dyn Connector; 1] = [&TWO_PRS];

#[gpui::test]
fn an_answer_for_another_selection_is_dropped(cx: &mut TestAppContext) {
    let work = [
        (1, on(fixture::done("task-of-1", "b1", "Forge"))),
        (2, on(fixture::done("task-of-2", "b2", "Forge"))),
    ]
    .into();
    let rig = rig("dropped", TWO_OPEN, work, &TWO_PRS_ON, cx);
    select(&rig, 1, cx);
    let first = pr_read(&rig, cx).unwrap().key;
    select(&rig, 2, cx);
    // The first read lands late, after the second selection is in hand.
    rig.view.update(cx, |view, cx| {
        view.landed(&first, Err("stale".into()), cx);
    });
    let held = pr_read(&rig, cx).unwrap();
    assert_eq!(held.key.0, "task-of-2");
    assert!(held.read.is_none(), "the stale answer was kept");
    settle(cx, |_| TWO_PRS.pull_request_reads() == 2);
    read_landed(&rig, cx);
    let url = pr_read(&rig, cx)
        .unwrap()
        .read
        .unwrap()
        .unwrap()
        .unwrap()
        .url;
    assert_eq!(url, "https://forge/pr/2");
}

static NOT_SIGNED_IN: Fake = Fake {
    read_fails: Some("gh: not signed in"),
    ..Fake::SERVING
};
static NOT_SIGNED_IN_ON: [&dyn Connector; 1] = [&NOT_SIGNED_IN];

static NOT_SIGNED_IN_KEPT: Fake = Fake {
    read_fails: Some("gh: not signed in"),
    ..Fake::SERVING
};
static NOT_SIGNED_IN_KEPT_ON: [&dyn Connector; 1] = [&NOT_SIGNED_IN_KEPT];

#[gpui::test]
fn a_read_that_fails_says_why_and_offers_refresh(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::done("t1", "b1", "Forge")))].into();
    let rig = rig("failed", TWO_OPEN, work, &NOT_SIGNED_IN_ON, cx);
    select(&rig, 1, cx);
    read_landed(&rig, cx);
    let next = next_of(&rig, 1, cx);
    assert_eq!(
        next.said.unwrap(),
        "The pull request could not be read: gh: not signed in"
    );
    assert_eq!(next.primary, Some(Act::Refresh));
    // Refresh asks the forge again.
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::Refresh, &doing, window);
    select(&rig, 1, cx);
    settle(cx, |_| NOT_SIGNED_IN.pull_request_reads() == 2);
}

#[gpui::test]
fn a_closed_issue_whose_task_still_works_says_so(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::running("t1")))].into();
    let rig = rig("closed", FIRST_CLOSED, work, &[], cx);
    let next = next_of(&rig, 1, cx);
    assert_eq!(next.said.as_deref(), Some("Closed, its work still runs"));
}

#[gpui::test]
fn pressing_a_tasks_act_tells_the_shell_which_task(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::running("t1")))].into();
    let rig = rig("press", TWO_OPEN, work, &[], cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::Stop, &doing, window);
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::Task { id, act: Act::Stop }) if id == "t1"
    ));
}

#[gpui::test]
fn the_pull_request_opens_at_the_kept_address_before_its_read_lands(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::done("t1", "b1", "Forge")))].into();
    let rig = rig("kept-unread", TWO_OPEN, work, &OPEN_PR_UNREAD_ON, cx);
    let doing = select(&rig, 1, cx);
    assert!(doing.pr.as_ref().is_some_and(|pr| pr.read.is_none()));
    let window = cx.add_empty_window();
    press(&rig, Act::OpenPullRequest, &doing, window);
    assert_eq!(cx.opened_url().as_deref(), Some("https://forge/kept/1"));
}

#[gpui::test]
fn the_pull_request_opens_at_the_kept_address_after_its_read_fails(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::done("t1", "b1", "Forge")))].into();
    let rig = rig("kept-failed", TWO_OPEN, work, &NOT_SIGNED_IN_KEPT_ON, cx);
    select(&rig, 1, cx);
    read_landed(&rig, cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::OpenPullRequest, &doing, window);
    assert_eq!(cx.opened_url().as_deref(), Some("https://forge/kept/1"));
}

#[gpui::test]
fn a_pull_request_with_no_address_known_says_so(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::running("t1")))].into();
    let rig = rig("no-address", TWO_OPEN, work, &[], cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::OpenPullRequest, &doing, window);
    assert!(rig.view.read_with(cx, |view, _| view.failed.is_some()));
}

fn board_offer(rig: &Rig, number: u64, cx: &mut TestAppContext) -> Option<Result<(), String>> {
    select(rig, number, cx).board
}

#[gpui::test]
fn an_issue_of_a_project_with_no_board_offers_no_add_to_board(cx: &mut TestAppContext) {
    let rig = rig_on("no-board", TWO_OPEN, ByNumber::new(), None, &[], cx);
    assert_eq!(board_offer(&rig, 2, cx), None);
}

#[gpui::test]
fn an_issue_on_the_board_refuses_add_to_board(cx: &mut TestAppContext) {
    let rig = rig_on(
        "on-board",
        TWO_OPEN,
        ByNumber::new(),
        board_of(&[1]),
        &[],
        cx,
    );
    assert_eq!(board_offer(&rig, 1, cx), Some(Err("On the board".into())));
    assert_eq!(board_offer(&rig, 2, cx), Some(Ok(())));
}

#[gpui::test]
fn a_closed_issue_refuses_add_to_board_in_cores_words(cx: &mut TestAppContext) {
    let rig = rig_on(
        "closed-board",
        FIRST_CLOSED,
        ByNumber::new(),
        board_of(&[]),
        &[],
        cx,
    );
    assert_eq!(
        board_offer(&rig, 1, cx),
        Some(Err("Only an open issue can go on the board".into()))
    );
}

#[gpui::test]
fn pressing_add_to_board_tells_the_shell_which_issue(cx: &mut TestAppContext) {
    let rig = rig_on(
        "add-board",
        TWO_OPEN,
        ByNumber::new(),
        board_of(&[]),
        &[],
        cx,
    );
    select(&rig, 2, cx);
    let window = cx.add_empty_window();
    window.update(|window, app| {
        rig.view
            .update(app, |view, cx| view.add_to_board(2, window, cx))
    });
    window.run_until_parked();
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::AddToBoard { root, number: 2 }) if *root == rig.project
    ));
}

#[gpui::test]
fn a_board_that_cannot_be_read_refuses_add_to_board_saying_why(cx: &mut TestAppContext) {
    let board = Some(OnBoard {
        issues: Default::default(),
        may_start: Default::default(),
        unqueued: Default::default(),
        refused: Some("Its board cannot be read: bad".into()),
    });
    let rig = rig_on("unread-board", TWO_OPEN, ByNumber::new(), board, &[], cx);
    assert_eq!(
        board_offer(&rig, 2, cx),
        Some(Err("Its board cannot be read: bad".into()))
    );
}

/// Issue `number` as the view keeps it once the write has landed.
fn kept_issue(rig: &Rig, number: u64, cx: &mut TestAppContext) -> onehand_core::issues::LocalIssue {
    rig.view.update(cx, |view, cx| {
        view.issues_of(&rig.project, cx)
            .unwrap()
            .get(number)
            .unwrap()
            .clone()
    })
}

#[gpui::test]
fn closing_an_issue_shows_at_once_and_is_written(cx: &mut TestAppContext) {
    let rig = rig("close", TWO_OPEN, ByNumber::new(), &[], cx);
    let doing = select(&rig, 1, cx);
    let file = rig.view.read_with(cx, |view, _| view.file().unwrap().1);
    let window = cx.add_empty_window();
    press(&rig, Act::CloseIssue, &doing, window);
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, cx| {
            view.issues_of(&rig.project, cx)
                .and_then(|kept| kept.get(1))
                .is_some_and(|issue| !issue.open())
        })
    });
    let issue = kept_issue(&rig, 1, cx);
    assert_eq!(issue.notes().last().unwrap().text, "Closed by you");
    let open_on_disk = |open| {
        let file = file.clone();
        move |_: &TestAppContext| {
            onehand_core::issues::load_blocking(&file)
                .is_ok_and(|kept| kept.get(1).unwrap().open() == open)
        }
    };
    settle(cx, open_on_disk(false));
    // Closed, it offers the way back.
    let doing = select(&rig, 1, cx);
    assert_eq!(doing.next.secondary.last(), Some(&Act::ReopenIssue));
    let window = cx.add_empty_window();
    press(&rig, Act::ReopenIssue, &doing, window);
    settle(cx, open_on_disk(true));
}

/// Issue 1 held by task `t1`'s run `r`, issue 2 by a session in `c9`.
const HELD: &str = r#"{"next": 3, "issues": [
    {"number": 1, "title": "one", "open": true,
     "held": {"by": {"kind": "task", "task": "t1", "run": "r"}, "since": 1}},
    {"number": 2, "title": "two", "open": true,
     "held": {"by": {"kind": "session", "conversation": "c9"}, "since": 1}}]}"#;

#[gpui::test]
fn pressing_start_task_tells_the_shell_which_issue(cx: &mut TestAppContext) {
    let rig = rig("start-task", TWO_OPEN, ByNumber::new(), &[], cx);
    let next = next_of(&rig, 2, cx);
    assert_eq!(
        next.secondary,
        [Act::WorkOnIssue, Act::StartTask, Act::Edit, Act::CloseIssue]
    );
    let doing = select(&rig, 2, cx);
    let window = cx.add_empty_window();
    let pressed = Pressed::of(Act::StartTask, 2, &doing);
    window.update(|window, app| {
        rig.view
            .update(app, |view, cx| pressed.run(view, window, cx))
    });
    window.run_until_parked();
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::StartTask { root, number: 2, title, closes_itself: false })
            if *root == rig.project && title == "two"
    ));
}

/// An issue a forge closes, linked to the forge its file is kept in step
/// with, is said so to the shell, whose dialog says the run will not close it.
#[gpui::test]
fn start_task_on_an_issue_a_forge_closes_says_so(cx: &mut TestAppContext) {
    let synced = r##"{"next": 2, "synced_with": "GitHub", "issues": [
        {"number": 1, "title": "one", "link": {"connector": "GitHub", "key": "6",
         "reference": "#6", "base": {"title": "", "open": true}}}]}"##;
    let rig = rig("start-task-forge", synced, ByNumber::new(), &[], cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    let pressed = Pressed::of(Act::StartTask, 1, &doing);
    window.update(|window, app| {
        rig.view
            .update(app, |view, cx| pressed.run(view, window, cx))
    });
    window.run_until_parked();
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::StartTask {
            number: 1,
            closes_itself: true,
            ..
        })
    ));
}

#[gpui::test]
fn an_issue_held_by_a_task_at_work_refuses_hand_on(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::running("t1")))].into();
    let rig = rig("held-at-work", HELD, work, &[], cx);
    let next = next_of(&rig, 1, cx);
    assert!(next.secondary.contains(&Act::HandOn));
    assert!(!next.secondary.contains(&Act::StartTask));
    assert_eq!(
        next.refused(Act::HandOn),
        Some("It is at work: Stop it first")
    );
}

/// Whether issue `number`'s file on disk still says it is held.
fn held_on_disk(rig: &Rig, number: u64, cx: &TestAppContext) -> bool {
    let file = rig.view.read_with(cx, |view, _| view.file().unwrap().1);
    let kept = onehand_core::issues::load_blocking(&file).unwrap();
    kept.get(number).unwrap().held().is_some()
}

#[gpui::test]
fn closing_while_the_holding_task_is_at_work_is_refused(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::running("t1")))].into();
    let rig = rig("close-at-work", HELD, work, &[], cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::CloseIssue, &doing, window);
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, _| view.failed.is_some())
    });
    let failed = rig.view.read_with(cx, |view, _| view.failed.clone());
    assert_eq!(failed.unwrap().1, "It is at work: Stop it first");
    assert!(held_on_disk(&rig, 1, cx));
    assert!(kept_issue(&rig, 1, cx).open());
}

#[gpui::test]
fn closing_once_the_holding_task_is_at_rest_lets_it_go(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::stopped("t1")))].into();
    let rig = rig("close-at-rest", HELD, work, &[], cx);
    let doing = select(&rig, 1, cx);
    assert_eq!(doing.next.refused(Act::CloseIssue), None);
    let window = cx.add_empty_window();
    press(&rig, Act::CloseIssue, &doing, window);
    settle(cx, |cx| !held_on_disk(&rig, 1, cx));
    assert!(!kept_issue(&rig, 1, cx).open());
}

#[gpui::test]
fn hand_on_at_rest_lets_the_issue_go(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::stopped("t1")))].into();
    let rig = rig("hand-on", HELD, work, &[], cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::HandOn, &doing, window);
    settle(cx, |cx| !held_on_disk(&rig, 1, cx));
    // The shell hears it once it is written, so the board looks again.
    settle(cx, |_| {
        matches!(rig.told.borrow().last(),
            Some(IssuesEvent::LookAtBoard { root }) if *root == rig.project)
    });
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::LookAtBoard { .. })
    ));
}

/// The session on `c9`, which holds issue 2, stands at `standing`.
fn stands(rig: &Rig, standing: Standing, cx: &mut TestAppContext) {
    let mut live = Live::default();
    live.add("c9".into(), standing);
    rig.view.update(cx, |view, cx| view.set_live(&live, cx));
}

/// Drawn while the session had stopped, pressed once it works again: read
/// at the press, so refused, and the issue stays as it was. Pressed when it
/// has stopped for good, the issue is free and keeps the session's result.
#[gpui::test]
fn finish_reads_the_session_at_the_press(cx: &mut TestAppContext) {
    let rig = rig("finish", HELD, ByNumber::new(), &[], cx);
    stands(&rig, Standing::Stopped, cx);
    let doing = select(&rig, 2, cx);
    let before = kept_issue(&rig, 2, cx);
    let finish = |cx: &mut TestAppContext| {
        let pressed = Pressed::of(Act::FinishWork, 2, &doing);
        cx.add_empty_window().update(|window, app| {
            rig.view
                .update(app, |view, cx| pressed.run(view, window, cx))
        });
    };
    stands(&rig, Standing::Working, cx);
    finish(cx);
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, _| view.failed.is_some())
    });
    let failed = rig.view.read_with(cx, |view, _| view.failed.clone());
    assert_eq!(failed.unwrap().1, "Its session is still working");
    assert_eq!(kept_issue(&rig, 2, cx), before);
    stands(&rig, Standing::Stopped, cx);
    finish(cx);
    settle(cx, |cx| !held_on_disk(&rig, 2, cx));
    let issue = kept_issue(&rig, 2, cx);
    assert!(issue.open());
    assert_eq!(issue.finished().unwrap().by.conversation(), Some("c9"));
    // Written, it is told to look for the pull request that session opened.
    settle(cx, |_| {
        matches!(rig.told.borrow().last(),
            Some(IssuesEvent::LookUpPull { number: 2, conversation, .. }) if conversation == "c9")
    });
}

/// A row says a session works it only while it does, and carries the bell
/// while that session needs a person, in that session's words.
#[gpui::test]
fn a_row_is_marked_by_its_sessions_standing(cx: &mut TestAppContext) {
    use super::super::detail::work::mark_said;
    let rig = rig("session-mark", HELD, ByNumber::new(), &[], cx);
    for (standing, said) in [
        (Standing::Starting, None),
        (Standing::Failed, Some("Its session failed")),
        (Standing::Waiting, Some("Its session needs you")),
        (Standing::Working, None),
        (Standing::Stopped, None),
        (Standing::Closed, None),
    ] {
        stands(&rig, standing, cx);
        let issue = kept_issue(&rig, 2, cx);
        let next = (rig.view).read_with(cx, |view, _| view.next_of(&issue, None));
        assert_eq!(next.mark.map(mark_said), said, "{standing:?}");
    }
}

#[gpui::test]
fn an_issue_a_session_holds_says_so_and_opens_it(cx: &mut TestAppContext) {
    let rig = rig("session-held", HELD, ByNumber::new(), &[], cx);
    // Open in no window, it is resumed; open in one, shown: the same way in.
    let next = next_of(&rig, 2, cx);
    assert_eq!(next.said.as_deref(), Some("Its session is closed"));
    assert_eq!(next.secondary[0], Act::ResumeSession);
    stands(&rig, Standing::Stopped, cx);
    let next = next_of(&rig, 2, cx);
    assert_eq!(next.said.as_deref(), Some("Its session has stopped"));
    assert_eq!(
        next.secondary,
        [
            Act::OpenWorkingSession,
            Act::FinishWork,
            Act::HandOn,
            Act::Edit,
            Act::CloseIssue
        ]
    );
    let doing = select(&rig, 2, cx);
    let window = cx.add_empty_window();
    let pressed = Pressed::of(Act::ResumeSession, 2, &doing);
    window.update(|window, app| {
        rig.view
            .update(app, |view, cx| pressed.run(view, window, cx))
    });
    window.run_until_parked();
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::OpenConversation(c)) if c == "c9"
    ));
}

#[gpui::test]
fn hand_on_pressed_while_its_task_is_at_work_leaves_the_hold(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::running("t1")))].into();
    let rig = rig("hand-on-at-work", HELD, work, &[], cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::HandOn, &doing, window);
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, _| view.failed.is_some())
    });
    let failed = rig.view.read_with(cx, |view, _| view.failed.clone());
    assert_eq!(failed.unwrap().1, "It is at work: Stop it first");
    assert!(held_on_disk(&rig, 1, cx));
    assert!(rig.told.borrow().is_empty(), "nothing was handed on");
}

/// A menu left open while other work took the issue: its *Hand on* was for
/// the holder it was drawn with, and the new one keeps the issue.
#[gpui::test]
fn hand_on_drawn_for_an_earlier_holder_leaves_the_new_one(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::stopped("t1")))].into();
    let rig = rig("hand-on-stale", HELD, work, &[], cx);
    let mut doing = select(&rig, 1, cx);
    doing.holder = Some(onehand_core::issues::link::take_for("t0", "r"));
    let window = cx.add_empty_window();
    for act in [Act::HandOn, Act::CloseIssue] {
        rig.view.update(window, |view, _| view.failed = None);
        press(&rig, act, &doing, window);
        settle(window, |cx| {
            rig.view.read_with(cx, |view, _| view.failed.is_some())
        });
        let failed = rig.view.read_with(window, |view, _| view.failed.clone());
        assert_eq!(failed.unwrap().1, "#1 was taken by other work meanwhile");
        assert!(held_on_disk(&rig, 1, window));
    }
}

/// Issue 1 free, standing on what its done task delivered; issue 2 held by
/// its task's run.
const DELIVERED: &str = r#"{"next": 3, "issues": [
    {"number": 1, "title": "one", "finished": {"by": {"kind": "task", "task": "t1", "run": "r"},
     "pull": {"number": 1, "url": "https://forge/kept/1"}}},
    {"number": 2, "title": "two",
     "held": {"by": {"kind": "task", "task": "t2", "run": "r"}, "since": 1}}]}"#;

/// A merge closes nothing by itself: the issue stays open, and closing it is
/// the one thing to press.
#[gpui::test]
fn an_issue_whose_pull_request_merged_offers_closing_it(cx: &mut TestAppContext) {
    let mut merged = on(fixture::done("t1", "b1", "Forge"));
    let read = onehand_core::connector::fake::pull(PrState::Merged, "https://forge/kept/1");
    merged.pull = Some(onehand_core::issues::work::OnPull {
        known: Some(onehand_core::issues::pulls::drive::Known {
            last: Some((read, 1)),
            ..Default::default()
        }),
        ..Default::default()
    });
    let work = [(1, merged), (2, on(fixture::running("t2")))].into();
    let rig = rig("merged", DELIVERED, work, &[], cx);
    assert_ne!(next_of(&rig, 2, cx).primary, Some(Act::CloseIssue));
    let doing = select(&rig, 1, cx);
    assert_eq!(doing.next.said.as_deref(), Some("#1 merged"));
    assert_eq!(doing.next.primary, Some(Act::CloseIssue));
    assert!(kept_issue(&rig, 1, cx).open());
    let window = cx.add_empty_window();
    press(&rig, Act::CloseIssue, &doing, window);
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, cx| {
            view.issues_of(&rig.project, cx)
                .and_then(|kept| kept.get(1))
                .is_some_and(|issue| !issue.open())
        })
    });
    let issue = kept_issue(&rig, 1, cx);
    assert_eq!(issue.finished(), None);
    assert_eq!(issue.notes().last().unwrap().text, "Closed by you");
}

/// The files a body names are drawn under it without the view reading
/// itself mid-draw, which panics.
#[gpui::test]
fn an_issue_naming_a_file_draws_its_files(cx: &mut TestAppContext) {
    let names = r#"{"next": 2, "issues": [
        {"number": 1, "title": "one", "body": "Look at src/main.rs please."}]}"#;
    cx.update(onehand_ui::init);
    let rig = rig("names-file", names, ByNumber::default(), &[], cx);
    std::fs::create_dir_all(rig.project.join("src")).unwrap();
    std::fs::write(rig.project.join("src/main.rs"), "").unwrap();
    rig.view.update(cx, |view, cx| view.show_issue(1, cx));
    let window = cx.add_empty_window();
    let draw = |window: &mut VisualTestContext| {
        window.update(|window, app| {
            rig.view.update(app, |view, cx| {
                use gpui::{IntoElement as _, Render as _};
                view.render(window, cx).into_any_element();
            })
        });
        window.run_until_parked();
    };
    // The first draw finds the files off the UI loop; the second draws them.
    draw(window);
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, _| {
            view.roots[&rig.project]
                .body
                .as_ref()
                .is_some_and(|body| !body.files.is_empty())
        })
    });
    let window = cx.add_empty_window();
    draw(window);
}

/// Four issues held, as an issue is where *Hand on* says what follows: two
/// by sessions, accepted before they took them, one by a session nobody
/// accepted, and one accepted that a task holds, as one cut off does.
const HELD_ON_BOARD: &str = r#"{"next": 5, "issues": [
    {"number": 1, "title": "one", "open_as": "ready",
     "held": {"by": {"kind": "session", "conversation": "c1"}, "since": 1}},
    {"number": 2, "title": "two", "open_as": "ready",
     "held": {"by": {"kind": "session", "conversation": "c2"}, "since": 1}},
    {"number": 3, "title": "three",
     "held": {"by": {"kind": "session", "conversation": "c3"}, "since": 1}},
    {"number": 4, "title": "four", "open_as": "ready",
     "held": {"by": {"kind": "task", "task": "t4", "run": "r"}, "since": 1}}]}"#;

#[gpui::test]
fn an_issue_waiting_on_the_board_says_the_board_may_start_it(cx: &mut TestAppContext) {
    let board = board_of(&[2, 3, 4]);
    let rig = rig_on("may-start", HELD_ON_BOARD, ByNumber::new(), board, &[], cx);
    let starts = |number, cx: &mut TestAppContext| {
        let issue = kept_issue(&rig, number, cx);
        rig.view
            .read_with(cx, |view, cx| view.board_starts(&rig.project, &issue, cx))
    };
    assert!(starts(2, cx));
    assert!(!starts(1, cx), "off the board");
    assert!(!starts(3, cx), "nobody accepted it");
    assert!(!starts(4, cx), "a task takes the acceptance with it");
}

/// The pull request read for one task never speaks for the next one, which
/// opened none.
#[gpui::test]
fn a_read_pull_request_never_speaks_for_a_newer_task(cx: &mut TestAppContext) {
    static NEWER: Fake = Fake {
        pulls: &[("b1", PrState::Open, "https://forge/pr/1")],
        ..Fake::SERVING
    };
    static NEWER_ON: [&dyn Connector; 1] = [&NEWER];
    let work = [(1, on(fixture::done("t1", "b1", "Forge")))].into();
    let rig = rig("newer-task", TWO_OPEN, work, &NEWER_ON, cx);
    select(&rig, 1, cx);
    read_landed(&rig, cx);
    let issue = kept_issue(&rig, 1, cx);
    let read = |work: Worked| {
        rig.view
            .read_with(cx, |view, _| view.next_of(&issue, Some(&on(work))))
    };
    let old = read(fixture::done("t1", "b1", "Forge"));
    assert_eq!(old.primary, Some(Act::OpenPullRequest));
    let newer = read(fixture::stopped("t2"));
    assert!(!newer.secondary.contains(&Act::OpenPullRequest));
    assert_ne!(newer.primary, Some(Act::OpenPullRequest));
    assert_eq!(newer.said, {
        rig.view.update(cx, |view, _| view.pr = None);
        let issue = kept_issue(&rig, 1, cx);
        let on = on(fixture::stopped("t2"));
        (rig.view
            .read_with(cx, |view, _| view.next_of(&issue, Some(&on))))
        .said
    });
}

/// The merge of an earlier pull request, read while newer work is on its way
/// or could not start, closes nothing and offers no close: the newer work's
/// own line stands, the older pull request still at hand.
#[gpui::test]
fn an_older_merge_never_closes_an_issue_being_started_again(cx: &mut TestAppContext) {
    static MERGED: Fake = Fake {
        pulls: &[("b1", PrState::Merged, "https://forge/pr/1")],
        ..Fake::SERVING
    };
    static MERGED_ON: [&dyn Connector; 1] = [&MERGED];
    let starting = DELIVERED.replacen(
        r#""title": "one","#,
        r#""title": "one", "held": {"by": {"kind": "task", "task": "t9", "run": "r"}, "since": 1},"#,
        1,
    );
    for (name, newer) in [
        ("older-merge-running", fixture::running("t9")),
        ("older-merge-stopped", fixture::stopped("t9")),
    ] {
        // Read for the older task before the newer one was in hand.
        let mut work = on(newer);
        work.earlier.push(fixture::done("t1", "b1", "Forge"));
        let rig = rig(name, &starting, [(1, work)].into(), &MERGED_ON, cx);
        select(&rig, 1, cx);
        let ask = fixture::done("t1", "b1", "Forge").pull_request.unwrap();
        let mut read = PrRead::asked(&ask);
        let key = read.key.clone();
        let answer = MERGED.pull_request_for_blocking(&ask.repo, &ask.branch);
        // Late: nothing asks for it any more, so it lands nowhere.
        rig.view
            .update(cx, |view, cx| view.landed(&key, answer.clone(), cx));
        assert!(pr_read(&rig, cx).is_none());
        // Landed just before, it speaks only for the older task.
        assert!(read.land(&key, answer));
        rig.view.update(cx, |view, _| view.pr = Some(read));
        let issue = kept_issue(&rig, 1, cx);
        let on = on(match name {
            "older-merge-running" => fixture::running("t9"),
            _ => fixture::stopped("t9"),
        });
        let next = rig
            .view
            .read_with(cx, |view, _| view.next_of(&issue, Some(&on)));
        assert_ne!(next.primary, Some(Act::CloseIssue), "{name}");
        assert!(!next.said.unwrap().contains("merged"), "{name}");
        assert!(next.secondary.contains(&Act::OpenPullRequest), "{name}");
        let kept = kept_issue(&rig, 1, cx);
        assert!(kept.open() && kept.finished().is_some(), "{name}");
    }
}

/// Issue 1, free, standing on pull request 8 of the session on `c1`.
const ON_PULL: &str = r#"{"next": 2, "issues": [
    {"number": 1, "title": "one", "open": true,
     "finished": {"by": {"kind": "session", "conversation": "c1"},
                  "pull": {"number": 8, "url": "https://forge/pr/8"}}}]}"#;

/// Drawn on an issue standing on a pull request, the detail has it read
/// again, once, and never asks by the branch.
#[gpui::test]
fn opening_an_issue_has_what_it_stands_on_read_again(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::done("t1", "b1", "Forge")))].into();
    let rig = rig("read-pull", ON_PULL, work, &[], cx);
    cx.update(onehand_ui::init);
    let window = cx.add_empty_window();
    window.update(|window, app| {
        rig.view.update(app, |view, cx| {
            view.show_issue(1, cx);
            let issues = view.issues_of(&rig.project, cx).unwrap().clone();
            for _ in 0..2 {
                view.detail(&rig.project, &issues, None, window, cx);
            }
            assert!(view.pr.is_none());
        })
    });
    window.run_until_parked();
    let told = rig.told.borrow();
    assert_eq!(told.len(), 1);
    assert!(matches!(
        told.last(),
        Some(IssuesEvent::ReadPull { url }) if url == "https://forge/pr/8"
    ));
}

/// What is offered on a result acts on that result: *Close issue when merged*
/// is written, then the pull requests looked at, and *Link pull request…*
/// and *Refresh* name it to the shell.
#[gpui::test]
fn what_a_result_offers_names_that_result(cx: &mut TestAppContext) {
    let rig = rig("result-acts", ON_PULL, ByNumber::new(), &[], cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::LinkPull, &doing, window);
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::LinkPull {
            number: 1, by, current: Some(current), closes: false, closes_itself: false, ..
        }) if by.conversation() == Some("c1") && current.number == 8
    ));
    press(&rig, Act::Refresh, &doing, window);
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::ReadPull { url }) if url == "https://forge/pr/8"
    ));
    press(&rig, Act::CloseWhenMerged, &doing, window);
    settle(cx, |_| {
        matches!(rig.told.borrow().last(), Some(IssuesEvent::LookAtPulls))
    });
    let file = rig.view.read_with(cx, |view, _| view.file().unwrap().1);
    assert!(
        std::fs::read_to_string(file)
            .unwrap()
            .contains("close_on_merge")
    );
}
