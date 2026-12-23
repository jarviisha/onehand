use super::*;
use crate::connector::fake::Fake;
use crate::git::branch::{commits_since_blocking, head_blocking};
use crate::git::run::read_blocking;
use crate::project::testing::{git, repo_with_worktree};
use std::path::PathBuf;

/// A repository with an `origin` beside it, `main` its default branch and
/// one commit ahead of what the repository last fetched.
struct Rig {
    here: PathBuf,
    origin: PathBuf,
    /// The commit `main` stands at on `origin`.
    newest: String,
    /// The one the repository last fetched.
    fetched: String,
}

impl Rig {
    fn new(case: &str) -> Self {
        let (here, _) = repo_with_worktree(&format!("base-{case}"));
        let origin = here.with_file_name("origin.git");
        let at = origin.to_str().unwrap();
        git(&here, &["init", "-q", "--bare", "-b", "main", at]);
        git(&here, &["remote", "add", "origin", at]);
        git(&here, &["push", "-q", "origin", "main"]);
        git(&here, &["fetch", "-q", "origin"]);
        git(&here, &["remote", "set-head", "origin", "main"]);
        let fetched = head_blocking(&here).unwrap();
        // Somebody else's commit, landed since, that this repository never saw.
        let other = here.with_file_name("other");
        let other_at = other.to_str().unwrap();
        git(&here, &["clone", "-q", at, other_at]);
        let by = ["-c", "user.name=T", "-c", "user.email=t@t"];
        let commit = ["commit", "-q", "--allow-empty", "-m", "theirs"];
        git(&other, &[&by[..], &commit].concat());
        git(&other, &["push", "-q", "origin", "main"]);
        let newest = head_blocking(&other).unwrap();
        // And the checkout stands on work of its own.
        git(&here, &["checkout", "-q", "-b", "feat/x"]);
        git(&here, &["commit", "-q", "--allow-empty", "-m", "mine"]);
        Self {
            here,
            origin,
            newest,
            fetched,
        }
    }

    fn settle(&self, from: &StartFrom) -> Result<Point, Refusal> {
        settle_blocking(&self.here, from, &[], &AtomicBool::new(false))
    }

    fn away(&self) {
        std::fs::rename(&self.origin, self.origin.with_extension("away")).unwrap();
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.here.parent().unwrap());
    }
}

fn remote(branch: &str) -> StartFrom {
    StartFrom::Branch(Base::origin(branch.into()))
}

#[test]
fn work_starts_at_the_default_branch_as_origin_has_it_now() {
    let rig = Rig::new("default");
    let at = rig.settle(&StartFrom::Default).unwrap();
    assert_eq!(
        (at.name.as_str(), at.into.as_deref()),
        ("origin/main", Some("main"))
    );
    assert_eq!(at.commit, rig.newest);
    // Cut there, the branch holds nothing of the one checked out, and tracks
    // nothing: a plain push of it never lands on the base.
    let cut = crate::task::cut_blocking(&rig.here, "Go", None, &[], at).unwrap();
    assert_eq!(commits_since_blocking(&cut.dir, "origin/main"), Ok(0));
    assert_eq!(head_blocking(&cut.dir).unwrap(), rig.newest);
    let tracks = format!("branch.{}.merge", cut.branch);
    assert!(read_blocking(&rig.here, &["config", "--get", &tracks]).is_err());
}

#[test]
fn a_default_the_repository_does_not_keep_is_asked_of_origin() {
    let rig = Rig::new("asked");
    git(&rig.here, &["remote", "set-head", "origin", "--delete"]);
    // Kept back by newer gits as they fetch, which this one is not to do.
    git(
        &rig.here,
        &["config", "remote.origin.followRemoteHEAD", "never"],
    );
    assert_eq!(choices_blocking(&rig.here).default, None);
    assert!(!choices_blocking(&rig.here).lacks_default());
    let at = rig.settle(&StartFrom::Default).unwrap();
    assert_eq!(
        (at.name.as_str(), at.commit),
        ("origin/main", rig.newest.clone())
    );
}

