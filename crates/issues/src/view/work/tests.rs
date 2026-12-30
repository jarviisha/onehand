//! What the view asks about the work on an issue and does with the answer:
//! the next action follows the task in hand, its pull request is asked for
//! once for the task and run in hand, and a task's act goes to the shell.

use super::super::actions::Pressed;
use super::super::detail::{Doing, IssueTab};
use super::super::{IssuesView, conversation_of};
use crate::{IssuesEvent, OnBoard};
use gpui::{Entity, TestAppContext, VisualTestContext};
use onehand_core::connector::{Connector, PrState};
use onehand_core::issues::pulls::drive::Known;
use onehand_core::issues::standing::{Live, Standing};
use onehand_core::issues::work::{ByNumber, OnIssue, OnPull, Worked, fixture};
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
        let (work, _) = view.work_on(&rig.project, number, cx);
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

/// Draw issue `number`'s detail, and answer how many times the shell was told
/// anything so far, which here is to read a pull request, and the branch of
/// the one last asked for.
fn drawn(rig: &Rig, number: u64, cx: &mut VisualTestContext) -> (usize, String) {
    let branch = cx.update(|window, app| {
        rig.view.update(app, |view, cx| {
            view.show_issue(number, cx);
            let issues = view.issues_of(&rig.project, cx).unwrap().clone();
            view.detail(&rig.project, &issues, None, window, cx);
            view.pr_asked.as_ref().unwrap().branch.clone()
        })
    });
    cx.run_until_parked();
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::ShowPull(ask)) if ask.branch == branch
    ));
    (rig.told.borrow().len(), branch)
}

/// What a read of a pull request came to.
fn known(read: Result<PrState, &str>) -> Option<Known> {
    let url = "https://forge/kept/1";
    Some(Known {
        last: (read.ok()).map(|state| (onehand_core::connector::fake::pull(state, url), 1)),
        failed: read.err().map(str::to_string),
        ..Known::default()
    })
}

fn press(rig: &Rig, act: Act, doing: &Doing, cx: &mut VisualTestContext) {
    let pressed = Pressed::of(act, 1, doing);
    cx.update(|window, app| {
        rig.view
            .update(app, |view, cx| pressed.run(view, window, cx))
    });
    cx.run_until_parked();
}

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

/// Asked for once however often it is drawn, and again when another issue was
/// opened in between.
#[gpui::test]
fn opening_an_issue_asks_for_its_tasks_pull_request_once(cx: &mut TestAppContext) {
    cx.update(onehand_ui::init);
    let work = [
        (1, on(fixture::done("t1", "b1", "Forge"))),
        (2, on(fixture::done("t2", "b2", "Forge"))),
    ];
    let rig = rig("once", TWO_OPEN, work.into(), &[], cx);
    let window = cx.add_empty_window();
    assert_eq!(drawn(&rig, 1, window), (1, "b1".into()));
    assert_eq!(drawn(&rig, 1, window), (1, "b1".into()));
    assert_eq!(drawn(&rig, 2, window), (2, "b2".into()));
    assert_eq!(drawn(&rig, 1, window), (3, "b1".into()));
}

#[gpui::test]
fn a_read_that_fails_says_why_and_offers_refresh(cx: &mut TestAppContext) {
    cx.update(onehand_ui::init);
    let mut work = fixture::done("t1", "b1", "Forge");
    work.known = known(Err("gh: not signed in"));
    let rig = rig("failed", TWO_OPEN, [(1, on(work))].into(), &[], cx);
    let window = cx.add_empty_window();
    assert_eq!(drawn(&rig, 1, window), (1, "b1".into()));
    let doing = select(&rig, 1, window);
    assert_eq!(
        doing.next.said.as_deref(),
        Some("The pull request could not be read: gh: not signed in")
    );
    assert_eq!(doing.next.primary, Some(Act::Refresh));
    press(&rig, Act::Refresh, &doing, window);
    assert_eq!(drawn(&rig, 1, window), (2, "b1".into()));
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
fn the_pull_request_opens_at_the_kept_address_while_it_is_not_read(cx: &mut TestAppContext) {
    for (name, known) in [
        ("kept-unread", None),
        ("kept-failed", known(Err("gh: not signed in"))),
    ] {
        let mut work = fixture::done("t1", "b1", "Forge");
        work.known = known;
        let rig = rig(name, TWO_OPEN, [(1, on(work))].into(), &[], cx);
        let doing = select(&rig, 1, cx);
        assert!(doing.pull_request().is_none());
        let window = cx.add_empty_window();
        press(&rig, Act::OpenPullRequest, &doing, window);
        assert_eq!(cx.opened_url().as_deref(), Some("https://forge/kept/1"));
    }
}

/// Both are of the pull request read open, and of the project shown.
#[gpui::test]
fn merging_and_closing_name_the_pull_request_and_its_project(cx: &mut TestAppContext) {
    cx.update(onehand_ui::init);
    let mut work = fixture::done("t1", "b1", "Forge");
    let read = "https://forge/kept/1";
    work.known = known(Ok(PrState::Open));
    let rig = rig("merge-close", TWO_OPEN, [(1, on(work))].into(), &[], cx);
    let doing = select(&rig, 1, cx);
    let window = cx.add_empty_window();
    let root = rig
        .view
        .read_with(window, |view, _| view.root.clone().unwrap());
    press(&rig, Act::MergePull, &doing, window);
    window.run_until_parked();
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::MergePull { root: at, url }) if *at == root && url == read
    ));
    press(&rig, Act::ClosePull, &doing, window);
    window.run_until_parked();
    assert!(matches!(
        rig.told.borrow().last(),
        Some(IssuesEvent::ClosePull { root: at, url }) if *at == root && url == read
    ));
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

/// Wait until issue `number` is let go, on disk and in the view, which
/// hears of a write only once it has landed.
fn let_go(rig: &Rig, number: u64, cx: &mut TestAppContext) {
    settle(cx, |cx| {
        !held_on_disk(rig, number, cx)
            && rig.view.read_with(cx, |view, cx| {
                view.issues_of(&rig.project, cx)
                    .and_then(|kept| kept.get(number))
                    .is_some_and(|issue| issue.held().is_none())
            })
    });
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
    let_go(&rig, 1, cx);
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
    let_go(&rig, 2, cx);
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
    merged.pull = Some(OnPull {
        known: known(Ok(PrState::Merged)),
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

/// The merge of an earlier pull request, known while newer work is on its way
/// or could not start, closes nothing and offers no close: the newer work's
/// own line stands, the older pull request still at hand.
#[gpui::test]
fn an_older_merge_never_closes_an_issue_being_started_again(cx: &mut TestAppContext) {
    let starting = DELIVERED.replacen(
        r#""title": "one","#,
        r#""title": "one", "held": {"by": {"kind": "task", "task": "t9", "run": "r"}, "since": 1},"#,
        1,
    );
    for (name, newer) in [
        ("older-merge-running", fixture::running("t9")),
        ("older-merge-stopped", fixture::stopped("t9")),
    ] {
        let mut work = on(newer);
        work.earlier.push(fixture::done("t1", "b1", "Forge"));
        work.pull = Some(OnPull {
            known: known(Ok(PrState::Merged)),
            ..Default::default()
        });
        let rig = rig(name, &starting, [(1, work)].into(), &[], cx);
        let doing = select(&rig, 1, cx);
        assert!(doing.pull_request().is_none(), "{name}");
        let next = doing.next;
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
            assert!(view.pr_asked.is_none());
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
