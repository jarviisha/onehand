use super::*;
use crate::connector::fake::pull;
use crate::connector::{Check, RemoteIssue, SyncListing};
use crate::issues::Snapshot;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Mutex;

const URL: &str = "https://forge.test/o/r/pull/7";

pub(super) fn merging() -> Merging {
    Merging {
        pull: PullRequest {
            title: "Fix login".into(),
            head: "c".into(),
            ..pull(PrState::Open, URL)
        },
        from: "fix/login".into(),
        into: "main".into(),
        unapproved: false,
        unsettled: false,
        ways: vec![Way::Squash, Way::Rebase],
        queue: false,
    }
}

/// A forge that answers a merge with `says`, and reads `then` after it.
struct Forge {
    says: Result<(), String>,
    then: Result<Option<PullRequest>, String>,
    asked: Mutex<Vec<(String, Way, String)>>,
    /// How many reads after an act still show it a draft.
    behind: AtomicUsize,
}

impl Connector for Forge {
    fn name(&self) -> &'static str {
        "Forge"
    }
    fn account_blocking(&self) -> Result<String, String> {
        unreachable!()
    }
    fn serves_blocking(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }
    fn default_branch_blocking(&self, _: &Path) -> Result<String, String> {
        unreachable!()
    }
    fn pull_request_for_blocking(&self, _: &Path, _: &str) -> Result<Option<PullRequest>, String> {
        unreachable!()
    }
    fn pull_request_at_blocking(&self, _: &Path, _: &str) -> Result<Option<PullRequest>, String> {
        let less = |n: usize| n.checked_sub(1);
        let behind = self.behind.fetch_update(SeqCst, SeqCst, less).is_ok();
        self.then.clone().map(|found| {
            found.map(|pull| PullRequest {
                draft: pull.draft || behind,
                ..pull
            })
        })
    }
    fn close_pull_blocking(&self, _: &Path, _: &str) -> Result<(), String> {
        self.says.clone()
    }
    fn merge_blocking(&self, _: &Path, url: &str, way: Way, head: &str) -> Result<(), String> {
        let asked = (url.to_string(), way, head.to_string());
        self.asked.lock().unwrap().push(asked);
        self.says.clone()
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
    fn mark_ready_blocking(&self, _: &Path, at: &str) -> Result<(), String> {
        assert_eq!(at, URL);
        self.says.clone()
    }
    fn issues_for_sync_blocking(
        &self,
        _: &Path,
        _: Option<u64>,
        _: usize,
    ) -> Result<SyncListing, String> {
        unreachable!()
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

/// What the pull request is afterwards decides, not the forge's answer alone.
#[test]
fn what_came_of_a_merge_is_read_not_guessed() {
    let shown = merging();
    let at = |state, head: &str| {
        Ok(Some(PullRequest {
            state,
            head: head.into(),
            ..shown.pull.clone()
        }))
    };
    let no = || Err("no".to_string());
    let came = |says: Result<(), String>, then| {
        let forge: &'static Forge = Box::leak(Box::new(Forge {
            says,
            then,
            asked: Mutex::default(),
            behind: AtomicUsize::new(0),
        }));
        let came = merge_blocking(Path::new("/p"), &shown, Way::Squash, &[forge]);
        let asked = forge.asked.lock().unwrap().clone();
        assert_eq!(asked, [(URL.to_string(), Way::Squash, "c".to_string())]);
        came
    };
    assert_eq!(came(Ok(()), at(PrState::Merged, "c")), Came::Merged);
    assert_eq!(came(no(), at(PrState::Merged, "c")), Came::Merged);
    assert_eq!(came(Ok(()), at(PrState::Open, "c")), Came::Taken);
    for odd in [at(PrState::Closed, "c"), Ok(None)] {
        assert!(matches!(came(Ok(()), odd), Came::Failed(_)));
    }
    assert_eq!(came(no(), at(PrState::Open, "d")), Came::Moved);
    assert_eq!(
        came(no(), at(PrState::Open, "c")),
        Came::Failed("no".into())
    );
    for says in [Ok(()), no()] {
        let Came::Failed(why) = came(says, Err("no".into())) else {
            panic!("nobody could tell");
        };
        assert!(why.ends_with("it may be merged"), "{why}");
    }
}