#[test]
fn with_no_origin_nothing_is_assumed() {
    let rig = Rig::new("none");
    git(&rig.here, &["remote", "remove", "origin"]);
    assert_eq!(rig.settle(&StartFrom::Default), Err(Refusal::NoBase));
    let choices = choices_blocking(&rig.here);
    assert!(choices.lacks_default());
    assert_eq!(choices.current.as_deref(), Some("feat/x"));
    // Its own branches are what a person may choose from.
    let main = Base {
        remote: None,
        branch: "main".into(),
    };
    assert!(choices.branches.contains(&main));
    let at = rig.settle(&StartFrom::Branch(main)).unwrap();
    assert_eq!((at.commit, at.into), (rig.fetched.clone(), None));
    // The checkout's own commit only when it is picked.
    let mine = rig.settle(&StartFrom::Current).unwrap();
    assert_eq!(mine.commit, head_blocking(&rig.here).unwrap());
    assert_eq!((mine.name.as_str(), mine.into), ("feat/x", None));
}

#[test]
fn a_fetch_that_fails_refuses_and_offers_the_last_copy() {
    let rig = Rig::new("away");
    rig.away();
    let Err(Refusal::NotFetched {
        base,
        kept: Some(kept),
        ..
    }) = rig.settle(&StartFrom::Default)
    else {
        panic!("started without a fetch");
    };
    assert_eq!(base.to_string(), "origin/main");
    let at = rig.settle(&StartFrom::Kept(kept)).unwrap();
    assert_eq!(
        (at.commit, at.into),
        (rig.fetched.clone(), Some("main".into()))
    );
    // One never fetched here has no copy to offer.
    let never = rig.settle(&remote("develop")).unwrap_err();
    assert!(matches!(never, Refusal::NotFetched { kept: None, .. }));
}

#[test]
fn a_branch_gone_from_origin_is_refused_in_gits_words() {
    let rig = Rig::new("gone");
    let said = rig.settle(&remote("develop")).unwrap_err().to_string();
    assert!(
        said.starts_with("origin/develop could not be fetched"),
        "{said}"
    );
    assert!(said.contains("couldn't find remote ref"), "{said}");
}

#[test]
fn one_called_off_says_so_and_touches_nothing() {
    let rig = Rig::new("off");
    let under_way = UnderWay::default();
    let flag = under_way.flag();
    assert!(under_way.is(&flag));
    drop(under_way);
    let off = settle_blocking(&rig.here, &StartFrom::Default, &[], &flag);
    assert_eq!(off, Err(Refusal::CalledOff));
    let still = read_blocking(&rig.here, &["rev-parse", "origin/main"]).unwrap();
    assert_eq!(still, rig.fetched);
}

#[test]
fn many_at_once_all_start_at_the_newest() {
    let rig = Rig::new("many");
    let starts: Vec<_> = std::thread::scope(|scope| {
        let going: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| rig.settle(&StartFrom::Default)))
            .collect();
        going
            .into_iter()
            .map(|going| going.join().unwrap())
            .collect()
    });
    for start in starts {
        assert_eq!(start.unwrap().commit, rig.newest);
    }
}

#[test]
fn a_forge_serving_the_project_fetches_origin_and_no_other_remote() {
    static FORGE: Fake = Fake::SERVING;
    let rig = Rig::new("forge");
    let served = |of| forge_for(of, &rig.here, &[&FORGE]).map(|forge| forge.name());
    assert_eq!(served("origin"), Some("Forge"));
    assert_eq!(served("upstream"), None);
}

#[test]
fn branches_are_named_with_their_remote_latest_first() {
    let rig = Rig::new("branches");
    let origin = rig.origin.to_str().unwrap();
    git(&rig.here, &["remote", "add", "team/fork", origin]);
    git(&rig.here, &["push", "-q", "origin", "feat/x"]);
    git(&rig.here, &["fetch", "-q", "team/fork", "main"]);
    let named: Vec<_> = choices_blocking(&rig.here)
        .branches
        .into_iter()
        .map(|base| (base.remote.unwrap(), base.branch))
        .collect();
    let of = |remote: &str, branch: &str| (remote.to_string(), branch.to_string());
    // `origin/HEAD` names another branch, so it is not one.
    assert_eq!(named.len(), 3, "{named:?}");
    for branch in [
        of("origin", "main"),
        of("origin", "feat/x"),
        of("team/fork", "main"),
    ] {
        assert!(named.contains(&branch), "{named:?}");
    }
}
