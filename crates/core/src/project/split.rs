//! A new worktree a person asks for, on a project's page or in its dialog: a
//! branch of the name they wrote, cut from the base they picked.
//!
//! **A branch that is there already is never opened by a name alone.** It
//! holds work of its own, so the base picked would not be what the new
//! worktree starts from: it is refused with the one way on, to open it as it
//! stands, which starts from nothing.

use super::{MadeBy, Worktree};
use crate::base::{self, Kept, Point, Refusal, StartFrom};
use crate::connector::Connector;
use crate::git::branch::{branch_exists_blocking, validate_branch};
use crate::git::{repo, worktree};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub mod drive;

/// Said where nothing says what the new branch starts from: where it is asked
/// for, it can be picked there.
const NO_BASE: &str = "No base branch: pick what it starts from, or set one in Settings ▸ Projects";

/// What the branch of the worktree a person asked for is to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// A new one, from here.
    New(StartFrom),
    /// The one of that name there is, as it stands.
    Standing,
}

/// The one way on past a refusal, which is the person's to take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WayOn {
    /// From the copy there is of a base that could not be fetched.
    LastCopy(Kept),
    /// The branch named, there already, as it stands.
    AsItStands,
}

impl WayOn {
    /// What the button taking it says.
    pub fn label(&self) -> String {
        match self {
            Self::LastCopy(kept) => kept.way_on(),
            Self::AsItStands => "Open it as it stands".to_string(),
        }
    }

    /// What the branch named is to be once it is taken.
    pub fn wanted(self) -> Wanted {
        match self {
            Self::LastCopy(kept) => Wanted::New(StartFrom::Kept(kept)),
            Self::AsItStands => Wanted::Standing,
        }
    }
}

/// Why nothing is cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsettled {
    /// The person called it off.
    CalledOff,
    Refused {
        why: String,
        way: Option<WayOn>,
    },
}

impl From<String> for Unsettled {
    fn from(why: String) -> Self {
        Self::Refused { why, way: None }
    }
}

impl From<Refusal> for Unsettled {
    fn from(refusal: Refusal) -> Self {
        let why = refusal.to_string();
        match refusal {
            Refusal::CalledOff => Self::CalledOff,
            Refusal::NoBase => NO_BASE.to_string().into(),
            Refusal::NotFetched { kept, .. } => Self::Refused {
                why,
                way: kept.map(|kept| WayOn::LastCopy(*kept)),
            },
            Refusal::Other(_) => why.into(),
        }
    }
}

/// Where a new `branch` asked to start `from` starts, its base fetched first
/// by the first of `connectors` serving the project at `root`. What would
/// refuse it whatever was fetched is said before anything is. `parent` is the
/// project's worktree folder, none for beside the repository. Blocking, on
/// the network, until `cancel` is set.
pub fn settle_blocking(
    root: &Path,
    branch: &str,
    from: &StartFrom,
    parent: Option<&Path>,
    connectors: &[&'static dyn Connector],
    cancel: &AtomicBool,
) -> Result<Point, Unsettled> {
    validate_branch(branch).map_err(|why| Unsettled::from(why.to_string()))?;
    still_there(parent)?;
    let top = top_of(root)?;
    if branch_exists_blocking(&top, branch)? {
        return Err(Unsettled::Refused {
            why: format!("{branch} exists already"),
            way: Some(WayOn::AsItStands),
        });
    }
    base::settle_blocking(root, from, connectors, cancel).map_err(Unsettled::from)
}

/// Cut a worktree of the project at `root` on `branch`: a new one at `start`,
/// or with none the one there is. What the project records of it, its folder
/// the same one of the new checkout as `root` is of its own. Blocking.
pub fn cut_blocking(
    root: &Path,
    branch: String,
    parent: Option<&Path>,
    start: Option<Point>,
) -> Result<Worktree, String> {
    // Asked again: the folder may have gone while the base was fetched, and
    // git makes one it is given that is not there.
    still_there(parent)?;
    let top = top_of(root)?;
    let dir = worktree::dir_for(parent, &top, &branch);
    let made = match &start {
        Some(start) => worktree::branch_off_blocking(&top, &branch, &dir, &start.commit),
        // Gone since it was offered, git would make it anew of a remote's
        // branch of that name.
        None if !branch_exists_blocking(&top, &branch)? => {
            Err(format!("{branch} is not there any more"))
        }
        None => worktree::check_out_blocking(&top, &branch, &dir),
    }?;
    let made = worktree::subtree_or(made, &top, root);
    let (from, start) = start.map(|start| (start.name, start.commit)).unzip();
    Ok(Worktree {
        path: std::fs::canonicalize(&made).unwrap_or(made),
        branch,
        issue: None,
        from,
        start,
        made_by: MadeBy::Split,
        offload: None,
        build_pin: None,
    })
}

fn still_there(parent: Option<&Path>) -> Result<(), String> {
    match parent.filter(|parent| !parent.is_dir()) {
        Some(parent) => Err(format!("{} is not there any more", parent.display())),
        None => Ok(()),
    }
}

/// The repository `root` sits in, which is what git checks out.
pub(super) fn top_of(root: &Path) -> Result<PathBuf, String> {
    let repo = repo::repo_of_blocking(root)?
        .ok_or_else(|| format!("{} is not in a git repository", root.display()))?;
    Ok(repo.top)
}

#[cfg(test)]
mod tests;
