//! A connector: one outside system a project's work also lives on — a forge,
//! an issue tracker — and the calls the app makes to it.
//!
//! The trait is here and every implementation is a feature crate, the same
//! split the remote bridge keeps: what the app asks is decided in core, and how
//! one system answers is that system's crate. So nothing in core knows which
//! program or which API a connector drives.
//!
//! **Every call is blocking and runs in the project it is about**, because a
//! connector that shells out to a CLI learns the repository from its working
//! directory, and one that speaks HTTP can read it off the same checkout.
//!
//! One flat trait while the only connector is a forge that has both halves —
//! issues and pull requests. A system with only one of them (a tracker with no
//! code) is when the two halves split into capabilities of their own.

use crate::git::remote::NotPushed;
use crate::issues::Snapshot;
use crate::merge::{Merging, Way};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub mod accounts;

/// An issue as a forge holds it, for keeping a local one in step with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteIssue {
    /// What the connector identifies it by.
    pub key: String,
    /// How a person refers to it there: `#123`.
    pub reference: String,
    pub snapshot: Snapshot,
}

/// A pull request as a forge holds it now: where it is, whether it is still
/// open, what commit it is at, and what its status checks say about that commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    pub url: String,
    pub number: u64,
    pub title: String,
    pub state: PrState,
    pub draft: bool,
    /// Its reviewers approved it, as the forge weighs their reviews.
    pub approved: bool,
    /// The commit the pull request is at, as the forge last saw it pushed.
    pub head: String,
    /// The forge says it cannot be merged as it stands: it conflicts with its
    /// base.
    pub conflicting: bool,
    /// Every check reported on `head`, required or not.
    pub checks: Vec<Check>,
}

impl PullRequest {
    /// It as an issue names it.
    pub fn named(&self) -> crate::issues::PullRef {
        crate::issues::PullRef {
            number: self.number,
            url: self.url.clone(),
        }
    }

    /// Whether nothing the forge reports is in the way of merging it: ready,
    /// approved, no conflict, and no check failing or still running.
    pub fn mergeable(&self) -> bool {
        let passed = |check: &Check| check.state == CheckState::Passed;
        self.approved && !self.draft && !self.conflicting && self.checks.iter().all(passed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Open,
    Closed,
    Merged,
}

/// One check a forge ran, or is running, on a pull request's head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub state: CheckState,
    /// Where the forge shows it, which is also how its log is found.
    pub link: Option<String>,
}

/// What a check says. Cancelled, timed out and anything else that did not
/// pass are all `Failed`: none of them is evidence the change works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Pending,
    Passed,
    Failed,
}

/// What a forge lists for a sync. Two lists because they answer different
/// questions: a cut in `open` only means fewer imports, while a cut in
/// `changed` means a change may be missing, and the sync has to ask about
/// each issue instead.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncListing {
    /// The open issues, by anybody — what a sync brings in.
    pub open: Vec<RemoteIssue>,
    /// At least every issue changed since the sync point, whatever its
    /// state; empty when there is no point.
    pub changed: Vec<RemoteIssue>,
}

