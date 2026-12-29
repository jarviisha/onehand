//! A pull request merged by a person, marked ready for it, or closed without:
//! what the forge says of it now, and what came of it.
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
    /// The forge has not worked out yet whether it conflicts.
    pub unsettled: bool,
    /// The ways the repository allows, the person's own there first.
    pub ways: Vec<Way>,
    /// The branch it goes into takes them through a queue of the forge's,
    /// which merges its own way.
    pub queue: bool,
}

impl Merging {
    /// It by its number and title.
    pub fn named(&self) -> String {
        format!("#{} {}", self.pull.number, self.pull.title)
    }

    /// It is a draft, to be marked ready before it is merged.
    pub fn draft(&self) -> bool {
        self.pull.state == PrState::Open && self.pull.draft
    }

    /// Why it cannot be merged at all as it stands.
    pub fn refuses(&self) -> Option<&'static str> {
        match self.pull.state {
            PrState::Merged => return Some("It is merged already"),
            PrState::Closed => return Some("It was closed"),
            PrState::Open => {}
        }
        if self.draft() {
            return Some("It is a draft");
        }
        if self.pull.conflicting {
            return Some("It conflicts with the branch it goes into");
        }
        // Handed over short of its rules, the forge would have it merge by
        // itself later, at whatever commit it is at by then.
        if self.queue && self.lacks().is_some() {
            return Some(
                "Its merge queue takes it once its status checks passed and it is approved",
            );
        }
        (self.ways.is_empty() && !self.queue).then_some("Its repository allows no way to merge it")
    }

    /// It in a line: its number, and what the forge has for it.
    pub fn said(&self) -> String {
        let checks = &self.pull.checks;
        let passed = checks.iter().all(|check| check.state == CheckState::Passed);
        let has = [
            (!checks.is_empty() && passed).then_some("status checks passed"),
            self.pull.approved.then_some("approved"),
        ];
        let number = format!("#{}", self.pull.number);
        let has = has.into_iter().flatten().map(str::to_string);
        std::iter::once(number)
            .chain(has)
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// What a person should know before they press: what it lacks, and what
    /// pressing does about it.
    pub fn warns(&self) -> Option<String> {
        if self.draft() {
            let so_far = std::iter::once("It is a draft".to_string()).chain(self.lacks());
            let so_far = so_far.collect::<Vec<_>>().join(", ");
            return Some(format!("{so_far}: marking it ready asks its reviewers"));
        }
        let lacks = self.lacks().filter(|_| self.refuses().is_none())?;
        Some(format!("{lacks}: the forge decides whether it takes it"))
    }

    /// How it is merged where there is nothing to pick.
    pub fn only_way(&self) -> Option<String> {
        match &self.ways[..] {
            _ if self.queue => Some("Merged by its repository's merge queue".to_string()),
            [way] => Some(format!(
                "{}, the one way its repository allows",
                way.label()
            )),
            _ => None,
        }
    }

    /// What it lacks that a person should know of: status checks that did not
    /// pass, a review, and what the forge does not know yet. A draft's conflict
    /// is one of these, as it does not stop it being marked ready.
    pub fn lacks(&self) -> Option<String> {
        const FAILED: Noun = Noun::new("status check failed", "status checks failed");
        const RUNNING: Noun = Noun::new("status check still runs", "status checks still run");
        let of = |state| {
            let checks = self.pull.checks.iter();
            checks.filter(|check| check.state == state).count()
        };
        let said = |n: usize, noun: Noun| (n > 0).then(|| noun.counted(n));
        let lacks = [
            said(of(CheckState::Failed), FAILED),
            said(of(CheckState::Pending), RUNNING),
            (self.draft() && self.pull.conflicting)
                .then(|| "in conflict with the branch it goes into".to_string()),
            (self.unapproved).then(|| "not approved".to_string()),
            (self.unsettled).then(|| "not known yet whether it conflicts".to_string()),
        ];
        let lacks: Vec<String> = lacks.into_iter().flatten().collect();
        (!lacks.is_empty()).then(|| lacks.join(", "))
    }
}

/// How many times one the forge is behind on is looked at again, and how long
/// between.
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
    let forge = forge(root, connectors)?;
    let read = || {
        forge
            .merging_blocking(root, url)?
            .ok_or_else(|| "The forge has no such pull request any more".to_string())
    };
    let mut found = read()?;
    // Asked about a conflict, a forge works it out and answers the next time.
    for _ in 0..LOOKS {
        if !found.unsettled {
            break;
        }
        std::thread::sleep(LOOK_EVERY);
        found = read()?;
    }
    Ok(found)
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
    let now = settled(&asked, read, |pull| pull.state == PrState::Open);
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

/// Take the pull request at `url`, of the project at `root`, out of draft. What
/// it is afterwards decides. Blocking, on the network.
pub fn ready_blocking(
    root: &Path,
    url: &str,
    connectors: &[&'static dyn Connector],
) -> Result<(), String> {
    let forge = forge(root, connectors)?;
    let asked = forge.mark_ready_blocking(root, url);
    let read = || forge.pull_request_at_blocking(root, url);
    match (settled(&asked, read, |pull| pull.draft), asked) {
        (Ok(Some(now)), _) if !now.draft => Ok(()),
        (_, Err(why)) => Err(why),
        (Ok(_), Ok(())) => Err("The forge took it, and does not show it ready yet".to_string()),
        (Err(_), Ok(())) => {
            Err("The forge took it, and could not be read since: it may be ready".to_string())
        }
    }
}

/// Close the pull request at `url`, of the project at `root`, without merging
/// it. What it is afterwards decides, so one that was merged or closed
/// meanwhile is said as it is. Blocking, on the network.
pub fn close_blocking(
    root: &Path,
    url: &str,
    connectors: &[&'static dyn Connector],
) -> Result<(), String> {
    let forge = forge(root, connectors)?;
    let asked = forge.close_pull_blocking(root, url);
    let read = || forge.pull_request_at_blocking(root, url);
    let now = settled(&asked, read, |pull| pull.state == PrState::Open);
    match (asked, now) {
        (_, Ok(Some(now))) if now.state == PrState::Closed => Ok(()),
        (_, Ok(Some(now))) if now.state == PrState::Merged => {
            Err("It was merged meanwhile".to_string())
        }
        (Ok(()), Ok(_)) => Err("The forge took it, and does not show it closed yet".to_string()),
        (Ok(()), Err(_)) => {
            Err("The forge took it, and could not be read since: it may be closed".to_string())
        }
        (Err(why), Ok(_)) => Err(why),
        (Err(why), Err(_)) => Err(format!(
            "{why}. The forge could not be read since, so it may be closed"
        )),
    }
}

/// The pull request as `read` finds it after what was `asked` of the forge,
/// looked at again while one it took is `behind` still: a forge can be behind its
/// own answer for a moment.
fn settled(
    asked: &Result<(), String>,
    read: impl Fn() -> Result<Option<PullRequest>, String>,
    behind: impl Fn(&PullRequest) -> bool,
) -> Result<Option<PullRequest>, String> {
    let mut now = read();
    for _ in 0..LOOKS {
        match (asked, &now) {
            (Ok(()), Ok(Some(pull))) if behind(pull) => {}
            (Ok(()) | Err(_), _) => break,
        }
        std::thread::sleep(LOOK_EVERY);
        now = read();
    }
    now
}

#[cfg(test)]
mod tests;
