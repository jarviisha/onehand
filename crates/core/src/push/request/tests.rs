use super::*;
use crate::base::StartFrom;
use crate::connector::{PrState, RemoteIssue, SyncListing};
use crate::issues::Snapshot;
use crate::project::testing::{git, repo_with_worktree};
use crate::push::read_plan_blocking;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

/// A forge serving every project, which opens what it is asked to, and, told
/// to, says it did not.
#[derive(Default)]
struct Forge {
    open: Mutex<Vec<PullRequest>>,
    asked: Mutex<Vec<(Option<String>, String, String)>>,
    mute: bool,
    elsewhere: bool,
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
        Ok("main".into())
    }
    fn pull_request_for_blocking(&self, _: &Path, _: &str) -> Result<Option<PullRequest>, String> {
        unreachable!()
    }
    fn pulls_elsewhere_blocking(&self, _: &Path) -> Result<bool, String> {
        Ok(self.elsewhere)
    }
    fn open_pull_requests_blocking(&self, _: &Path, _: &str) -> Result<Vec<PullRequest>, String> {
        Ok(self.open.lock().unwrap().clone())
    }
    fn open_pull_request_blocking(
        &self,
        _: &Path,
        _: &str,
        into: Option<&str>,
        title: &str,
        body: &str,
    ) -> Result<(), String> {
        let said = (into.map(str::to_string), title.into(), body.into());
        self.asked.lock().unwrap().push(said);
        let pull = crate::connector::fake::pull(PrState::Open, "https://forge.test/o/r/pull/7");
        self.open.lock().unwrap().push(pull);
        match self.mute {
            true => Err("gh pr: did not finish".into()),
            false => Ok(()),
        }
    }
    fn mark_ready_blocking(&self, _: &Path, _: &str) -> Result<(), String> {
        unreachable!()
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

/// None offered for the branch work goes into; for another, words from its
/// commits, and one draft however often it is asked for or left unanswered.
#[test]
fn a_branch_gets_one_draft_worded_from_its_commits() {
    let (main, wt) = repo_with_worktree("push-request");
    let bare = main.with_file_name("bare.git");
    let bare = bare.to_str().unwrap();
    git(&main, &["init", "-q", "--bare", "-b", "main", bare]);
    git(&main, &["remote", "add", "origin", bare]);
    git(&main, &["push", "-q", "origin", "main"]);
    git(&main, &["remote", "set-head", "origin", "main"]);
    for subject in ["Begin it", "End it"] {
        git(&wt, &["commit", "-q", "--allow-empty", "-m", subject]);
    }
    let forge: &'static Forge = Box::leak(Box::new(Forge {
        mute: true,
        ..Forge::default()
    }));
    let forges: [&'static dyn Connector; 1] = [forge];
    let never = AtomicBool::new(false);
    let read = |dir: &Path| read_plan_blocking(dir, &StartFrom::Default, &[], &never).unwrap();
    assert_eq!(
        look_blocking(&main, &read(&main), &forges),
        Standing::NotOffered
    );
    let plan = read(&wt);
    assert_eq!(plan.into.as_deref(), Some("main"));
    assert_eq!(look_blocking(&wt, &plan, &[]), Standing::NotOffered);
    assert_eq!(
        look_blocking(&wt, &plan, &forges),
        Standing::None {
            title: "Begin it".into(),
            body: "- Begin it\n- End it".into(),
        }
    );
    let open = || open_blocking(&wt, &plan, ("T", "B"), &forges);
    let number = open().unwrap();
    assert_eq!(open(), Ok(number));
    let asked = forge.asked.lock().unwrap().clone();
    assert_eq!(asked, [(None, "T".to_string(), "B".to_string())]);
    assert!(matches!(
        look_blocking(&wt, &plan, &forges),
        Standing::Open { .. }
    ));

    // Renamed since it was pushed, it still adds what it adds to its base;
    // and a base somebody chose is named to the forge.
    git(&wt, &["push", "-q", "origin", "w"]);
    git(&wt, &["branch", "-q", "-m", "w", "renamed"]);
    let chosen = StartFrom::Branch(crate::base::Base::origin("main".into()));
    let plan = read_plan_blocking(&wt, &chosen, &[], &never).unwrap();
    let fresh: &'static Forge = Box::leak(Box::default());
    let forges: [&'static dyn Connector; 1] = [fresh];
    assert!(matches!(
        look_blocking(&wt, &plan, &forges),
        Standing::None { title, .. } if title == "Begin it"
    ));
    open_blocking(&wt, &plan, ("T", ""), &forges).unwrap();
    assert_eq!(fresh.asked.lock().unwrap()[0].0.as_deref(), Some("main"));
    let fork: &'static Forge = Box::leak(Box::new(Forge {
        elsewhere: true,
        ..Forge::default()
    }));
    assert_eq!(look_blocking(&wt, &plan, &[fork]), Standing::Elsewhere);
    let _ = std::fs::remove_dir_all(main.parent().unwrap());
}
