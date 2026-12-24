use super::*;
use crate::git::compare::tests::write;
use crate::project::testing::scratch;
use std::path::PathBuf;

/// When the session of a case began, and when what follows happened.
const THEN: u64 = 1_800_000_000;
const AFTER: u64 = THEN + 100;
const BEFORE: u64 = THEN - 100;

/// Run git in `dir` with its clock at `at`.
fn git(dir: &Path, at: u64, args: &[&str]) {
    let when = format!("{at} +0000");
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_COMMITTER_DATE", &when)
        .env("GIT_AUTHOR_DATE", &when)
        .env("GIT_EDITOR", "true")
        .output()
        .expect("git must be installed to run this test");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Commit a file named `name` to `dir`.
fn commit(dir: &Path, at: u64, name: &str) {
    write(dir, name, name);
    git(dir, at, &["add", "."]);
    git(dir, at, &["commit", "-qm", name]);
}

fn init(dir: &Path) {
    git(dir, BEFORE, &["init", "-q", "-b", "main"]);
    git(dir, BEFORE, &["config", "user.email", "t@example.com"]);
    git(dir, BEFORE, &["config", "user.name", "T"]);
}

/// A repository on `main` of two commits, and a branch `other` of one more,
/// all from before the session.
fn before(case: &str) -> PathBuf {
    let top = std::fs::canonicalize(scratch(case)).unwrap();
    init(&top);
    commit(&top, BEFORE, "one");
    commit(&top, BEFORE, "two");
    git(&top, BEFORE, &["switch", "-qc", "other"]);
    commit(&top, BEFORE, "of other");
    git(&top, BEFORE, &["switch", "-q", "main"]);
    top
}

fn head(top: &Path) -> Option<String> {
    stood_blocking(top).unwrap().commit
}

fn since(top: &Path, start: &Start) -> Since {
    since_blocking(top, start, head(top).as_deref()).unwrap()
}

/// A session's start on `top` as it stands: kept, and as git's log alone
/// tells it.
fn starts(top: &Path) -> [Start; 2] {
    let stood = stood_blocking(top);
    assert!(stood.is_some());
    [
        Start { at: THEN, stood },
        Start {
            at: THEN,
            stood: None,
        },
    ]
}

/// What is done in a checkout once its session began.
type Act<'a> = &'a dyn Fn(&Path);

/// What `act` leaves of a session begun on a repository of [`before`], told
/// both ways. `true` is compared from where it began.
fn after(case: &str, act: impl Fn(&Path)) -> [Result<bool, Since>; 2] {
    let top = before(case);
    let (began, starts) = (head(&top), starts(&top));
    act(&top);
    let told = starts.map(|start| match since(&top, &start) {
        Since::From(from) => Ok(from == began),
        why => Err(why),
    });
    let _ = std::fs::remove_dir_all(&top);
    told
}

/// A session's own work, whatever it does with its history, is compared from
/// where it began.
#[test]
fn work_committed_here_is_compared_from_the_start() {
    let cases: [(&str, Act); 9] = [
        ("nothing", &|_| {}),
        ("commits", &|top| {
            commit(top, AFTER, "a");
            commit(top, AFTER, "b");
        }),
        ("a commit that says nothing", &|top| {
            let said = [
                "commit",
                "-q",
                "--allow-empty",
                "--allow-empty-message",
                "-m",
                "",
            ];
            git(top, AFTER, &said);
        }),
        ("a new branch", &|top| {
            git(top, AFTER, &["switch", "-qc", "new"]);
            commit(top, AFTER, "a");
        }),
        ("amended, undone, squashed", &|top| {
            commit(top, AFTER, "a");
            commit(top, AFTER, "b");
            git(top, AFTER, &["commit", "-q", "--amend", "-m", "c"]);
            commit(top, AFTER, "d");
            git(top, AFTER, &["reset", "-q", "--soft", "HEAD~2"]);
            git(top, AFTER, &["commit", "-qm", "both"]);
        }),
        ("away and back", &|top| {
            commit(top, AFTER, "a");
            git(top, AFTER, &["switch", "-q", "other"]);
            git(top, AFTER, &["switch", "-q", "main"]);
        }),
        ("its own branch merged", &|top| {
            git(top, AFTER, &["switch", "-qc", "new"]);
            commit(top, AFTER, "a");
            git(top, AFTER, &["switch", "-q", "main"]);
            commit(top, AFTER, "b");
            git(top, AFTER, &["merge", "-q", "--no-edit", "new"]);
        }),
        ("its own work rebased", &|top| {
            commit(top, AFTER, "a");
            git(top, AFTER, &["switch", "-qc", "new", "HEAD~1"]);
            commit(top, AFTER, "b");
            git(top, AFTER, &["rebase", "-q", "main"]);
        }),
        ("picked and reverted", &|top| {
            git(top, AFTER, &["cherry-pick", "other"]);
            git(top, AFTER, &["revert", "--no-edit", "HEAD"]);
        }),
    ];
    for (n, (case, act)) in cases.into_iter().enumerate() {
        let told = after(&format!("start-own-{n}"), act);
        assert_eq!(told, [Ok(true), Ok(true)], "{case}");
    }
}

/// Commits that came from elsewhere are no work of the session's, and a
/// start no longer under the checkout is none to compare from.
#[test]
fn what_came_from_elsewhere_or_left_the_start_is_refused() {
    let cases: [(&str, Since, Act); 7] = [
        ("another branch", Since::Elsewhere, &|top| {
            git(top, AFTER, &["switch", "-q", "other"]);
        }),
        ("merged", Since::Elsewhere, &|top| {
            commit(top, AFTER, "a");
            git(top, AFTER, &["merge", "-q", "--no-edit", "other"]);
        }),
        ("fast-forwarded", Since::Elsewhere, &|top| {
            git(top, AFTER, &["merge", "-q", "--ff-only", "other"]);
        }),
        ("picked as it is", Since::Elsewhere, &|top| {
            git(top, AFTER, &["cherry-pick", "--ff", "other"]);
        }),
        ("rebased onto one", Since::Elsewhere, &|top| {
            commit(top, AFTER, "a");
            git(top, AFTER, &["rebase", "-q", "other"]);
        }),
        ("the start amended", Since::Gone, &|top| {
            git(top, AFTER, &["commit", "-q", "--amend", "-m", "c"]);
        }),
        ("reset below it", Since::Gone, &|top| {
            git(top, AFTER, &["reset", "-q", "--hard", "HEAD~1"]);
            commit(top, AFTER, "a");
        }),
    ];
    for (n, (case, why, act)) in cases.into_iter().enumerate() {
        let told = after(&format!("start-else-{n}"), act);
        assert_eq!(told, [Err(why.clone()), Err(why)], "{case}");
    }
}

/// With no commit when it began, everything is its work, as long as it was
/// committed here.
#[test]
fn a_session_begun_before_the_first_commit_is_compared_from_nothing() {
    let top = std::fs::canonicalize(scratch("start-unborn")).unwrap();
    init(&top);
    let starts = starts(&top);
    for start in &starts {
        assert_eq!(since(&top, start), Since::From(None));
    }
    commit(&top, AFTER, "a");
    commit(&top, AFTER, "b");
    for start in &starts {
        assert_eq!(since(&top, start), Since::From(None));
    }
    let _ = std::fs::remove_dir_all(&top);
}

#[test]
fn another_checkout_and_a_log_not_kept_are_refused() {
    let top = before("start-log");
    let wt = scratch("start-log-wt").join("wt");
    let path = wt.to_str().unwrap();
    git(&top, BEFORE, &["worktree", "add", "-qb", "w", path]);
    let [kept, log] = starts(&top);
    assert_eq!(since(&wt, &kept), Since::OtherCheckout);

    commit(&top, AFTER, "a");
    std::fs::remove_file(top.join(".git/logs/HEAD")).unwrap();
    assert_eq!(since(&top, &kept), Since::NoLog);
    assert_eq!(since(&top, &log), Since::NoLog);
    // One kept anew says nothing of before.
    commit(&top, AFTER, "b");
    assert_eq!(since(&top, &kept), Since::NoLog);
    assert_eq!(since(&top, &log), Since::NoLog);
    let _ = std::fs::remove_dir_all(&top);
    let _ = std::fs::remove_dir_all(wt.parent().unwrap());
}

/// A branch committed to here, but before the session, is not its work.
#[test]
fn what_was_committed_here_before_it_began_is_not_its_work() {
    let top = before("start-earlier");
    let start = &starts(&top)[0];
    git(&top, AFTER, &["switch", "-q", "other"]);
    assert_eq!(since(&top, start), Since::Elsewhere);
    let _ = std::fs::remove_dir_all(&top);
}

#[test]
fn a_folder_in_no_repository_stands_nowhere() {
    let dir = scratch("start-none");
    assert_eq!(stood_blocking(&dir), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A commit can be given any date; where the start is known, what was logged
/// after it tells.
#[test]
fn a_commit_dated_before_the_start_is_still_its_work() {
    let top = before("start-dated");
    let start = &starts(&top)[0];
    commit(&top, BEFORE - 100, "a");
    commit(&top, AFTER, "b");
    assert_eq!(
        since(&top, start),
        Since::From(start.stood.clone().unwrap().commit)
    );
    let _ = std::fs::remove_dir_all(&top);
}

/// Of a branch with no commit, the log says whether there ever was one.
#[test]
fn a_branch_begun_anew_no_longer_holds_the_start() {
    let top = before("start-orphan");
    let starts = starts(&top);
    git(&top, AFTER, &["switch", "-q", "--orphan", "new"]);
    for start in &starts {
        assert_eq!(since(&top, start), Since::Gone);
    }
    let _ = std::fs::remove_dir_all(&top);
}

/// As git words them, a rebase named by the pull that ran it among them.
#[test]
fn a_move_that_commits_is_told_from_one_that_goes() {
    for what in [
        "commit:",
        "commit: fast-forward",
        "commit (merge): x",
        "pull -r (pick): x",
        "rebase (continue): x",
        "merge x: In-index merge",
    ] {
        assert!(makes(what), "{what}");
    }
    for what in [
        "",
        "cherry-pick: fast-forward",
        "checkout: moving from a to b",
        "merge x: Fast-forward",
        "pull: Fast-forward",
        "rebase (start): checkout x",
        "rebase (finish): returning to x",
        "reset: moving to x",
    ] {
        assert!(!makes(what), "{what}");
    }
}
