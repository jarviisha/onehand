//! A new branch in a worktree at hand: cut from the base and checked out in
//! the same folder, whose installed packages, build output and ignored files
//! stay for the next piece of work. The branch that was there stays too.
//!
//! **git would do it over work not committed, and say nothing**: a changed
//! file that does not conflict, or a new one, goes along to the new branch.
//! So what is not committed refuses it here, and there is no going ahead
//! anyway. What is read is read twice, before the base is fetched and again
//! right before the switch, as anybody may have worked there meanwhile.

use super::split::{top_of, Unsettled};
use crate::base::{self, Point, StartFrom};
use crate::connector::Connector;
use crate::editor::neovim::Neovim;
use crate::git::branch::{branch_exists_blocking, current_branch_blocking, validate_branch};
use crate::git::repo::repo_of_blocking;
use crate::git::run::read_blocking;
use crate::git::status::uncommitted_blocking;
use crate::git::worktree::switch_to_new_blocking;
use crate::issues::{self, Holder};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// The worktree a new branch is asked for in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Its folder, as its project records it.
    pub folder: PathBuf,
    /// Every folder a project here has, its worktrees' too. Which of them
    /// are in the same checkout is asked of git: a worktree can stand inside
    /// another and be none of it.
    pub folders: Vec<PathBuf>,
    /// Every Neovim running here, in any window.
    pub neovims: Vec<Neovim>,
    /// The files issues are kept in, of every project here: another may have
    /// a folder in the same checkout, and a session there.
    pub issues: Vec<PathBuf>,
    /// Where conversations are kept, each with the folder it ran in.
    pub conversations: PathBuf,
}

/// A branch cut in a worktree at hand, and checked out there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// Those of [`Place::folders`] in its checkout.
    pub folders: Vec<PathBuf>,
    pub branch: String,
    /// What it was cut from.
    pub start: Point,
    /// What git failed on once it had switched, a hook of the person's.
    pub failed: Option<String>,
}

