//! The boards' carrier: a write landing once and reaching the drive, a
//! failed one put back, and the team's track written at quit.

use crate::shell::rig::{folder, shell};
use crate::state::Shared;
use gpui::{BorrowAppContext as _, TestAppContext, VisualTestContext};
use onehand_core::board::Board;
use onehand_core::board::drive::BoardDrive;
use onehand_core::project::ProjectId;
use std::path::Path;

/// Run the loop until `done`, letting what runs off the UI thread land.
fn until(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    for _ in 0..300 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("never came to pass");
}

/// Let every write asked for land, and its answer come back.
fn landed(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let writer = cx.update(|_, cx| Shared::global(cx).writer.clone());
    assert!(writer.flush(crate::shell::rig::LANDS));
    cx.run_until_parked();
}

/// A boards' drive writing into `store`, with project `id`'s board holding
/// `todo` written there.
fn boards(id: &ProjectId, store: &Path, todo: &[u64], cx: &mut VisualTestContext) {
    let (id, store) = (id.clone(), store.to_path_buf());
    let board = Board::made("builtin:branch".into(), 2, todo, 0);
    cx.update(|_, cx| {
        let fx = cx.update_global::<Shared, _>(|shared, _| {
            shared.boards = BoardDrive::new(Default::default(), Default::default(), store);
            shared.boards.set_board(&id, Some(board))
        });
        crate::board::carry(fx, cx);
    });
}

fn file_of(store: &Path, id: &ProjectId) -> String {
    std::fs::read_to_string(
        store
            .join(id.as_str())
            .join(onehand_core::board::file::FILE),
    )
    .unwrap_or_default()
}

fn todo(id: &ProjectId, cx: &mut VisualTestContext) -> Option<Vec<u64>> {
    cx.update(|_, cx| Shared::global(cx).boards.board(id).map(Board::todo))
}

#[gpui::test]
fn a_write_lands_once_and_reaches_the_drive(cx: &mut TestAppContext) {
    let dir = folder("board-write");
    let (_, _, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, store) = (ProjectId::mint(61), dir.join("projects"));
    boards(&id, &store, &[], cx);
    cx.update(|_, cx| {
        let now = onehand_core::Now::read();
        let fx = cx.update_global::<Shared, _>(|shared, _| shared.boards.add_todo(&id, 4, now));
        crate::board::carry(fx, cx);
    });
    until(cx, |_| file_of(&store, &id).contains("issue = 4"));
    assert_eq!(todo(&id, cx), Some(vec![4]));
    let waiting = cx.update(|_, cx| cx.update_global::<Shared, _>(|s, _| s.boards.flush().len()));
    assert_eq!(waiting, 0, "nothing waits to be written");
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn a_failed_write_reaches_the_drive(cx: &mut TestAppContext) {
    let dir = folder("board-write-fails");
    let (_, _, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, store) = (ProjectId::mint(62), dir.join("projects"));
    boards(&id, &store, &[4], cx);
    until(cx, |_| file_of(&store, &id).contains("issue = 4"));
    // The project's folder made a file: no board can be written in it.
    std::fs::remove_dir_all(store.join(id.as_str())).unwrap();
    std::fs::write(store.join(id.as_str()), "").unwrap();
    cx.update(|_, cx| {
        let now = onehand_core::Now::read();
        let fx = cx.update_global::<Shared, _>(|shared, _| shared.boards.add_todo(&id, 9, now));
        crate::board::carry(fx, cx);
    });
    assert_eq!(todo(&id, cx), Some(vec![4, 9]), "shown at once");
    until(cx, |cx| todo(&id, cx) == Some(vec![4]));
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn quit_flushes_a_waiting_team(cx: &mut TestAppContext) {
    let dir = folder("board-flush");
    let (_, _, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, store) = (ProjectId::mint(63), dir.join("projects"));
    boards(&id, &store, &[], cx);
    until(cx, |_| file_of(&store, &id).contains("team = 2"));
    cx.update(|_, cx| {
        let fx = cx.update_global::<Shared, _>(|shared, _| shared.boards.set_team(&id, 6));
        crate::board::carry(fx, cx);
        crate::board::flush(cx);
    });
    until(cx, |_| file_of(&store, &id).contains("team = 6"));
    let _ = std::fs::remove_dir_all(dir);
}

/// What the boards hold reaches the tasks once they are read: a task they no
/// longer hold can be dismissed again.
#[gpui::test]
fn a_held_set_reaches_the_tasks(cx: &mut TestAppContext) {
    let dir = folder("board-held");
    let (handle, _, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, store) = (ProjectId::mint(64), dir.join("projects"));
    boards(&id, &store, &[], cx);
    let refused = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            crate::task::with_drive(cx, |d| {
                let fx = d.dismiss("gone", handle);
                (!fx.is_empty(), Vec::new())
            }) == Some(true)
        })
    };
    cx.update(|_, cx| {
        crate::task::with_drive(cx, |d| {
            d.set_held(["gone".to_string()].into_iter().collect());
            ((), Vec::new())
        })
    });
    assert!(refused(cx), "held, so refused");
    cx.update(|_, cx| crate::board::tasks_read(cx));
    cx.run_until_parked();
    assert!(!refused(cx), "the boards hold nothing now");
    let _ = std::fs::remove_dir_all(dir);
}

