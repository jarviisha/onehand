use super::*;
use crate::project::testing::{git, repo_with_worktree};
use std::path::PathBuf;

static NEVER: AtomicBool = AtomicBool::new(false);

/// A repository on `main` with an `origin` beside it that has it, and a
/// worktree on `w`, which is on no remote.
fn repo(case: &str) -> (PathBuf, PathBuf) {
    let (main, wt) = repo_with_worktree(case);
    let bare = main.with_file_name("bare.git");
    let bare = bare.to_str().unwrap();
    git(&main, &["init", "-q", "--bare", "-b", "main", bare]);
    git(&main, &["remote", "add", "origin", bare]);
    git(&main, &["push", "-q", "origin", "main"]);
    git(&main, &["remote", "set-head", "origin", "main"]);
    (main, wt)
}

fn commit(dir: &Path, subject: &str) {
    git(dir, &["commit", "-q", "--allow-empty", "-m", subject]);
}

fn plan(dir: &Path) -> Plan {
    read_plan_blocking(dir, &StartFrom::Default, &[], &NEVER).unwrap()
}

fn send(dir: &Path, plan: &Plan) -> Sent {
    send_blocking(dir, plan, &[], &NEVER)
}

/// What was shown goes, and nothing made or left out since.
#[test]
fn exactly_the_commits_shown_are_sent() {
    let (main, wt) = repo("push-shown");
    commit(&wt, "one");
    commit(&wt, "two");
    std::fs::write(wt.join("loose"), "x").unwrap();
    let shown = plan(&wt);
    let subjects: Vec<&str> = shown.commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["two", "one"]);
    assert_eq!(
        (shown.new, shown.base, shown.refuses()),
        (true, false, None)
    );
    assert_eq!(shown.said(), "New branch on origin · 2 commits");
    assert_eq!(
        shown.stays().as_deref(),
        Some("1 file is not committed and stays here")
    );
    commit(&wt, "three");
    assert_eq!(send(&wt, &shown), Sent::Landed { newer: 1 });

    let next = plan(&wt);
    assert_eq!((next.new, next.count), (false, 1));
    assert_eq!(next.commits[0].subject, "three");
    assert_eq!(send(&wt, &next), Sent::Landed { newer: 0 });
    let none = plan(&wt);
    assert_eq!(none.said(), "Nothing to push");
    assert!(none.refuses().is_some() && !none.is_behind());
    let _ = std::fs::remove_dir_all(main.parent().unwrap());
}

/// History rewritten after a push would lose what is there; so would a branch
/// somebody else added to, before it was read or after.
#[test]
fn a_branch_that_moved_on_origin_is_never_pushed_over() {
    let (main, wt) = repo("push-behind");
    commit(&wt, "one");
    assert_eq!(send(&wt, &plan(&wt)), Sent::Landed { newer: 0 });
    git(
        &wt,
        &["commit", "-q", "--amend", "--allow-empty", "-m", "uno"],
    );
    let rewritten = plan(&wt);
    assert!(rewritten.is_behind());
    assert_eq!(
        rewritten.refuses().as_deref(),
        Some("origin/w has 1 commit this branch does not, and onehand never forces a push")
    );
    let stale = Plan {
        behind: 0,
        ..rewritten
    };
    assert_eq!(send(&wt, &stale), Sent::Behind);
    let _ = std::fs::remove_dir_all(main.parent().unwrap());
}

/// One stopped is said by what `origin` has, not by git having been stopped.
#[test]
fn a_push_called_off_is_looked_for() {
    let (main, wt) = repo("push-stopped");
    commit(&wt, "one");
    let shown = plan(&wt);
    let stopped = AtomicBool::new(true);
    let said = send_blocking(&wt, &shown, &[], &stopped);
    assert_eq!(
        said,
        Sent::Failed("It was stopped, and nothing was sent".into())
    );
    assert_eq!(send(&wt, &shown), Sent::Landed { newer: 0 });
    let said = send_blocking(&wt, &shown, &[], &stopped);
    assert_eq!(said, Sent::Landed { newer: 0 });
    std::fs::remove_dir_all(main.with_file_name("bare.git")).unwrap();
    let said = send_blocking(&wt, &shown, &[], &stopped);
    assert!(matches!(said, Sent::Unsure(_)), "{said:?}");
    let _ = std::fs::remove_dir_all(main.parent().unwrap());
}

#[test]
fn where_it_goes_is_told_or_refused() {
    let (main, wt) = repo("push-where");
    commit(&main, "one");
    assert!(plan(&main).base);
    let chosen = StartFrom::Branch(Base {
        remote: Some("origin".into()),
        branch: "w".into(),
    });
    let read = |dir: &Path, base: &StartFrom| read_plan_blocking(dir, base, &[], &NEVER);
    assert!(!read(&main, &chosen).unwrap().base);
    git(&wt, &["checkout", "-q", "--detach"]);
    assert_eq!(
        read(&wt, &StartFrom::Default),
        Err("No branch is checked out here".to_string())
    );
    git(&main, &["remote", "remove", "origin"]);
    assert!(read(&main, &StartFrom::Default).is_err());
    let _ = std::fs::remove_dir_all(main.parent().unwrap());
}
