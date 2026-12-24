use super::*;
use crate::git::branch::head_blocking;
use crate::project::testing::{git, repo_with_worktree};

/// A worktree on `w` of a repository whose `main` its `origin` holds, a
/// commit `w` does not have ahead, which ignores `built/` everywhere.
struct Rig {
    main: PathBuf,
    here: PathBuf,
}

impl Rig {
    fn new(case: &str) -> Self {
        let (main, here) = repo_with_worktree(&format!("in-place-{case}"));
        let origin = main.with_file_name("origin.git");
        let at = origin.to_str().unwrap();
        std::fs::write(main.join(".git/info/exclude"), "built/\n").unwrap();
        git(&main, &["init", "-q", "--bare", "-b", "main", at]);
        git(&main, &["remote", "add", "origin", at]);
        std::fs::write(main.join("b.txt"), "of the base").unwrap();
        git(&main, &["add", "."]);
        git(&main, &["commit", "-qm", "two"]);
        git(&main, &["push", "-q", "origin", "main"]);
        git(&main, &["remote", "set-head", "origin", "main"]);
        Self { main, here }
    }

    fn place(&self) -> Place {
        self.place_at(self.here.clone())
    }

    fn place_at(&self, folder: PathBuf) -> Place {
        Place {
            folders: vec![folder.clone(), self.main.clone()],
            folder,
            neovims: Vec::new(),
            issues: ["other.json", "issues.json"]
                .map(|file| self.main.with_file_name(file))
                .into(),
            conversations: self.main.with_file_name("conversations"),
        }
    }

    fn settle(&self, branch: &str, from: StartFrom) -> Result<Point, Unsettled> {
        let off = AtomicBool::new(false);
        settle_blocking(&self.place(), branch, &from, &[], &off)
    }

    /// `main` as the base, settled with nothing in the way.
    fn start(&self) -> Point {
        Point {
            name: "origin/main".into(),
            commit: head_blocking(&self.main).unwrap(),
            into: None,
        }
    }

    fn switch(&self, branch: &str) -> Result<Made, String> {
        switch_blocking(&self.place(), branch.into(), self.start())
    }

    /// Refused before the fetch and again before the switch, in one sentence
    /// holding `why`, and nothing changed.
    fn refuses(&self, branch: &str, why: &str) {
        let (at, on) = (head_blocking(&self.here), self.on());
        // So nothing is fetched before it is said.
        git(&self.main, &["remote", "set-url", "origin", "/nowhere"]);
        let Err(Unsettled::Refused { why: said, way }) = self.settle(branch, StartFrom::Default)
        else {
            panic!("not refused");
        };
        assert!(said.contains(why), "{said}");
        assert_eq!(way, None, "no way on");
        assert_eq!(self.switch(branch), Err(said));
        assert_eq!((head_blocking(&self.here), self.on()), (at, on));
    }

    fn on(&self) -> Result<String, String> {
        current_branch_blocking(&self.here)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.main.parent().unwrap());
    }
}

/// What the folder was kept for stays: what git ignores in it.
#[test]
fn a_new_branch_is_cut_from_the_base_in_the_same_folder() {
    let rig = Rig::new("base");
    std::fs::create_dir(rig.here.join("built")).unwrap();
    std::fs::write(rig.here.join("built/out"), "kept").unwrap();
    let was = head_blocking(&rig.here).unwrap();
    let start = rig.settle("feat/y", StartFrom::Default).unwrap();
    assert_eq!(rig.on().as_deref(), Ok("w"), "settling switches nothing");
    let made = switch_blocking(&rig.place(), "feat/y".into(), start.clone()).unwrap();
    assert_eq!((made.start, made.failed), (start.clone(), None));
    assert_eq!(rig.on().as_deref(), Ok("feat/y"));
    assert_eq!(head_blocking(&rig.here), Ok(start.commit));
    assert!(rig.here.join("b.txt").exists());
    assert_eq!(
        std::fs::read_to_string(rig.here.join("built/out")).unwrap(),
        "kept"
    );
    // The branch that was there stands where it did, and the new one tracks
    // nothing, or a bare push would go to the base.
    assert_eq!(read_blocking(&rig.main, &["rev-parse", "w"]), Ok(was));
    assert!(read_blocking(&rig.here, &["rev-parse", "@{upstream}"]).is_err());
}

