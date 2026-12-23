use super::*;
use crate::base::Base;
use crate::git::branch::{current_branch_blocking, head_blocking};
use crate::project::testing::{git, repo_with_worktree};

/// A repository standing on `feat/x`, a commit ahead of `main`, which its
/// `origin` holds, and with `old` there already.
struct Rig {
    here: PathBuf,
    main: String,
}

impl Rig {
    fn new(case: &str) -> Self {
        let (here, _) = repo_with_worktree(&format!("split-{case}"));
        let origin = here.with_file_name("origin.git");
        let at = origin.to_str().unwrap();
        git(&here, &["init", "-q", "--bare", "-b", "main", at]);
        git(&here, &["remote", "add", "origin", at]);
        git(&here, &["push", "-q", "origin", "main"]);
        git(&here, &["remote", "set-head", "origin", "main"]);
        let main = head_blocking(&here).unwrap();
        git(&here, &["checkout", "-q", "-b", "feat/x"]);
        git(&here, &["commit", "-q", "--allow-empty", "-m", "mine"]);
        git(&here, &["branch", "old"]);
        Self { here, main }
    }

    fn settle(&self, branch: &str, from: StartFrom) -> Result<Point, Unsettled> {
        self.settle_in(branch, from, None, false)
    }

    fn settle_in(
        &self,
        branch: &str,
        from: StartFrom,
        parent: Option<&Path>,
        off: bool,
    ) -> Result<Point, Unsettled> {
        let off = AtomicBool::new(off);
        settle_blocking(&self.here, branch, &from, parent, &[], &off)
    }

    fn away(&self) {
        std::fs::remove_dir_all(self.here.with_file_name("origin.git")).unwrap();
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.here.parent().unwrap());
    }
}

#[test]
fn a_new_branch_starts_from_the_base_and_records_it() {
    let rig = Rig::new("base");
    let start = rig.settle("feat/y", StartFrom::Default).unwrap();
    let made = cut_blocking(&rig.here.join("sub"), "feat/y".into(), None, Some(start)).unwrap();
    assert_eq!(made.from.as_deref(), Some("origin/main"));
    assert_eq!(made.start.as_deref(), Some(rig.main.as_str()));
    assert_eq!(head_blocking(&made.path), Ok(rig.main.clone()));
    assert_eq!(made.made_by, MadeBy::Split);
    assert!(made.path.ends_with("sub"), "the folder split, not the top");
}

/// Said before anything is fetched, so it is said with no network too.
#[test]
fn a_branch_there_already_is_opened_only_as_it_stands() {
    let rig = Rig::new("exists");
    rig.away();
    assert_eq!(
        rig.settle("old", StartFrom::Default),
        Err(Unsettled::Refused {
            why: "old exists already".into(),
            way: Some(WayOn::AsItStands),
        })
    );
    let made = cut_blocking(&rig.here, "old".into(), None, None).unwrap();
    assert_eq!((made.from, made.start), (None, None), "cut from nothing");
    assert_eq!(current_branch_blocking(&made.path).as_deref(), Ok("old"));
    assert_ne!(head_blocking(&made.path), Ok(rig.main.clone()));
}

/// Gone since it was offered, a branch is not made anew off the checkout.
#[test]
fn a_branch_gone_meanwhile_is_not_made_from_head() {
    let rig = Rig::new("gone");
    // Nor of a remote's branch of its name.
    git(&rig.here, &["push", "-q", "origin", "main:never"]);
    git(&rig.here, &["fetch", "-q", "origin"]);
    assert!(cut_blocking(&rig.here, "never".into(), None, None).is_err());
    assert_eq!(branch_exists_blocking(&rig.here, "never"), Ok(false));
}

#[test]
fn a_base_out_of_reach_offers_its_last_copy() {
    let rig = Rig::new("away");
    rig.away();
    let Err(Unsettled::Refused {
        why,
        way: Some(way),
    }) = rig.settle("feat/y", StartFrom::Default)
    else {
        panic!("not offered");
    };
    assert!(why.starts_with("origin/main could not be fetched"), "{why}");
    assert!(way.label().starts_with("Start from the last copy ("));
    let Wanted::New(from) = way.wanted() else {
        panic!("not a new branch");
    };
    let start = rig.settle("feat/y", from);
    assert_eq!(start.unwrap().commit, rig.main);
}

#[test]
fn with_no_base_it_asks_for_a_pick_and_takes_one() {
    let rig = Rig::new("none");
    git(&rig.here, &["remote", "remove", "origin"]);
    assert_eq!(
        rig.settle("feat/y", StartFrom::Default),
        Err(NO_BASE.to_string().into())
    );
    let main = Base {
        remote: None,
        branch: "main".into(),
    };
    let start = rig.settle("feat/y", StartFrom::Branch(main));
    assert_eq!(start.unwrap().commit, rig.main);
}

#[test]
fn what_would_refuse_it_anyway_is_said_before_the_fetch() {
    let rig = Rig::new("before");
    rig.away();
    let gone = rig.here.with_file_name("trees");
    let said = rig.settle_in("feat/y", StartFrom::Default, Some(&gone), false);
    let why = format!("{} is not there any more", gone.display());
    assert_eq!(said, Err(why.into()));
    assert!(rig.settle("no spaces", StartFrom::Default).is_err());
    assert!(cut_blocking(&rig.here, "old".into(), Some(&gone), None).is_err());
    assert!(!gone.exists(), "nothing made");
}

#[test]
fn a_fetch_called_off_is_no_refusal() {
    let rig = Rig::new("off");
    let said = rig.settle_in("feat/y", StartFrom::Default, None, true);
    assert_eq!(said, Err(Unsettled::CalledOff));
}
