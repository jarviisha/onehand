use super::{task_line, task_offers};
use crate::task::Row;
use onehand_core::task::Group;

fn row(group: Group, at: &str, waits: Option<&str>) -> Row {
    Row {
        id: "t".into(),
        title: "Fix it".into(),
        name: "from the board · Build".into(),
        at: at.into(),
        waits: waits.map(str::to_string),
        waits_for_room: false,
        opened: None,
        to_review: None,
        project: "/p".into(),
        group,
        session: None,
        resumable: false,
        stoppable: false,
        stopping: false,
        extendable: false,
    }
}

#[test]
fn a_task_says_what_it_waits_on() {
    let approval = row(Group::Waiting, "Build", Some("Approving starts Review"));
    assert_eq!(
        task_line(&approval, "Build"),
        "Needs attention · Approving starts Review"
    );
    let card = row(
        Group::Waiting,
        "Build",
        Some("The agent asks something in its session"),
    );
    assert_eq!(
        task_line(&card, "Build"),
        "Needs attention · The agent asks something in its session"
    );
    let mut room = row(Group::Running, "Waiting for room at Review", None);
    room.waits_for_room = true;
    assert_eq!(task_line(&room, "Review"), "Waiting for room at Review");
    assert_eq!(
        task_line(&row(Group::Running, "Build", None), "Build"),
        "Running"
    );
    assert_eq!(
        task_line(&row(Group::Queued, "Build", None), "Gone"),
        "Queued · Build"
    );
    let failed = row(
        Group::Ended,
        "failed",
        Some("The agent of Build did not start"),
    );
    assert_eq!(
        task_line(&failed, "Build"),
        "Needs attention · The agent of Build did not start"
    );
}

/// A board's task offers what the Tasks page offers it, but Dismiss: the
/// board holds it, and it leaves by *Remove from board*.
#[test]
fn a_task_offers_the_tasks_pages_acts_but_dismiss() {
    let labels = |row: &Row| -> Vec<&'static str> {
        task_offers(row)
            .into_iter()
            .map(|act| act.map_or("Show task", |act| act.label()))
            .collect()
    };
    let mut ended = row(Group::Ended, "failed", Some("It failed"));
    ended.resumable = true;
    assert_eq!(labels(&ended), ["Show task", "Resume", "Retry…"]);
    let mut running = row(Group::Running, "Build", None);
    running.stoppable = true;
    assert_eq!(labels(&running), ["Show task", "Stop"]);
    assert_eq!(labels(&row(Group::Finished, "done", None)), ["Show task"]);
    let mut out = row(Group::Waiting, "Build", Some("Out of time at Build"));
    out.stoppable = true;
    out.extendable = true;
    assert_eq!(labels(&out), ["Show task", "Extend", "Stop"]);
}

mod strain {
    use super::super::column::COLUMN_W;
    use crate::shell::rig::strain::{
        NARROWEST, TO_150, WIDE, assert_inside, bounds, same, selector, unbroken, width,
    };
    use crate::shell::rig::{board_page, folder, keep_projects, nowhere, shell_on, zoom_pane};
    use gpui::{Entity, Pixels, TestAppContext, VisualTestContext};
    use onehand_core::board::Board;
    use onehand_core::config::PanelLayout;
    use onehand_core::project::{Project, ProjectId};
    use onehand_core::workflow::Template;
    use onehand_core::workspace::Workspace;
    use std::time::Duration;

    /// The shipped board workflow, which has more steps than a narrow pane
    /// holds side by side.
    fn team() -> Template {
        onehand_core::workflow::builtin::all()
            .into_iter()
            .find(|t| t.id == "builtin:board")
            .expect("the shipped board workflow")
    }

    /// A board of a column per step of the shipped board workflow, so it
    /// has more columns than a narrow pane holds side by side.
    fn wide(template: &Template) -> Board {
        let mut board = Board::made(template.id.clone(), 2, &[], 0);
        for step in &template.steps {
            board.columns.push(onehand_core::board::Column {
                id: step.id.clone(),
                name: step.label.clone(),
                work: onehand_core::board::Work::Person,
                starts: onehand_core::board::Starts::OnEntry,
                moves_on: onehand_core::board::MovesOn::ByPerson,
                limit: None,
                entries: Vec::new(),
            });
        }
        board
    }

