//! Branches: what one may be called, the one checked out, its commits, and
//! its rename.
//!
//! The name check answers *before* anything is created, so a dialog can say
//! what is wrong with a name while it is being typed, and it is the same rule
//! git is finally handed.

use super::run::{act, git_message, look, read_blocking, LOCAL_LIMIT};
use crate::process::output_within;
use std::path::Path;

/// Why a branch name cannot be used, written for the person typing it.
///
/// A subset of `git check-ref-format`, kept to the mistakes a person actually
/// makes: git's full rule set includes cases (a trailing `.lock`, a component
/// beginning with a dot) nobody types by hand but which still have to be
/// refused, so they are checked and simply share one message. Anything this
/// misses is caught by git itself and surfaces as the command's own error —
/// this exists to answer *early*, not to be the only gate.
pub fn validate_branch(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("Give the branch a name.");
    }
    if name == "@" {
        return Err("`@` on its own is git's name for HEAD, so a branch cannot take it.");
    }
    if name.chars().any(|c| c.is_whitespace()) {
        return Err("Branch names cannot hold spaces.");
    }
    if name
        .chars()
        .any(|c| c.is_control() || "~^:?*[\\".contains(c))
    {
        return Err("Branch names cannot hold ~ ^ : ? * [ or \\.");
    }
    if name.contains("..") || name.contains("@{") {
        return Err("Branch names cannot hold `..` or `@{`.");
    }
    if name.starts_with('/') || name.ends_with('/') || name.contains("//") {
        return Err(
            "A `/` in a branch name separates two parts, so it cannot start, end or double.",
        );
    }
    if name.starts_with('-') || name.ends_with('.') {
        return Err("Branch names cannot start with `-` or end with `.`.");
    }
    if name
        .split('/')
        .any(|part| part.starts_with('.') || part.ends_with(".lock"))
    {
        return Err("No part of a branch name may start with `.` or end with `.lock`.");
    }
    Ok(())
}

/// Whether `branch` already names a local branch of the repository at `root`.
///
/// An error when git gave no answer, which is never "there is none": a
/// branch taken for free is one a run would be cut on. Blocking, and
/// runtime-agnostic like every other process call in this crate.
pub(crate) fn branch_exists_blocking(root: &Path, branch: &str) -> Result<bool, String> {
    let mut asked = look(root);
    asked
        .args(["rev-parse", "--verify", "--quiet"])
        .arg(format!("refs/heads/{branch}"));
    output_within(&mut asked, LOCAL_LIMIT)
        .map(|out| out.status.success())
        .map_err(|err| format!("git {err}"))
}

/// The branch checked out at `root`: what a run on a project with no forge
/// starts from, since there is no remote default branch to ask for. A detached
/// HEAD is refused rather than started from, because the run's commits would
/// then be measured against a commit nobody named.
pub fn current_branch_blocking(root: &Path) -> Result<String, String> {
    let out = output_within(
        // Whole, as the short form of one a tag shares its name with is not
        // its name.
        look(root).args(["symbolic-ref", "-q", "HEAD"]),
        LOCAL_LIMIT,
    )
    .map_err(|err| format!("git {err}"))?;
    let said = String::from_utf8_lossy(&out.stdout);
    match said.trim().strip_prefix("refs/heads/") {
        Some(name) if out.status.success() => Ok(name.to_string()),
        Some(_) | None => {
            Err("it is on a detached HEAD, so there is no branch to start from".to_string())
        }
    }
}

/// The commit checked out at `dir`.
pub fn head_blocking(dir: &Path) -> Result<String, String> {
    read_blocking(dir, &["rev-parse", "HEAD"])
}

/// The branches the repository at `root` keeps of its remotes, each with its
/// remote, the latest commit first; its own branches, with none, when it
/// keeps no remote's. Blocking.
pub fn branches_blocking(root: &Path) -> Result<Vec<(Option<String>, String)>, String> {
    let list = |under: &str| {
        // A ref standing for another, as `origin/HEAD`, says which.
        let format = "--format=%(symref)%09%(refname)";
        let sort = "--sort=-committerdate";
        read_blocking(root, &["for-each-ref", sort, format, under])
    };
    let remotes = read_blocking(root, &["remote"])?;
    let of_remotes: Vec<_> = (list("refs/remotes")?.lines())
        // The first line lost its leading tab to the trim.
        .map(|line| line.strip_prefix('\t').unwrap_or(line))
        .filter(|line| !line.contains('\t'))
        .filter_map(|line| {
            let name = line.strip_prefix("refs/remotes/")?;
            // A remote's name may hold a `/` of its own.
            (remotes.lines())
                .filter_map(|remote| Some((remote, name.strip_prefix(remote)?.strip_prefix('/')?)))
                .max_by_key(|(remote, _)| remote.len())
                .map(|(remote, branch)| (Some(remote.to_string()), branch.to_string()))
        })
        .collect();
    if !of_remotes.is_empty() {
        return Ok(of_remotes);
    }
    Ok((list("refs/heads")?.lines())
        .filter_map(|line| line.trim_start().strip_prefix("refs/heads/"))
        .map(|branch| (None, branch.to_string()))
        .collect())
}