/// Task `t1` on issue 4 of project `mint`, open in a window, the issue held
/// by `by` when some, and the board asking for its next run `r2`: the
/// project, the window's shell and the project's issues file.
fn next_run(
    mint: u64,
    by: Option<onehand_core::issues::Holder>,
    policy: Option<onehand_core::chat::Permissions>,
    cx: &mut TestAppContext,
) -> (
    ProjectId,
    gpui::Entity<crate::shell::Shell>,
    std::path::PathBuf,
    &mut VisualTestContext,
) {
    use onehand_core::board::drive::Effect;
    let dir = folder(&format!("board-next-run-{mint}"));
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, root, file) = crate::holds::tests::project(mint, &dir, by, handle, &shell, cx);
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    cx.run_until_parked();
    let template = onehand_core::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    let brief = onehand_core::workflow::Brief {
        title: "Issue".into(),
        body: String::new(),
        instructions: None,
        closes: None,
    };
    let setup = onehand_core::workflow::Setup {
        repo: root.clone(),
        dir: root.clone(),
        branch: None,
        agent: None,
        check: None,
        permissions: None,
        plan: None,
        mode: None,
        forge: None,
        into: None,
    };
    let task = onehand_core::task::Task::new("t1".into(), template.clone(), brief, setup);
    cx.update(|_, cx| {
        crate::task::with_drive(cx, |d| ((), d.add(task)));
    });
    if let Some(policy) = policy {
        let (id, store) = (id.clone(), dir.join("boards"));
        cx.update(|_, cx| {
            let board = Board {
                permissions: Some(policy),
                ..Board::made("builtin:branch".into(), 2, &[], 0)
            };
            let fx = cx.update_global::<Shared, _>(|shared, _| {
                shared.boards = BoardDrive::new(Default::default(), Default::default(), store);
                shared.boards.set_board(&id, Some(board))
            });
            crate::board::carry(fx, cx);
        });
    }
    cx.update(|_, cx| {
        let next = Effect::NextRun {
            id: id.clone(),
            issue: 4,
            task: "t1".into(),
            run: "r2".into(),
            template,
            column: "Ship".into(),
        };
        crate::board::carry(vec![next], cx);
    });
    (id, shell, file, cx)
}

/// A next run the board asks for takes the issue for that run, and lands on
/// the same task, as its second run, started in the column it entered.
#[gpui::test]
fn a_next_run_lands_on_the_same_task(cx: &mut TestAppContext) {
    let (_, _, file, cx) = next_run(65, None, None, cx);
    until(cx, |cx| {
        cx.update(|_, cx| crate::task::task("t1", cx).is_some_and(|t| t.runs().len() == 2))
    });
    let last = cx.update(|_, cx| {
        crate::task::task("t1", cx)
            .unwrap()
            .runs()
            .last()
            .cloned()
            .unwrap()
    });
    assert_eq!(
        (last.id.as_str(), last.column.as_deref()),
        ("r2", Some("Ship"))
    );
    let by = onehand_core::issues::Holder::Task {
        task: "t1".into(),
        run: "r2".into(),
    };
    assert_eq!(crate::holds::tests::holder(&file), Some(by));
}

