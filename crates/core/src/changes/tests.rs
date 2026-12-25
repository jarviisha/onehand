use super::*;
use crate::git::compare::tests::{repo, write};
use crate::project::testing::{git, repo_with_worktree};

fn ask(root: &Path, comparison: Comparison) -> Ask {
    Ask {
        root: root.to_path_buf(),
        comparison,
        base: StartFrom::Default,
        session: None,
        before: None,
        open: Vec::new(),
    }
}

fn listed(ask: &Ask) -> Arc<Listing> {
    read(ask).unwrap().listing.expect("something moved")
}

fn file<'a>(listing: &'a Listing, name: &str) -> &'a File {
    let found = listing.files.iter().find(|f| f.path == Path::new(name));
    found.unwrap_or_else(|| panic!("{name} is not listed: {:?}", listing.files))
}

/// Long enough past its last write that a file's stamp can be told from a
/// later one.
fn settle() {
    std::thread::sleep(Duration::from_millis(2100));
}

/// **A clean checkout is said only of a clean one**: a change staged and
/// since undone on disk is nothing to a diff, and is still there to commit.
#[test]
fn a_change_staged_and_undone_is_still_shown() {
    let top = repo("chg-undone", &[("a", "1\n"), ("b", "1\n")]);
    let uncommitted = ask(&top, Comparison::Uncommitted);
    assert_eq!(listed(&uncommitted).totals.files, 0);
    write(&top, "a", "2\n");
    write(&top, "new", "2\n");
    git(&top, &["add", "."]);
    write(&top, "a", "1\n");
    std::fs::remove_file(top.join("new")).unwrap();
    let listing = listed(&uncommitted);
    assert_eq!(listing.totals.files, 2);
    for name in ["a", "new"] {
        let file = file(&listing, name);
        assert_eq!(file.note, Some(Note::StagedThenUndone), "{name}");
        assert!(!file.opens());
    }
    let _ = std::fs::remove_dir_all(top);
}

/// One taken out of the index and left on disk is one row, not a deletion
/// beside a new file.
#[test]
fn a_file_no_longer_tracked_is_one_row() {
    let top = repo("chg-cached", &[("a", "1\n")]);
    git(&top, &["rm", "-q", "--cached", "a"]);
    let listing = listed(&ask(&top, Comparison::Uncommitted));
    assert_eq!(listing.files.len(), 1);
    assert_eq!(file(&listing, "a").note, Some(Note::NoLongerTracked));
    assert_eq!(listing.totals.removed, 0);
    let _ = std::fs::remove_dir_all(top);
}

/// Before a first commit everything there is, is new.
#[test]
fn a_checkout_with_no_commit_is_compared_from_nothing() {
    let top = std::fs::canonicalize(crate::project::testing::scratch("chg-unborn")).unwrap();
    git(&top, &["init", "-q", "-b", "main"]);
    write(&top, "staged", "1\n2\n");
    git(&top, &["add", "."]);
    write(&top, "loose", "1\n");
    let listing = listed(&ask(&top, Comparison::Uncommitted));
    assert_eq!(file(&listing, "staged").change, FileChange::Added);
    assert_eq!(file(&listing, "loose").change, FileChange::Untracked);
    assert_eq!((listing.totals.files, listing.totals.added), (2, 3));
    let refused = read(&ask(&top, Comparison::Base)).unwrap_err();
    assert_eq!(refused, Miss::Refused(Refusal::NoBase));
    let _ = std::fs::remove_dir_all(top);
}