/// The commit `name` stands for at `root`: its name, its short name, and when
/// it was made, in seconds since the epoch. Blocking.
pub(crate) fn commit_blocking(root: &Path, name: &str) -> Result<(String, String, u64), String> {
    let commit = format!("{name}^{{commit}}");
    let said = "--format=%H %h %ct";
    let said = read_blocking(
        root,
        &["log", "-1", "--no-show-signature", said, &commit, "--"],
    )?;
    let mut said = said.split(' ');
    let read = (
        said.next(),
        said.next(),
        said.next().and_then(|at| at.parse().ok()),
    );
    match read {
        (Some(commit), Some(short), Some(made)) => Ok((commit.into(), short.into(), made)),
        (_, _, _) => Err(format!("git named no commit for {name}")),
    }
}

/// How many commits the checkout at `dir` has that `base` does not — what a run
/// with no pull request to open left behind.
pub fn commits_since_blocking(dir: &Path, base: &str) -> Result<u64, String> {
    let out = output_within(
        look(dir).args(["rev-list", "--count", &format!("{base}..HEAD")]),
        LOCAL_LIMIT,
    )
    .map_err(|err| format!("git {err}"))?;
    if !out.status.success() {
        return Err(git_message(&out.stderr));
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .map_err(|err| format!("git printed an unreadable count: {err}"))
}

/// One commit, as a pull request is written from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub subject: String,
    pub body: String,
}

/// The commits of `branch` at `root` up to `tip`, oldest first: those on no
/// other branch of a remote, its own pushed copy left out, which is the work
/// the branch adds. Blocking: it runs git.
pub fn branch_commits_blocking(
    root: &Path,
    tip: &str,
    branch: &str,
) -> Result<Vec<Commit>, String> {
    // Matched as `--remotes` names them: without `refs/remotes/`.
    let own = format!("--exclude=*/{branch}");
    commits(root, &[tip, "--not", &own, "--remotes"])
}

/// The commits at `root` up to `tip` that `base` does not have, oldest first:
/// what a pull request from one into the other holds. Blocking.
pub(crate) fn commits_past_blocking(
    root: &Path,
    tip: &str,
    base: &str,
) -> Result<Vec<Commit>, String> {
    commits(root, &[tip, "--not", base])
}