/// A next run on an issue another task holds is refused: no run is made,
/// the hold stays the other's, the board says why it did not start, and the
/// row asking for that run reads *Did not start*.
#[gpui::test]
fn a_next_run_on_an_issue_held_by_other_work_does_not_start(cx: &mut TestAppContext) {
    use crate::holds::tests::{holder, other};
    use onehand_core::board::Entry;
    let (id, shell, file, cx) = next_run(72, Some(other()), None, cx);
    until(cx, |cx| {
        cx.update(|_, cx| !shell.read(cx).refused.is_empty())
    });
    let said = cx.update(|_, cx| shell.update(cx, |s, _| std::mem::take(&mut s.refused)));
    assert_eq!(
        said,
        ["Could not start #4 from the board: #4 is being worked by another task"]
    );
    let runs = cx.update(|_, cx| crate::task::task("t1", cx).unwrap().runs().len());
    assert_eq!(runs, 1, "no run made");
    assert_eq!(holder(&file), Some(other()));
    let mut board = Board::made("builtin:branch".into(), 2, &[], 0);
    let entry = Entry {
        issue: 4,
        task: Some("t1".into()),
        run: Some("r2".into()),
        since: 0,
        done: false,
    };
    board.columns[1].entries.push(entry.clone());
    let (line, _) = cx.update(|_, cx| {
        let facts = crate::board::entry_facts(&id, &entry, None, cx);
        onehand_core::board::line::line(&board, 4, &facts)
    });
    assert_eq!(line.words(), "Did not start");
}

/// A project open in a window, its board `board` written in `store`.
fn open_board<'a>(
    name: &str,
    seed: u64,
    board: Board,
    cx: &'a mut TestAppContext,
) -> (
    ProjectId,
    std::path::PathBuf,
    gpui::AnyWindowHandle,
    &'a mut VisualTestContext,
) {
    let dir = folder(name);
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let project = onehand_core::project::Project::new(ProjectId::mint(seed), None, root.clone());
    let id = project.id.clone();
    crate::shell::rig::keep_projects(handle, &shell, vec![project], cx);
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let store = dir.join("projects");
    let (i, s) = (id.clone(), store.clone());
    cx.update(|_, cx| {
        let fx = cx.update_global::<Shared, _>(|shared, _| {
            shared.boards = BoardDrive::new(Default::default(), Default::default(), s);
            shared.boards.set_board(&i, Some(board))
        });
        crate::board::carry(fx, cx);
    });
    landed(cx);
    (id, store, handle, cx)
}

fn place(
    id: &ProjectId,
    issue: u64,
    to: Option<&str>,
    before: Option<u64>,
    cx: &mut VisualTestContext,
) {
    let (id, to) = (id.clone(), to.map(String::from));
    cx.update(|window, cx| crate::board::place(&id, issue, to, before, window, cx));
    landed(cx);
}

/// To do holding issues 4 and 9, each worked by a task, so a look keeps
/// them whatever the tracker says.
fn worked_todo() -> Board {
    let mut board = Board::made("w".into(), 2, &[], 0);
    for (issue, task) in [(4, "a"), (9, "b")] {
        board.columns[0].entries.push(onehand_core::board::Entry {
            issue,
            task: Some(task.into()),
            ..onehand_core::board::Entry::default()
        });
    }
    board
}

fn order(id: &ProjectId, cx: &mut VisualTestContext) -> Vec<u64> {
    cx.update(|_, cx| {
        let board = Shared::global(cx).boards.board(id).cloned().unwrap();
        board.columns[0].entries.iter().map(|e| e.issue).collect()
    })
}

