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
use crate::git::branch::{branch_exists_blocking, current_branch_blocking, validate_branch};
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
    /// The file its project's issues are kept in.
    pub issues: PathBuf,
    /// Where conversations are kept, each with the folder it ran in.
    pub conversations: PathBuf,
}

/// A branch cut in a worktree at hand, and checked out there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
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
/// its end once begun; an error means nothing changed there.
pub fn switch_blocking(place: &Place, branch: String, start: Point) -> Result<Made, String> {
    ready_blocking(place, &branch)?;
    let folder = &place.folder;
    // git removes a folder the base does not have, whoever works in it.
    let under = read_blocking(folder, &["rev-parse", "--show-prefix"])?;
    let under = under.trim_end_matches('/');
    if !under.is_empty() {
        let there = format!("{}:{under}", start.commit);
        let kind = read_blocking(folder, &["cat-file", "-t", &there]);
        if kind.as_deref() != Ok("tree") {
            return Err(format!(
                "{} has no folder {under}, which the project is",
                start.name
            ));
        }
    }
    let failed = switch_to_new_blocking(folder, &branch, &start.commit)?;
    Ok(Made {
        branch,
        start,
        failed,
    })
}

/// Whether the checkout at `place` can take a new `branch` as it stands.
fn ready_blocking(place: &Place, branch: &str) -> Result<(), String> {
    validate_branch(branch)?;
    let folder = &place.folder;
    let top = top_of(folder)?;
    if branch_exists_blocking(folder, branch)? {
        return Err(format!("{branch} exists already"));
    }
    // git only warns, and the bisect goes on over the new branch.
    let bisect = read_blocking(folder, &["rev-parse", "--git-path", "BISECT_LOG"])?;
    if folder.join(bisect).exists() {
        return Err("A bisect is under way here: end it first".to_string());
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
    match held_blocking(place, &top)? {
        // Its pull request is looked for by the branch checked out.
        Some(number) => Err(format!(
            "A session here is on issue #{number}: finish work on the issue first"
        )),
        None => Ok(()),
    }
}

/// The issue a session whose conversation ran in the checkout at `top` holds,
/// that session open or not.
fn held_blocking(place: &Place, top: &Path) -> Result<Option<u64>, String> {
    let issues = issues::load_blocking(&place.issues)?;
    let here = |conversation: &str| {
        crate::chat::find_conversation(&place.conversations, conversation)
            .and_then(|(folder, _)| std::fs::canonicalize(folder).ok())
            .is_some_and(|folder| folder.starts_with(top))
    };
    Ok((issues.listed().into_iter())
        .find(|issue| {
            (issue.held().map(|hold| &hold.by))
                .and_then(Holder::conversation)
                .is_some_and(here)
        })
        .map(|issue| issue.number()))
}

#[cfg(test)]
mod tests;
