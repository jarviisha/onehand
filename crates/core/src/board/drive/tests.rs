use super::*;
use crate::chat::Permissions;
use crate::project::ProjectId;
use crate::workflow::{Place, Template};

fn now() -> Now {
    Now {
        secs: 100,
        at: std::time::Instant::now(),
    }
}

fn id() -> ProjectId {
    ProjectId::mint(1)
}

fn drive() -> BoardDrive {
    BoardDrive::new(HashMap::new(), HashMap::new(), "/data/projects".into())
}

fn board(todo: &[u64]) -> Board {
    Board::made("mine".into(), 3, todo, 1)
}

/// A drive whose project has a board holding `todo`, written.
fn drive_with_todo(todo: &[u64]) -> BoardDrive {
    let mut d = drive();
    let w = write_of(d.set_board(&id(), Some(board(todo))));
    let _ = d.handle(
        Input::Written {
            id: id(),
            pending: w.pending,
            seq: w.seq,
            result: Ok(()),
        },
        now(),
    );
    d
}

fn todo_of(d: &BoardDrive) -> Vec<u64> {
    d.board(&id()).unwrap().todo()
}

/// The write among `fx`, taken out.
fn write_of(fx: Vec<Effect>) -> Box<BoardWrite> {
    fx.into_iter()
        .find_map(|e| match e {
            Effect::Write(w) => Some(w),
            Effect::Arm { .. }
            | Effect::Changed(_)
            | Effect::Signal(_)
            | Effect::ReadIssues { .. }
            | Effect::GivePlace { .. }
            | Effect::Resume { .. }
            | Effect::Start { .. }
            | Effect::NextRun { .. }
            | Effect::LeftDone { .. }
            | Effect::EnteredDone { .. }
            | Effect::Held { .. }
            | Effect::Accept { .. } => None,
        })
        .expect("a write")
}

fn flow(place: Place) -> Template {
    let mut template = crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    template.place = place;
    template
}

#[test]
fn add_todo_appends_once() {
    let mut d = drive_with_todo(&[]);
    let _ = d.add_todo(&id(), 4, now());
    assert!(d.add_todo(&id(), 4, now()).is_empty());
    assert_eq!(todo_of(&d), [4]);
}

#[test]
fn add_todo_leaves_an_issue_in_the_backlog() {
    let mut d = drive_with_todo(&[]);
    let _ = d.add(&id(), 7, Ok(()), now()).unwrap();
    assert!(d.add_todo(&id(), 7, now()).is_empty());
    assert!(todo_of(&d).is_empty());
    assert_eq!(backlog_of(&d), [7]);
}

#[test]
fn set_team_clamps() {
    let mut d = drive_with_todo(&[]);
    let _ = d.set_team(&id(), 0);
    assert_eq!(d.board(&id()).unwrap().team, 1);
    let _ = d.set_team(&id(), 12);
    assert_eq!(d.board(&id()).unwrap().team, 8);
}

#[test]
fn a_project_without_a_board_ignores_todo_changes() {
    let mut d = drive();
    assert!(d.add_todo(&id(), 4, now()).is_empty());
    assert!(d.set_team(&id(), 3).is_empty());
    assert!(d.board(&id()).is_none());
}

#[test]
fn bind_starts_small_and_keeps_what_a_rebind_had() {
    let mut d = drive();
    let flow = flow(Place::Worktree);
    assert!(d.bind(&id(), Some(&flow), Permissions::Auto, now()).is_ok());
    let bound = d.board(&id()).unwrap().clone();
    assert_eq!((bound.workflow(), bound.team), ("builtin:branch", 2));
    assert_eq!(
        bound.permissions,
        Some(Permissions::Auto),
        "the level chosen"
    );
    assert_eq!(bound.columns[1].limit, Some(4), "twice the team");
    assert!(bound.todo().is_empty());
    let _ = d.set_board(&id(), Some(board(&[4])));
    let mut copy = flow.clone();
    copy.id = "copy".into();
    assert!(d
        .bind_copy(&id(), "mine", &copy, now())
        .is_some_and(|bound| bound.is_ok()));
    let kept = d.board(&id()).unwrap().clone();
    assert_eq!((kept.workflow(), kept.team), ("copy", 3));
    assert_eq!(kept.todo(), [4]);
}

