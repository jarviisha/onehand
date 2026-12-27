use super::*;
use crate::git::branch::head_blocking;
use crate::project::testing::{git, repo_with_worktree};

/// A checkout on `w` and another of the same branch elsewhere, which adds to
/// it on the `origin` both share: `(everything, here, there)`.
fn two(case: &str) -> (PathBuf, PathBuf, PathBuf) {
    let (main, here) = repo_with_worktree(case);
    let base = main.parent().unwrap().to_path_buf();
    let (bare, there) = (base.join("bare.git"), base.join("there"));
    git(&main, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    git(&main, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git(&here, &["push", "-q", "origin", "w"]);
    let from = [bare.to_str().unwrap(), there.to_str().unwrap()];
    git(&base, &[&["clone", "-q", "-b", "w"][..], &from].concat());
    git(&there, &["config", "user.email", "t@example.com"]);
    git(&there, &["config", "user.name", "T"]);
    (base, here, there)
}

fn commit(dir: &Path, file: &str, text: &str) {
    std::fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", "-f", file]);
    git(dir, &["commit", "-qm", file]);
}

fn ask(dir: &Path) -> Result<Option<Coming>, String> {
    ask_blocking(dir, &[], &AtomicBool::new(false))
}

#[test]
fn what_origin_added_comes_and_loose_work_stays() {
    let (base, here, there) = two("pull-adds");
    assert_eq!(ask(&here), Ok(None));
    commit(&there, "a", "1");
    commit(&there, "b", "1");
    git(&there, &["push", "-q", "origin", "w"]);
    std::fs::write(here.join("sub/a.txt"), "edited").unwrap();
    let coming = ask(&here).unwrap().unwrap();
    assert_eq!(coming.said(), "Pulled 2 commits from origin/w");
    assert!(!here.join("a").exists(), "asking changes nothing");
    take_blocking(&here, &coming, &[]).unwrap();
    assert_eq!(head_blocking(&here), head_blocking(&there));
    let kept = std::fs::read_to_string(here.join("sub/a.txt")).unwrap();
    assert_eq!(kept, "edited");
    let _ = std::fs::remove_dir_all(base);
}

/// Edited, new or ignored, a file in the way refuses it all, whatever the
/// person has git do by itself.
#[test]
fn a_file_in_its_way_is_never_touched() {
    let (base, here, there) = two("pull-in-the-way");
    git(&here, &["config", "merge.autoStash", "true"]);
    commit(&there, "sub/a.txt", "theirs");
    commit(&there, "new", "theirs");
    commit(&there, "log.txt", "theirs");
    git(&there, &["push", "-q", "origin", "w"]);
    let coming = ask(&here).unwrap().unwrap();
    let was = head_blocking(&here).unwrap();
    let exclude = base.join("main/.git/info/exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(exclude, "log.txt\n").unwrap();
    for file in ["sub/a.txt", "new", "log.txt"] {
        std::fs::write(here.join(file), "mine").unwrap();
        let said = take_blocking(&here, &coming, &[]).unwrap_err();
        assert!(said.contains(file), "{said}");
        assert_eq!(std::fs::read_to_string(here.join(file)).unwrap(), "mine");
        assert_eq!(head_blocking(&here).unwrap(), was);
        match file {
            "sub/a.txt" => git(&here, &["checkout", "-q", file]),
            _ => std::fs::remove_file(here.join(file)).unwrap(),
        }
    }
    take_blocking(&here, &coming, &[]).unwrap();
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn a_branch_that_went_two_ways_is_left_as_it_is() {
    let (base, here, there) = two("pull-two-ways");
    commit(&there, "a", "1");
    let gone = ask(&here);
    assert_eq!(gone, Ok(None), "not pushed yet");
    git(&there, &["push", "-q", "origin", "w"]);
    let coming = ask(&here).unwrap().unwrap();
    commit(&here, "b", "1");
    let said = ask(&here).unwrap_err();
    assert!(said.contains("has 1 commit origin does not"), "{said}");
    // One committed between the two halves is not merged either.
    assert!(take_blocking(&here, &coming, &[]).is_err());
    git(&here, &["switch", "-qc", "x"]);
    assert_eq!(ask(&here), Err("origin has no branch x".into()));
    let said = take_blocking(&here, &coming, &[]);
    assert_eq!(said, Err("w is no longer checked out here".into()));
    let _ = std::fs::remove_dir_all(base);
}

/// git failing once it writes leaves files behind: they are said, and what
/// was edited before is not counted among them.
#[test]
fn files_git_left_halfway_are_said() {
    let (base, here, there) = two("pull-halfway");
    commit(&there, ".gitattributes", "z filter=broken\n");
    commit(&there, "a", "1");
    commit(&there, "z", "1");
    git(&there, &["push", "-q", "origin", "w"]);
    let coming = ask(&here).unwrap().unwrap();
    git(&here, &["config", "filter.broken.smudge", "false"]);
    git(&here, &["config", "filter.broken.required", "true"]);
    std::fs::write(here.join("sub/a.txt"), "edited").unwrap();
    let said = take_blocking(&here, &coming, &[]).unwrap_err();
    assert!(
        said.starts_with("git stopped partway and changed "),
        "{said}"
    );
    let left = uncommitted_blocking(&here).unwrap().len() - 1;
    assert!(said.contains(&format!("changed {left} file")), "{said}");
    let _ = std::fs::remove_dir_all(base);
}

/// One a person's settings have git squash is no pull, and a folder open here
/// is not taken away.
#[test]
fn what_would_mislead_is_refused_or_done_right() {
    let (base, here, there) = two("pull-odd");
    git(&here, &["config", "branch.w.mergeOptions", "--squash"]);
    commit(&there, "a", "1");
    git(&there, &["push", "-q", "origin", "w"]);
    let coming = ask(&here).unwrap().unwrap();
    take_blocking(&here, &coming, &[]).unwrap();
    assert_eq!(head_blocking(&here), head_blocking(&there));
    git(&there, &["rm", "-qr", "sub"]);
    git(&there, &["commit", "-qm", "gone"]);
    git(&there, &["push", "-q", "origin", "w"]);
    let sub = here.join("sub");
    let coming = ask(&sub).unwrap().unwrap();
    let said = take_blocking(&sub, &coming, &[]).unwrap_err();
    assert!(said.contains("removed the folder sub"), "{said}");
    assert!(sub.is_dir());
    let _ = std::fs::remove_dir_all(base);
}