#[gpui::test]
fn placing_an_issue_before_another_moves_it_there(cx: &mut TestAppContext) {
    let (id, _, _, cx) = open_board("place-before", 71, worked_todo(), cx);
    place(&id, 9, Some("todo"), Some(4), cx);
    assert_eq!(order(&id, cx), [9, 4]);
}

#[gpui::test]
fn placing_an_issue_where_it_stands_writes_nothing(cx: &mut TestAppContext) {
    let (id, store, _, cx) = open_board("place-same", 72, worked_todo(), cx);
    let before = file_of(&store, &id);
    assert!(before.contains("issue = 9"), "{before}");
    place(&id, 9, Some("todo"), None, cx);
    assert_eq!(file_of(&store, &id), before);
    assert_eq!(order(&id, cx), [4, 9]);
}

#[gpui::test]
fn a_refused_move_says_why(cx: &mut TestAppContext) {
    let mut board = Board::made("w".into(), 2, &[], 0);
    board.columns[1].entries.push(onehand_core::board::Entry {
        issue: 4,
        task: Some("busy".into()),
        run: Some("busy".into()),
        ..onehand_core::board::Entry::default()
    });
    let (id, _, handle, cx) = open_board("place-busy", 73, board, cx);
    let root = cx.update(|_, cx| Shared::global(cx).projects.get(&id).unwrap().path.clone());
    cx.update(|_, cx| {
        let template = onehand_core::workflow::builtin::all().remove(0);
        let brief = onehand_core::workflow::Brief {
            title: "Busy".into(),
            body: String::new(),
            instructions: None,
            closes: None,
        };
        let setup = onehand_core::workflow::Setup {
            repo: root.clone(),
            dir: root.clone(),
            branch: None,
            agent: None,
            check: None,
            permissions: None,
            plan: None,
            mode: None,
            forge: None,
            into: None,
        };
        let task = onehand_core::task::Task::new("busy".into(), template, brief, setup);
        crate::task::hold_place(task, handle, cx);
    });
    let notes = |cx: &mut VisualTestContext| cx.update(onehand_ui::toasts_shown);
    let before = notes(cx);
    place(&id, 4, Some("todo"), None, cx);
    assert_eq!(notes(cx), before + 1, "said");
    let at = cx.update(|_, cx| {
        Shared::global(cx)
            .boards
            .board(&id)
            .unwrap()
            .at(4)
            .map(|(a, _)| a)
    });
    assert_eq!(at, Some(1), "it stays");
}

#[gpui::test]
fn removing_takes_it_off_the_board(cx: &mut TestAppContext) {
    let (id, _, _, cx) = open_board("remove-off", 74, worked_todo(), cx);
    let i = id.clone();
    cx.update(|window, cx| crate::board::remove(&i, 4, Some("a"), window, cx));
    cx.run_until_parked();
    assert_eq!(order(&id, cx), [9]);
}

/// Adding an issue a column holds says why it is refused, and writes
/// nothing.
#[gpui::test]
fn adding_an_issue_on_a_column_says_so_and_writes_nothing(cx: &mut TestAppContext) {
    let (id, store, _, cx) = open_board("add-on-column", 75, worked_todo(), cx);
    until(cx, |_| !file_of(&store, &id).is_empty());
    let before = file_of(&store, &id);
    let notes = |cx: &mut VisualTestContext| cx.update(onehand_ui::toasts_shown);
    let said = notes(cx);
    let i = id.clone();
    cx.update(|window, cx| crate::board::add(&i, 4, window, cx));
    until(cx, |cx| notes(cx) == said + 1);
    assert_eq!(file_of(&store, &id), before, "nothing written");
    let backlog = cx.update(|_, cx| {
        Shared::global(cx)
            .boards
            .board(&id)
            .unwrap()
            .backlog()
            .len()
    });
    assert_eq!(backlog, 0);
    assert_eq!(order(&id, cx), [4, 9]);
}

/// Entering Done is written into the project's issues file: an issue of its
/// own tracker with no pull request to wait for is closed.
#[gpui::test]
fn entering_done_closes_the_issue(cx: &mut TestAppContext) {
    let issues = serde_json::json!({
        "next": 5,
        "issues": [{"number": 4, "title": "Ship it", "open_as": "ready"}],
    });
    assert!(!entered_done(cx, 66, issues, None).open());
}