/// Against the base, what was committed since shows with what was not, each
/// by how it differs from the base and not from the last commit; what the
/// base gained meanwhile does not.
#[test]
fn work_against_the_base_holds_commits_and_loose_changes() {
    let (main, wt) = repo_with_worktree("chg-base");
    write(&main, "of main", "1\n");
    git(&main, &["add", "."]);
    git(&main, &["commit", "-qm", "on main"]);
    write(&wt, "committed", "1\n");
    git(&wt, &["add", "."]);
    git(&wt, &["commit", "-qm", "on w"]);
    write(&wt, "committed", "1\n2\n");
    write(&wt, "loose", "1\n");
    let mut asked = ask(&wt, Comparison::Base);
    asked.base = StartFrom::Branch(Base {
        remote: None,
        branch: "main".into(),
    });
    let listing = listed(&asked);
    assert_eq!(listing.base.as_deref(), Some("main"));
    assert_eq!(listing.totals.files, 2);
    assert_eq!(file(&listing, "committed").change, FileChange::Added);
    assert_eq!(file(&listing, "loose").change, FileChange::Untracked);

    asked.base = StartFrom::Branch(Base {
        remote: None,
        branch: "none".into(),
    });
    let Err(Miss::Refused(refusal)) = read(&asked) else {
        panic!("compared with a branch that is not here");
    };
    assert_eq!(refusal.to_string(), "There is no copy of none here yet");
    let _ = std::fs::remove_dir_all(main.parent().unwrap());
}

/// Work since the session's start is what it committed and what it did not,
/// and each way there is none to show is said.
#[test]
fn work_since_the_session_started_holds_commits_and_loose_changes() {
    let top = repo("chg-session", &[("kept", "1\n"), ("edited", "1\n")]);
    let mut asked = ask(&top, Comparison::Session);
    let refused = |asked: &Ask| match read(asked) {
        Err(Miss::Refused(why)) => why,
        other => panic!("{other:?}"),
    };
    assert_eq!(refused(&asked), Refusal::NoSession);
    asked.session = Some(Began::NotYet);
    assert_eq!(refused(&asked), Refusal::NotStarted);
    asked.session = Some(Began::Unknown);
    assert_eq!(refused(&asked), Refusal::StartUnknown);

    let start = |at| start::Start {
        at,
        stood: start::stood_blocking(&top),
    };
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let began = start(now.unwrap().as_secs());
    asked.session = Some(Began::At(began));
    write(&top, "committed", "1\n");
    git(&top, &["add", "."]);
    git(&top, &["commit", "-qm", "two"]);
    write(&top, "edited", "2\n");
    write(&top, "loose", "1\n");
    let listing = listed(&asked);
    assert_eq!(listing.totals.files, 3);
    assert_eq!(file(&listing, "committed").change, FileChange::Added);
    assert_eq!(file(&listing, "edited").change, FileChange::Modified);
    assert_eq!(file(&listing, "loose").change, FileChange::Untracked);

    // Where it is compared from is found again only for another commit.
    std::fs::remove_file(top.join(".git/logs/HEAD")).unwrap();
    asked.before = Some(listing);
    write(&top, "loose", "1\n2\n");
    assert_eq!(listed(&asked).totals.files, 3);
    let unlogged = "core.logAllRefUpdates=false";
    git(&top, &["-c", unlogged, "commit", "-qam", "three"]);
    assert_eq!(refused(&asked), Refusal::NoLog);
    let _ = std::fs::remove_dir_all(&top);
}

/// A project in a folder of its repository is shown the whole checkout, and
/// told so.
#[test]
fn a_folder_of_a_repository_sees_the_whole_checkout() {
    let top = repo("chg-within", &[("in/a", "1\n"), ("out/b", "1\n")]);
    write(&top, "out/b", "2\n");
    let listing = listed(&ask(&top.join("in"), Comparison::Uncommitted));
    assert_eq!(listing.files[0].path, Path::new("out/b"));
    let name = top.file_name().unwrap().to_str().unwrap();
    assert_eq!(
        listing.place.scope(),
        format!("Everything changed in {name}, not only in in")
    );
    let _ = std::fs::remove_dir_all(top);
}

#[test]
fn a_folder_in_no_repository_is_refused() {
    let dir = crate::project::testing::scratch("chg-none");
    let refused = read(&ask(&dir, Comparison::Uncommitted)).unwrap_err();
    assert_eq!(refused, Miss::Refused(Refusal::NoRepository));
    let _ = std::fs::remove_dir_all(dir);
}

