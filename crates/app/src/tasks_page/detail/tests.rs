//! A done task's way out reads its pull request as the issue's view does,
//! and offers nothing its head already holds.

use super::way;
use onehand_core::connector::{PrState, PullRequest};
use onehand_core::issues::work::fixture;
use onehand_core::task::work::PrSeen;

#[test]
fn a_done_tasks_way_out_follows_its_pull_request() {
    let work = fixture::done("t", "b", "GitHub").work;
    let pr = PullRequest {
        url: "https://forge/pr/1".into(),
        number: 1,
        state: PrState::Open,
        draft: false,
        head: "abc".into(),
        conflicting: false,
        checks: Vec::new(),
    };
    let (said, offered, primary) = way(&work, PrSeen::Read(Some(&pr))).unwrap();
    assert_eq!(said, "Review it on GitHub");
    // The pull request's own line opens it: no button says it again.
    assert!(offered.is_empty());
    assert!(!primary);
    let (said, offered, _) = way(&work, PrSeen::Failed("gh is not signed in")).unwrap();
    assert_eq!(
        said,
        "The pull request could not be read: gh is not signed in"
    );
    assert!(offered.is_empty());
}
