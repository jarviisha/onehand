//! The branch checked out brought forward to where it is on `origin`.
//!
//! **Only where `origin` just added to it.** With commits of its own on both
//! sides it is refused: bringing those together is work, for an agent or a
//! person, and nothing here merges or rebases.
//!
//! **Two halves.** Asking `origin` changes nothing here, can be stopped, and
//! agents go on working meanwhile. Moving the branch changes the checkout, so
//! nobody may be at work there, which is the caller's to hold.

use crate::base::{self, Stop, ORIGIN};
use crate::connector::Connector;
use crate::editor::neovim::Neovim;
use crate::git::branch::{commit_blocking, current_branch_blocking};
use crate::git::remote::{self, origin_url_blocking};
use crate::git::repo::repo_of_blocking;
use crate::git::worktree::forward_blocking;
use crate::project::in_place::unsaved_in_neovim_blocking;
use crate::push::{count, COMMITS};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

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

/// Bring the branch checked out at `folder` forward to what is `coming`,
/// `neovims` being every one running here. Blocking, and run to its end once
/// begun. Refused whole where a file not committed or not saved is in its
/// way; any other not committed stays as it is.
pub fn take_blocking(folder: &Path, coming: &Coming, neovims: &[Neovim]) -> Result<(), String> {
    let top = repo_of_blocking(folder)?
        .ok_or("This folder is not in a git repository")?
        .top;
    // Another may have been checked out while origin was asked.
    if current_branch_blocking(folder).as_ref() != Ok(&coming.branch) {
        return Err(format!("{} is no longer checked out here", coming.branch));
    }
    unsaved_in_neovim_blocking(neovims, &top)?;
    forward_blocking(folder, &coming.commit)
}

/// The folders a pull is under way in, each with what stops it while it still
/// can be stopped.
#[derive(Debug, Default)]
pub struct Pulls(HashMap<PathBuf, Option<Stop>>);

impl Pulls {
    /// Whether one in `folder` can be stopped.
    pub fn stoppable(&self, folder: &Path) -> bool {
        self.0.get(folder).is_some_and(Option::is_some)
    }

    /// Begin one in `folder`: what stops it, or none where one is under way,
    /// which this press stopped if it still could be.
    pub fn press(&mut self, folder: &Path) -> Option<Stop> {
        match self.0.get(folder) {
            Some(Some(stop)) => {
                stop.store(true, Ordering::SeqCst);
                None
            }
            Some(None) => None,
            None => {
                let stop = Stop::default();
                self.0.insert(folder.to_path_buf(), Some(stop.clone()));
                Some(stop)
            }
        }
    }

    /// `origin` answered the one in `folder`: whether to go on and move the
    /// branch, from where nothing stops it.
    pub fn answered(&mut self, folder: &Path) -> bool {
        let Some(stop) = self.0.get_mut(folder).and_then(Option::take) else {
            return false;
        };
        !stop.load(Ordering::SeqCst)
    }

    /// The one in `folder` is over.
    pub fn over(&mut self, folder: &Path) {
        self.0.remove(folder);
    }
}

#[cfg(test)]
mod tests;