/// The carrier writes the forge the board read its issues with: an issue
/// linked to that forge, in a file kept in step with it, stays open for the
/// forge's own close.
#[gpui::test]
fn entering_done_leaves_the_close_to_the_forge_the_board_read(cx: &mut TestAppContext) {
    let issues = serde_json::json!({
        "next": 5,
        "synced_with": "Forge",
        "issues": [{
            "number": 4,
            "title": "Ship it",
            "open_as": "ready",
            "link": {"connector": "Forge", "key": "4", "reference": "#4",
                     "base": {"title": "Ship it", "open": true}},
        }],
    });
    let issue = entered_done(cx, 67, issues, Some("Forge"));
    assert!(issue.open() && !issue.accepted());
}

/// Issue 4 of project `mint`, whose issues file holds `issues`, entering
/// Done, the board having read it with the forge named `forge`: that issue
/// once the write lands.
fn entered_done(
    cx: &mut TestAppContext,
    mint: u64,
    issues: serde_json::Value,
    forge: Option<&str>,
) -> onehand_core::issues::LocalIssue {
    use onehand_core::board::drive::Effect;
    use onehand_core::project::Project;
    let dir = folder(&format!("board-entered-done-{mint}"));
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let project = Project::new(
        ProjectId::mint(mint),
        None,
        std::fs::canonicalize(root).unwrap(),
    );
    let id = project.id.clone();
    let file = onehand_core::project::file::issues_file(&id);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, issues.to_string()).unwrap();
    crate::shell::rig::keep_projects(handle, &shell, vec![project], cx);
    let forge = forge.map(str::to_string);
    cx.update(|_, cx| {
        crate::board::carry(
            vec![Effect::EnteredDone {
                id,
                issue: 4,
                forge,
                task: None,
            }],
            cx,
        );
    });
    let issue = || {
        let kept = onehand_core::issues::load_blocking(&file).ok()?;
        kept.get(4).cloned()
    };
    until(cx, |_| issue().is_some_and(|issue| !issue.accepted()));
    let landed = issue().unwrap();
    let _ = std::fs::remove_dir_all(dir);
    landed
}

/// A board task's run ending done owes its issue the run's report, then
/// the board's Done: written in that order, though the board's comes only
/// after a later read, so the report finds the hold it names and the issue
/// ends free and closed on its own tracker.
#[gpui::test]
fn a_board_runs_report_is_written_before_its_done(cx: &mut TestAppContext) {
    use onehand_core::board::Entry;
    use onehand_core::task::IssueRef;
    use onehand_core::task::tasks::{Effect, Signal};
    use onehand_core::workflow::Outcome;
    let mut board = Board::made("builtin:branch".into(), 2, &[], 0);
    board.columns[1].entries.push(Entry {
        issue: 4,
        task: Some("t1".into()),
        run: Some("t1".into()),
        ..Entry::default()
    });
    let (id, _, _, cx) = open_board("board-report-first", 105, board, cx);
    let file = onehand_core::project::file::issues_file(&id);
    let issues = serde_json::json!({"next": 5, "issues": [{
        "number": 4, "title": "Ship it",
        "held": {"by": {"kind": "task", "task": "t1", "run": "t1"}, "since": 1},
    }]});
    std::fs::write(&file, issues.to_string()).unwrap();
    // As the tasks say a board task's end: its issue's first.
    let said = vec![
        Effect::Signal(Signal::IssueEnded {
            issue: IssueRef {
                project: id.clone(),
                number: 4,
            },
            task: "t1".into(),
            run: "t1".into(),
            outcome: Outcome::Done,
            finishes: false,
            session: None,
            pull: None,
        }),
        Effect::Signal(Signal::BoardEnded {
            project: id.clone(),
            issue: 4,
            task: "t1".into(),
            run: Some("t1".into()),
            outcome: Some(Outcome::Done),
        }),
    ];
    cx.update(|_, cx| crate::task::with_drive(cx, |_| ((), said)));
    let read = || {
        let kept = onehand_core::issues::load_blocking(&file).ok()?;
        let issue = kept.get(4)?;
        let notes: Vec<String> = issue.notes().iter().map(|n| n.text.clone()).collect();
        Some((issue.open(), issue.held().is_some(), notes))
    };
    until(cx, |_| read().is_some_and(|(open, _, _)| !open));
    let (_, held, notes) = read().unwrap();
    assert!(!held, "free");
    let at = |text: &str| notes.iter().position(|n| n.contains(text));
    let (report, done) = (at("ended done"), at("on entering Done"));
    assert!(report.is_some() && report < done, "{notes:?}");
}

