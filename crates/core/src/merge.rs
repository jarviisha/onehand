//! A pull request merged by a person: what the forge says of it now, and what
//! came of merging it.
//!
//! **Exactly what was shown is merged**: the commit read with the form is
//! named to the forge, which refuses once the branch moved on. No rule of the
//! repository is passed over; what the forge asks for and does not have is
//! said, and it is the forge that refuses.
//!
//! **One without an answer proves nothing**, so the pull request is read again
//! before anything is said.
//!
//! What happens next is [`drive::MergeDrive`]'s. What a merge means for an
//! issue is the pull requests' own drive's, told to read it again.

use crate::connector::{self, CheckState, Connector, PrState, PullRequest};
use crate::cut::Noun;
use std::path::Path;
use std::time::Duration;

pub mod drive;

/// A way a forge merges a pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Squash,
    Merge,
    Rebase,
}

impl Way {
    pub fn label(self) -> &'static str {
        match self {
            Self::Squash => "Squash",
            Self::Merge => "Merge commit",
            Self::Rebase => "Rebase",
        }
    }
}

/// A pull request as a person is to merge it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merging {
    pub pull: PullRequest,
    /// The branch it is from, and the one it goes into.
    pub from: String,
    pub into: String,
    /// The repository asks for a review that has not approved it.
    pub unapproved: bool,
    /// The ways the repository allows, the person's own there first.
    pub ways: Vec<Way>,
}

impl Merging {
    /// It by its number and title.
    pub fn named(&self) -> String {
        format!("#{} {}", self.pull.number, self.pull.title)
    }

    /// Why it cannot be merged at all as it stands.
    pub fn refuses(&self) -> Option<&'static str> {
        match self.pull.state {
            PrState::Merged => return Some("It is merged already"),
            PrState::Closed => return Some("It was closed"),
            PrState::Open => {}
        }
        if self.pull.draft {
            return Some("It is a draft: mark it ready on the forge first");
        }
        if self.pull.conflicting {
            return Some("It conflicts with the branch it goes into");
        }
        (self.ways.is_empty()).then_some("Its repository allows no way to merge it")
    }

    /// What a person should know before merging it, the forge's rules
    /// deciding: checks that did not pass, and a review it lacks.
    pub fn warns(&self) -> Option<String> {
        const FAILED: Noun = Noun::new("check failed", "checks failed");
        const RUNNING: Noun = Noun::new("check still runs", "checks still run");
        let of = |state| {
            let checks = self.pull.checks.iter();
            checks.filter(|check| check.state == state).count()
        };
        let said = |n: usize, noun: Noun| (n > 0).then(|| noun.counted(n));
        let lacks = [
            said(of(CheckState::Failed), FAILED),
            said(of(CheckState::Pending), RUNNING),
            (self.unapproved).then(|| "not approved".to_string()),
        ];
        let lacks: Vec<String> = lacks.into_iter().flatten().collect();
        (!lacks.is_empty()).then(|| lacks.join(", "))
    }
}

/// How many times one taken is looked at again, and how long between.
const LOOKS: usize = 2;
const LOOK_EVERY: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 1500 });

/// What came of merging one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Came {
    Merged,
    /// The forge took it, and does not show it merged yet: it waits for its
    /// turn there, or for the forge to catch up.
    Taken,
    /// Its branch moved on since it was shown.
    Moved,
    /// It is not known to be merged, and why.
    Failed(String),
}

fn forge(
    root: &Path,
    connectors: &[&'static dyn Connector],
) -> Result<&'static dyn Connector, String> {
    Ok(connectors[connector::serving(connectors, root)?])
}

/// The pull request at `url`, of the project at `root`, as it stands now.
/// Blocking, on the network.
pub fn read_blocking(
    root: &Path,
    url: &str,
    connectors: &[&'static dyn Connector],
) -> Result<Merging, String> {
    forge(root, connectors)?
        .merging_blocking(root, url)?
        .ok_or_else(|| "The forge has no such pull request any more".to_string())
}

/// Merge what is `shown`, `way`. Blocking, on the network.
pub fn merge_blocking(
    root: &Path,
    shown: &Merging,
    way: Way,
    connectors: &[&'static dyn Connector],
) -> Came {
    let forge = match forge(root, connectors) {
        Ok(forge) => forge,
        Err(why) => return Came::Failed(why),
    };
    let pull = &shown.pull;
    let asked = forge.merge_blocking(root, &pull.url, way, &pull.head);
    let read = || forge.pull_request_at_blocking(root, &pull.url);
    let mut now = read();
    // A forge can be behind its own answer for a moment.
    for _ in 0..LOOKS {
        match (&asked, &now) {
            (Ok(()), Ok(Some(pull))) if pull.state == PrState::Open => {}
            (Ok(()) | Err(_), _) => break,
        }
        std::thread::sleep(LOOK_EVERY);
        now = read();
    }
    match (asked, now) {
        (_, Ok(Some(now))) if now.state == PrState::Merged => Came::Merged,
        (Ok(()), Ok(Some(now))) if now.state == PrState::Open => Came::Taken,
        (Ok(()), Ok(_)) => {
            Came::Failed("The forge took it, and does not show it merged".to_string())
        }
        (Ok(()), Err(_)) => Came::Failed(
            "The forge took it, and could not be read since: it may be merged".to_string(),
        ),
        (Err(_), Ok(Some(now))) if now.head != pull.head => Came::Moved,
        (Err(why), Ok(_)) => Came::Failed(why),
        (Err(why), Err(_)) => Came::Failed(format!(
            "{why}. The forge could not be read since, so it may be merged"
        )),
    }
}

#[cfg(test)]
mod tests;
