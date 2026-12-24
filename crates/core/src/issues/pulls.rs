//! What the pull request an issue's result names is for: linking one, asking
//! that its merge close the issue, and that close.
//!
//! **A merge alone never means an issue is settled**, since a pull request
//! may solve only part of it: it closes a local issue whose result asked for
//! that, and an issue its forge closes is that forge's.
//!
//! **Each change names the result it was made for** and is decided under the
//! file's lock: an issue taken, queued, handed on, closed or opened again
//! while the forge was asked keeps what it has.

use super::drive::Applied;
use super::{prompt, Holder, Issues, LocalIssue, PullRef};
use crate::connector::{self, Connector, PullRequest};
use crate::project::Worktree;
use std::path::Path;

pub mod drive;

/// What looking once for a session's pull request, as its work was finished,
/// came to. None is ever guessed: one is linked only when it is surely the
/// issue's, anything else open there is offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    None,
    One(PullRef),
    /// For a person to confirm or pick from: at least one.
    Offered(Vec<PullRequest>),
    /// The forge or the session's folder could not be read, and why.
    Failed(String),
}

/// A pull request as a person types it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    number: u64,
    /// Its address, when that is what was typed.
    url: Option<String>,
}

/// How many parts of an address, cut at `/`, name its repository: the
/// scheme, the gap after it, the host, the owner and the name.
const REPOSITORY_PARTS: usize = 5;

impl Typed {
    /// `text` as a number, `#` before it or not, or an address ending
    /// `/number`, a tab's own path past that left out.
    pub fn read(text: &str) -> Result<Self, String> {
        let refused = || "Type its number or its address".to_string();
        let text = text.trim();
        if let Ok(number) = text.strip_prefix('#').unwrap_or(text).parse() {
            return Ok(Self { number, url: None });
        }
        let address = text.split(['?', '#']).next().unwrap_or(text);
        if !address.starts_with("https://") && !address.starts_with("http://") {
            return Err(refused());
        }
        let mut upto = 0;
        for (at, part) in address.split('/').enumerate() {
            upto += part.len() + 1;
            // Past the host, the owner and the repository, each of which may
            // be a number too.
            if let Some(number) = part.parse().ok().filter(|_| at >= REPOSITORY_PARTS) {
                let url = address[..upto - 1].to_string();
                return Ok(Self {
                    number,
                    url: Some(url),
                });
            }
        }
        Err(refused())
    }

    /// The pull request typed, as the repository at `root` has it. One of
    /// another repository is refused: read by its number here, it is not at
    /// the address typed. Blocking.
    pub fn find_blocking(
        &self,
        connectors: &'static [&'static dyn Connector],
        root: &Path,
    ) -> Result<PullRef, String> {
        let forge = connectors[connector::serving(connectors, root)?];
        let number = self.number;
        let found = forge.pull_request_at_blocking(root, &number.to_string())?;
        let same =
            |url: &str| (self.url.as_ref()).is_none_or(|typed| typed.eq_ignore_ascii_case(url));
        match found {
            Some(pr) if same(&pr.url) => Ok(pr.named()),
            Some(_) => Err("That pull request is of another repository".into()),
            None if self.url.is_some() => {
                Err(format!("This repository has no pull request #{number}"))
            }
            None => Err(format!("There is no pull request #{number}")),
        }
    }
}

/// Look for the pull request of the session that worked issue `number` of
/// `file` in `folder`: an open one of the repository at `root` itself, from
/// the branch checked out there. It is linked when it is the only one and
/// that branch was cut for the issue ([`cut_for`], `worktrees` being what the
/// issue's project records), and offered otherwise. A merged one never fits:
/// a branch used again would bring the old merge back. Blocking.
pub fn look_up_blocking(
    connectors: &'static [&'static dyn Connector],
    (root, file): (&Path, &Path),
    number: u64,
    folder: &Path,
    worktrees: &[Worktree],
) -> Lookup {
    let look = || -> Result<Lookup, String> {
        let issues = super::load_blocking(file)?;
        // On no branch, or its issue gone: nothing to ask by.
        let (Some(issue), Ok(branch), Ok(forge)) = (
            issues.get(number),
            crate::git::branch::current_branch_blocking(folder),
            connector::serving(connectors, root),
        ) else {
            return Ok(Lookup::None);
        };
        let found = connectors[forge].open_pull_requests_blocking(root, &branch)?;
        Ok(match &found[..] {
            [] => Lookup::None,
            [one] if cut_for(issue, folder, &branch, worktrees) => Lookup::One(one.named()),
            _ => Lookup::Offered(found),
        })
    };
    look().unwrap_or_else(Lookup::Failed)
}

