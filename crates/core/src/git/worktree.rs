//! Splitting a project root onto its own branch, as a git worktree.
//!
//! A worktree is a second checkout of one repository: another directory, on
//! another branch, sharing the same history and the same object store. That is
//! exactly the shape the workspace tree already has a slot for — the new
//! directory is just another project root, with its own file tree, its own
//! terminal and its own sessions, because every per-root map in the app is
//! keyed by path.
//!
//! The folder rules live here rather than at the call site, so the folder a
//! dialog shows is the one `git worktree add` is finally handed.

pub mod occupants;
pub mod removal;
pub mod worker;

use super::branch::branch_exists_blocking;
use super::run::{act, git_message, read_blocking};
use crate::label_for;
use crate::process::output_within;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A branch name as a directory name: `/` is the one character a valid branch
/// may hold that a single folder name may not, and anything else the filesystem
/// or the eye would rather not carry goes the same way.
///
/// Runs of separators collapse and the ends are trimmed, so `feat//x-` cannot
/// produce a name with a doubled or dangling dash — this is a label, and a
/// label that reads as a typo reads as the app having made one.
pub(crate) fn slug(branch: &str) -> String {
    let mut out = String::with_capacity(branch.len());
    for ch in branch.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '.' {
            out.push(ch);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// Where a worktree of `root` on `branch` goes when nobody says otherwise:
/// beside the project it came from.
///
/// Beside rather than inside, deliberately. A worktree under the repository is
/// a second checkout sitting in the first one's file tree and in its
/// `git status` — the project would start reporting its own copy as untracked
/// work, and the file panel would offer to open it — and the only thing that
/// keeps it out is an ignore rule the app would be quietly asking every
/// repository it touches to add.
pub fn worktree_dir(root: &Path, branch: &str) -> PathBuf {
    worktree_dir_in(root.parent().unwrap_or(root), root, branch)
}

/// The same folder name under a parent the user chose instead.
///
/// The project's own name stays in it. A folder called after the branch alone
/// is unreadable the moment two projects are split onto branches called
/// `fix` — and a chosen parent is *where the worktrees live*, which is
/// precisely the case where that collision is waiting.
pub fn worktree_dir_in(parent: &Path, root: &Path, branch: &str) -> PathBuf {
    let (repo, branch) = (slug(&label_for(root)), slug(branch));
    // A branch of nothing but punctuation slugs away to nothing, and git will
    // take such a name: `+++` is a branch. Both folder names that would follow
    // are wrong, and the second is dangerous — a trailing dash, or, when the
    // project has no name to prefix with either, the *parent itself*, which is
    // then what `git worktree add` is pointed at. A stand-in keeps the target
    // inside the folder it was supposed to go in; two such branches want the
    // same folder, and git refusing the second is the right way to find that
    // out, since the alternative is a folder name nobody can read.
    let branch = if branch.is_empty() {
        "branch".to_string()
    } else {
        branch
    };
    if repo.is_empty() {
        parent.join(branch)
    } else {
        parent.join(format!("{repo}-{branch}"))
    }
}

/// The folder to adopt inside a fresh checkout, when the project split was a
/// folder inside the repository rather than the repository itself.
///
/// The new root is the *same subtree* of the new checkout. Handing back the
/// repository top instead would quietly change which files the project's agent,
/// file tree and terminal are pointed at — the user split one part of a
/// monorepo and would find themselves standing in all of it.
///
/// Pure: whether that subtree exists on the branch being checked out is a
/// question for whoever has just run git, not for the rule.
pub(crate) fn subtree_in(made: &Path, top: &Path, root: &Path) -> PathBuf {
    match root.strip_prefix(top) {
        Ok(rel) if !rel.as_os_str().is_empty() => made.join(rel),
        _ => made.to_path_buf(),
    }
}

/// Check the branch `branch`, there already, out as a worktree of `root` at
/// `dir`: the directory git made, canonical so it compares equal to a root
/// added any other way. Blocking.
///
/// Every failure git can have here is a sentence worth showing (the branch is
/// checked out in another worktree, the directory is not empty), so its own
/// words are passed through.
pub(crate) fn check_out_blocking(root: &Path, branch: &str, dir: &Path) -> Result<PathBuf, String> {
    worktree_add(root, dir, &[dir.as_os_str(), branch.as_ref()])
}

/// Cut a worktree for a run under `top`: on `wanted`, or the first name after
/// it that is free here and `taken` does not say is taken elsewhere, in the
/// directory such a branch gets, branched off the commit `start`. The branch made and the
/// directory git made. Blocking.
///
/// `parent` is the project's worktree folder, none for beside the
/// repository.
///
/// The one way every run gets its worktree: a branch left by
/// an earlier run is never reused, and the directory is always where the
/// rest of onehand looks for it.
pub(crate) fn cut_blocking(
    top: &Path,
    wanted: &str,
    parent: Option<&Path>,
    start: &str,
) -> Result<(String, PathBuf), String> {
    // git makes a folder it is given that is not there, so a project's
    // worktree folder since gone is refused rather than made again.
    if let Some(parent) = parent.filter(|parent| !parent.is_dir()) {
        return Err(format!("{} is not there any more", parent.display()));
    }
    let branch = free_branch_blocking(top, wanted, parent)?;
    let dir = dir_for(parent, top, &branch);
    let made = branch_off_blocking(top, &branch, &dir, start)?;
    Ok((branch, made))
}

/// Where a worktree of `top` on `branch` goes: in `parent`, the project's
/// worktree folder, else beside the repository.
pub(crate) fn dir_for(parent: Option<&Path>, top: &Path, branch: &str) -> PathBuf {
    match parent {
        Some(parent) => worktree_dir_in(parent, top, branch),
        None => worktree_dir(top, branch),
    }
}

/// The folder of `made` that `root` is of `top`, when the branch checked out
/// has that folder; else `made` itself. A root pointing at nothing is worse
/// than a wider one.
pub(crate) fn subtree_or(made: PathBuf, top: &Path, root: &Path) -> PathBuf {
    let subtree = subtree_in(&made, top, root);
    if subtree.is_dir() {
        subtree
    } else {
        made
    }
}

/// How long `git worktree add` may take. It is a local checkout, but a checkout
/// can run hooks and fetch large files, and either can wait on a network.
const ADD_LIMIT: Duration = Duration::from_secs(300);

/// `git -C <root> worktree add <args>`, answering with the directory made.
fn worktree_add(root: &Path, dir: &Path, args: &[&std::ffi::OsStr]) -> Result<PathBuf, String> {
    let out = output_within(act(root).args(["worktree", "add"]).args(args), ADD_LIMIT)
        .map_err(|err| format!("git worktree add {err}"))?;
    if !out.status.success() {
        return Err(git_message(&out.stderr));
    }
    Ok(std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()))
}

/// Create a worktree of `root` at `dir` on a **new** branch cut from `start`.
///
/// The caller says what the branch starts from rather than inheriting
/// whatever the checkout has at HEAD, whose pull request would otherwise
/// carry every commit of the branch the user happened to be on. Always `-b`:
/// a name that already exists is git's refusal, since reusing it would start
/// from someone else's work. `start` is a commit rather than a remote's branch
/// by name, which git would have the new branch track.
pub(crate) fn branch_off_blocking(
    root: &Path,
    branch: &str,
    dir: &Path,
    start: &str,
) -> Result<PathBuf, String> {
    worktree_add(
        root,
        dir,
        &[
            "-b".as_ref(),
            branch.as_ref(),
            dir.as_os_str(),
            start.as_ref(),
        ],
    )
}

/// Check a **new** branch `branch` at the commit `start` out in the checkout
/// at `dir`, in place of the one there. What git still had to say when it
/// failed after all that, as it does over a hook of the person's; an error
/// means the branch there is the one it was, though git may have written some
/// files of `start` before it stopped. Blocking.
///
/// **The branch checked out decides, not git's exit code**, which is a
/// failure once a `post-checkout` hook fails, the switch long made.
///
/// A file git ignores here and `start` tracks is git's refusal: by itself it
/// writes over one without a word.
pub(crate) fn switch_to_new_blocking(
    dir: &Path,
    branch: &str,
    start: &str,
) -> Result<Option<String>, String> {
    let mut switch = act(dir);
    switch
        .args(["switch", "--no-track", "--no-overwrite-ignore", "-c"])
        .args([branch, start]);
    let said = match output_within(&mut switch, ADD_LIMIT) {
        Ok(out) if out.status.success() => None,
        Ok(out) => Some(git_message(&out.stderr)),
        Err(err) => Some(format!("git switch {err}")),
    };
    match (super::branch::current_branch_blocking(dir), said) {
        (Ok(now), said) if now == branch => Ok(said),
        (_, Some(why)) => Err(why),
        (Ok(now), None) => Err(format!("git left {now} checked out, not {branch}")),
        // Not read back, git's own word is all there is.
        (Err(_), None) => Ok(None),
    }
}

/// Bring the branch checked out in the checkout at `dir` forward to `commit`,
/// which only adds to it, and the files with it. Blocking.
///
/// **Work not committed is git's to refuse, whole, and never to move**: with
/// a stash of its own, as a person may have set, git leaves a file it cannot
/// put back in conflict. A file git ignores here and `commit` tracks refuses
/// too, where by itself git writes over it. One that fails once git writes
/// files, over a filter or out of time, leaves those it wrote.
pub(crate) fn forward_blocking(dir: &Path, commit: &str) -> Result<(), String> {
    let mut merge = act(dir);
    merge
        .args(["merge", "--quiet", "--ff-only", "--no-squash"])
        .args(["--no-autostash", "--no-overwrite-ignore", commit]);
    let said = match output_within(&mut merge, ADD_LIMIT) {
        Ok(out) if out.status.success() => "git left the branch where it was".to_string(),
        Ok(out) => git_message(&out.stderr),
        Err(err) => format!("git merge {err}"),
    };
    // Where it stands decides, not git's exit code: a hook may have failed.
    match super::branch::head_blocking(dir) {
        Ok(now) if now == commit => Ok(()),
        Ok(_) | Err(_) => Err(said),
    }
}

/// One checkout `git worktree list` names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The checkout's top, canonical.
    pub path: PathBuf,
    /// The branch checked out there; none when detached.
    pub branch: Option<String>,
}