/// **An open file is read again when it moved, and only then**, told by the
/// file and not by its counts: one line replaced by another has the same.
#[test]
fn an_open_file_is_read_again_only_when_it_moved() {
    let top = repo("chg-open", &[("a", "1\n"), ("b", "1\n")]);
    write(&top, "a", "2\n");
    write(&top, "b", "2\n");
    write(&top, "new", "2\n");
    settle();
    let mut asked = ask(&top, Comparison::Uncommitted);
    asked.open = vec![("a".into(), None), ("new".into(), None)];
    let first = read(&asked).unwrap();
    let listing = first.listing.unwrap();
    assert_eq!(first.texts.len(), 2);
    assert!(first.texts.iter().all(|(_, text)| text.settled));

    asked.before = Some(listing.clone());
    asked.open = first
        .texts
        .iter()
        .map(|(path, text)| (path.clone(), Some(text.version.clone())))
        .collect();
    let quiet = read(&asked).unwrap();
    assert!(quiet.listing.is_none() && quiet.texts.is_empty());

    write(&top, "a", "3\n");
    let moved = read(&asked).unwrap();
    let (path, text) = &moved.texts[0];
    assert_eq!((moved.texts.len(), path.as_path()), (1, Path::new("a")));
    let rows = [Row::Removed("1".into()), Row::Added("3".into())];
    assert_eq!(text.rows, rows);
    assert_eq!(moved.listing.unwrap().totals, listing.totals);
    assert!(!text.settled, "written a moment ago, so read once more");
    let _ = std::fs::remove_dir_all(top);
}

/// Past the cap files are counted and not listed; a file too large, a binary
/// one and one whose turn has not come make the counts a floor.
#[test]
fn the_counts_are_of_every_file_and_say_what_they_lack() {
    let top = repo("chg-caps", &[("a", "1\n")]);
    for n in 0..FILES_SHOWN + 5 {
        write(&top, &format!("n{n:04}"), "1\n");
    }
    write(&top, "bin", "a\0b");
    write(&top, "large", &"a".repeat(compare::FILE_BYTES as usize + 1));
    let listing = listed(&ask(&top, Comparison::Uncommitted));
    assert_eq!(listing.files.len(), FILES_SHOWN);
    assert_eq!(listing.totals.files, FILES_SHOWN + 7);
    assert_eq!(listing.totals.added, FILES_SHOWN + 5);
    assert_eq!(file(&listing, "bin").lines, Lines::Binary);
    assert_eq!(file(&listing, "large").lines, Lines::TooLarge);
    let left_out = listing.totals.left_out();
    assert_eq!(left_out.as_deref(), Some("2 binary or too large"));

    let mut room = 1;
    let disk = Stamp::of(&top.join("n0000")).unwrap();
    assert_eq!(count(&top.join("n0000"), disk, &mut room), Lines::NotYet);
    let _ = std::fs::remove_dir_all(top);
}

/// A tracked file git counts no lines of is told apart by what is on disk.
#[test]
fn a_changed_binary_and_one_too_large_are_told_apart() {
    let top = repo(
        "chg-unread",
        &[("bin", "a\0b"), ("large", "1\n"), ("gone", "a\0")],
    );
    write(&top, "bin", "a\0c");
    write(&top, "large", &"a".repeat(compare::FILE_BYTES as usize + 1));
    std::fs::remove_file(top.join("gone")).unwrap();
    let listing = listed(&ask(&top, Comparison::Uncommitted));
    assert_eq!(file(&listing, "bin").lines, Lines::Binary);
    assert_eq!(file(&listing, "large").lines, Lines::TooLarge);
    assert_eq!(file(&listing, "gone").lines, Lines::BinaryOrTooLarge);
    let _ = std::fs::remove_dir_all(top);
}

/// Whatever its attributes have git say, a file too large on either side is
/// not opened, and the counts leave it out.
#[test]
fn a_file_its_attributes_call_text_is_still_too_large() {
    let long = "a line of it\n".repeat(compare::FILE_BYTES as usize / 13 + 1);
    let files = [
        (".gitattributes", "* diff\n"),
        ("shrunk", &long),
        ("grown", "1\n"),
    ];
    let top = repo("chg-attributes", &files);
    write(&top, "shrunk", "1\n");
    write(&top, "grown", &long);
    let mut asked = ask(&top, Comparison::Uncommitted);
    let listing = listed(&asked);
    assert_eq!(file(&listing, "grown").lines, Lines::TooLarge);
    assert!(file(&listing, "shrunk").opens(), "told as it is opened");
    asked.open = vec![("shrunk".into(), None)];
    let found = read(&asked).unwrap();
    assert!(found.texts.is_empty());
    let listing = found.listing.unwrap();
    assert_eq!(file(&listing, "shrunk").lines, Lines::TooLarge);
    assert_eq!(
        listing.totals,
        Totals {
            files: 2,
            unread: 2,
            ..Totals::default()
        }
    );
    let _ = std::fs::remove_dir_all(top);
}