/// Where a new `branch` asked for at `place` to start `from` starts, its base
/// fetched first by the first of `connectors` serving the project. What would
/// refuse it whatever was fetched is said before anything is. Nothing at
/// `place` changes. Blocking, on the network, until `cancel` is set.
pub fn settle_blocking(
    place: &Place,
    branch: &str,
    from: &StartFrom,
    connectors: &[&'static dyn Connector],
    cancel: &AtomicBool,
) -> Result<Point, Unsettled> {
    ready_blocking(place, branch)?;
    base::settle_blocking(&place.folder, from, connectors, cancel).map_err(Unsettled::from)
}

/// Cut `branch` at `start` and check it out at `place`. Blocking, and run to
/// its end once begun. On an error the branch there is the one it was; git
/// stopped in the middle leaves files of `start` behind, which is said and
/// never cleaned up here.
pub fn switch_blocking(place: &Place, branch: String, start: Point) -> Result<Made, String> {
    ready_blocking(place, &branch)?;
    let folder = &place.folder;
    let top = top_of(folder)?;
    let mut folders = Vec::new();
    let others = place.folders.iter().filter(|at| *at != folder);
    for at in std::iter::once(folder).chain(others) {
        let Some(under) = under_blocking(&top, at)? else {
            continue;
        };
        // git removes a folder the base does not have, whoever works in it;
        // one it does not track stays as it is.
        let under = under.to_string_lossy();
        if loses_blocking(&top, &under, &start.commit)? {
            let whose = match at == folder {
                true => "the project",
                false => "a project here",
            };
            return Err(format!(
                "{} has no folder {under}, which {whose} is",
                start.name
            ));
        }
        folders.push(at.clone());
    }
    let failed = switch_to_new_blocking(folder, &branch, &start.commit).map_err(|why| {
        // Nothing was uncommitted a moment ago.
        match uncommitted_blocking(&top).map_or(0, |left| left.len()) {
            0 => why,
            1 => format!("git stopped partway and left 1 file changed here, to discard: {why}"),
            n => format!("git stopped partway and left {n} files changed here, to discard: {why}"),
        }
    })?;
    Ok(Made {
        folders,
        branch,
        start,
        failed,
    })
}

/// Whether the folder `under` the checkout at `top` is in the commit checked
/// out and not in `commit`, so git would remove it. Blocking.
pub(crate) fn loses_blocking(top: &Path, under: &str, commit: &str) -> Result<bool, String> {
    let has = |commit: &str| {
        read_blocking(top, &["ls-tree", "-d", "--name-only", commit, "--", under])
            .map(|found| !found.is_empty())
    };
    Ok(!under.is_empty() && has("HEAD")? && !has(commit)?)
}

/// Why no new branch is checked out over `n` files of the checkout edited in
/// the Workbench's editor and not saved, which git knows nothing of: the one
/// thing asked here that only a front end sees.
pub fn edited_refuses(n: usize) -> Option<String> {
    unsaved_refuses(n, "")
}

fn unsaved_refuses(n: usize, by: &str) -> Option<String> {
    match n {
        0 => None,
        1 => Some(format!(
            "1 file from here is edited{by} and not saved: save or close it first"
        )),
        n => Some(format!(
            "{n} files from here are edited{by} and not saved: save or close them first"
        )),
    }
}

/// Where `folder` is in the checkout at `top`, both read as git does; none
/// for one elsewhere, gone, or in another checkout that stands inside this.
pub(crate) fn under_blocking(top: &Path, folder: &Path) -> Result<Option<PathBuf>, String> {
    let Ok(real) = std::fs::canonicalize(folder) else {
        return Ok(None);
    };
    let Ok(under) = real.strip_prefix(top) else {
        return Ok(None);
    };
    let same = repo_of_blocking(&real)?.is_some_and(|repo| repo.top == top);
    Ok(same.then(|| under.to_path_buf()))
}

/// Whether the checkout at `place` can take a new `branch` as it stands.
fn ready_blocking(place: &Place, branch: &str) -> Result<(), String> {
    validate_branch(branch)?;
    let folder = &place.folder;
    let top = top_of(folder)?;
    if branch_exists_blocking(folder, branch)? {
        return Err(format!("{branch} exists already"));
    }
    // Over a bisect git only warns, and it goes on over the new branch; in a
    // rebase no branch is checked out, and none can be.
    for (left, what) in [
        ("BISECT_LOG", "bisect"),
        ("rebase-merge", "rebase"),
        ("rebase-apply", "rebase"),
    ] {
        let at = read_blocking(folder, &["rev-parse", "--git-path", left])?;
        if folder.join(at).exists() {
            return Err(format!("A {what} is under way here: end it first"));
        }
    }
    if current_branch_blocking(folder).is_err() {
        return Err(
            "No branch is checked out here, so commits made here could be lost: \
             check one out first"
                .to_string(),
        );
    }
    match uncommitted_blocking(&top)?.len() {
        0 => {}
        1 => {
            return Err("1 file here is not committed: commit or discard it first".to_string());
        }
        n => {
            return Err(format!(
                "{n} files here are not committed: commit or discard them first"
            ));
        }
    }
    // Its pull request is looked for by the branch checked out.
    if let Some(number) = held_blocking(place, &top)? {
        return Err(format!(
            "A session here is on issue #{number}: finish work on the issue first"
        ));
    }
    unsaved_in_neovim_blocking(&place.neovims, &top)
}

/// Refuse while a file of the checkout at `top` is edited and not saved in
/// one of `neovims`. Asked last of what may refuse a change there: each goes
/// on taking keys meanwhile.
pub(crate) fn unsaved_in_neovim_blocking(neovims: &[Neovim], top: &Path) -> Result<(), String> {
    let mut unsaved = 0;
    for neovim in neovims {
        // One opened elsewhere is not asked: it could keep this waiting on
        // something that has nothing to do with it.
        if under_blocking(top, &neovim.folder)?.is_some() {
            for file in neovim.unsaved_blocking()? {
                // Where it is to be written: through a link where the file
                // is one, and the file may be a new one.
                let file = std::fs::canonicalize(&file).unwrap_or(file);
                let at = file.ancestors().skip(1).find(|at| at.is_dir());
                unsaved += usize::from(match at {
                    Some(at) => under_blocking(top, at)?.is_some(),
                    None => false,
                });
            }
        }
    }
    match unsaved_refuses(unsaved, " in Neovim") {
        Some(why) => Err(why),
        None => Ok(()),
    }
}

/// The issue a session whose conversation ran in the checkout at `top` holds,
/// that session open or not.
fn held_blocking(place: &Place, top: &Path) -> Result<Option<u64>, String> {
    let here = |conversation: &str| {
        crate::chat::find_conversation(&place.conversations, conversation)
            // One git cannot read may be of this checkout.
            .is_some_and(|(folder, _)| !matches!(under_blocking(top, &folder), Ok(None)))
    };
    for file in &place.issues {
        let issues = issues::load_blocking(file)?;
        let held = issues.listed().into_iter().find(|issue| {
            (issue.held().map(|hold| &hold.by))
                .and_then(Holder::conversation)
                .is_some_and(here)
        });
        if let Some(issue) = held {
            return Ok(Some(issue.number()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