pub trait Connector: Send + Sync + 'static {
    /// The system's name, as a person knows it: "GitHub".
    fn name(&self) -> &'static str;

    /// Who the connector acts as, as a sentence that reads on its own under
    /// the system's name: "Signed in as …"; or why it cannot act at all, in
    /// words saying what to do.
    fn account_blocking(&self) -> Result<String, String>;

    /// Whether this connector can work the project at `root`, and why not.
    /// Read locally where it can be, since it is asked on every tick for every
    /// project switched on.
    fn serves_blocking(&self, root: &Path) -> Result<(), String>;

    /// The repository's default branch, as the system has it.
    fn default_branch_blocking(&self, root: &Path) -> Result<String, String>;

    /// The pull request opened from `branch`, open or not, if there is one.
    fn pull_request_for_blocking(
        &self,
        root: &Path,
        branch: &str,
    ) -> Result<Option<PullRequest>, String>;

    /// The pull request `at`, its number in the repository of `root` or its
    /// address, or `None` when the forge has none there.
    fn pull_request_at_blocking(
        &self,
        _root: &Path,
        _at: &str,
    ) -> Result<Option<PullRequest>, String> {
        Err(format!(
            "{} reads no pull request by its address.",
            self.name()
        ))
    }

    /// The pull request at `url` as a person is to merge it, or `None` when
    /// the forge has none there.
    fn merging_blocking(&self, _root: &Path, _url: &str) -> Result<Option<Merging>, String> {
        Err(format!("{} merges no pull request.", self.name()))
    }

    /// Merge the pull request at `url`, `way`, while its branch is at the
    /// commit `head`, passing over no rule of its repository.
    fn merge_blocking(
        &self,
        _root: &Path,
        _url: &str,
        _way: Way,
        _head: &str,
    ) -> Result<(), String> {
        Err(format!("{} merges no pull request.", self.name()))
    }

    /// Close the pull request at `url` without merging it, its branch left as
    /// it is.
    fn close_pull_blocking(&self, _root: &Path, _url: &str) -> Result<(), String> {
        Err(format!("{} closes no pull request.", self.name()))
    }

    /// The open pull requests from `branch` of this repository itself, a
    /// fork's on a branch of the same name left out.
    fn open_pull_requests_blocking(
        &self,
        _root: &Path,
        _branch: &str,
    ) -> Result<Vec<PullRequest>, String> {
        Err(format!("{} lists no pull requests.", self.name()))
    }

    /// Whether the pull requests of the project at `root` are another
    /// repository's than its `origin`, as those of a fork may be: a branch
    /// pushed there is then none this connector finds or opens one from.
    fn pulls_elsewhere_blocking(&self, _root: &Path) -> Result<bool, String> {
        Ok(false)
    }

    /// Put `commit` on the forge as `branch`. Plain `git push` to `origin`
    /// unless a connector knows another way in. For `limit` at most, until
    /// `cancel` is set.
    fn push_blocking(
        &self,
        root: &Path,
        commit: &str,
        branch: &str,
        limit: Duration,
        cancel: &AtomicBool,
    ) -> Result<(), NotPushed> {
        crate::git::remote::push_blocking(root, commit, branch, limit, cancel)
    }

    /// Bring `branch` of `origin` to its remote-tracking branch here, until
    /// `cancel` is set. Plain `git fetch` unless a connector knows another
    /// way in.
    fn fetch_blocking(&self, root: &Path, branch: &str, cancel: &AtomicBool) -> Result<(), String> {
        crate::git::remote::fetch_blocking(root, "origin", branch, cancel)
    }

    /// Open a draft pull request from `branch` into the branch `into`, or
    /// into the default one with none.
    fn open_pull_request_blocking(
        &self,
        root: &Path,
        branch: &str,
        into: Option<&str>,
        title: &str,
        body: &str,
    ) -> Result<(), String>;

    /// Take the pull request `at` this number or address out of draft, so its
    /// reviewers are asked.
    fn mark_ready_blocking(&self, root: &Path, at: &str) -> Result<(), String>;

    /// The end of a failed check's log, for an agent repairing it.
    fn check_log_blocking(&self, _root: &Path, check: &Check) -> Result<String, String> {
        Err(format!("{} gives no log for {}.", self.name(), check.name))
    }

    /// What a sync needs to see, at most `limit` in each list; `changed` is
    /// asked for from `since`.
    fn issues_for_sync_blocking(
        &self,
        root: &Path,
        since: Option<u64>,
        limit: usize,
    ) -> Result<SyncListing, String>;

    /// One issue by its key, open or closed, or `None` if the forge no longer
    /// has it.
    fn issue_blocking(&self, root: &Path, key: &str) -> Result<Option<RemoteIssue>, String>;

    /// Open an issue saying what `said` says, labels included.
    fn create_issue_blocking(&self, root: &Path, said: &Snapshot) -> Result<RemoteIssue, String>;

    /// Change issue `key` from saying `from` to saying `to`, touching only what
    /// differs.
    fn update_issue_blocking(
        &self,
        root: &Path,
        key: &str,
        from: &Snapshot,
        to: &Snapshot,
    ) -> Result<(), String>;

    /// The web address of issue `key`, for a person to open or share.
    fn issue_url_blocking(&self, _root: &Path, _key: &str) -> Result<String, String> {
        Err(format!("{} gives no address for an issue.", self.name()))
    }
}

