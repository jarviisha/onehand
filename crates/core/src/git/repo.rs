//! What a repository and a checkout are: the checkout's top folder, and the
//! common git directory every worktree of one repository shares.

use super::run::{git_message, look, LOCAL_LIMIT};
use crate::process::output_within;
use std::path::{Path, PathBuf};

/// A checkout and the repository it belongs to, both canonical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    /// The checkout's top level.
    pub top: PathBuf,
    /// The repository's common git directory, shared by every worktree.
    pub common: PathBuf,
}

impl Repo {
    /// Whether the checkout is the repository's main one, not a linked
    /// worktree.
    pub(crate) fn is_main(&self) -> bool {
        self.common == self.top.join(".git")
    }
}

/// The checkout `dir` is in, and its repository: `None` when git says it is
/// in no checkout at all. Blocking.
///
/// **git failing is not "no checkout".** Out of time, missing, or unable to
/// read the folder, git answered nothing about it, and a caller treating
/// that as a plain folder would drop the repository's `.git` from what a
/// worker on a linked worktree may write, and its commits would fail.
pub fn repo_of_blocking(dir: &Path) -> Result<Option<Repo>, String> {
    if !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    let mut asked = look(dir);
    // git's own words in English, whatever the person's language: "no
    // checkout" is read from them.
    asked
        .env("LC_ALL", "C")
        .args(["rev-parse", "--show-toplevel", "--git-common-dir"]);
    let out = output_within(&mut asked, LOCAL_LIMIT)
        .map_err(|why| format!("git could not be run in {}: {why}", dir.display()))?;
    if !out.status.success() {
        let said = git_message(&out.stderr);
        return match said.contains("not a git repository") {
            true => Ok(None),
            false => Err(format!("git could not read {}: {said}", dir.display())),
        };
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut lines = stdout.lines();
    let mut next = || -> Result<PathBuf, String> {
        let said = PathBuf::from(lines.next().unwrap_or("").trim());
        let full = if said.is_absolute() {
            said
        } else {
            dir.join(said)
        };
        std::fs::canonicalize(&full).map_err(|why| format!("{}: {why}", full.display()))
    };
    Ok(Some(Repo {
        top: next()?,
        common: next()?,
    }))
}

/// The top level of the repository `root` sits in, if it sits in one.
///
/// A project root does not have to *be* a repository — a folder inside one is a
/// project the app supports everywhere else, git status included — and a
/// worktree cannot be taken of a folder: git checks out repositories. So the
/// question every part of this has to be asked about is the repository, not the
/// root: put the second checkout beside *that*, name it after *that*, and the
/// worktree lands next to the repository instead of inside it, which is what the
/// whole beside-rather-than-inside rule was for.
///
/// Blocking, and runtime-agnostic like every other process call in this crate.
pub fn repo_top_blocking(root: &Path) -> Option<PathBuf> {
    let out = look(root)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        return None;
    }
    let top = PathBuf::from(text);
    Some(std::fs::canonicalize(&top).unwrap_or(top))
}
