//! What the view asks about the work on an issue and does with the answer:
//! the next action follows the task in hand, its pull request is read once
//! for the task and run in hand, and a task's act goes to the shell.

use super::super::actions::{self, Pressed};
use super::super::detail::{Doing, IssueTab};
use super::super::{IssuesView, conversation_holding, work::PrRead};
use crate::{IssuesEvent, OnBoard};
use gpui::{Entity, TestAppContext, VisualTestContext};
use onehand_core::connector::fake::Fake;
use onehand_core::connector::{Connector, PrState};
use onehand_core::issues::standing::{Live, Standing};
use onehand_core::issues::work::{ByNumber, OnIssue, Worked, fixture};
use onehand_core::task::work::{Act, Held, Next};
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
        earlier: Vec::new(),
        earlier_left_out: 0,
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
            .cloned();
        Doing {
            work,
            work_focus: Vec::new(),
            pr,
            session: issue.as_ref().and_then(conversation_holding),
            holder: issue.and_then(|issue| Some(issue.held()?.by.clone())),
            held: view.held(&rig.project, number, cx),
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
    let doing = select(rig, number, cx);
    rig.view.update(cx, |view, cx| {
        let issue = view
            .issues_of(&rig.project, cx)
            .unwrap()
            .get(number)
            .unwrap()
            .clone();
        actions::next_for(&issue, &doing)
    })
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
    assert_eq!(next.secondary, [Act::OpenSession, Act::Stop, Act::Edit]);
}

#[gpui::test]
fn an_issue_whose_task_was_stopped_can_still_be_worked_on(cx: &mut TestAppContext) {
    let work = [(1, on(fixture::stopped("t1")))].into();
    let rig = rig("stopped", TWO_OPEN, work, &[], cx);
    let next = next_of(&rig, 1, cx);
    assert_eq!(next.primary, None);
    assert_eq!(
        next.secondary,
        [Act::WorkOnIssue, Act::StartTask, Act::Edit]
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
    assert!(next_of(&rig, 1, cx).still_active);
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
fn picking_ready_on_a_new_issue_marks_it_ready(cx: &mut TestAppContext) {
    use onehand_core::issues::{OpenAs, State};
    let rig = rig("mark-ready", TWO_OPEN, ByNumber::new(), &[], cx);
    select(&rig, 1, cx);
    assert_eq!(kept_issue(&rig, 1, cx).state(), State::Open(OpenAs::New));
    let seen = kept_issue(&rig, 1, cx).held().map(|hold| hold.by.clone());
    rig.view.update(cx, |view, cx| {
        view.set_state(1, State::Open(OpenAs::Ready), seen, cx)
    });
    let file = rig.view.read_with(cx, |view, _| view.file().unwrap().1);
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, cx| {
            view.issues_of(&rig.project, cx)
                .and_then(|kept| kept.get(1))
                .is_some_and(|issue| !issue.notes().is_empty())
        })
    });
    let issue = kept_issue(&rig, 1, cx);
    assert_eq!(issue.state(), State::Open(OpenAs::Ready));
    assert_eq!(issue.notes().last().unwrap().text, "Marked Ready");
    // Shown first, then written: the file follows.
    settle(cx, |_| {
        onehand_core::issues::load_blocking(&file)
            .is_ok_and(|kept| kept.get(1).unwrap().state() == State::Open(OpenAs::Ready))
    });
}

#[gpui::test]
fn picking_the_current_state_writes_nothing(cx: &mut TestAppContext) {
    use onehand_core::issues::{OpenAs, State};
    let rig = rig("mark-same", TWO_OPEN, ByNumber::new(), &[], cx);
    select(&rig, 1, cx);
    let file = rig.view.read_with(cx, |view, _| view.file().unwrap().1);
    let before = std::fs::read(&file).unwrap();
    let seen = kept_issue(&rig, 1, cx).held().map(|hold| hold.by.clone());
    rig.view.update(cx, |view, cx| {
        view.set_state(1, State::Open(OpenAs::New), seen, cx)
    });
    // Long enough for a write, were one made, to land.
    for _ in 0..30 {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    let issue = kept_issue(&rig, 1, cx);
    assert_eq!(issue.state(), State::Open(OpenAs::New));
    assert!(issue.notes().is_empty());
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

/// Issue 1 held by task `t1`'s run `r`, issue 2 by a session in `c9`.
const HELD: &str = r#"{"next": 3, "issues": [
    {"number": 1, "title": "one", "open_as": "in_progress",
     "held": {"by": {"kind": "task", "task": "t1", "run": "r"}, "since": 1}},
    {"number": 2, "title": "two", "open_as": "in_progress",
     "held": {"by": {"kind": "session", "conversation": "c9"}, "since": 1}}]}"#;

#[gpui::test]
fn pressing_start_task_tells_the_shell_which_issue(cx: &mut TestAppContext) {
    let rig = rig("start-task", TWO_OPEN, ByNumber::new(), &[], cx);
    let next = next_of(&rig, 2, cx);
    assert_eq!(
        next.secondary,
        [Act::WorkOnIssue, Act::StartTask, Act::Edit]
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
fn marking_new_while_the_holding_task_is_at_work_is_refused(cx: &mut TestAppContext) {
    use onehand_core::issues::{OpenAs, State};
    let work = [(1, on(fixture::running("t1")))].into();
    let rig = rig("mark-at-work", HELD, work, &[], cx);
    select(&rig, 1, cx);
    let seen = kept_issue(&rig, 1, cx).held().map(|hold| hold.by.clone());
    rig.view.update(cx, |view, cx| {
        view.set_state(1, State::Open(OpenAs::New), seen, cx)
    });
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, _| view.failed.is_some())
    });
    let failed = rig.view.read_with(cx, |view, _| view.failed.clone());
    assert_eq!(failed.unwrap().1, "It is at work: Stop it first");
    assert!(held_on_disk(&rig, 1, cx));
    assert_eq!(
        kept_issue(&rig, 1, cx).state(),
        State::Open(OpenAs::InProgress)
    );
}