impl Listed {
    /// The branch it is on, or `HEAD` for a detached checkout: what a
    /// worktree taken in from git's list records.
    pub fn branch_or_head(&self) -> String {
        self.branch.clone().unwrap_or_else(|| "HEAD".to_string())
    }
}

/// Every checkout of the repository `folder` is in, as git lists them: the
/// main one first. One whose folder is gone (git says prunable, or an older
/// git says nothing and the folder is not there) is left out, as is a bare
/// repository. Blocking.
pub fn list_blocking(folder: &Path) -> Result<Vec<Listed>, String> {
    let out = read_blocking(folder, &["worktree", "list", "--porcelain"])?;
    let mut listed = Vec::new();
    for block in out.split("\n\n") {
        let mut path = None;
        let mut branch = None;
        let mut gone = false;
        for line in block.lines() {
            match line.split_once(' ').unwrap_or((line, "")) {
                ("worktree", at) => path = Some(PathBuf::from(at)),
                ("branch", name) => {
                    branch = Some(name.strip_prefix("refs/heads/").unwrap_or(name).to_string())
                }
                ("bare" | "prunable", _) => gone = true,
                _ => {}
            }
        }
        // A git before 2.31 says nothing of a folder gone: it is asked.
        if let Some(path) = path.filter(|path| !gone && path.is_dir()) {
            let path = std::fs::canonicalize(&path).unwrap_or(path);
            listed.push(Listed { path, branch });
        }
    }
    Ok(listed)
}