#[test]
fn work_not_committed_refuses_it() {
    let rig = Rig::new("dirty");
    // One git would carry along, and one it would not know of, even where
    // the person has git keep quiet about it.
    git(&rig.main, &["config", "status.showUntrackedFiles", "no"]);
    std::fs::write(rig.here.join("new.txt"), "new").unwrap();
    rig.refuses("feat/y", "1 file here is not committed");
    std::fs::write(rig.here.join("sub/a.txt"), "changed").unwrap();
    rig.refuses("feat/y", "2 files here are not committed");
}

/// Seen from a project that is a folder of the repository too.
#[test]
fn work_not_committed_beside_the_projects_folder_refuses_it() {
    let rig = Rig::new("beside");
    std::fs::write(rig.here.join("new.txt"), "new").unwrap();
    let place = rig.place_at(rig.here.join("sub"));
    let said = switch_blocking(&place, "feat/y".into(), rig.start()).unwrap_err();
    assert!(said.contains("1 file here is not committed"), "{said}");
}

/// git by itself writes over it and says nothing.
#[test]
fn an_ignored_file_the_base_has_is_never_written_over() {
    let rig = Rig::new("ignored");
    std::fs::create_dir(rig.main.join("built")).unwrap();
    std::fs::write(rig.main.join("built/env"), "of the base").unwrap();
    git(&rig.main, &["add", "-f", "built/env"]);
    git(&rig.main, &["commit", "-qm", "three"]);
    std::fs::create_dir(rig.here.join("built")).unwrap();
    std::fs::write(rig.here.join("built/env"), "mine").unwrap();
    let said = rig.switch("feat/y").unwrap_err();
    assert!(said.contains("built/env"), "{said}");
    assert_eq!(
        std::fs::read_to_string(rig.here.join("built/env")).unwrap(),
        "mine"
    );
    assert_eq!(rig.on().as_deref(), Ok("w"));
    assert_eq!(branch_exists_blocking(&rig.main, "feat/y"), Ok(false));
}

/// Never opened as it stands, as a new worktree may: it holds other work.
#[test]
fn a_name_that_cannot_be_new_refuses_it() {
    let rig = Rig::new("name");
    git(&rig.main, &["branch", "old"]);
    rig.refuses("old", "old exists already");
    rig.refuses("two words", "cannot hold spaces");
}

#[test]
fn no_branch_checked_out_refuses_it() {
    let rig = Rig::new("detached");
    git(&rig.here, &["checkout", "-q", "--detach"]);
    rig.refuses("feat/y", "No branch is checked out here");
}

#[test]
fn a_bisect_refuses_it() {
    let rig = Rig::new("bisect");
    // Still on its branch: only the bisect is in the way.
    git(&rig.here, &["bisect", "start"]);
    assert_eq!(rig.on().as_deref(), Ok("w"));
    rig.refuses("feat/y", "A bisect is under way");
}

/// Its branch is not checked out while it is on: the rebase is what to end,
/// not a branch to check out.
#[test]
fn a_rebase_stopped_for_the_person_refuses_it() {
    let rig = Rig::new("rebase");
    git(&rig.here, &["commit", "-q", "--allow-empty", "-m", "mine"]);
    let todo = "sequence.editor=sed -i.bak 's/^pick/edit/'";
    git(
        &rig.here,
        &["-c", todo, "rebase", "-q", "-i", "--keep-empty", "HEAD~1"],
    );
    rig.refuses("feat/y", "A rebase is under way");
}

/// As a large file that cannot be fetched stops it: the branch stays, and
/// what git wrote by then is told, never cleaned up.
#[test]
fn a_switch_stopped_partway_says_what_it_left() {
    let rig = Rig::new("partway");
    std::fs::write(rig.main.join(".gitattributes"), "*.big filter=big\n").unwrap();
    std::fs::write(rig.main.join("a.txt"), "of the base").unwrap();
    std::fs::write(rig.main.join("z.big"), "big").unwrap();
    git(&rig.main, &["add", "."]);
    git(&rig.main, &["commit", "-qm", "three"]);
    git(&rig.main, &["config", "filter.big.smudge", "false"]);
    git(&rig.main, &["config", "filter.big.required", "true"]);
    let said = rig.switch("feat/y").unwrap_err();
    assert!(said.starts_with("git stopped partway and left "), "{said}");
    assert!(said.contains("to discard: "), "{said}");
    assert_eq!(rig.on().as_deref(), Ok("w"));
    assert_eq!(branch_exists_blocking(&rig.main, "feat/y"), Ok(false));
}