fn commits(root: &Path, range: &[&str]) -> Result<Vec<Commit>, String> {
    let mut asked = look(root);
    asked
        .args(["log", "--reverse", "--no-show-signature"])
        .arg("--format=%s%x1f%b%x1e")
        .args(range)
        .arg("--");
    let out = output_within(&mut asked, LOCAL_LIMIT).map_err(|err| format!("git log {err}"))?;
    if !out.status.success() {
        return Err(git_message(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\x1e')
        .filter_map(|record| {
            let (subject, body) = record.trim_start_matches('\n').split_once('\x1f')?;
            Some(Commit {
                subject: subject.trim().to_string(),
                body: body.trim().to_string(),
            })
        })
        .collect())
}

/// Rename the branch that is checked out at `root`, in place.
///
/// **`-m` and never `-M`.** The forced form overwrites a branch that already
/// carries the new name, which throws away whatever was on it -- and the whole
/// of what the user asked for is that this branch be called something else. git
/// refuses on the collision and its sentence says so, which is the answer.
///
/// The name goes through the same rule a new worktree's does: a branch is a
/// branch whichever gesture made it, and a second spelling of what git will
/// accept is a second place for the two to disagree.
///
/// Blocking, like every other call here, and git's own words are passed through
/// for the same reason -- "a branch named x already exists" and "cannot rename
/// a detached HEAD" are sentences worth showing, and nothing here could write
/// them better.
///
/// Answers the name it had, read here and handed to git, so the branch renamed
/// is the one named whatever was checked out when it was last looked at.
pub fn rename_branch_blocking(root: &Path, name: &str) -> Result<String, String> {
    validate_branch(name).map_err(str::to_string)?;
    let from = current_branch_blocking(root).ok();
    let mut rename = act(root);
    rename.args(["branch", "-m"]).args(&from).arg(name);
    let out = output_within(&mut rename, LOCAL_LIMIT).map_err(|err| format!("git branch {err}"))?;
    if !out.status.success() {
        return Err(git_message(&out.stderr));
    }
    Ok(from.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The branch's own commits, oldest first: those no other branch on a
    /// remote has, its own pushed copy left out.
    #[test]
    fn a_branch_s_own_commits_are_read_oldest_first() {
        let top =
            std::env::temp_dir().join(format!("onehand-branch-commits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let (origin, work) = (top.join("origin.git"), top.join("work"));
        let run = |dir: &Path, args: &[&str]| {
            let out = act(dir).args(args).output().unwrap();
            assert!(
                out.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        std::fs::create_dir_all(&top).unwrap();
        run(&top, &["init", "--quiet", "--bare", "origin.git"]);
        run(
            &top,
            &["clone", "--quiet", origin.to_str().unwrap(), "work"],
        );
        let commit = |message: &str| {
            run(
                &work,
                &[
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "commit",
                    "--quiet",
                    "--allow-empty",
                    "-m",
                    message,
                ],
            );
        };
        commit("base");
        run(
            &work,
            &["push", "--quiet", "origin", "HEAD:refs/heads/main"],
        );
        run(&work, &["checkout", "--quiet", "-b", "w"]);
        commit("feat: a\n\nWhy a.");
        commit("fix: b");
        run(&work, &["push", "--quiet", "origin", "w"]);
        let read = branch_commits_blocking(&work, "HEAD", "w").unwrap();
        assert_eq!(
            read,
            [
                Commit {
                    subject: "feat: a".into(),
                    body: "Why a.".into()
                },
                Commit {
                    subject: "fix: b".into(),
                    body: String::new()
                },
            ]
        );
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_plain_name_is_accepted() {
        for name in ["fix", "feat/rail-menu", "v2.1", "user_x-1"] {
            assert_eq!(validate_branch(name), Ok(()), "{name} should be a branch");
        }
    }

    #[test]
    fn the_names_git_would_refuse_are_refused_first() {
        for name in [
            "",
            "@",
            "has space",
            "a~b",
            "a^b",
            "a:b",
            "a?b",
            "a*b",
            "a[b",
            "a\\b",
            "a..b",
            "a@{b",
            "/a",
            "a/",
            "a//b",
            "-a",
            "a.",
            ".a",
            "a/.b",
            "a.lock",
            "a/b.lock",
        ] {
            assert!(
                validate_branch(name).is_err(),
                "{name:?} should not be a branch"
            );
        }
    }

    /// The rename, against a real repository for the same reason: what it does
    /// is one argument order, and the two failures worth having are both git's
    /// rather than ours.
    #[test]
    fn rename_moves_the_checked_out_branch_and_refuses_a_collision() {
        let git = |dir: &Path, args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .output()
                .expect("git must be installed to run this test")
        };
        let head = |dir: &Path| {
            let out = git(dir, &["branch", "--show-current"]);
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };

        let repo = std::env::temp_dir().join(format!("onehand-rename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.email", "t@example.com"]);
        git(&repo, &["config", "user.name", "T"]);
        std::fs::write(repo.join("a.txt"), "x").unwrap();
        git(&repo, &["add", "a.txt"]);
        git(&repo, &["commit", "-qm", "one"]);

        assert_eq!(rename_branch_blocking(&repo, "trunk").unwrap(), "main");
        assert_eq!(head(&repo), "trunk");

        // A name the branch rule refuses never reaches git.
        assert!(rename_branch_blocking(&repo, "  ").is_err());
        assert_eq!(head(&repo), "trunk", "a refused name changes nothing");

        // And `-m` rather than `-M`, so a name already taken is git's refusal
        // and not a branch quietly destroyed.
        git(&repo, &["branch", "keep"]);
        let clash = rename_branch_blocking(&repo, "keep");
        assert!(
            clash.is_err(),
            "renaming onto an existing branch must refuse"
        );
        assert_eq!(head(&repo), "trunk");
        assert!(
            branch_exists_blocking(&repo, "keep").unwrap(),
            "and must not destroy it"
        );

        let _ = std::fs::remove_dir_all(&repo);
    }
}