/// `branch`, or the first of `branch-2` … `branch-99` the repository at
/// `root` does not have yet and whose worktree folder is not on disk.
///
/// The folder is asked as well as the branch: a branch deleted by hand leaves
/// its worktree folder behind, and `git worktree add` refuses a folder that is
/// there. Past the last name it is an error, never a name nobody looked at.
fn free_branch_blocking(
    root: &Path,
    branch: &str,
    parent: Option<&Path>,
) -> Result<String, String> {
    for name in std::iter::once(branch.to_string()).chain((2..=99).map(|n| format!("{branch}-{n}")))
    {
        if !branch_exists_blocking(root, &name)? && !dir_for(parent, root, &name).exists() {
            return Ok(name);
        }
    }
    Err(format!(
        "every branch from `{branch}` to `{branch}-99` is taken"
    ))
}

#[cfg(test)]
mod tests {
    use super::super::branch::{commits_since_blocking, current_branch_blocking, validate_branch};
    use super::super::repo::repo_top_blocking;
    use super::*;

    #[test]
    fn git_lists_the_main_checkout_then_the_linked_one() {
        let (main, wt) = crate::project::testing::repo_with_worktree("list-worktrees");
        let listed = list_blocking(&main.join("sub")).unwrap();
        assert_eq!(
            listed,
            [
                Listed {
                    path: main.clone(),
                    branch: Some("main".into())
                },
                Listed {
                    path: wt.clone(),
                    branch: Some("w".into())
                },
            ]
        );
        let _ = std::fs::remove_dir_all(main.parent().unwrap());
    }

