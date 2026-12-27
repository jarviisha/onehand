//! The branch checked out brought forward to where it is on `origin`.
//!
//! **Only where `origin` just added to it.** With commits of its own on both
//! sides it is refused: bringing those together is work, for an agent or a
//! person, and nothing here merges or rebases.
//!
//! **Two halves.** Asking `origin` changes nothing here, can be stopped, and
//! agents go on working meanwhile. Moving the branch changes the checkout, so
//! nobody may be at work there, which is the caller's to hold.
//!
//! What happens next is [`drive::PullDrive`]'s.

use crate::base::{self, ORIGIN};
use crate::connector::Connector;
use crate::editor::neovim::Neovim;
use crate::git::branch::{commit_blocking, current_branch_blocking};
use crate::git::remote::{self, origin_url_blocking};
use crate::git::repo::repo_of_blocking;
use crate::git::status::uncommitted_blocking;
use crate::git::worktree::forward_blocking;
use crate::project::in_place::{loses_blocking, under_blocking, unsaved_in_neovim_blocking};
use crate::push::{count, COMMITS};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub mod drive;

/// What `origin` added to a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coming {
    branch: String,
    commit: String,
    count: usize,
}

impl Coming {
    /// Said once it is here.
    pub fn said(&self) -> String {
        format!(
            "Pulled {} from origin/{}",
            COMMITS.counted(self.count),
            self.branch
        )
    }
}

/// What `origin` added to the branch checked out at `folder`; none where it
/// added nothing. Nothing here changes. Blocking, on the network, until
/// `cancel` is set.
pub fn ask_blocking(
    folder: &Path,
    connectors: &[&'static dyn Connector],
    cancel: &AtomicBool,
) -> Result<Option<Coming>, String> {
    origin_url_blocking(folder)?.ok_or("This repository has no remote named origin")?;
    let branch =
        current_branch_blocking(folder).map_err(|_| "No branch is checked out here".to_string())?;
    base::fetch_blocking((ORIGIN, &branch), folder, connectors, cancel).map_err(|why| {
        match remote::is_gone(&why) {
            true => format!("origin has no branch {branch}"),
            false => why,
        }
    })?;
    let (commit, _, _) = commit_blocking(folder, &format!("refs/remotes/{ORIGIN}/{branch}"))?;
    let here = format!("refs/heads/{branch}");
    let theirs = count(folder, &[&commit, "--not", &here])?;
    if theirs == 0 {
        return Ok(None);
    }
    let own = count(folder, &[&here, "--not", &commit])?;
    if own > 0 {
        return Err(format!(
            "{branch} has {} origin does not, and origin has {} it does not. \
             Have the agent bring them together",
            COMMITS.counted(own),
            COMMITS.counted(theirs)
        ));
    }
    Ok(Some(Coming {
        branch,
        commit,
        count: theirs,
    }))
}

/// Why nothing could be brought to the checkout `folder` is in as it stands,
/// `neovims` being every one running here. Blocking.
pub fn ready_blocking(folder: &Path, neovims: &[Neovim]) -> Result<(), String> {
    unsaved_in_neovim_blocking(neovims, &top_blocking(folder)?)
}

fn top_blocking(folder: &Path) -> Result<PathBuf, String> {
    Ok(repo_of_blocking(folder)?
        .ok_or("This folder is not in a git repository")?
        .top)
}

/// Bring the branch checked out at `folder` forward to what is `coming`,
/// `neovims` being every one running here. Blocking, and run to its end once
/// begun. A file not committed or not saved in its way refuses it, nothing
/// changed; any other not committed stays as it is. git failing once it
/// writes leaves files changed, which is said and never cleaned up here.
pub fn take_blocking(folder: &Path, coming: &Coming, neovims: &[Neovim]) -> Result<(), String> {
    let top = top_blocking(folder)?;
    // Another may have been checked out while origin was asked.
    if current_branch_blocking(folder).as_ref() != Ok(&coming.branch) {
        return Err(format!("{} is no longer checked out here", coming.branch));
    }
    if let Some(under) = under_blocking(&top, folder)? {
        let under = under.to_string_lossy();
        if loses_blocking(&top, &under, &coming.commit)? {
            return Err(format!(
                "origin removed the folder {under}, which is open here"
            ));
        }
    }
    unsaved_in_neovim_blocking(neovims, &top)?;
    let before = uncommitted_blocking(&top)?;
    forward_blocking(folder, &coming.commit).map_err(|why| {
        let after = uncommitted_blocking(&top).unwrap_or_default();
        // What was changed before is the person's, and is not counted.
        match after.iter().filter(|line| !before.contains(line)).count() {
            0 => why,
            1 => format!("git stopped partway and changed 1 file here that was not: {why}"),
            n => format!("git stopped partway and changed {n} files here that were not: {why}"),
        }
    })
}

#[cfg(test)]
mod tests;
