use super::super::*;
use crate::project::ProjectId;
use std::collections::HashSet;

fn now() -> Now {
    Now {
        secs: 100,
        at: std::time::Instant::now(),
    }
}

fn id() -> ProjectId {
    ProjectId::mint(1)
}

/// A drive whose project's board holds `todo`, its work column `work` and
/// Done `done`, as this build writes a board under way.
fn drive(todo: &[u64], work: &[(&str, u64)], done: &[(&str, u64)]) -> BoardDrive {
    let entry = |run: bool| {
        move |&(task, issue): &(&str, u64)| crate::board::Entry {
            issue,
            task: Some(task.into()),
            run: run.then(|| task.into()),
            since: 1,
            done: false,
        }
    };
    let board = Board::made("w".into(), 2, todo, 1).holding(
        work.iter().map(entry(true)).collect(),
        done.iter().map(entry(false)).collect(),
    );
    let mut boards = HashMap::new();
    boards.insert(id(), board);
    BoardDrive::new(boards, HashMap::new(), "/data/projects".into())
}

fn held(fx: &[Effect]) -> Option<HashSet<String>> {
    fx.iter().find_map(|e| match e {
        Effect::Held { tasks } => Some(tasks.clone()),
        Effect::Accept { .. }
        | Effect::Write(_)
        | Effect::Arm { .. }
        | Effect::Changed(_)
        | Effect::Signal(_)
        | Effect::ReadIssues { .. }
        | Effect::GivePlace { .. }
        | Effect::Resume { .. }
        | Effect::Start { .. }
        | Effect::NextRun { .. }
        | Effect::KeepOpen { .. }
        | Effect::EnteredDone { .. } => None,
    })
}

fn read(d: &mut BoardDrive) -> Vec<Effect> {
    d.handle(Input::TasksRead, now())
}

/// The tasks read, a board says what its work column holds, and changes
/// nothing: a board kept as this build writes it is read as it is.
#[test]
fn held_names_work_entries_only_and_the_board_is_unchanged() {
    let mut d = drive(&[4], &[("a", 5), ("b", 6)], &[("c", 7)]);
    let before = d.board(&id()).cloned();
    let fx = read(&mut d);
    assert_eq!(
        held(&fx),
        Some(["a", "b"].map(String::from).into_iter().collect())
    );
    assert_eq!(d.board(&id()).cloned(), before);
    assert_eq!(fx.len(), 1, "nothing written");
}

#[test]
fn an_entry_whose_start_is_on_its_way_is_kept() {
    let mut d = drive(&[4], &[], &[]);
    d.starting.entry(id()).or_default().insert(4);
    let board = d
        .board(&id())
        .unwrap()
        .placed(4, 1, None, 2)
        .begun(4, "t", "t");
    d.boards.boards.insert(id(), board);
    let _ = read(&mut d);
    assert_eq!(d.board(&id()).unwrap().work().len(), 1);
}
