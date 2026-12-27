//! A branch put on `origin` by a person: what would go, and what came of
//! sending it.
//!
//! **Exactly what was shown goes.** The newest commit is read with the list a
//! person confirms, and that commit is sent, never the branch: one an agent
//! adds meanwhile stays behind and is counted in the answer. Nothing of the
//! checkout is needed, so agents go on working in it.
//!
//! **Never by force.** A branch on `origin` holding commits this one lacks is
//! refused, history rewritten here after a push among it.
//!
//! What happens next is [`drive::PushDrive`]'s.

use crate::base::{self, Base, StartFrom, ORIGIN};
use crate::connector::Connector;
use crate::cut::Noun;
use crate::git::remote::{self, NotPushed, PUSH_LIMIT};
use crate::git::run::{read_blocking, without_sign_in};
use crate::git::{branch, status};
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub mod drive;

/// How many commits are listed; the count is of all of them.
pub const COMMITS_SHOWN: usize = 50;

const COMMITS: Noun = Noun::new("commit", "commits");

/// A commit that would go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Goes {
    pub short: String,
    pub subject: String,
}

/// What a push of the branch checked out would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub branch: String,
    /// The address of `origin`, any sign-in in it left out.
    pub address: String,
    /// The commit that is sent.
    commit: String,
    /// The commits that go, the newest first, [`COMMITS_SHOWN`] at most.
    pub commits: Vec<Goes>,
    pub count: usize,
    /// `origin` has no such branch yet.
    pub new: bool,
    /// How many commits the branch on `origin` has that this one lacks.
    behind: usize,
    /// How many files are not committed, and stay.
    uncommitted: usize,
    /// It is the branch the project's work goes into.
    pub base: bool,
}

impl Plan {
    /// What goes, in words.
    pub fn said(&self) -> String {
        match (self.new, self.count) {
            (true, 0) => "New branch on origin, with no commit of its own yet".to_string(),
            (true, n) => format!("New branch on origin · {}", COMMITS.counted(n)),
            (false, 0) => "Nothing to push".to_string(),
            (false, n) => COMMITS.counted(n),
        }
    }

    /// Why it cannot be sent.
    pub fn refuses(&self) -> Option<String> {
        if self.behind > 0 {
            return Some(format!(
                "origin/{} has {} this branch does not, and onehand never forces a push",
                self.branch,
                COMMITS.counted(self.behind)
            ));
        }
        (!self.new && self.count == 0)
            .then(|| format!("Every commit of {} is on origin already", self.branch))
    }

    /// Whether what refuses it is commits on `origin` rather than nothing
    /// being left to send.
    pub fn is_behind(&self) -> bool {
        self.behind > 0
    }

    /// What stays here, in words.
    pub fn stays(&self) -> Option<String> {
        match self.uncommitted {
            0 => None,
            1 => Some("1 file is not committed and stays here".to_string()),
            n => Some(format!("{n} files are not committed and stay here")),
        }
    }
}

/// What came of a push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    /// It is on `origin`; `newer` commits were made here meanwhile.
    Landed { newer: usize },
    /// The branch on `origin` moved on since it was read.
    Behind,
    /// It is not there, and why.
    Failed(String),
    /// Nobody could tell, and why.
    Unsure(String),
}