    /// The selectors of the board's columns, left to right.
    fn columns(template: &Template) -> Vec<&'static str> {
        std::iter::once("board-column-backlog".to_string())
            .chain(
                wide(template)
                    .columns
                    .iter()
                    .map(|c| format!("board-column-{}", c.id)),
            )
            .chain(["board-column-Done".to_string()])
            .map(|id| selector(format!("{id}-box")))
            .collect()
    }

    /// A board on a project whose one open issue, titled `title`, is in its
    /// Backlog, beside the narrowest rail, drawn once its issue is read.
    fn board<'a>(
        name: &str,
        seed: u64,
        title: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<crate::shell::Shell>, &'a mut VisualTestContext) {
        board_named(name, seed, title, None, cx)
    }

    /// [`board`], its first step's column named `column` where one is given,
    /// with a limit, so its head says "n of m" in words.
    fn board_named<'a>(
        name: &str,
        seed: u64,
        title: &str,
        column: Option<String>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<crate::shell::Shell>, &'a mut VisualTestContext) {
        let dir = folder(name);
        let home = dir.join("p");
        std::fs::create_dir_all(&home).unwrap();
        let home = std::fs::canonicalize(home).unwrap();
        let mut ws = Workspace::seeded("/tmp");
        ws.layout.rail_w = PanelLayout::RAIL_MIN;
        let (handle, shell, cx) = shell_on(cx, dir.join("tasks"), vec![nowhere()], ws);
        cx.update(|_, cx| crate::workflow::offer(vec![team()], cx));
        let project = Project::new(ProjectId::mint(seed), None, home);
        let file = onehand_core::project::file::issues_file(&project.id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let issues = serde_json::json!({
            "next": 2,
            "issues": [{"number": 1, "title": title, "body": "What it is for."}],
        });
        std::fs::write(&file, issues.to_string()).unwrap();
        keep_projects(handle, &shell, vec![project.clone()], cx);
        let id = project.id.clone();
        cx.update(|_, cx| {
            use gpui::BorrowAppContext as _;
            let mut board = wide(&team());
            if let Some(column) = column {
                board.columns[0].name = column;
                board.columns[0].limit = Some(5);
            }
            board.backlog.push(onehand_core::board::Entry {
                issue: 1,
                ..Default::default()
            });
            let fx = cx.update_global::<crate::state::Shared, _>(|shared, _| {
                shared.boards.set_board(&id, Some(board))
            });
            crate::board::carry(fx, cx);
        });
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_board(id, window, cx)));
        for _ in 0..300 {
            cx.run_until_parked();
            if cx.debug_bounds("board-issue-1").is_some() {
                return (shell, cx);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the board never drew its issue");
    }

    fn across(shell: &Entity<crate::shell::Shell>, cx: &mut VisualTestContext) -> Pixels {
        let page = board_page(shell, cx);
        cx.update(|_, cx| page.read(cx).across_max())
    }

    #[gpui::test]
    fn columns_past_the_width_scroll_sideways_and_keep_their_width(cx: &mut TestAppContext) {
        let template = team();
        let (shell, cx) = board("strain-board-across", 914_001, "Notes", cx);
        let rem = cx.update(|window, _| window.rem_size());
        width(cx, NARROWEST);
        for column in columns(&template) {
            let drawn = bounds(cx, column);
            assert!(
                same(drawn.size.width, COLUMN_W.to_pixels(rem)),
                "{column} gave way to the pane: {drawn:?}"
            );
        }
        assert!(
            across(&shell, cx) > Pixels::ZERO,
            "the columns past the pane's width cannot be scrolled to"
        );
        width(cx, WIDE);
        let drawn = bounds(cx, "board-columns");
        let last = bounds(cx, columns(&template).last().copied().unwrap());
        let fits = last.right() <= drawn.right();
        assert_eq!(
            across(&shell, cx) > Pixels::ZERO,
            !fits,
            "the board scrolls sideways exactly when its columns do not fit"
        );
    }

    #[gpui::test]
    fn a_long_column_name_gives_way_to_its_count(cx: &mut TestAppContext) {
        let id = wide(&team()).columns[0].id.clone();
        let (shell, cx) = board_named(
            "strain-board-column",
            914_003,
            "Notes",
            Some(unbroken()),
            cx,
        );
        let part = |what: &str| selector(format!("board-column-{id}-{what}"));
        for steps in [0, TO_150] {
            zoom_pane(&shell, steps, cx);
            let at = format!("a long column name, zoomed {steps}");
            let (frame, name, said) = (
                bounds(cx, part("box")),
                bounds(cx, part("title")),
                bounds(cx, part("said")),
            );
            assert_inside(said, frame, &at);
            assert!(
                name.right() <= said.left(),
                "{at}: the name runs into its count"
            );
            assert!(
                said.size.height <= name.size.height,
                "{at}: the count wrapped onto a second line"
            );
        }
    }

    #[gpui::test]
    fn a_long_task_title_stays_inside_its_column(cx: &mut TestAppContext) {
        let (shell, cx) = board("strain-board-title", 914_002, &unbroken(), cx);
        for steps in [0, TO_150] {
            zoom_pane(&shell, steps, cx);
            for w in [NARROWEST, WIDE] {
                width(cx, w);
                assert_inside(
                    bounds(cx, "board-issue-1-title"),
                    bounds(cx, "board-column-backlog-box"),
                    &format!("a long issue title at {w:?}, zoomed {steps}"),
                );
                let off = bounds(cx, "board-issue-1-title").left()
                    - bounds(cx, "board-column-backlog-title").left();
                assert!(
                    off.abs() < gpui::px(1.),
                    "zoomed {steps}: the issue's words stand {off:?} off the column's name"
                );
            }
        }
    }
}

