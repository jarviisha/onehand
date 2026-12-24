//! Where a checkout stood as a session began, and whether what was committed
//! since was committed there.
//!
//! **Kept, or read back.** A session keeps the commit as it is sent its first
//! prompt. One that did not (it is older than that, or its agent was faster)
//! is placed by git's own log of `HEAD`, whose clock counts whole seconds.
//!
//! **A commit is the session's checkout's own when that log says it was made
//! there**, not that `HEAD` only came to it: a pull, a merge or a switch of
//! branch brings in work of others, which is no part of what changed since.
//! Who made it is not known, only where and when.

use super::compare::steady;
use super::run::{git_message, read_blocking, LOCAL_LIMIT};
use crate::process::output_within;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

/// Where a checkout stood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stood {
    /// The commit checked out; none before the first one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
    /// The checkout's own git directory, which tells it from another of the
    /// same repository. Text, since a path that is none would keep the whole
    /// of what it is saved with from being written.
    git_dir: String,
}

/// A session's first prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    /// When it was sent, in seconds since the epoch.
    pub at: u64,
    /// Where the checkout stood then, where that was read in time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stood: Option<Stood>,
}

/// Whether a session began, and what is known of when.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Began {
    /// It was sent nothing yet.
    #[default]
    NotYet,
    /// It was, and nobody kept when.
    Unknown,
    /// Its agent works on a host, in a copy of its own.
    OnHost,
    At(Start),
}

/// Where the checkout holding `dir` stands; none outside a repository, or
/// where git does not say. Blocking.
pub fn stood_blocking(dir: &Path) -> Option<Stood> {
    let git_dir = git_dir_blocking(dir).ok()?;
    let mut asked = steady(dir);
    asked.args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]);
    let out = output_within(&mut asked, LOCAL_LIMIT).ok()?;
    let commit = match out.status.code() {
        Some(0) => Some(String::from_utf8_lossy(&out.stdout).trim().to_string()),
        // Quiet about a branch with no commit.
        Some(1) => None,
        Some(_) | None => return None,
    };
    Some(Stood { commit, git_dir })
}

fn git_dir_blocking(dir: &Path) -> Result<String, String> {
    read_blocking(dir, &["rev-parse", "--absolute-git-dir"])
}

/// What to compare a checkout from to see what changed since a session
/// began, or why nothing is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Since {
    /// This commit, or, none made yet then, nothing.
    From(Option<String>),
    /// The session began in another checkout.
    OtherCheckout,
    /// What is checked out does not build on the commit it began from.
    Gone,
    /// Some of what was committed since was not committed here.
    Elsewhere,
    /// git's log does not go back to it.
    NoLog,
}

/// One entry of git's log of `HEAD`.
#[derive(Debug)]
struct Move {
    to: String,
    at: u64,
    /// The commit moved to was made by the move.
    made: bool,
    /// Nothing was committed before it.
    first: bool,
}

/// What the checkout at `top`, now on `head`, is compared from since `start`.
/// Blocking.
pub(crate) fn since_blocking(
    top: &Path,
    start: &Start,
    head: Option<&str>,
) -> Result<Since, String> {
    if let Some(stood) = &start.stood {
        if stood.git_dir != git_dir_blocking(top)? {
            return Ok(Since::OtherCheckout);
        }
        if stood.commit.as_deref() == head {
            return Ok(Since::From(stood.commit.clone()));
        }
    }
    let Some(head) = head else {
        // A branch with no commit builds on nothing; a log says there was a
        // commit once.
        let some = match &start.stood {
            Some(stood) => stood.commit.is_some(),
            None => logged_blocking(top)?,
        };
        return Ok(match some {
            true => Since::Gone,
            false => Since::From(None),
        });
    };
    // Newest first.
    let moves = moves_blocking(top)?;
    let Some(oldest) = moves.last() else {
        return Ok(Since::NoLog);
    };
    let later = || moves.iter().filter(|to| to.at >= start.at).collect();
    // What it is compared from, the moves since, and whether the log goes
    // back to it.
    let (from, since, whole): (_, Vec<&Move>, _) = match &start.stood {
        // By its place where it is there: a commit can be given any date.
        Some(Stood {
            commit: Some(commit),
            ..
        }) => {
            let then = |to: &Move| to.to == *commit && to.at <= start.at;
            let then = moves.iter().position(then);
            let since = then.map_or_else(later, |then| moves[..then].iter().collect());
            (Some(commit.clone()), since, then.is_some())
        }
        Some(Stood { commit: None, .. }) => (None, later(), oldest.first),
        None => match moves.iter().position(|to| to.at <= start.at) {
            Some(then) => {
                let since = moves[..then].iter().collect();
                (Some(moves[then].to.clone()), since, true)
            }
            None if oldest.first => (None, moves.iter().collect(), true),
            None => return Ok(Since::NoLog),
        },
    };
    if let Some(from) = &from {
        if from == head {
            return Ok(Since::From(Some(from.clone())));
        }
        if !under_blocking(top, from, head)? {
            return Ok(Since::Gone);
        }
    }
    let made: HashSet<&str> = since
        .iter()
        .filter(|to| to.made)
        .map(|to| to.to.as_str())
        .collect();
    let range = match &from {
        Some(from) => format!("{from}..{head}"),
        None => head.to_string(),
    };
    // One more than were made here cannot all have been, however many a
    // branch switched to holds.
    let most = format!("--max-count={}", made.len() + 1);
    let commits = printed(top, &["rev-list", &most, &range, "--"])?;
    let ours = commits.lines().all(|commit| made.contains(commit));
    Ok(match (ours, whole) {
        (true, _) => Since::From(from),
        (false, true) => Since::Elsewhere,
        (false, false) => Since::NoLog,
    })
}

