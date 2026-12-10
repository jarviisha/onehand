use super::*;
use crate::board::model::Board;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onehand-boardfile-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn made() -> Board {
    Board::made("builtin:board".into(), 3, &[4, 9], 100)
}

#[test]
fn a_board_round_trips() {
    let dir = scratch("round");
    save_blocking(&dir, Some(&made())).unwrap();
    match load_from(&dir) {
        BoardLoad::Found(board) => assert_eq!(board, made()),
        BoardLoad::Missing | BoardLoad::Unreadable(_) => panic!("not read back"),
    }
}

#[test]
fn none_removes_the_file() {
    let dir = scratch("none");
    save_blocking(&dir, Some(&made())).unwrap();
    save_blocking(&dir, None).unwrap();
    assert!(!dir.join(FILE).exists());
    save_blocking(&dir, None).unwrap();
    match load_from(&dir) {
        BoardLoad::Missing => {}
        BoardLoad::Found(_) | BoardLoad::Unreadable(_) => panic!("still there"),
    }
}

#[test]
fn a_newer_version_is_unreadable() {
    let dir = scratch("newer");
    let mut board = made();
    board.schema_version = 7;
    save_blocking(&dir, Some(&board)).unwrap();
    match load_from(&dir) {
        BoardLoad::Unreadable(why) => assert!(why.contains('7'), "{why}"),
        BoardLoad::Found(_) | BoardLoad::Missing => panic!("read a newer board"),
    }
}

#[test]
fn load_all_lists_boards_and_problems() {
    let root = scratch("all");
    let id = crate::project::ProjectId::mint;
    let (a, b, c) = (
        root.join(id(1).as_str()),
        root.join(id(2).as_str()),
        root.join(id(3).as_str()),
    );
    for dir in [&a, &b, &c] {
        std::fs::create_dir_all(dir).unwrap();
    }
    save_blocking(&a, Some(&made())).unwrap();
    std::fs::write(b.join(FILE), "not = [toml").unwrap();
    let (boards, problems) = load_all_blocking(&root);
    assert_eq!(boards.get(&id(1)), Some(&made()));
    assert!(!boards.contains_key(&id(3)));
    assert!(problems.contains_key(&id(2)));
    assert_eq!(problems.len(), 1);
}

/// A board of an earlier version is unreadable, and stays as it is.
#[test]
fn an_earlier_version_is_unreadable_and_kept() {
    for version in [1, 2, 3] {
        let dir = scratch(&format!("earlier-{version}"));
        let mut board = made();
        board.schema_version = version;
        save_blocking(&dir, Some(&board)).unwrap();
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        match load_from(&dir) {
            BoardLoad::Unreadable(why) => {
                assert!(why.contains(&format!("version {version}")), "{why}")
            }
            BoardLoad::Found(_) | BoardLoad::Missing => panic!("read version {version}"),
        }
        assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), text);
    }
}

/// A `board` key left in `project.toml` is not a board: the project's folder
/// reads as having none.
#[test]
fn a_board_key_in_its_project_is_no_board() {
    let root = scratch("in-project");
    let id = crate::project::ProjectId::mint(8);
    let dir = root.join(id.as_str());
    let project = crate::project::Project::new(id.clone(), None, "/code/a".into());
    crate::project::file::save_to(&project, &dir).unwrap();
    let path = dir.join(crate::project::file::FILE);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("\n[board]\nworkflow = \"w\"\ntodo = [4]\n");
    std::fs::write(&path, text).unwrap();
    let (boards, unreadable) = load_all_blocking(&root);
    assert!(boards.is_empty() && unreadable.is_empty(), "{unreadable:?}");
}

/// A board under way, sparse lists left out, reads back as written.
#[test]
fn a_board_under_way_round_trips() {
    let dir = scratch("under-way");
    let board = made().holding(
        vec![crate::board::Entry {
            issue: 4,
            task: Some("a".into()),
            run: Some("a".into()),
            since: 1,
            done: false,
        }],
        Vec::new(),
    );
    save_blocking(&dir, Some(&board)).unwrap();
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
    assert!(
        !text.contains("backlog") && !text.contains("done = ["),
        "{text}"
    );
    let BoardLoad::Found(read) = load_from(&dir) else {
        panic!("not read back")
    };
    assert_eq!(read, board);
}

#[test]
fn a_backlog_round_trips() {
    let dir = scratch("backlog");
    let board = made().added(7, 5).added(8, 6);
    save_blocking(&dir, Some(&board)).unwrap();
    let BoardLoad::Found(read) = load_from(&dir) else {
        panic!("not read back")
    };
    assert_eq!(read, board);
    assert_eq!(read.backlog().len(), 2);
}

/// A board's level round-trips; a board written with none reads as Manual,
/// and a board with none writes no line for it.
#[test]
fn a_boards_level_round_trips_and_none_reads_as_manual() {
    use crate::chat::Permissions;
    let dir = scratch("level");
    let auto = made().with_permissions(Permissions::Auto);
    save_blocking(&dir, Some(&auto)).unwrap();
    match load_from(&dir) {
        BoardLoad::Found(board) => assert_eq!(board.runs_may(), Permissions::Auto),
        BoardLoad::Missing | BoardLoad::Unreadable(_) => panic!("not read back"),
    }
    save_blocking(&dir, Some(&made())).unwrap();
    let written = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
        .collect::<String>();
    assert!(!written.contains("permissions"), "{written}");
    match load_from(&dir) {
        BoardLoad::Found(board) => assert_eq!(board.runs_may(), Permissions::Manual),
        BoardLoad::Missing | BoardLoad::Unreadable(_) => panic!("not read back"),
    }
}