#[test]
fn bind_refuses_what_a_board_cannot_run() {
    let mut d = drive();
    assert!(d
        .bind(&id(), None, Permissions::Auto, now())
        .is_err_and(|why| why.contains("gone")));
    let checkout = flow(Place::Checkout);
    assert!(d
        .bind(&id(), Some(&checkout), Permissions::Auto, now())
        .is_err());
    assert!(d.board(&id()).is_none());
    assert!(
        d.bind_copy(&id(), "mine", &checkout, now()).is_none(),
        "no board to copy for"
    );
}

#[test]
fn unbinding_asks_only_over_a_to_do() {
    assert!(!drive().unbinding_asks(&id()));
    assert!(!drive_with_todo(&[]).unbinding_asks(&id()));
    assert!(drive_with_todo(&[4]).unbinding_asks(&id()));
}

#[test]
fn unbind_writes_none() {
    let mut d = drive_with_todo(&[4]);
    let w = write_of(d.unbind(&id()));
    assert!(w.board.is_none());
    assert_eq!(
        w.dir,
        std::path::Path::new("/data/projects").join(id().as_str())
    );
    assert!(d.board(&id()).is_none());
}

#[test]
fn a_failed_write_puts_the_board_back() {
    let mut d = drive_with_todo(&[4]);
    let w = write_of(d.add_todo(&id(), 9, now()));
    assert_eq!(w.board.as_ref().unwrap().todo(), [4, 9]);
    let fx = d.handle(
        Input::Written {
            id: id(),
            pending: w.pending,
            seq: w.seq,
            result: Err("disk full".into()),
        },
        now(),
    );
    assert_eq!(todo_of(&d), [4]);
    let changed = fx.iter().any(|e| match e {
        Effect::Changed(of) => *of == id(),
        Effect::Write(_)
        | Effect::Arm { .. }
        | Effect::Signal(_)
        | Effect::ReadIssues { .. }
        | Effect::GivePlace { .. }
        | Effect::Resume { .. }
        | Effect::Start { .. }
        | Effect::NextRun { .. }
        | Effect::LeftDone { .. }
        | Effect::EnteredDone { .. }
        | Effect::Held { .. }
        | Effect::Accept { .. } => false,
    });
    let said = fx.iter().any(|e| match e {
        Effect::Signal(Signal::SaveFailed { id: of, why }) => *of == id() && why == "disk full",
        Effect::Signal(Signal::NotStarted { .. }) => false,
        Effect::Write(_)
        | Effect::Arm { .. }
        | Effect::Changed(_)
        | Effect::ReadIssues { .. }
        | Effect::GivePlace { .. }
        | Effect::Resume { .. }
        | Effect::Start { .. }
        | Effect::NextRun { .. }
        | Effect::LeftDone { .. }
        | Effect::EnteredDone { .. }
        | Effect::Held { .. }
        | Effect::Accept { .. } => false,
    });
    assert!(changed && said);
}

#[test]
fn set_team_waits_then_writes_once() {
    let mut d = drive_with_todo(&[]);
    let token = |fx: &[Effect]| {
        fx.iter()
            .find_map(|e| match e {
                Effect::Arm { token, .. } => Some(*token),
                Effect::Write(_)
                | Effect::Changed(_)
                | Effect::Signal(_)
                | Effect::ReadIssues { .. }
                | Effect::GivePlace { .. }
                | Effect::Resume { .. }
                | Effect::Start { .. }
                | Effect::NextRun { .. }
                | Effect::LeftDone { .. }
                | Effect::EnteredDone { .. }
                | Effect::Held { .. }
                | Effect::Accept { .. } => None,
            })
            .expect("a wait")
    };
    let first = token(&d.set_team(&id(), 4));
    let second = token(&d.set_team(&id(), 5));
    assert!(d.handle(Input::Elapsed { token: first }, now()).is_empty());
    let w = write_of(d.handle(Input::Elapsed { token: second }, now()));
    assert_eq!(w.board.unwrap().team, 5);
}