/// A file changed as the list was made and put back since is in no status:
/// its stamp is what tells the next read to look again.
#[test]
fn a_file_only_the_list_saw_move_is_looked_at_again() {
    let top = repo("chg-between", &[("a", "1\n")]);
    let mut asked = ask(&top, Comparison::Uncommitted);
    let clean = listed(&asked).seen.status.clone();
    write(&top, "a", "2\n");
    settle();
    let mut listing = listed(&asked);
    // As it is where the status was asked for before the change.
    Arc::make_mut(&mut listing).seen.status = clean;
    assert!(listing.seen.settled);
    write(&top, "a", "1\n");
    asked.before = Some(listing);
    assert_eq!(listed(&asked).totals.files, 0);

    // Against a base, a committed file is in no status either.
    git(&top, &["checkout", "-qb", "work"]);
    write(&top, "a", "3\n");
    git(&top, &["commit", "-qam", "three"]);
    let mut asked = ask(&top, Comparison::Base);
    asked.base = StartFrom::Branch(Base {
        remote: None,
        branch: "main".into(),
    });
    assert!(listed(&asked).seen.stamps.contains_key(Path::new("a")));
    let _ = std::fs::remove_dir_all(top);
}

/// An open file's counts are its text's, the later look of the two, and a
/// list they correct is made anew by the next read.
#[test]
fn an_open_files_counts_are_its_texts() {
    let top = repo("chg-agree", &[("a", "1\n"), ("b", "1\n")]);
    write(&top, "a", "2\n3\n");
    write(&top, "b", "2\n");
    settle();
    let mut asked = ask(&top, Comparison::Uncommitted);
    asked.open = vec![("a".into(), None), ("b".into(), None)];
    let found = read(&asked).unwrap();
    let texts: Vec<_> = found.texts.into_iter().map(|(p, t)| (p, Some(t))).collect();
    let mut listing = found.listing.unwrap();
    assert!(agree(&mut listing, &texts) && listing.seen.settled);
    let right = listing.totals;
    let stale = Arc::make_mut(&mut listing);
    stale.files[0].lines = Lines::Counted {
        added: 9,
        removed: 0,
    };
    stale.totals = Totals {
        added: right.added + 7,
        removed: right.removed - 1,
        ..right
    };
    assert!(!agree(&mut listing, &texts));
    let counted = Lines::Counted {
        added: 2,
        removed: 1,
    };
    assert_eq!((listing.files[0].lines, listing.totals), (counted, right));
    assert!(!listing.seen.settled);
    let _ = std::fs::remove_dir_all(top);
}

/// A file in conflict says so whatever its text, and opens onto git's marks.
#[test]
fn a_file_in_conflict_opens_onto_its_marks() {
    let top = repo("chg-conflict", &[("a", "1\n")]);
    git(&top, &["checkout", "-qb", "other"]);
    write(&top, "a", "2\n");
    git(&top, &["commit", "-qam", "two"]);
    git(&top, &["checkout", "-q", "main"]);
    write(&top, "a", "3\n");
    git(&top, &["commit", "-qam", "three"]);
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&top)
        .args(["merge", "-q", "other"])
        .output();
    let mut asked = ask(&top, Comparison::Uncommitted);
    asked.open = vec![("a".into(), None)];
    let found = read(&asked).unwrap();
    assert!(found.texts[0]
        .1
        .rows
        .contains(&Row::Added("=======".into())));
    assert_eq!(
        found.listing.unwrap().files[0].change,
        FileChange::Conflicted
    );

    // Put back as the commit has it, and still not resolved.
    write(&top, "a", "3\n");
    asked.open.clear();
    let listing = listed(&asked);
    assert_eq!(file(&listing, "a").change, FileChange::Conflicted);
    let _ = std::fs::remove_dir_all(top);
}