/// Whether `branch`, checked out in `folder`, was cut for `issue`: the record
/// of that worktree says so of that very branch, or, where no issue was
/// recorded, the branch carries the issue's number on its forge.
fn cut_for(issue: &LocalIssue, folder: &Path, branch: &str, worktrees: &[Worktree]) -> bool {
    let kept = worktrees.iter().find(|worktree| worktree.path == folder);
    match kept.and_then(|kept| Some((kept.issue?, &kept.branch))) {
        Some((number, on)) => number == issue.number && on == branch,
        None => prompt::numbered_for(branch, issue),
    }
}

impl Issues {
    /// Issue `number`, open, free and not queued again, while it stands on
    /// the result of `by`.
    fn standing_on(&mut self, number: u64, by: &Holder) -> Option<&mut LocalIssue> {
        (self.find_mut(number).ok()).filter(|issue| {
            issue.open
                && issue.held.is_none()
                && !issue.accepted
                && issue.finished.as_ref().is_some_and(|f| f.by == *by)
        })
    }

    /// See [`super::drive::Change::LinkPull`].
    pub(super) fn link_pull(
        &mut self,
        number: u64,
        by: &Holder,
        pull: PullRef,
        closes: Option<bool>,
        now: u64,
    ) -> Applied {
        let forge_closes = self.forge_closes(number, self.synced_with());
        let Some(issue) = self.standing_on(number, by) else {
            return Applied::Stale(number);
        };
        let Some(finished) = issue.finished.as_mut() else {
            return Applied::Stale(number);
        };
        // A lookup only fills what is missing; a person replaces.
        if closes.is_none() && finished.pull.is_some() {
            return Applied::Stale(number);
        }
        let asks = closes.unwrap_or(false) && !forge_closes;
        if finished.pull.as_ref() == Some(&pull) && finished.close_on_merge == asks {
            return Applied::Already(number);
        }
        let text = format!("Linked pull request #{} {}", pull.number, pull.url);
        finished.pull = Some(pull);
        finished.close_on_merge = asks;
        issue.noted(text, now);
        Applied::Named(number)
    }

    /// See [`super::drive::Change::CloseWhenMerged`].
    pub(super) fn close_when_merged(
        &mut self,
        number: u64,
        (by, pull): (&Holder, &PullRef),
        on: bool,
        now: u64,
    ) -> Applied {
        if on && self.forge_closes(number, self.synced_with()) {
            return Applied::Stale(number);
        }
        let Some(issue) = self.standing_on(number, by) else {
            return Applied::Stale(number);
        };
        let Some(finished) = issue.finished.as_mut() else {
            return Applied::Stale(number);
        };
        if finished.pull.as_ref() != Some(pull) {
            return Applied::Stale(number);
        }
        if finished.close_on_merge == on {
            return Applied::Already(number);
        }
        finished.close_on_merge = on;
        let when = if on { "To close" } else { "To stay open" };
        issue.noted(format!("{when} when #{} merges", pull.number), now);
        Applied::Named(number)
    }

    /// See [`super::drive::Change::Merged`].
    pub(super) fn merged(&mut self, number: u64, by: &Holder, pull: &PullRef, now: u64) -> Applied {
        if self.forge_closes(number, self.synced_with()) {
            return Applied::Stale(number);
        }
        let asked = |issue: &&mut LocalIssue| {
            (issue.finished.as_ref())
                .is_some_and(|f| f.close_on_merge && f.pull.as_ref() == Some(pull))
        };
        match self.standing_on(number, by).filter(asked) {
            Some(issue) => {
                issue.close(format!("Closed: pull request #{} merged", pull.number), now);
                Applied::Named(number)
            }
            None => Applied::Stale(number),
        }
    }
}

#[cfg(test)]
mod tests;