mod columns {
    use crate::board_page::column::column_count;
    use crate::shell::rig::{board_page, folder, keep_projects, nowhere, shell_on};
    use gpui::{BorrowAppContext as _, TestAppContext};
    use onehand_core::board::{Board, Column, Entry, MovesOn, Starts, Work};
    use onehand_core::project::{Project, ProjectId};
    use onehand_core::workspace::Workspace;
    use std::time::Duration;

    fn column(id: &str, name: &str, work: Work, starts: Starts) -> Column {
        Column {
            id: id.into(),
            name: name.into(),
            work,
            starts,
            moves_on: MovesOn::ByPerson,
            limit: None,
            entries: Vec::new(),
        }
    }

    /// To do, Plan (the branch workflow, started on a press, holding issue
    /// 4) and Review (a person's).
    fn board() -> Board {
        let mut board = Board::made("builtin:branch".into(), 2, &[], 0);
        board.columns[1] = column(
            "plan",
            "Plan",
            Work::Workflow {
                id: "builtin:branch".into(),
            },
            Starts::OnPress,
        );
        board.columns[1].entries.push(Entry {
            issue: 4,
            ..Entry::default()
        });
        board
            .columns
            .push(column("review", "Review", Work::Person, Starts::OnEntry));
        board
    }

    #[gpui::test]
    fn the_page_draws_the_boards_columns_in_order(cx: &mut TestAppContext) {
        let dir = folder("board-own-columns");
        let home = dir.join("p");
        std::fs::create_dir_all(&home).unwrap();
        let home = std::fs::canonicalize(home).unwrap();
        let (handle, shell, cx) = shell_on(
            cx,
            dir.join("tasks"),
            vec![nowhere()],
            Workspace::seeded("/tmp"),
        );
        let branch = onehand_core::workflow::builtin::all()
            .into_iter()
            .find(|t| t.id == "builtin:branch")
            .unwrap();
        cx.update(|_, cx| crate::workflow::offer(vec![branch], cx));
        let project = Project::new(ProjectId::mint(921), None, home);
        let file = onehand_core::project::file::issues_file(&project.id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let issues = serde_json::json!({"next": 5, "issues": [{"number": 4, "title": "Four"}]});
        std::fs::write(&file, issues.to_string()).unwrap();
        keep_projects(handle, &shell, vec![project.clone()], cx);
        let id = project.id.clone();
        cx.update(|_, cx| {
            let fx = cx.update_global::<crate::state::Shared, _>(|shared, _| {
                shared.boards.set_board(&id, Some(board()))
            });
            crate::board::carry(fx, cx);
        });
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_board(id, window, cx)));
        for _ in 0..300 {
            cx.run_until_parked();
            if cx.debug_bounds("board-issue-4").is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = board_page(&shell, cx);
        let x = |selector: &'static str, cx: &mut gpui::VisualTestContext| {
            cx.debug_bounds(selector)
                .unwrap_or_else(|| panic!("{selector} drawn"))
                .origin
                .x
        };
        let order = [
            "board-column-backlog-box",
            "board-column-todo-box",
            "board-column-plan-box",
            "board-column-review-box",
            "board-column-Done-box",
        ];
        let xs: Vec<_> = order.iter().map(|s| x(s, cx)).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "left to right");
        assert!(
            cx.debug_bounds("board-issue-4-answer-0").is_some(),
            "a row waiting for Start draws Start"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_column_with_a_limit_says_how_full_it_is() {
        let mut review = column("review", "Review", Work::Person, Starts::OnEntry);
        assert_eq!(column_count(&review), "0");
        review.limit = Some(2);
        review.entries.push(Entry::default());
        assert_eq!(column_count(&review), "1 of 2");
    }
}