/// A board's next run starts at the board's policy now, not the level its
/// last run started at: a policy raised since reaches it.
#[gpui::test]
fn a_next_run_starts_at_the_boards_policy_now(cx: &mut TestAppContext) {
    use onehand_core::chat::Permissions;
    let (_, _, _, cx) = next_run(84, None, Some(Permissions::Auto), cx);
    until(cx, |cx| {
        cx.update(|_, cx| crate::task::task("t1", cx).is_some_and(|t| t.runs().len() == 2))
    });
    let level = cx.update(|_, cx| {
        crate::task::task("t1", cx)
            .unwrap()
            .runs()
            .last()
            .unwrap()
            .setup
            .permissions
    });
    assert_eq!(level, Some(Permissions::Auto));
}

/// Issue 4 of the project of `board`, open in a window as `mint`, written
/// `open_as`: the project, the issues file and the window's context.
fn with_issue<'a>(
    name: &str,
    mint: u64,
    board: Board,
    open_as: &str,
    cx: &'a mut TestAppContext,
) -> (ProjectId, std::path::PathBuf, &'a mut VisualTestContext) {
    let (id, _, _, cx) = open_board(name, mint, board, cx);
    let file = onehand_core::project::file::issues_file(&id);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let issues = serde_json::json!({"next": 5, "issues": [
        {"number": 4, "title": "Ship it", "open_as": open_as},
    ]});
    std::fs::write(&file, issues.to_string()).unwrap();
    (id, file, cx)
}

/// What issue 4 of `file` was said to go through, as written.
fn notes_of(file: &Path) -> Vec<String> {
    (onehand_core::issues::load_blocking(file).ok())
        .and_then(|kept| {
            Some(
                kept.get(4)?
                    .notes()
                    .iter()
                    .map(|n| n.text.clone())
                    .collect(),
            )
        })
        .unwrap_or_default()
}

/// Queueing an issue nobody accepted puts it on the board and accepts it as
/// the person saw it.
#[gpui::test]
fn queueing_an_issue_puts_it_on_the_board_and_accepts_it(cx: &mut TestAppContext) {
    let board = Board::made("builtin:branch".into(), 2, &[], 0);
    let (id, file, cx) = with_issue("board-queue", 131, board, "new", cx);
    let (i, seen) = (id.clone(), ("Ship it".to_string(), String::new()));
    cx.update(|window, cx| crate::board::queue(&i, 4, Some(seen), false, window, cx));
    until(cx, |_| {
        notes_of(&file).iter().any(|n| n == "Accepted to run")
    });
    let on = cx.update(|_, cx| {
        Shared::global(cx)
            .boards
            .board(&id)
            .unwrap()
            .at(4)
            .is_some()
    });
    assert!(on, "on a column");
}