#[gpui::test]
fn marking_new_once_the_holding_task_is_at_rest_lets_it_go(cx: &mut TestAppContext) {
    use onehand_core::issues::{OpenAs, State};
    let work = [(1, on(fixture::stopped("t1")))].into();
    let rig = rig("mark-at-rest", HELD, work, &[], cx);
    select(&rig, 1, cx);
    assert_eq!(next_of(&rig, 1, cx).refused(Act::HandOn), None);
    let seen = kept_issue(&rig, 1, cx).held().map(|hold| hold.by.clone());
    rig.view.update(cx, |view, cx| {
        view.set_state(1, State::Open(OpenAs::New), seen, cx)
    });
    settle(cx, |cx| !held_on_disk(&rig, 1, cx));
    assert_eq!(kept_issue(&rig, 1, cx).state(), State::Open(OpenAs::New));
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
            Some(IssuesEvent::HandedOn { root }) if *root == rig.project)
    });
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::HandedOn { .. })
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
/// has stopped for good, the issue is in review and free.
#[gpui::test]
fn finish_reads_the_session_at_the_press(cx: &mut TestAppContext) {
    use onehand_core::issues::{OpenAs, State};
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
    assert_eq!(
        kept_issue(&rig, 2, cx).state(),
        State::Open(OpenAs::InReview)
    );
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
        let (held, mark) = (rig.view).read_with(cx, |view, _| view.held_and_mark(&issue, None));
        assert_eq!(held, Held::Session(Some(standing)));
        assert_eq!(mark.map(mark_said), said, "{standing:?}");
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
            Act::Edit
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
    for act in [Act::HandOn, Act::MarkDone] {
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

static MERGED_PR: Fake = Fake {
    pulls: &[("b1", PrState::Merged, "https://forge/pr/1")],
    ..Fake::SERVING
};
static MERGED_PR_ON: [&dyn Connector; 1] = [&MERGED_PR];

/// Issue 1 *In review* and free, its done task's report having let the hold
/// go; issue 2 *In progress*, held by its task's run.
const IN_REVIEW: &str = r#"{"next": 3, "issues": [
    {"number": 1, "title": "one", "open_as": "in_review"},
    {"number": 2, "title": "two", "open_as": "in_progress",
     "held": {"by": {"kind": "task", "task": "t2", "run": "r"}, "since": 1}}]}"#;

#[gpui::test]
fn mark_done_on_an_issue_in_review_whose_pull_request_merged_closes_it(cx: &mut TestAppContext) {
    use onehand_core::issues::{ClosedAs, State};
    let work = [
        (1, on(fixture::done("t1", "b1", "Forge"))),
        (2, on(fixture::done("t2", "b1", "Forge"))),
    ]
    .into();
    let rig = rig("mark-done", IN_REVIEW, work, &MERGED_PR_ON, cx);
    // In progress, its pull request merged: closing it is not offered.
    select(&rig, 2, cx);
    read_landed(&rig, cx);
    let next = next_of(&rig, 2, cx);
    assert_ne!(next.primary, Some(Act::MarkDone));
    assert!(!next.secondary.contains(&Act::MarkDone));

    select(&rig, 1, cx);
    read_landed(&rig, cx);
    assert_eq!(next_of(&rig, 1, cx).primary, Some(Act::MarkDone));
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    press(&rig, Act::MarkDone, &doing, window);
    settle(cx, |cx| {
        rig.view.read_with(cx, |view, cx| {
            view.issues_of(&rig.project, cx)
                .and_then(|kept| kept.get(1))
                .is_some_and(|issue| !issue.open())
        })
    });
    let issue = kept_issue(&rig, 1, cx);
    assert_eq!(issue.state(), State::Closed(ClosedAs::Done));
    assert_eq!(issue.notes().last().unwrap().text, "Closed");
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

/// Three issues held, as an issue is where *Hand on* says what follows: two
/// accepted before their work took them, the last not.
const HELD_ON_BOARD: &str = r#"{"next": 4, "issues": [
    {"number": 1, "title": "one", "open_as": "ready",
     "held": {"by": {"kind": "task", "task": "t1", "run": "r"}, "since": 1}},
    {"number": 2, "title": "two", "open_as": "ready",
     "held": {"by": {"kind": "task", "task": "t2", "run": "r"}, "since": 1}},
    {"number": 3, "title": "three",
     "held": {"by": {"kind": "task", "task": "t3", "run": "r"}, "since": 1}}]}"#;

#[gpui::test]
fn an_issue_waiting_on_the_board_says_the_board_may_start_it(cx: &mut TestAppContext) {
    let board = board_of(&[2, 3]);
    let rig = rig_on("may-start", HELD_ON_BOARD, ByNumber::new(), board, &[], cx);
    let starts = |number, cx: &mut TestAppContext| {
        let issue = kept_issue(&rig, number, cx);
        rig.view
            .read_with(cx, |view, cx| view.board_starts(&rig.project, &issue, cx))
    };
    assert!(starts(2, cx));
    assert!(!starts(1, cx), "off the board");
    assert!(!starts(3, cx), "nobody accepted it");
}