    #[test]
    fn a_branch_whose_worktree_folder_is_left_is_passed_over() {
        let parent =
            std::env::temp_dir().join(format!("onehand-left-folder-{}", std::process::id()));
        let root = parent.join("proj");
        std::fs::create_dir_all(worktree_dir(&root, "onehand/x")).unwrap();
        assert_eq!(
            free_branch_blocking(&root, "onehand/x", None),
            Ok("onehand/x-2".to_string())
        );
        std::fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn a_slug_is_one_folder_name() {
        assert_eq!(slug("feat/rail-menu"), "feat-rail-menu");
        assert_eq!(slug("v2.1"), "v2.1");
        // Runs collapse and the ends are trimmed, so no doubled or dangling
        // dash reaches a folder name.
        assert_eq!(slug("a//b--c"), "a-b-c");
        assert_eq!(slug("-a-"), "a");
        assert_eq!(slug("việt"), "việt"); // alphanumeric is not ASCII-only
    }

    #[test]
    fn the_default_folder_sits_beside_the_project() {
        assert_eq!(
            worktree_dir(Path::new("/code/onehand"), "feat/rail"),
            PathBuf::from("/code/onehand-feat-rail")
        );
    }

    #[test]
    fn a_chosen_parent_keeps_the_project_name() {
        // Two projects split onto a branch of the same name land in one folder
        // of worktrees, so the project's name is what tells them apart.
        assert_eq!(
            worktree_dir_in(Path::new("/wt"), Path::new("/code/onehand"), "fix"),
            PathBuf::from("/wt/onehand-fix")
        );
        assert_eq!(
            worktree_dir_in(Path::new("/wt"), Path::new("/code/other"), "fix"),
            PathBuf::from("/wt/other-fix")
        );
    }

    #[test]
    fn a_rootless_path_still_produces_a_name() {
        // `/` has no name of its own to prefix with, and a folder called `-fix`
        // is a folder every command-line tool reads as a flag.
        assert_eq!(worktree_dir(Path::new("/"), "fix"), PathBuf::from("/fix"));
    }

    /// A branch git accepts but a slug cannot represent still has to land
    /// somewhere, and the somewhere must be a new folder inside the parent.
    #[test]
    fn a_branch_that_slugs_to_nothing_still_names_a_folder() {
        assert_eq!(slug("+++"), "", "this is the name that has no slug");
        assert_eq!(validate_branch("+++"), Ok(()), "and git would take it");

        // Not `/code/onehand-`, which reads as a typo…
        assert_eq!(
            worktree_dir(Path::new("/code/onehand"), "+++"),
            PathBuf::from("/code/onehand-branch")
        );
        // …and above all not the parent itself, which is what would then be
        // handed to `git worktree add` as the directory to create.
        assert_eq!(
            worktree_dir(Path::new("/"), "+++"),
            PathBuf::from("/branch")
        );
    }

    /// Splitting a folder *inside* a repository puts the checkout beside the
    /// repository, and adopts the same folder inside it.
    #[test]
    fn a_subtree_keeps_its_place_in_the_new_checkout() {
        let (top, root) = (Path::new("/code/mono"), Path::new("/code/mono/apps/web"));
        // Named and placed after the repository, since that is what git checks
        // out -- not after the folder that was split.
        assert_eq!(
            worktree_dir(top, "fix"),
            PathBuf::from("/code/mono-fix"),
            "beside the repository, not inside it"
        );
        assert_eq!(
            subtree_in(Path::new("/code/mono-fix"), top, root),
            PathBuf::from("/code/mono-fix/apps/web")
        );
        // A root that is the repository adopts the checkout itself.
        assert_eq!(
            subtree_in(Path::new("/code/mono-fix"), top, top),
            PathBuf::from("/code/mono-fix")
        );
        // And a root that is not under the top at all is not forced under it.
        assert_eq!(
            subtree_in(Path::new("/code/mono-fix"), top, Path::new("/elsewhere")),
            PathBuf::from("/code/mono-fix")
        );
    }

    /// The command itself, against a real repository: the argument order for a
    /// new branch and for an existing one differ, and no amount of unit-testing
    /// the surrounding rules would catch getting either of them wrong.
    #[test]
    fn add_creates_a_branch_and_checks_out_an_existing_one() {
        let git = |dir: &Path, args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .output()
                .expect("git must be installed to run this test")
        };

        let repo = std::env::temp_dir().join(format!("onehand-worktree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.email", "t@example.com"]);
        git(&repo, &["config", "user.name", "T"]);
        std::fs::write(repo.join("a.txt"), "x").unwrap();
        git(&repo, &["add", "a.txt"]);
        git(&repo, &["commit", "-qm", "one"]);

        // A folder inside the repository answers with the repository, which is
        // what decides where its worktree goes and what it is called.
        let inner = repo.join("apps").join("web");
        std::fs::create_dir_all(&inner).unwrap();
        let top = std::fs::canonicalize(&repo).unwrap();
        assert_eq!(repo_top_blocking(&inner), Some(top.clone()));
        assert_eq!(repo_top_blocking(&repo), Some(top));
        // Somewhere that is no repository at all has no top to answer with.
        assert_eq!(repo_top_blocking(Path::new("/")), None);

        let made =
            branch_off_blocking(&repo, "feat/x", &worktree_dir(&repo, "feat/x"), "HEAD").unwrap();
        assert!(made.join("a.txt").exists());
        assert!(branch_exists_blocking(&repo, "feat/x").unwrap());

        // A branch that already exists is checked out rather than re-created.
        git(&repo, &["branch", "spare"]);
        let spare = check_out_blocking(&repo, "spare", &worktree_dir(&repo, "spare")).unwrap();
        assert!(spare.join("a.txt").exists());

        // And a branch already checked out somewhere is git's refusal to pass
        // on, not a panic or a silent success.
        let again = check_out_blocking(&repo, "spare", &repo.parent().unwrap().join("dupe"));
        assert!(again.is_err(), "a checked-out branch cannot be split twice");

        // Branching off a named start ignores what the checkout has at HEAD:
        // a commit made on another branch does not come along.
        git(&repo, &["checkout", "-qb", "feature"]);
        std::fs::write(repo.join("b.txt"), "y").unwrap();
        git(&repo, &["add", "b.txt"]);
        git(&repo, &["commit", "-qm", "two"]);
        let run = branch_off_blocking(&repo, "run", &worktree_dir(&repo, "run"), "main").unwrap();
        assert!(run.join("a.txt").exists());
        assert!(
            !run.join("b.txt").exists(),
            "HEAD's commit must not come along"
        );
        // And a name that exists is refused rather than reused.
        let twice = branch_off_blocking(&repo, "run", &repo.parent().unwrap().join("x"), "main");
        assert!(twice.is_err());

        // A run on a project with no forge starts from the branch checked out
        // and is judged by what it committed past that start.
        assert_eq!(current_branch_blocking(&repo), Ok("feature".to_string()));
        assert_eq!(commits_since_blocking(&run, "main"), Ok(0));
        std::fs::write(run.join("c.txt"), "z").unwrap();
        git(&run, &["add", "c.txt"]);
        git(&run, &["commit", "-qm", "three"]);
        assert_eq!(commits_since_blocking(&run, "main"), Ok(1));
        assert!(commits_since_blocking(&run, "no-such-branch").is_err());
        git(&repo, &["checkout", "-q", "--detach"]);
        assert!(
            current_branch_blocking(&repo).is_err(),
            "a detached HEAD has no branch"
        );

        for dir in [&repo, &made, &spare, &run] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_cut_goes_in_the_projects_worktree_folder() {
        let (main, _) = crate::project::testing::repo_with_worktree("cut-parent");
        let trees = main.parent().unwrap().join("trees");
        assert_eq!(
            cut_blocking(&main, "onehand/y", Some(&trees), "HEAD"),
            Err(format!("{} is not there any more", trees.display()))
        );
        std::fs::create_dir_all(&trees).unwrap();
        let (branch, made) = cut_blocking(&main, "onehand/y", Some(&trees), "HEAD").unwrap();
        assert_eq!(branch, "onehand/y");
        assert_eq!(
            std::fs::canonicalize(&made).unwrap(),
            std::fs::canonicalize(worktree_dir_in(&trees, &main, "onehand/y")).unwrap()
        );
        let _ = std::fs::remove_dir_all(main.parent().unwrap());
    }

    #[test]
    fn a_cut_takes_the_next_free_name() {
        let git = |dir: &Path, args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .output()
                .expect("git must be installed to run this test");
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        let repo = std::env::temp_dir().join(format!("onehand-cut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.email", "t@example.com"]);
        git(&repo, &["config", "user.name", "T"]);
        std::fs::write(repo.join("a.txt"), "x").unwrap();
        git(&repo, &["add", "a.txt"]);
        git(&repo, &["commit", "-qm", "one"]);

        let (first, made) = cut_blocking(&repo, "onehand/x", None, "HEAD").unwrap();
        assert_eq!(first, "onehand/x");
        assert!(made.is_dir());
        // The name is now a branch here, so the next cut steps past it.
        let (second, again) = cut_blocking(&repo, "onehand/x", None, "HEAD").unwrap();
        assert_eq!(second, "onehand/x-2");
        assert_ne!(made, again);
        for dir in [made, again] {
            let _ = std::fs::remove_dir_all(dir);
        }
        let _ = std::fs::remove_dir_all(repo);
    }

    #[test]
    fn the_subtree_is_taken_only_where_the_branch_has_it() {
        let made = std::env::temp_dir().join(format!("onehand-subtree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&made);
        std::fs::create_dir_all(made.join("apps").join("web")).unwrap();
        let top = Path::new("/repo");
        let web = subtree_or(made.clone(), top, &top.join("apps").join("web"));
        assert_eq!(web, made.join("apps").join("web"));
        // A folder the branch does not have falls back to the whole checkout.
        let gone = subtree_or(made.clone(), top, &top.join("apps").join("gone"));
        assert_eq!(gone, made);
        // The root being the top is the whole checkout too.
        assert_eq!(subtree_or(made.clone(), top, top), made);
        let _ = std::fs::remove_dir_all(made);
    }
}