/// A *Queue* refused, To do being full, still takes back the right of the
/// pull request delivered before it to close the issue, which stays in Done.
#[gpui::test]
fn a_queue_refused_keeps_the_issue_open_past_an_older_merge(cx: &mut TestAppContext) {
    let mut board = Board::made("builtin:branch".into(), 2, &[1], 0);
    board.columns[0].limit = Some(1);
    board.done.push(onehand_core::board::Entry {
        issue: 4,
        ..onehand_core::board::Entry::default()
    });
    let (id, file, cx) = with_issue("board-queue-refused", 134, board, "new", cx);
    let issues = serde_json::json!({"next": 5, "issues": [
        {"number": 4, "title": "Ship it", "finished": {
            "by": {"kind": "session", "conversation": "c"},
            "pull": {"number": 81, "url": "https://forge/pull/81"},
            "close_on_merge": true,
        }},
    ]});
    std::fs::write(&file, issues.to_string()).unwrap();
    let seen = Some(("Ship it".to_string(), String::new()));
    cx.update(|window, cx| crate::board::queue(&id, 4, seen, false, window, cx));
    let finished = || {
        let kept = onehand_core::issues::load_blocking(&file).ok()?;
        kept.get(4)?.finished().cloned()
    };
    until(cx, |_| finished().is_some_and(|f| !f.close_on_merge));
    assert_eq!(finished().unwrap().pull.unwrap().number, 81);
    let in_done = cx.update(|_, cx| {
        let board = Shared::global(cx).boards.board(&id).unwrap();
        board.done().iter().any(|e| e.issue == 4)
    });
    assert!(in_done, "refused, it stays where it was");
}

/// A person's Start needs no acceptance: an issue nobody queued, on a
/// workflow column, is taken for the task the press starts.
#[gpui::test]
fn a_persons_start_takes_an_issue_nobody_accepted(cx: &mut TestAppContext) {
    let mut board = Board::made("builtin:branch".into(), 2, &[], 0);
    board.columns[1].entries.push(onehand_core::board::Entry {
        issue: 4,
        ..onehand_core::board::Entry::default()
    });
    let (id, file, cx) = with_issue("board-press-new", 132, board, "new", cx);
    // As a press does, with the workflow the test app has no list of.
    let template = (onehand_core::workflow::builtin::all().into_iter())
        .find(|t| t.id == "builtin:branch")
        .ok_or_else(|| "no builtin:branch".to_string());
    cx.update(|_, cx| {
        let ids = vec![onehand_core::task::new_id()];
        let (started, fx) = cx.update_global::<Shared, _>(|shared, _| {
            shared.boards.start(&id, 4, false, false, ids, template)
        });
        assert_eq!(started, Ok(()));
        crate::board::carry(fx, cx);
    });
    until(cx, |_| {
        notes_of(&file)
            .iter()
            .any(|n| n.starts_with("Taken by task"))
    });
}

/// Queueing several at once queues each that can be, in the order chosen,
/// and says once which could not.
#[gpui::test]
fn queueing_several_queues_each_and_says_the_refused_once(cx: &mut TestAppContext) {
    let board = Board::made("builtin:branch".into(), 2, &[], 0);
    let (id, file, cx) = with_issue("board-queue-all", 133, board, "new", cx);
    let issues = serde_json::json!({"next": 8, "issues": [
        {"number": 4, "title": "Ship it"},
        {"number": 5, "title": "Test it"},
        {"number": 7, "title": "Gone", "open": false},
    ]});
    std::fs::write(&file, issues.to_string()).unwrap();
    let notes = |cx: &mut VisualTestContext| cx.update(onehand_ui::toasts_shown);
    let said = notes(cx);
    let seen = |title: &str| (title.to_string(), String::new());
    let items = vec![
        (id.clone(), 4, seen("Ship it")),
        (id.clone(), 5, seen("Test it")),
        (id.clone(), 7, seen("Gone")),
    ];
    cx.update(|window, cx| crate::board::queue_all(items, Vec::new(), window, cx));
    until(cx, |cx| notes(cx) == said + 1);
    assert_eq!(todo(&id, cx).map(|t| t.len()), Some(2));
    let accepted = || {
        let kept = onehand_core::issues::load_blocking(&file).unwrap();
        [4, 5].map(|n| {
            kept.get(n)
                .unwrap()
                .notes()
                .iter()
                .any(|n| n.text == "Accepted to run")
        })
    };
    until(cx, |_| accepted() == [true, true]);
}