/// The connector in `connectors` called `name`, if there is one.
pub fn named(connectors: &[&'static dyn Connector], name: &str) -> Option<&'static dyn Connector> {
    connectors.iter().copied().find(|c| c.name() == name)
}

/// Where in `connectors` the first one that serves the project at `root` is,
/// or every reason none does.
///
/// A position rather than the connector itself, because what else is known
/// about a connector — what it said about its account — is kept beside the
/// list in the same order, and a name is not an identity two connectors are
/// barred from sharing.
pub fn serving(connectors: &[&'static dyn Connector], root: &Path) -> Result<usize, String> {
    let mut refusals = Vec::new();
    for (at, connector) in connectors.iter().enumerate() {
        match connector.serves_blocking(root) {
            Ok(()) => return Ok(at),
            Err(why) => refusals.push(why),
        }
    }
    Err(if refusals.is_empty() {
        "no connector is built into this onehand".to_string()
    } else {
        refusals.join("; ")
    })
}

/// A connector for tests. Built for this crate's tests, and wherever the
/// `test-support` feature is on, which a test build of the workspace turns
/// on through the crates that take it for their tests.
#[cfg(any(test, feature = "test-support"))]
pub mod fake {
    use super::*;

    /// It serves or refuses as told, answers for its `account`, has the pull
    /// requests in `pulls` by
    /// branch and lists those of `listed`, fetches nothing, finds nothing to
    /// sync, and fails the test if asked anything else.
    pub struct Fake {
        pub name: &'static str,
        pub serves: Result<(), &'static str>,
        pub account: Result<&'static str, &'static str>,
        /// Branch, state and address of each pull request it knows of.
        pub pulls: &'static [(&'static str, PrState, &'static str)],
        /// Its default branch; `None` is a question it was not told to answer.
        pub default_branch: Option<&'static str>,
        /// The branches its list of pull requests holds, of those in
        /// `pulls`, and whether the list was cut; `None` gives no list.
        pub listed: Option<(&'static [&'static str], bool)>,
        /// How many times a pull request was read by branch.
        pub reads: std::sync::atomic::AtomicUsize,
        /// Why every such read fails, when it should.
        pub read_fails: Option<&'static str>,
        /// Its pull requests are drafts, until one is marked ready.
        pub drafts: std::sync::atomic::AtomicBool,
    }

    impl Fake {
        // A const on purpose: each test starts from a fresh copy, so its
        // read counter is its own.
        #[allow(clippy::declare_interior_mutable_const)]
        pub const SERVING: Fake = Fake {
            name: "Forge",
            serves: Ok(()),
            account: Ok("Signed in as t"),
            pulls: &[],
            default_branch: Some("main"),
            listed: None,
            reads: std::sync::atomic::AtomicUsize::new(0),
            read_fails: None,
            drafts: std::sync::atomic::AtomicBool::new(false),
        };

        /// How many pull requests were read by branch so far. Only a
        /// `static` of a test's own counts anything: each use of
        /// [`Fake::SERVING`] is a fresh value with a counter of its own, and
        /// a static two tests share counts both tests' reads.
        pub fn pull_request_reads(&self) -> usize {
            self.reads.load(std::sync::atomic::Ordering::SeqCst)
        }

        fn pull(&self, state: PrState, url: &str) -> PullRequest {
            PullRequest {
                draft: self.drafts.load(std::sync::atomic::Ordering::SeqCst),
                ..pull(state, url)
            }
        }
    }

    /// A pull request at `state` and `url`, numbered by its address where that
    /// ends in a number, else the first.
    pub fn pull(state: PrState, url: &str) -> PullRequest {
        PullRequest {
            title: String::new(),
            url: url.to_string(),
            number: (url.rsplit('/').next())
                .and_then(|n| n.parse().ok())
                .unwrap_or(1),
            state,
            draft: false,
            approved: false,
            head: String::new(),
            conflicting: false,
            checks: Vec::new(),
        }
    }

    impl Connector for Fake {
        fn name(&self) -> &'static str {
            self.name
        }
        fn account_blocking(&self) -> Result<String, String> {
            self.account.map(str::to_string).map_err(str::to_string)
        }
        fn serves_blocking(&self, _: &Path) -> Result<(), String> {
            self.serves.map_err(str::to_string)
        }
        fn default_branch_blocking(&self, _: &Path) -> Result<String, String> {
            Ok(self
                .default_branch
                .unwrap_or_else(|| unreachable!())
                .to_string())
        }
        fn pull_request_for_blocking(
            &self,
            _: &Path,
            branch: &str,
        ) -> Result<Option<PullRequest>, String> {
            self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if let Some(why) = self.read_fails {
                return Err(why.to_string());
            }
            Ok(self
                .pulls
                .iter()
                .find(|(on, _, _)| *on == branch)
                .map(|&(_, state, url)| pull(state, url)))
        }
        fn pull_request_at_blocking(
            &self,
            _: &Path,
            at: &str,
        ) -> Result<Option<PullRequest>, String> {
            self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if let Some(why) = self.read_fails {
                return Err(why.to_string());
            }
            let named = |url: &str| url == at || url.rsplit('/').next() == Some(at);
            let found = self.pulls.iter().find(|(_, _, url)| named(url));
            Ok(found.map(|&(_, state, url)| self.pull(state, url)))
        }
        fn merging_blocking(&self, _: &Path, url: &str) -> Result<Option<Merging>, String> {
            let found = self.pulls.iter().find(|(_, _, at)| *at == url);
            Ok(found.map(|&(from, state, url)| Merging {
                pull: self.pull(state, url),
                from: from.to_string(),
                into: "main".to_string(),
                unapproved: false,
                unsettled: false,
                ways: vec![Way::Squash, Way::Merge],
                queue: false,
            }))
        }
        fn merge_blocking(&self, _: &Path, _: &str, _: Way, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn close_pull_blocking(&self, _: &Path, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn open_pull_requests_blocking(
            &self,
            _: &Path,
            branch: &str,
        ) -> Result<Vec<PullRequest>, String> {
            if let Some(why) = self.read_fails {
                return Err(why.to_string());
            }
            Ok((self.pulls.iter())
                .filter(|(on, state, _)| *on == branch && *state == PrState::Open)
                .map(|&(_, state, url)| pull(state, url))
                .collect())
        }
        fn open_pull_request_blocking(
            &self,
            _: &Path,
            _: &str,
            _: Option<&str>,
            _: &str,
            _: &str,
        ) -> Result<(), String> {
            unreachable!()
        }
        fn mark_ready_blocking(&self, _: &Path, _: &str) -> Result<(), String> {
            self.drafts
                .store(false, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
        /// Nothing on the far side: a sync moves nothing, and lands.
        fn issues_for_sync_blocking(
            &self,
            _: &Path,
            _: Option<u64>,
            _: usize,
        ) -> Result<SyncListing, String> {
            Ok(SyncListing::default())
        }
        fn issue_blocking(&self, _: &Path, _: &str) -> Result<Option<RemoteIssue>, String> {
            unreachable!()
        }
        fn create_issue_blocking(&self, _: &Path, _: &Snapshot) -> Result<RemoteIssue, String> {
            unreachable!()
        }
        fn update_issue_blocking(
            &self,
            _: &Path,
            _: &str,
            _: &Snapshot,
            _: &Snapshot,
        ) -> Result<(), String> {
            unreachable!()
        }
    }
}

/// A forge kept in memory, for tests that have to watch a sync or a run move
/// things on the far side.
#[cfg(test)]
pub(crate) mod memory {
    use super::*;
    use std::sync::Mutex;

    /// A forge kept in memory, counting what was asked of it.
    #[derive(Default)]
    pub(crate) struct Forge {
        pub(crate) issues: Mutex<Vec<RemoteIssue>>,
        pub(crate) updates: Mutex<usize>,
        pub(crate) refuse_updates: bool,
        /// Keys left out of the changed list, as a real forge leaves out an
        /// issue nothing touched since the sync point.
        pub(crate) unchanged: Mutex<Vec<String>>,
        /// How many times one issue was asked about by itself.
        pub(crate) lookups: Mutex<usize>,
    }

    impl Forge {
        pub(crate) fn with(issues: Vec<(u64, Snapshot)>) -> Self {
            Self {
                issues: Mutex::new(
                    issues
                        .into_iter()
                        .map(|(n, snapshot)| RemoteIssue {
                            key: n.to_string(),
                            reference: format!("#{n}"),
                            snapshot,
                        })
                        .collect(),
                ),
                ..Self::default()
            }
        }
        pub(crate) fn said(&self, key: &str) -> Snapshot {
            let issues = self.issues.lock().unwrap();
            issues
                .iter()
                .find(|r| r.key == key)
                .unwrap()
                .snapshot
                .clone()
        }
        pub(crate) fn set(&self, key: &str, said: Snapshot) {
            let mut issues = self.issues.lock().unwrap();
            issues.iter_mut().find(|r| r.key == key).unwrap().snapshot = said;
        }
    }

    impl Connector for Forge {
        fn name(&self) -> &'static str {
            "Forge"
        }
        fn account_blocking(&self) -> Result<String, String> {
            unreachable!()
        }
        fn serves_blocking(&self, _: &Path) -> Result<(), String> {
            unreachable!()
        }
        fn default_branch_blocking(&self, _: &Path) -> Result<String, String> {
            unreachable!()
        }
        fn pull_request_for_blocking(
            &self,
            _: &Path,
            _: &str,
        ) -> Result<Option<PullRequest>, String> {
            unreachable!()
        }
        fn open_pull_request_blocking(
            &self,
            _: &Path,
            _: &str,
            _: Option<&str>,
            _: &str,
            _: &str,
        ) -> Result<(), String> {
            unreachable!()
        }
        fn mark_ready_blocking(&self, _: &Path, _: &str) -> Result<(), String> {
            unreachable!()
        }
        /// Everything it holds as changed once `since` is given — more than a
        /// real forge would list, which is allowed: what it has to list is at
        /// least what changed.
        fn issues_for_sync_blocking(
            &self,
            _: &Path,
            since: Option<u64>,
            limit: usize,
        ) -> Result<SyncListing, String> {
            let issues = self.issues.lock().unwrap();
            let open = issues.iter().filter(|r| r.snapshot.open);
            let unchanged = self.unchanged.lock().unwrap();
            let changed = issues
                .iter()
                .filter(|r| since.is_some() && !unchanged.contains(&r.key));
            Ok(SyncListing {
                open: open.take(limit).cloned().collect(),
                changed: changed.take(limit).cloned().collect(),
            })
        }
        fn issue_blocking(&self, _: &Path, key: &str) -> Result<Option<RemoteIssue>, String> {
            *self.lookups.lock().unwrap() += 1;
            let issues = self.issues.lock().unwrap();
            Ok(issues.iter().find(|r| r.key == key).cloned())
        }
        fn create_issue_blocking(&self, _: &Path, said: &Snapshot) -> Result<RemoteIssue, String> {
            let mut issues = self.issues.lock().unwrap();
            let n = 100 + issues.len() as u64;
            let made = RemoteIssue {
                key: n.to_string(),
                reference: format!("#{n}"),
                snapshot: said.clone(),
            };
            issues.push(made.clone());
            Ok(made)
        }
        fn update_issue_blocking(
            &self,
            _: &Path,
            key: &str,
            _: &Snapshot,
            to: &Snapshot,
        ) -> Result<(), String> {
            if self.refuse_updates {
                return Err("offline".to_string());
            }
            *self.updates.lock().unwrap() += 1;
            let mut issues = self.issues.lock().unwrap();
            issues.iter_mut().find(|r| r.key == key).unwrap().snapshot = to.clone();
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Fake;
    use super::*;

    static REFUSES: Fake = Fake {
        name: "Elsewhere",
        serves: Err("its remote is on elsewhere.org"),
        ..Fake::SERVING
    };
    static ALSO_REFUSES: Fake = Fake {
        name: "Tracker",
        serves: Err("no board is set"),
        ..Fake::SERVING
    };
    static SERVES: Fake = Fake::SERVING;

    #[test]
    fn the_first_connector_that_serves_is_the_one_a_project_gets() {
        let root = std::env::temp_dir();
        assert_eq!(serving(&[&REFUSES, &SERVES, &SERVES], &root), Ok(1));
        assert_eq!(serving(&[&SERVES, &REFUSES], &root), Ok(0));
    }

    #[test]
    fn a_project_nobody_serves_hears_every_reason() {
        let root = std::env::temp_dir();
        assert_eq!(
            serving(&[&REFUSES], &root),
            Err("its remote is on elsewhere.org".to_string()),
            "one connector's refusal is said as it is"
        );
        assert_eq!(
            serving(&[&REFUSES, &ALSO_REFUSES], &root),
            Err("its remote is on elsewhere.org; no board is set".to_string())
        );
        assert!(serving(&[], &root).is_err());
    }
}