/// An issue dragged near an edge of the board scrolls it a step that way,
/// held to the board's ends; away from the edges, nothing moves.
#[test]
fn a_drag_near_an_edge_scrolls_the_board_that_way() {
    use crate::board_page::column::dragged_to;
    use gpui::px;
    let (span, edge_step) = ((px(100.), px(900.)), (px(48.), px(16.)));
    // Scrolled 200 into 500, near the right edge: on, by a step.
    assert_eq!(
        dragged_to(px(880.), span, (px(-200.), px(500.)), edge_step),
        Some(px(-216.))
    );
    // Near the left edge: back, by a step.
    assert_eq!(
        dragged_to(px(120.), span, (px(-200.), px(500.)), edge_step),
        Some(px(-184.))
    );
    // Held to the ends.
    assert_eq!(
        dragged_to(px(120.), span, (px(-10.), px(500.)), edge_step),
        Some(px(0.))
    );
    assert_eq!(
        dragged_to(px(880.), span, (px(-500.), px(500.)), edge_step),
        None
    );
    // Away from the edges, or already at the end it nears.
    assert_eq!(
        dragged_to(px(500.), span, (px(-200.), px(500.)), edge_step),
        None
    );
    assert_eq!(
        dragged_to(px(120.), span, (px(0.), px(500.)), edge_step),
        None
    );
}

/// *Show issue* asks the window for the row's issue, by its number on the
/// board's project.
#[gpui::test]
fn show_issue_asks_the_window_for_the_issue(cx: &mut gpui::TestAppContext) {
    use super::{BoardPage, BoardPageEvent, press};
    use onehand_core::board::offers::Offer;
    use std::cell::RefCell;
    use std::rc::Rc;
    cx.update(onehand_ui::init);
    let (page, cx) = cx.add_window_view(|_, cx| BoardPage::new(cx));
    let heard: Rc<RefCell<Vec<u64>>> = Rc::default();
    let sink = heard.clone();
    cx.update(|_, cx| {
        cx.subscribe(&page, move |_, event: &BoardPageEvent, _| {
            let number = match event {
                BoardPageEvent::OpenIssue(number) => Some(*number),
                BoardPageEvent::OpenTask(_)
                | BoardPageEvent::Task(_)
                | BoardPageEvent::ProjectSettings(_)
                | BoardPageEvent::EditWorkflow { .. }
                | BoardPageEvent::EditColumn { .. } => None,
            };
            sink.borrow_mut().extend(number);
        })
        .detach();
    });
    let board = onehand_core::board::Board::made("w".into(), 1, &[4], 0);
    let id = onehand_core::project::ProjectId::mint(916_001);
    let show = press(&page.downgrade(), &id, &board, 4, &Offer::ShowIssue);
    let click = gpui::ClickEvent::Keyboard(Default::default());
    cx.update(|window, cx| show(&click, window, cx));
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [4]);
}