#[test]
fn flush_writes_a_waiting_team() {
    let mut d = drive_with_todo(&[]);
    let _ = d.set_team(&id(), 6);
    let w = write_of(d.flush());
    assert_eq!(w.board.unwrap().team, 6);
    assert!(d.flush().is_empty(), "nothing waits any more");
}

#[test]
fn an_unreadable_board_is_never_written() {
    let mut unreadable = HashMap::new();
    unreadable.insert(id(), "too new".to_string());
    let mut d = BoardDrive::new(HashMap::new(), unreadable, "/data/projects".into());
    assert!(d.add_todo(&id(), 4, now()).is_empty());
    assert!(d.set_team(&id(), 3).is_empty());
    assert!(d.unbind(&id()).is_empty());
    assert_eq!(d.unreadable(&id()), Some("too new"));
}

#[test]
fn binding_an_unreadable_board_says_why() {
    let mut unreadable = HashMap::new();
    unreadable.insert(id(), "too new".to_string());
    let mut d = BoardDrive::new(HashMap::new(), unreadable, "/data/projects".into());
    let flow = flow(Place::Worktree);
    assert!(d
        .bind(&id(), Some(&flow), Permissions::Auto, now())
        .is_err_and(|why| why.contains("too new")));
    assert!(d
        .bind_copy(&id(), "mine", &flow, now())
        .is_some_and(|bound| bound.is_err_and(|why| why.contains("too new"))));
}

#[test]
fn a_change_says_changed() {
    let mut d = drive_with_todo(&[]);
    let fx = d.add_todo(&id(), 4, now());
    assert!(fx.iter().any(|e| match e {
        Effect::Changed(of) => *of == id(),
        Effect::Write(_)
        | Effect::Arm { .. }
        | Effect::Signal(_)
        | Effect::ReadIssues { .. }
        | Effect::GivePlace { .. }
        | Effect::Resume { .. }
        | Effect::Start { .. }
        | Effect::NextRun { .. }
        | Effect::LeftDone { .. }
        | Effect::EnteredDone { .. }
        | Effect::Held { .. }
        | Effect::Accept { .. } => false,
    }));
}

#[test]
fn bind_copy_rebinds_the_columns_running_what_it_copies() {
    let mut d = drive_with_todo(&[4]);
    let mut copy = flow(Place::Worktree);
    copy.id = "copy".into();
    assert!(
        d.bind_copy(&id(), "elsewhere", &copy, now()).is_none(),
        "the board runs no such workflow"
    );
    assert!(d
        .bind_copy(&id(), "mine", &copy, now())
        .is_some_and(|bound| bound.is_ok()));
    assert_eq!(d.board(&id()).unwrap().workflow(), "copy");
}

#[test]
fn column_holding_names_the_column_whose_entry_names_the_task() {
    let mut b = board(&[]);
    b.columns[1].entries.push(crate::board::Entry {
        issue: 4,
        task: Some("t".into()),
        ..crate::board::Entry::default()
    });
    let mut d = drive();
    let w = write_of(d.set_board(&id(), Some(b)));
    let _ = d.handle(
        Input::Written {
            id: id(),
            pending: w.pending,
            seq: w.seq,
            result: Ok(()),
        },
        now(),
    );
    let name = d.board(&id()).unwrap().columns[1].name.clone();
    assert_eq!(d.column_holding("t"), Some(name.as_str()));
    assert_eq!(d.column_holding("other"), None);
}