/// What a look at `top` printed.
fn printed(top: &Path, args: &[&str]) -> Result<String, String> {
    let out =
        output_within(steady(top).args(args), LOCAL_LIMIT).map_err(|err| format!("git {err}"))?;
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        false => Err(git_message(&out.stderr)),
    }
}

/// Whether `head` builds on `commit`, which may be gone altogether.
fn under_blocking(top: &Path, commit: &str, head: &str) -> Result<bool, String> {
    let mut asked = steady(top);
    asked.args(["merge-base", "--is-ancestor", commit, head]);
    let out = output_within(&mut asked, LOCAL_LIMIT).map_err(|err| format!("git {err}"))?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        Some(_) | None => {
            let kept = printed(top, &["cat-file", "-e", &format!("{commit}^{{commit}}")]);
            match kept {
                Ok(_) => Err(git_message(&out.stderr)),
                Err(_) => Ok(false),
            }
        }
    }
}

/// Whether git keeps a log of the checkout's `HEAD`.
fn logged_blocking(top: &Path) -> Result<bool, String> {
    let mut asked = steady(top);
    asked.args(["reflog", "exists", "HEAD"]);
    let out = output_within(&mut asked, LOCAL_LIMIT).map_err(|err| format!("git {err}"))?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        Some(_) | None => Err(git_message(&out.stderr)),
    }
}

/// git's log of the checkout's `HEAD`, newest first; empty where none is
/// kept.
fn moves_blocking(top: &Path) -> Result<Vec<Move>, String> {
    // Asked for one that is not kept, git reads the branch's in its place
    // and says nothing of it, commits made in other checkouts among it.
    if !logged_blocking(top)? {
        return Ok(Vec::new());
    }
    let said = printed(
        top,
        &[
            "log",
            "--walk-reflogs",
            "--no-show-signature",
            "--date=unix",
            "--format=%H%x09%gd%x09%gs",
            "HEAD",
            "--",
        ],
    )?;
    Ok(said.lines().filter_map(entry).collect())
}

fn entry(line: &str) -> Option<Move> {
    let mut parts = line.splitn(3, '\t');
    let (to, when, what) = (parts.next()?, parts.next()?, parts.next()?);
    let at = when.split_once("@{")?.1.strip_suffix('}')?.parse().ok()?;
    Some(Move {
        to: to.to_string(),
        at,
        made: makes(what),
        first: what.starts_with("commit (initial)"),
    })
}

/// Whether a move git logged as `what` made the commit it went to.
fn makes(what: &str) -> bool {
    /// The steps of a rebase that commit, however it was started.
    const STEPS: [&str; 7] = [
        "(pick)",
        "(reword)",
        "(edit)",
        "(squash)",
        "(fixup)",
        "(continue)",
        "(merge)",
    ];
    let (act, rest) = what.split_once(':').unwrap_or((what, ""));
    let rest = rest.trim_start();
    act == "commit"
        || act.starts_with("commit (")
        // One picked onto its own parent is gone to, as it is.
        || (matches!(act, "cherry-pick" | "revert" | "am") && rest != "fast-forward")
        // The other side's commits are looked up by themselves.
        || rest.starts_with("Merge made by")
        || rest.starts_with("In-index merge")
        || STEPS.into_iter().any(|step| act.ends_with(step))
}

#[cfg(test)]
mod tests;