/// What only git can tell is said in its words, and what stands in the way is
/// left there.
#[test]
fn a_merge_and_a_lock_are_gits_to_refuse() {
    let rig = Rig::new("merge");
    git(&rig.here, &["commit", "-q", "--allow-empty", "-m", "mine"]);
    git(&rig.main, &["commit", "-q", "--allow-empty", "-m", "more"]);
    git(&rig.here, &["reset", "-q", "--hard", "main~1"]);
    git(&rig.here, &["commit", "-q", "--allow-empty", "-m", "mine"]);
    git(
        &rig.here,
        &["merge", "-q", "--no-commit", "--no-ff", "main"],
    );
    let said = rig.switch("feat/y").unwrap_err();
    assert!(said.contains("merg"), "{said}");
    git(&rig.here, &["merge", "--abort"]);
    let lock = read_blocking(&rig.here, &["rev-parse", "--git-path", "index.lock"]).unwrap();
    let lock = rig.here.join(lock);
    std::fs::write(&lock, "").unwrap();
    let said = rig.switch("feat/y").unwrap_err();
    assert!(said.contains("index.lock"), "{said}");
    assert!(lock.exists());
    assert_eq!(rig.on().as_deref(), Ok("w"));
    assert_eq!(branch_exists_blocking(&rig.main, "feat/y"), Ok(false));
}

#[test]
fn a_base_without_the_projects_folder_refuses_it() {
    let rig = Rig::new("sub");
    git(&rig.main, &["rm", "-qr", "sub"]);
    git(&rig.main, &["commit", "-qm", "gone"]);
    let place = rig.place_at(rig.here.join("sub"));
    let said = switch_blocking(&place, "feat/y".into(), rig.start()).unwrap_err();
    assert_eq!(said, "origin/main has no folder sub, which the project is");
    // A file of that name is none either.
    std::fs::write(rig.main.join("sub"), "").unwrap();
    git(&rig.main, &["add", "."]);
    git(&rig.main, &["commit", "-qm", "a file"]);
    assert!(switch_blocking(&place, "feat/y".into(), rig.start()).is_err());
    assert_eq!(rig.on().as_deref(), Ok("w"));
    // While it is there, it goes on.
    let start = Point {
        commit: read_blocking(&rig.main, &["rev-parse", "main~2"]).unwrap(),
        ..rig.start()
    };
    assert!(switch_blocking(&place, "feat/y".into(), start).is_ok());
}

/// Asked from the whole repository, whose folder the base has.
#[test]
fn a_base_without_another_projects_folder_refuses_it() {
    let rig = Rig::new("sibling");
    git(&rig.main, &["rm", "-qr", "sub"]);
    git(&rig.main, &["commit", "-qm", "gone"]);
    let sub = rig.here.join("sub");
    let place = Place {
        folders: vec![rig.here.clone(), sub.clone()],
        ..rig.place()
    };
    let said = switch_blocking(&place, "feat/y".into(), rig.start()).unwrap_err();
    assert_eq!(
        said,
        "origin/main has no folder sub, which a project here is"
    );
    assert_eq!(rig.on().as_deref(), Ok("w"));
    assert!(sub.is_dir());
}

/// git leaves a folder it ignores where it is, whatever the base has.
#[test]
fn a_projects_folder_git_does_not_track_refuses_nothing() {
    let rig = Rig::new("untracked");
    let built = rig.here.join("built");
    std::fs::create_dir(&built).unwrap();
    let place = Place {
        folders: vec![rig.here.clone(), built.clone()],
        ..rig.place()
    };
    let made = switch_blocking(&place, "feat/y".into(), rig.start()).unwrap();
    assert_eq!(made.folders, place.folders);
    assert!(built.is_dir());
}

/// A worktree standing inside this one is another checkout: neither its
/// record nor what a session there holds is this one's.
#[test]
fn a_worktree_inside_this_one_is_not_of_it() {
    let rig = Rig::new("nested");
    let inner = rig.here.join("built/inner");
    let at = inner.to_str().unwrap();
    git(&rig.main, &["worktree", "add", "-q", "-b", "inner", at]);
    holds(&rig.place(), &[(3, "inner", Some(&inner))]);
    let place = Place {
        folders: vec![rig.here.clone(), rig.here.join("sub"), inner.clone()],
        ..rig.place()
    };
    let made = switch_blocking(&place, "feat/y".into(), rig.start()).unwrap();
    assert_eq!(made.folders, [rig.here.clone(), rig.here.join("sub")]);
    assert_eq!(current_branch_blocking(&inner).as_deref(), Ok("inner"));
}