/// The Backlog a person fills: empty on a board read up from version 3,
/// then holding what is added, dropped on it or taken off it.
mod backlog {
    use crate::board_page::entries::{EntryDrag, to_backlog};
    use crate::board_page::press;
    use crate::shell::rig::strain::{assert_inside, bounds};
    use crate::shell::rig::{board_page, folder, keep_projects, nowhere, shell_on};
    use gpui::{BorrowAppContext as _, TestAppContext, VisualTestContext};
    use onehand_core::board::file::{BoardLoad, load_from, save_blocking};
    use onehand_core::board::offers::Offer;
    use onehand_core::board::{Board, Entry};
    use onehand_core::project::{Project, ProjectId};
    use onehand_core::workspace::Workspace;
    use std::time::Duration;

    fn until(
        what: &str,
        cx: &mut VisualTestContext,
        mut done: impl FnMut(&mut VisualTestContext) -> bool,
    ) {
        for _ in 0..300 {
            cx.run_until_parked();
            if done(cx) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{what} never came to pass");
    }

    /// A board as its file holds it: To do holding issue 2, worked by task
    /// `t-2`, and no Backlog.
    fn under_way(dir: &std::path::Path) -> Board {
        let mut board = Board::made("w".into(), 2, &[], 0);
        board.columns[0].entries.push(Entry {
            issue: 2,
            task: Some("t-2".into()),
            ..Entry::default()
        });
        let at = dir.join("under-way");
        save_blocking(&at, Some(&board)).unwrap();
        match load_from(&at) {
            BoardLoad::Found(board) => board,
            _ => panic!("the board is read back"),
        }
    }

    fn backlog_of(id: &ProjectId, cx: &mut VisualTestContext) -> Vec<(u64, Option<String>)> {
        cx.update(|_, cx| {
            let shared = crate::state::Shared::global(cx);
            (shared.boards.board(id).unwrap().backlog().iter())
                .map(|e| (e.issue, e.task.clone()))
                .collect()
        })
    }

    #[gpui::test]
    fn the_backlog_takes_what_is_added_dropped_and_removed(cx: &mut TestAppContext) {
        let dir = folder("board-backlog");
        let home = dir.join("p");
        std::fs::create_dir_all(&home).unwrap();
        let home = std::fs::canonicalize(home).unwrap();
        let (handle, shell, cx) = shell_on(
            cx,
            dir.join("tasks"),
            vec![nowhere()],
            Workspace::seeded("/tmp"),
        );
        let project = Project::new(ProjectId::mint(922), None, home.clone());
        let file = onehand_core::project::file::issues_file(&project.id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let issues = serde_json::json!({"next": 5, "issues": [
            {"number": 2, "title": "Two"},
            {"number": 4, "title": "Four"},
        ]});
        std::fs::write(&file, issues.to_string()).unwrap();
        keep_projects(handle, &shell, vec![project.clone()], cx);
        // Held by the window, so a change to its board redraws it.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(home, window, cx)));
        let id = project.id.clone();
        let board = under_way(&dir);
        assert!(board.backlog().is_empty(), "read with an empty Backlog");
        cx.update(|_, cx| {
            let store = dir.join("projects");
            let fx = cx.update_global::<crate::state::Shared, _>(|shared, _| {
                shared.boards = onehand_core::board::drive::BoardDrive::new(
                    Default::default(),
                    Default::default(),
                    store,
                );
                shared.boards.set_board(&id, Some(board))
            });
            crate::board::carry(fx, cx);
        });
        let i = id.clone();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_board(i, window, cx)));
        until("the board drawn", cx, |cx| {
            cx.debug_bounds("board-issue-2").is_some()
        });
        assert!(
            cx.debug_bounds("board-column-backlog-note").is_some(),
            "an empty Backlog says so: its one note, the issues being read or not"
        );

        let i = id.clone();
        cx.update(|window, cx| crate::board::add(&i, 4, window, cx));
        until("#4 added", cx, |cx| !backlog_of(&id, cx).is_empty());
        until("#4 drawn", cx, |cx| {
            cx.debug_bounds("board-issue-4").is_some()
        });
        assert_inside(
            bounds(cx, "board-issue-4"),
            bounds(cx, "board-column-backlog-box"),
            "an added issue stands in the Backlog",
        );
        assert!(cx.debug_bounds("board-column-backlog-note").is_none());

        let drop = to_backlog(&id, None);
        let drag = EntryDrag {
            issue: 2,
            task: Some("t-2".into()),
        };
        cx.update(|window, cx| drop(&drag, window, cx));
        until("#2 dropped", cx, |cx| backlog_of(&id, cx).len() == 2);
        assert_eq!(backlog_of(&id, cx), [(4, None), (2, Some("t-2".into()))]);

        // A Backlog row dropped on the one above it lands just before it.
        let onto_four = to_backlog(&id, Some(4));
        cx.update(|window, cx| onto_four(&drag, window, cx));
        until("#2 moved up", cx, |cx| backlog_of(&id, cx)[0].0 == 2);
        assert_eq!(backlog_of(&id, cx), [(2, Some("t-2".into())), (4, None)]);

        let page = board_page(&shell, cx);
        let board = cx.update(|_, cx| crate::state::Shared::global(cx).boards.board(&id).cloned());
        let remove = press(&page.downgrade(), &id, &board.unwrap(), 4, &Offer::Remove);
        let click = gpui::ClickEvent::Keyboard(Default::default());
        cx.update(|window, cx| remove(&click, window, cx));
        until("#4 removed", cx, |cx| backlog_of(&id, cx).len() == 1);
        assert_eq!(backlog_of(&id, cx), [(2, Some("t-2".into()))]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Issues that cannot be read are said once, along the page's foot, and
/// the Backlog's rows are still drawn by their numbers.
#[gpui::test]
fn an_unreadable_issues_file_is_said_at_the_pages_foot(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::{folder, keep_projects, nowhere, shell_on};
    use gpui::BorrowAppContext as _;
    use onehand_core::project::{Project, ProjectId};
    let dir = folder("board-unread");
    let home = dir.join("p");
    std::fs::create_dir_all(&home).unwrap();
    let home = std::fs::canonicalize(home).unwrap();
    let ws = onehand_core::workspace::Workspace::seeded("/tmp");
    let (handle, shell, cx) = shell_on(cx, dir.join("tasks"), vec![nowhere()], ws);
    let project = Project::new(ProjectId::mint(923), None, home.clone());
    let file = onehand_core::project::file::issues_file(&project.id);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{ not json").unwrap();
    keep_projects(handle, &shell, vec![project.clone()], cx);
    let id = project.id.clone();
    cx.update(|_, cx| {
        let mut board = onehand_core::board::Board::made("w".into(), 2, &[], 0);
        board.backlog.push(onehand_core::board::Entry {
            issue: 4,
            ..Default::default()
        });
        let fx = cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared.boards.set_board(&id, Some(board))
        });
        crate::board::carry(fx, cx);
    });
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_board(id, window, cx)));
    let mut said = false;
    for _ in 0..300 {
        cx.run_until_parked();
        said = cx.debug_bounds("board-issues-failed").is_some()
            && cx.debug_bounds("board-issue-4").is_some();
        if said {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let _ = std::fs::remove_dir_all(dir);
    assert!(
        said,
        "the failed read was never said, or the Backlog never drawn"
    );
    assert!(
        cx.debug_bounds("board-issues-reading").is_none(),
        "the read's state is said once"
    );
}