#[test]
fn what_stands_in_its_way_refuses_and_what_it_lacks_warns() {
    let ready = merging();
    assert_eq!((ready.refuses(), ready.lacks()), (None, None));
    assert_eq!((ready.said().as_str(), ready.only_way()), ("#7", None));
    let refused = |change: fn(&mut Merging)| {
        let mut merging = merging();
        change(&mut merging);
        assert!(merging.refuses().is_some());
    };
    refused(|m| m.pull.draft = true);
    refused(|m| m.pull.conflicting = true);
    refused(|m| m.pull.state = PrState::Closed);
    refused(|m| m.pull.state = PrState::Merged);
    refused(|m| m.ways.clear());

    let check = |state| Check {
        name: "c".into(),
        state,
        link: None,
    };
    let mut lacking = merging();
    lacking.unapproved = true;
    lacking.pull.checks = vec![
        check(CheckState::Failed),
        check(CheckState::Pending),
        check(CheckState::Pending),
        check(CheckState::Passed),
    ];
    assert_eq!(lacking.refuses(), None);
    let words = "1 status check failed, 2 status checks still run, not approved";
    assert_eq!(lacking.lacks().as_deref(), Some(words));
    // A queue would keep it, and merge whatever it is once it passes.
    lacking.queue = true;
    assert!(lacking.refuses().is_some());

    lacking.pull.draft = true;
    lacking.pull.conflicting = true;
    let words = "It is a draft, 1 status check failed, 2 status checks still run, in conflict \
                 with the branch it goes into, not approved: marking it ready asks its reviewers";
    assert_eq!(lacking.warns().as_deref(), Some(words));

    let mut passed = merging();
    passed.queue = true;
    passed.ways.clear();
    passed.pull.checks = vec![check(CheckState::Passed)];
    passed.pull.approved = true;
    assert_eq!(passed.refuses(), None);
    assert_eq!(passed.said(), "#7 · status checks passed · approved");
    assert!(passed.only_way().is_some());
}

/// Closed is what it is afterwards, and one merged meanwhile is not.
#[test]
fn a_close_is_told_by_what_the_pull_request_is() {
    let closed = |says: Result<(), String>, state| {
        let forge: &'static Forge = Box::leak(Box::new(Forge {
            says,
            then: Ok(Some(pull(state, URL))),
            asked: Mutex::default(),
            behind: AtomicUsize::new(0),
        }));
        close_blocking(Path::new("/p"), URL, &[forge])
    };
    let no = || Err("no".to_string());
    assert_eq!(closed(Ok(()), PrState::Closed), Ok(()));
    assert_eq!(closed(no(), PrState::Closed), Ok(()));
    assert_eq!(closed(no(), PrState::Open), no());
    for says in [Ok(()), no()] {
        let said = closed(says, PrState::Merged);
        assert_eq!(said, Err("It was merged meanwhile".into()));
    }
    assert!(closed(Ok(()), PrState::Open).is_err(), "not closed yet");
}

/// Ready is what it is afterwards, whatever the forge answered.
#[test]
fn a_draft_is_ready_once_it_is_read_so() {
    let readied = |says: Result<(), String>, then, behind| {
        let forge: &'static Forge = Box::leak(Box::new(Forge {
            says,
            then,
            asked: Mutex::default(),
            behind: AtomicUsize::new(behind),
        }));
        ready_blocking(Path::new("/p"), URL, &[forge])
    };
    let at = |draft| {
        Ok(Some(PullRequest {
            draft,
            ..pull(PrState::Open, URL)
        }))
    };
    let no = || Err("no".to_string());
    assert_eq!(readied(Ok(()), at(false), 0), Ok(()));
    assert_eq!(readied(Ok(()), at(false), LOOKS), Ok(()), "looked at again");
    assert_eq!(readied(no(), at(false), 0), Ok(()), "ready already");
    assert_eq!(readied(no(), at(true), 0), no());
    assert!(readied(Ok(()), at(true), 0).is_err(), "not ready yet");
    assert!(readied(Ok(()), Err("no".into()), 0).is_err(), "not known");
}