/// What a push of the branch checked out at `folder` would do, asked of
/// `origin` as it is now; `base` is where the project's new work starts.
/// Blocking, on the network, until `cancel` is set.
pub fn read_plan_blocking(
    folder: &Path,
    base: &StartFrom,
    connectors: &[&'static dyn Connector],
    cancel: &AtomicBool,
) -> Result<Plan, String> {
    let address = remote::origin_url_blocking(folder)?
        .ok_or("This repository has no remote named origin to push to")?;
    let branch = branch::current_branch_blocking(folder)
        .map_err(|_| "No branch is checked out here".to_string())?;
    let (commit, _, _) = branch::commit_blocking(folder, &format!("refs/heads/{branch}"))
        .map_err(|_| format!("{branch} has no commit to push yet"))?;
    let there = format!("refs/remotes/{ORIGIN}/{branch}");
    let new = match base::fetch_blocking((ORIGIN, &branch), folder, connectors, cancel) {
        Ok(()) => false,
        Err(why) if remote::is_gone(&why) => true,
        Err(why) => return Err(why),
    };
    // Of a new branch, what no other branch of a remote has: a copy kept of
    // one deleted there says nothing.
    let own = format!("--exclude={ORIGIN}/{branch}");
    let range: Vec<&str> = match new {
        true => vec![&commit, "--not", &own, "--remotes"],
        false => vec![&commit, "--not", &there],
    };
    let most = format!("--max-count={COMMITS_SHOWN}");
    let log = ["log", "--no-show-signature", "--format=%h%x09%s", &most];
    let commits = read_blocking(folder, &[&log[..], &range, &["--"]].concat())?;
    let into = match base {
        StartFrom::Branch(base) => Some(base.clone()),
        StartFrom::Default => (remote::default_branch_blocking(folder, cancel).ok())
            .flatten()
            .map(Base::origin),
        // Picked for one piece of new work, never a project's own.
        StartFrom::Current | StartFrom::Kept(_) => None,
    };
    Ok(Plan {
        address: without_sign_in(&address),
        commits: commits
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(short, subject)| Goes {
                short: short.to_string(),
                subject: subject.to_string(),
            })
            .collect(),
        count: count(folder, &range)?,
        new,
        behind: match new {
            true => 0,
            false => count(folder, &[&there, "--not", &commit])?,
        },
        uncommitted: status::uncommitted_blocking(folder)?.len(),
        base: into.is_some_and(|into| {
            into.branch == branch && into.remote.is_none_or(|remote| remote == ORIGIN)
        }),
        branch,
        commit,
    })
}

/// How many commits `range` holds.
fn count(folder: &Path, range: &[&str]) -> Result<usize, String> {
    let said = read_blocking(folder, &[&["rev-list", "--count"], range, &["--"]].concat())?;
    (said.parse()).map_err(|err| format!("git printed an unreadable count: {err}"))
}

/// Send what `plan` shows, from the repository `folder` is in. Blocking, on
/// the network, until `cancel` is set.
///
/// **One cut off proves nothing of `origin`**, which is read again to say
/// whether it landed.
pub fn send_blocking(
    folder: &Path,
    plan: &Plan,
    connectors: &[&'static dyn Connector],
    cancel: &AtomicBool,
) -> Sent {
    let (commit, branch) = (plan.commit.as_str(), plan.branch.as_str());
    let pushed = match base::forge_for(ORIGIN, folder, connectors) {
        Some(forge) => forge.push_blocking(folder, commit, branch, PUSH_LIMIT, cancel),
        None => remote::push_blocking(folder, commit, branch, PUSH_LIMIT, cancel),
    };
    let landed = || Sent::Landed {
        newer: count(folder, &[&format!("refs/heads/{branch}"), "--not", commit]).unwrap_or(0),
    };
    let why = match pushed {
        Ok(()) => return landed(),
        Err(NotPushed::Behind(_)) => return Sent::Behind,
        Err(NotPushed::TurnedDown(why) | NotPushed::Unsent(why)) => return Sent::Failed(why),
        Err(NotPushed::CalledOff) => "It was stopped".to_string(),
        Err(NotPushed::OutOfTime(why)) => why,
    };
    // Called off is the push, not this look.
    let never = AtomicBool::new(false);
    let there = format!("refs/remotes/{ORIGIN}/{branch}");
    let missing = match base::fetch_blocking((ORIGIN, branch), folder, connectors, &never) {
        Ok(()) => count(folder, &[commit, "--not", &there]),
        Err(gone) if remote::is_gone(&gone) => Ok(1),
        Err(why) => Err(why),
    };
    match missing {
        Ok(0) => landed(),
        Ok(_) => Sent::Failed(format!("{why}, and nothing was sent")),
        Err(_) => Sent::Unsure(format!(
            "{why}, and origin could not be read since: it may have been sent"
        )),
    }
}

#[cfg(test)]
mod tests;