#[test]
fn a_queue_of_several_names_the_first_refused_and_counts_the_rest() {
    let said = super::not_queued;
    let refused: Vec<String> = (1..=5).map(|n| format!("#{n} (It is closed)")).collect();
    assert_eq!(said(7, &[]), None);
    let first = "#1 (It is closed), #2 (It is closed), #3 (It is closed)";
    assert_eq!(
        said(7, &refused[..4]),
        Some((
            false,
            format!("Queued 3 of 7; not queued: {first} and 1 more issue")
        ))
    );
    assert_eq!(
        said(5, &refused),
        Some((true, format!("{first} and 2 more issues")))
    );
}

/// Issue 4, accepted once, held by run `t1` of task `t1`, which is kept.
fn held_by_kept_task<'a>(
    name: &str,
    mint: u64,
    cx: &'a mut TestAppContext,
) -> (
    ProjectId,
    std::path::PathBuf,
    gpui::AnyWindowHandle,
    &'a mut VisualTestContext,
) {
    use onehand_core::issues::work::fixture;
    let (id, _, handle, cx) = open_board(name, mint, Board::made("w".into(), 2, &[], 0), cx);
    let file = onehand_core::project::file::issues_file(&id);
    let issues = serde_json::json!({"next": 5, "issues": [{
        "number": 4, "title": "Ship it", "open_as": "ready",
        "held": {"by": {"kind": "task", "task": "t1", "run": "t1"}, "since": 1},
    }]});
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, issues.to_string()).unwrap();
    let on = onehand_core::task::IssueRef {
        project: id.clone(),
        number: 4,
    };
    let task = fixture::on_issue(fixture::done_task("t1", "b", "Forge"), on, None);
    cx.update(|_, cx| crate::task::keep(task, cx));
    (id, file, handle, cx)
}

/// An entry dragged into Done whose task rests, its hold kept: the hold goes,
/// and the pull request its last run opened is waited for, its merge to close
/// the issue. One whose task is at work keeps its hold.
#[gpui::test]
fn entering_done_lets_a_resting_task_go_and_never_one_at_work(cx: &mut TestAppContext) {
    use onehand_core::board::drive::Effect;
    let (id, file, handle, cx) = held_by_kept_task("done-held", 107, cx);
    let done = |cx: &mut VisualTestContext| {
        let effect = Effect::EnteredDone {
            id: id.clone(),
            issue: 4,
            forge: None,
            task: Some("t1".into()),
        };
        cx.update(|_, cx| crate::board::carry(vec![effect], cx));
    };
    let read = || {
        let kept = onehand_core::issues::load_blocking(&file).unwrap();
        let issue = kept.get(4).unwrap();
        let waits = (issue.finished()).is_some_and(|f| f.pull.is_some() && f.close_on_merge);
        (issue.open(), issue.held().is_some(), waits)
    };
    cx.update(|_, cx| crate::task::occupy("t1", handle, cx));
    done(cx);
    for _ in 0..30 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(read(), (true, true, false), "at work");
    let resting = onehand_core::issues::work::fixture::done_task("t1", "b", "Forge");
    cx.update(|_, cx| {
        crate::task::with_drive(cx, |d| {
            *d = Default::default();
            ((), Vec::new())
        });
        crate::task::keep(resting, cx);
    });
    done(cx);
    until(cx, |_| read() == (true, false, true));
}

/// A dismissed task takes its issue's acceptance with it, so its board does
/// not start another.
#[gpui::test]
fn a_dismissed_task_leaves_its_issue_not_accepted(cx: &mut TestAppContext) {
    use onehand_core::task::tasks::{Effect, Signal};
    let (id, file, _, cx) = held_by_kept_task("dismissed-held", 108, cx);
    let said = Effect::Signal(Signal::IssueLetGo {
        issue: onehand_core::task::IssueRef {
            project: id,
            number: 4,
        },
        task: "t1".into(),
    });
    cx.update(|_, cx| crate::task::with_drive(cx, |_| ((), vec![said])));
    let read = || onehand_core::issues::load_blocking(&file).unwrap();
    until(cx, |_| read().get(4).unwrap().held().is_none());
    assert!(!read().get(4).unwrap().accepted());
}