fn reads(fx: &[Effect]) -> bool {
    fx.iter().any(|e| match e {
        Effect::ReadIssues { .. } => true,
        Effect::Write(_)
        | Effect::Arm { .. }
        | Effect::Changed(_)
        | Effect::Signal(_)
        | Effect::GivePlace { .. }
        | Effect::Resume { .. }
        | Effect::Start { .. }
        | Effect::NextRun { .. }
        | Effect::LeftDone { .. }
        | Effect::EnteredDone { .. }
        | Effect::Held { .. }
        | Effect::Accept { .. } => false,
    })
}

fn backlog_of(d: &BoardDrive) -> Vec<u64> {
    (d.board(&id()).unwrap().backlog().iter())
        .map(|e| e.issue)
        .collect()
}

#[test]
fn add_writes_the_issue_into_the_backlog_and_looks() {
    let mut d = drive_with_todo(&[4]);
    let fx = d.add(&id(), 7, Ok(()), now()).unwrap();
    assert!(reads(&fx));
    let w = write_of(fx);
    assert!(w.board.unwrap().in_backlog(7));
    assert_eq!(backlog_of(&d), [7]);
}

#[test]
fn add_refuses_three_ways() {
    let mut d = drive_with_todo(&[4]);
    let why = "Only an open issue can go on the board".to_string();
    assert_eq!(d.add(&id(), 7, Err(why.clone()), now()).err().unwrap(), why);
    assert_eq!(
        d.add(&id(), 4, Ok(()), now()).err().unwrap(),
        "#4 is already on the board"
    );
    let _ = d.add(&id(), 7, Ok(()), now()).unwrap();
    assert_eq!(
        d.add(&id(), 7, Ok(()), now()).err().unwrap(),
        "#7 is already on the board"
    );
    assert_eq!(
        drive().add(&id(), 7, Ok(()), now()).err().unwrap(),
        "There is no board here"
    );
}

#[test]
fn back_refuses_while_its_task_works_and_else_writes() {
    let mut d = drive_with_todo(&[4]);
    assert_eq!(
        d.back(&id(), 4, None, true, now()).err().unwrap(),
        "It is at work: Stop it first"
    );
    let fx = d.back(&id(), 4, None, false, now()).unwrap();
    assert!(reads(&fx));
    assert_eq!(backlog_of(&d), [4]);
    assert!(todo_of(&d).is_empty());
}

#[test]
fn unbinding_asks_over_a_backlog_alone() {
    let mut d = drive_with_todo(&[]);
    let _ = d.add(&id(), 7, Ok(()), now()).unwrap();
    assert!(d.unbinding_asks(&id()));
}

#[test]
fn a_board_made_again_starts_with_an_empty_backlog() {
    let mut d = drive_with_todo(&[]);
    let _ = d.add(&id(), 7, Ok(()), now()).unwrap();
    let _ = d.unbind(&id());
    let _ = d
        .bind(
            &id(),
            Some(&flow(Place::Worktree)),
            Permissions::Auto,
            now(),
        )
        .unwrap();
    assert!(backlog_of(&d).is_empty());
}

/// The board's level is written at once and kept by a rebind.
#[test]
fn the_boards_level_is_set_and_kept_by_a_rebind() {
    let mut d = drive();
    let flow = flow(Place::Worktree);
    let _ = d
        .bind(&id(), Some(&flow), Permissions::AllowEdits, now())
        .unwrap();
    let fx = d.set_permissions(&id(), Permissions::Bypass);
    assert!(!fx.is_empty());
    assert_eq!(d.board(&id()).unwrap().runs_may(), Permissions::Bypass);
    let _ = d
        .bind(&id(), Some(&flow), Permissions::Manual, now())
        .unwrap();
    assert_eq!(d.board(&id()).unwrap().runs_may(), Permissions::Bypass);
}