/// git exits as failed, though the switch was made.
#[cfg(unix)]
#[test]
fn a_hook_failing_after_the_switch_is_said_and_the_branch_stands() {
    use std::os::unix::fs::PermissionsExt as _;
    let rig = Rig::new("hook");
    let hook = rig.main.join(".git/hooks/post-checkout");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\necho no luck >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let made = rig.switch("feat/y").unwrap();
    assert!(made.failed.unwrap().contains("no luck"));
    assert_eq!(rig.on().as_deref(), Ok("feat/y"));
}

/// Have issues held by sessions: each issue, the conversation that holds it
/// and the folder that ran in, none for one never kept.
fn holds(place: &Place, held: &[(u64, &str, Option<&Path>)]) {
    let mut issues = Vec::new();
    for (issue, conversation, folder) in held {
        issues.push(serde_json::json!({
            "number": issue, "title": "t", "open": true,
            "held": {"by": {"kind": "session", "conversation": conversation}, "since": 1},
        }));
        let Some(folder) = folder else {
            continue;
        };
        let dir = place.conversations.join(conversation);
        std::fs::create_dir_all(&dir).unwrap();
        let meta = serde_json::json!({
            "format": 2, "session_id": conversation, "root": folder, "agent": "Claude",
            "created": 1, "updated": 2, "items": 1, "title": null, "preview": "hello",
            "prefs": {},
        });
        std::fs::write(dir.join("meta.json"), meta.to_string()).unwrap();
    }
    let file = serde_json::json!({"next": 9, "issues": issues});
    // Another project's than the first, a folder of it in the checkout.
    std::fs::write(&place.issues[1], file.to_string()).unwrap();
}

/// Asked before the fetch and again before the switch. What is edited in
/// another checkout is in nobody's way, nor is a Neovim opened there asked.
#[cfg(unix)]
#[test]
fn what_neovim_holds_unsaved_refuses_it() {
    use crate::editor::neovim::tests::played;
    let rig = Rig::new("neovim");
    let dir = rig.main.parent().unwrap().to_path_buf();
    let on = |folder: &Path, body: String| Place {
        neovims: vec![played(&dir, folder, &body)],
        ..rig.place()
    };
    let refused = |place: &Place| {
        let off = AtomicBool::new(false);
        let settled = settle_blocking(place, "feat/y", &StartFrom::Default, &[], &off);
        let said = switch_blocking(place, "feat/y".into(), rig.start()).unwrap_err();
        assert_eq!(settled, Err(said.clone().into()));
        assert_eq!(rig.on().as_deref(), Ok("w"));
        said
    };
    let (here, main) = (rig.here.display(), rig.main.display());
    // One written through a link that stands elsewhere is here too.
    let link = dir.join("link.txt");
    std::os::unix::fs::symlink(rig.here.join("sub/a.txt"), &link).unwrap();
    assert!(link.exists(), "links to a file there is");
    let link = link.display();
    let new = format!(
        "printf '%s\\n' '{here}/sub/a.txt' '{here}/no/such/new.txt' '{link}' '{main}/b.txt'"
    );
    assert_eq!(
        refused(&on(&rig.here.join("sub"), new)),
        "3 files from here are edited in Neovim and not saved: save or close them first"
    );
    let gone = refused(&on(&rig.here, "exit 2".into()));
    assert!(gone.contains("could not be asked"), "{gone}");
    let far = on(&rig.main, "exit 2".into());
    assert!(switch_blocking(&far, "feat/y".into(), rig.start()).is_ok());
}

/// Its session open or not; one of another folder is not in the way.
#[test]
fn a_session_there_on_an_issue_refuses_it() {
    let rig = Rig::new("issue");
    let (place, sub) = (rig.place(), rig.here.join("sub"));
    let elsewhere = (3, "elsewhere", Some(rig.main.as_path()));
    holds(&place, &[elsewhere, (4, "there", Some(&sub))]);
    rig.refuses("feat/y", "A session here is on issue #4");
    holds(&place, &[elsewhere, (5, "never kept", None)]);
    assert!(rig.switch("feat/y").is_ok());
}

#[test]
fn a_base_out_of_reach_offers_its_last_copy() {
    let rig = Rig::new("away");
    std::fs::remove_dir_all(rig.main.with_file_name("origin.git")).unwrap();
    let Err(Unsettled::Refused { why, way }) = rig.settle("feat/y", StartFrom::Default) else {
        panic!("not refused");
    };
    assert!(why.starts_with("origin/main could not be fetched"), "{why}");
    let Some(super::super::split::WayOn::LastCopy(kept)) = way else {
        panic!("not offered");
    };
    let start = rig.settle("feat/y", StartFrom::Kept(kept)).unwrap();
    assert_eq!(start, rig.start());
}
