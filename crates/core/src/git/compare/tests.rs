use super::*;
use crate::project::testing::{git, repo_with_worktree, scratch};
use std::path::PathBuf;

/// A repository of one commit holding `files`.
pub(crate) fn repo(case: &str, files: &[(&str, &str)]) -> PathBuf {
    let top = std::fs::canonicalize(scratch(case)).unwrap();
    git(&top, &["init", "-q", "-b", "main"]);
    git(&top, &["config", "user.email", "t@example.com"]);
    git(&top, &["config", "user.name", "T"]);
    for (name, text) in files {
        write(&top, name, text);
    }
    git(&top, &["add", "."]);
    git(&top, &["commit", "-qm", "one"]);
    top
}

pub(crate) fn write(top: &Path, name: &str, text: &str) {
    let path = top.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn added(words: &str) -> Row {
    Row::Added(words.into())
}

fn removed(words: &str) -> Row {
    Row::Removed(words.into())
}

fn context(words: &str) -> Row {
    Row::Context(words.into())
}

/// The text of one tracked file against `HEAD`.
fn text(top: &Path, name: &str) -> Vec<Row> {
    let mut texts = texts_blocking(top, "HEAD", &[(name.into(), None)]).unwrap();
    texts
        .remove(Path::new(name))
        .unwrap()
        .expect("not too large")
}

/// Several hunks, blank lines, no newline at the end, and lines that look
/// like a patch's own.
#[test]
fn a_changed_files_lines_are_read_as_they_are() {
    let old: String = (1..=40).map(|n| format!("{n}\n")).collect();
    let top = repo("cmp-lines", &[("a", &old), ("b", "-- x\n\nend\n")]);
    write(
        &top,
        "a",
        &old.replace("\n20\n", "\nnew\n").replace("\n30\n", "\n"),
    );
    write(&top, "b", "diff --git a/z b/z\n@@ -1 +1 @@\n\nend");
    let rows = text(&top, "a");
    assert_eq!(rows[0], Row::Skipped(16));
    assert_eq!(rows[4..6], [removed("20"), added("new")]);
    assert_eq!(rows[9], Row::Skipped(3));
    assert_eq!(rows[13], removed("30"));
    assert_eq!(rows.len(), 17);
    assert_eq!(
        text(&top, "b"),
        [
            removed("-- x"),
            added("diff --git a/z b/z"),
            added("@@ -1 +1 @@"),
            context(""),
            removed("end"),
            added("end"),
        ]
    );
    let _ = std::fs::remove_dir_all(top);
}

/// A hunk holding only removals names the line before it.
#[test]
fn lines_past_a_pure_removal_keep_their_numbers() {
    let patch = b"diff --git a/a b/a\n@@ -5,2 +4,0 @@\n-x\n-y\n@@ -10 +8 @@\n-p\n+q\n";
    let rows = parse_patch(patch).remove(0);
    let numbers: Vec<_> = crate::diff::numbers(&rows).collect();
    assert_eq!(rows[0], Row::Skipped(4));
    assert_eq!(numbers.last(), Some(&Some(8)));
}

/// Files are told by what differs from the commit: one only touched, and one
/// changed and put back, are not among them.
#[cfg(unix)]
#[test]
fn each_file_is_listed_by_how_it_differs() {
    use std::os::unix::fs::{symlink, PermissionsExt as _};
    let names = ["same", "back", "mode", "link", "gone", "old name", "edit"];
    let files: Vec<_> = names.iter().map(|name| (*name, "1\n2\n3\n4\n")).collect();
    let top = repo("cmp-kinds", &files);
    // Its own lines, so git does not take it for what `new name` was.
    write(&top, "gone", "a\nb\nc\nd\n");
    git(&top, &["commit", "-qam", "two"]);
    // Written again as it was: only its times differ.
    write(&top, "same", "1\n2\n3\n4\n");
    write(&top, "back", "other");
    git(&top, &["add", "back"]);
    write(&top, "back", "1\n2\n3\n4\n");
    std::fs::set_permissions(top.join("mode"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_file(top.join("link")).unwrap();
    symlink("edit", top.join("link")).unwrap();
    std::fs::remove_file(top.join("gone")).unwrap();
    git(&top, &["mv", "old name", "new name"]);
    write(&top, "edit", "1\n2\n3\n5\n");
    write(&top, "bin", "a\0b");
    git(&top, &["add", "bin"]);

    let list = list_blocking(&top, "HEAD").unwrap();
    let said: Vec<_> = list
        .iter()
        .map(|file| (file.path.to_str().unwrap(), file.letter, file.lines))
        .collect();
    assert_eq!(
        said,
        [
            ("bin", Letter::Added, None),
            ("edit", Letter::Modified, Some((1, 1))),
            ("gone", Letter::Deleted, Some((0, 4))),
            ("link", Letter::Retyped, Some((1, 4))),
            ("mode", Letter::Modified, Some((0, 0))),
            ("new name", Letter::Renamed, Some((0, 0))),
        ]
    );
    let named = |name: &str| {
        list.iter()
            .find(|file| file.path == Path::new(name))
            .unwrap()
    };
    assert_eq!(named("mode").modes, (0o100_644, EXECUTABLE));
    assert_eq!(named("link").modes, (0o100_644, LINK));
    assert_eq!(
        named("new name").was.as_deref(),
        Some(Path::new("old name"))
    );

    // All read by one git, each under its own name.
    let wanted: Vec<_> = list
        .iter()
        .map(|file| (file.path.clone(), file.was.clone()))
        .collect();
    let texts = texts_blocking(&top, "HEAD", &wanted).unwrap();
    assert_eq!(texts.len(), wanted.len());
    let rows = |name: &str| texts[Path::new(name)].as_deref().expect("not too large");
    assert_eq!(rows("bin"), []);
    assert_eq!(rows("mode"), []);
    assert_eq!(rows("link").last(), Some(&added("edit")));
    assert_eq!(rows("edit")[3..], [removed("4"), added("5")]);
    let _ = std::fs::remove_dir_all(top);
}

/// A name is taken as it is spelt, never as a pattern, and one holding a tab
/// or a line's end is still that file's.
#[cfg(unix)]
#[test]
fn an_odd_name_is_its_own_file() {
    let names = ["a[1].txt", "a1.txt", ":(top)x", "tab\there", "two\nlines"];
    let files: Vec<_> = names.iter().map(|name| (*name, "1\n")).collect();
    let top = repo("cmp-names", &files);
    for name in names {
        write(&top, name, &format!("{name:?}\n"));
    }
    for name in names {
        let texts = texts_blocking(&top, "HEAD", &[(name.into(), None)]).unwrap();
        let rows = [removed("1"), added(&format!("{name:?}"))];
        assert_eq!(texts.len(), 1, "{name:?} alone");
        assert_eq!(texts[Path::new(name)].as_deref(), Some(&rows[..]));
    }
    let _ = std::fs::remove_dir_all(top);
}

/// Attributes that call every file text have git diff one of any size: one
/// the commit holds past the limit is told unread, and the others are read.
#[test]
fn a_file_too_large_before_is_not_read_whatever_its_attributes() {
    let long = "a line of it\n".repeat(FILE_BYTES as usize / 13 + 1);
    let files = [
        (".gitattributes", "* diff\n"),
        ("dir/dump", &long),
        ("a", "1\n"),
    ];
    let top = repo("cmp-large", &files);
    write(&top, "dir/dump", "1\n");
    write(&top, "a", "2\n");
    let wanted = [("dir/dump".into(), None), ("a".into(), None)];
    let texts = texts_blocking(&top, "HEAD", &wanted).unwrap();
    assert_eq!(texts[Path::new("dir/dump")], None);
    assert_eq!(texts[Path::new("a")], Some(vec![removed("1"), added("2")]));
    let alone = texts_blocking(&top, "HEAD", &wanted[..1]).unwrap();
    assert_eq!(alone[Path::new("dir/dump")], None);
    let _ = std::fs::remove_dir_all(top);
}

/// What only the status knows: in conflict, untracked, staged, and a
/// repository inside this one.
#[test]
fn the_status_says_what_a_diff_cannot() {
    let top = repo("cmp-status", &[("a", "1\n"), ("cached", "1\n")]);
    git(&top, &["checkout", "-qb", "other"]);
    write(&top, "a", "2\n");
    git(&top, &["commit", "-qam", "two"]);
    git(&top, &["checkout", "-q", "main"]);
    write(&top, "a", "3\n");
    git(&top, &["commit", "-qam", "three"]);
    // It fails on the conflict, as it must.
    let _ = output_within(
        super::super::run::act(&top).args(["merge", "-q", "other"]),
        LOCAL_LIMIT,
    );
    git(&top, &["rm", "-q", "--cached", "cached"]);
    write(&top, "in a folder/new", "n");
    std::fs::create_dir_all(top.join("inner")).unwrap();
    git(&top.join("inner"), &["init", "-q"]);

    let status = status_blocking(&top).unwrap();
    let said = |name: &str| status.paths[Path::new(name)];
    assert!(status.head.is_some());
    assert!(said("a").conflicted);
    assert!(said("cached").staged && said("cached").untracked);
    assert!(said("in a folder/new").untracked && !said("in a folder/new").staged);
    assert!(said("inner").repository);
    assert_eq!(status.paths.len(), 4);
    let _ = std::fs::remove_dir_all(top);
}

/// **A repository's configuration starts no program here**, but for the
/// filter its files are kept through: no external diff, no text converter,
/// no file system monitor.
#[cfg(unix)]
#[test]
fn a_read_starts_no_program_but_a_filter() {
    use std::os::unix::fs::PermissionsExt as _;
    let top = repo(
        "cmp-programs",
        &[("a.txt", "1\n"), ("b.dat", "1\n"), (".gitattributes", "")],
    );
    let ran = |name: &str| top.join(".git").join(format!("ran-{name}"));
    let program = |name: &str| {
        let path = top.join(".git").join(name);
        let script = format!("#!/bin/sh\ntouch '{}'\ncat \"$@\"\n", ran(name).display());
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_str().unwrap().to_string()
    };
    for (key, name) in [
        ("diff.external", "external"),
        ("diff.conv.textconv", "converter"),
        ("core.fsmonitor", "monitor"),
        ("filter.kept.clean", "filter"),
    ] {
        git(&top, &["config", key, &program(name)]);
    }
    write(
        &top,
        ".gitattributes",
        "*.txt diff=conv\n*.dat filter=kept\n",
    );
    write(&top, "a.txt", "2\n");
    write(&top, "b.dat", "2\n");

    status_blocking(&top).unwrap();
    assert_eq!(list_blocking(&top, "HEAD").unwrap().len(), 3);
    assert_eq!(text(&top, "a.txt"), [removed("1"), added("2")]);
    for name in ["external", "converter", "monitor"] {
        assert!(!ran(name).exists(), "the {name} ran");
    }
    assert!(ran("filter").exists(), "git compares through the filter");
    let _ = std::fs::remove_dir_all(top);
}

/// No read writes the index, whose content and place on disk stay as they
/// are though a file's times moved and a refresh would have something to
/// record.
#[cfg(unix)]
#[test]
fn no_read_writes_the_index() {
    use std::os::unix::fs::MetadataExt as _;
    for split in [false, true] {
        let top = repo("cmp-index", &[("a", "1\n"), ("b", "1\n")]);
        if split {
            git(&top, &["update-index", "--split-index"]);
        }
        let later = SystemTime::now() + std::time::Duration::from_secs(60);
        let touch = std::fs::File::options().write(true).open(top.join("a"));
        touch.unwrap().set_modified(later).unwrap();
        write(&top, "b", "2\n");
        let index = || {
            let path = top.join(".git/index");
            let meta = std::fs::metadata(&path).unwrap();
            (std::fs::read(path).unwrap(), meta.ino(), meta.mtime_nsec())
        };
        let before = index();
        status_blocking(&top).unwrap();
        assert!(before == index(), "the status, split {split}");
        list_blocking(&top, "HEAD").unwrap();
        assert!(before == index(), "the list, split {split}");
        text(&top, "b");
        assert!(before == index(), "the text, split {split}");
        merge_base_blocking(&top, "main").unwrap();
        empty_tree_blocking(&top).unwrap();
        assert!(before == index(), "the start, split {split}");
        assert!(!top.join(".git/index.lock").exists());
        let _ = std::fs::remove_dir_all(top);
    }
}

/// The base is where two branches parted; two with nothing in common have
/// none, which is no failure.
#[test]
fn the_base_is_where_the_work_left_the_branch() {
    let (main, wt) = repo_with_worktree("cmp-base");
    let start = crate::git::branch::head_blocking(&main).unwrap();
    git(&main, &["commit", "-q", "--allow-empty", "-m", "on main"]);
    git(&wt, &["commit", "-q", "--allow-empty", "-m", "on w"]);
    let base = |name| merge_base_blocking(&wt, name);
    assert_eq!(base("refs/heads/main"), Ok(Some(start)));
    assert!(base("refs/heads/none").is_err());
    git(&main, &["checkout", "-q", "--orphan", "apart"]);
    git(&main, &["commit", "-q", "--allow-empty", "-m", "apart"]);
    assert_eq!(base("refs/heads/apart"), Ok(None));
    let _ = std::fs::remove_dir_all(main.parent().unwrap());
}

/// An untracked file is read as itself: a link as where it leads, what git
/// would call binary as binary, one past the bound not at all.
#[cfg(unix)]
#[test]
fn an_untracked_file_is_read_without_following_it() {
    let dir = scratch("cmp-contents");
    let at = |name: &str, text: &[u8]| {
        std::fs::write(dir.join(name), text).unwrap();
        contents_blocking(&dir.join(name))
    };
    let lines = |words: &[&str]| Contents::Lines(words.iter().map(|w| w.to_string()).collect());
    assert_eq!(at("a", b"1\r\n\n2"), lines(&["1", "", "2"]));
    assert_eq!(at("b", b"1\n"), lines(&["1"]));
    assert_eq!(at("empty", b""), lines(&[]));
    assert_eq!(at("bin", b"a\0b"), Contents::Binary);
    assert_eq!(
        at("big", &vec![b'a'; FILE_BYTES as usize + 1]),
        Contents::Large
    );
    std::os::unix::fs::symlink("/etc/passwd", dir.join("link")).unwrap();
    assert_eq!(
        contents_blocking(&dir.join("link")),
        lines(&["/etc/passwd"])
    );
    assert_eq!(contents_blocking(&dir), Contents::Nothing);
    assert_eq!(contents_blocking(&dir.join("none")), Contents::Nothing);
    let _ = std::fs::remove_dir_all(dir);
}

/// A file rewritten at the same size with its own time put back has another
/// stamp all the same.
#[cfg(unix)]
#[test]
fn a_rewrite_with_its_time_put_back_is_told() {
    let dir = scratch("cmp-stamp");
    let path = dir.join("a");
    std::fs::write(&path, "one").unwrap();
    let before = Stamp::of(&path).unwrap();
    let time = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "two").unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(time).unwrap();
    assert_ne!(Stamp::of(&path), Some(before));
    let now = SystemTime::now();
    assert!(before.just_written(now));
    assert!(!before.just_written(now + std::time::Duration::from_secs(5)));
    let _ = std::fs::remove_dir_all(dir);
}
