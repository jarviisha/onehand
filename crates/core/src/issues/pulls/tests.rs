use super::*;
use crate::connector::fake::Fake;
use crate::connector::PrState;
use crate::issues::drive::Change;
use crate::issues::standing::Standing;
use crate::issues::{Draft, RunEnd};

const URL: &str = "https://forge.test/o/r/pull/81";

fn pull(number: u64) -> PullRef {
    PullRef {
        number,
        url: format!("https://forge.test/o/r/pull/{number}"),
    }
}

fn task(run: &str) -> Holder {
    Holder::Task {
        task: "t1".into(),
        run: run.into(),
    }
}

fn session(conversation: &str) -> Holder {
    Holder::Session {
        conversation: Some(conversation.into()),
    }
}

fn issues() -> Issues {
    let mut issues = Issues::default();
    let draft = Draft {
        title: "Fix the login".into(),
        ..Draft::default()
    };
    issues.create(draft, 1).unwrap();
    issues
}

/// Issue 1 worked by run r1 of t1, done with #81, ticked to `finish` or not.
fn delivered(finishes: bool) -> Issues {
    let mut issues = issues();
    issues.take(1, task("r1"), 2).unwrap();
    let done = Change::Report {
        number: 1,
        task: "t1".into(),
        run: "r1".into(),
        ended: RunEnd::Done { finishes },
        pull: Some(pull(81).into()),
    };
    done.apply(&mut issues, 3).unwrap();
    issues
}

/// Issue 1 finished by the session on `conversation`, naming no pull request.
fn finished_by(issues: &mut Issues, conversation: &str) {
    issues.take(1, session(conversation), 2).unwrap();
    issues
        .finish_by_session(1, conversation.into(), Standing::Stopped, 3)
        .unwrap();
}

fn merged(issues: &mut Issues, by: Holder, number: u64) -> Applied {
    let pull = pull(number);
    let change = Change::Merged {
        number: 1,
        by,
        pull,
    };
    change.apply(issues, 9).unwrap()
}

fn link(issues: &mut Issues, by: Holder, number: u64, closes: Option<bool>) -> Applied {
    let change = Change::LinkPull {
        number: 1,
        by,
        pull: pull(number),
        closes,
    };
    change.apply(issues, 8).unwrap()
}

fn kept(issues: &Issues) -> (Option<u64>, bool) {
    let finished = issues.get(1).unwrap().finished().unwrap();
    let pull = finished.pull.as_ref().map(|pull| pull.number);
    (pull, finished.close_on_merge)
}

fn linked(issues: &mut Issues) {
    issues.sync_with(Some("Forge".into()));
    issues.find_mut(1).unwrap().link = Some(super::super::Link {
        connector: "Forge".into(),
        key: "12".into(),
        reference: "#12".into(),
        base: Default::default(),
        conflict: None,
    });
}

#[test]
fn a_merge_closes_only_a_local_issue_that_asked() {
    let mut asked = delivered(true);
    assert_eq!(merged(&mut asked, task("r1"), 81), Applied::Named(1));
    let issue = asked.get(1).unwrap();
    assert!(!issue.open() && issue.finished().is_none());
    let said = &issue.notes().last().unwrap().text;
    assert_eq!(said, "Closed: pull request #81 merged");

    let mut unasked = delivered(false);
    assert_eq!(merged(&mut unasked, task("r1"), 81), Applied::Stale(1));
    assert!(unasked.get(1).unwrap().open());

    let mut forges = delivered(true);
    linked(&mut forges);
    assert_eq!(merged(&mut forges, task("r1"), 81), Applied::Stale(1));
    assert!(forges.get(1).unwrap().open());
}

/// Each way an issue moves on from what was delivered, the merge landing
/// last: it stays open.
#[test]
fn a_merge_after_the_issue_moved_on_changes_nothing() {
    type Moves = fn(&mut Issues);
    let moves: [(&str, Moves); 7] = [
        ("queued", |i| {
            i.accept(1, None, 5).unwrap();
        }),
        ("taken by a session", |i| {
            i.take(1, session("s"), 5).unwrap();
        }),
        ("the same task runs on", |i| {
            i.take(1, task("r2"), 5).unwrap();
        }),
        ("taken, then given back", |i| {
            i.take(1, session("s"), 5).unwrap();
            i.release(1, false, 6).unwrap();
        }),
        ("asked for again and refused", |i| {
            i.keep_open(1);
        }),
        ("closed and reopened", |i| {
            i.set_open(1, false, false, 5).unwrap();
            i.set_open(1, true, false, 6).unwrap();
        }),
        ("newer work finished", |i| finished_by(i, "s")),
    ];
    for (what, moved) in moves {
        let mut issues = delivered(true);
        moved(&mut issues);
        let before = issues.clone();
        for _ in 0..3 {
            assert_eq!(merged(&mut issues, task("r1"), 81), Applied::Stale(1));
        }
        assert_eq!(issues, before, "{what}");
        assert!(issues.get(1).unwrap().open(), "{what}");
    }
}

/// Issue 1 opened again at 6, then retried by run r2 with #81 carried over
/// from the run before, which had it at `at`, and ending done, or its entry
/// entering Done, whichever `ended` says.
fn retried(at: u64, ended: bool) -> Issues {
    let mut issues = delivered(true);
    issues.set_open(1, false, false, 5).unwrap();
    issues.set_open(1, true, false, 6).unwrap();
    issues.take(1, task("r2"), 7).unwrap();
    let pull = crate::workflow::PrOpened {
        at,
        ..pull(81).into()
    };
    let change = match ended {
        true => Change::Report {
            number: 1,
            task: "t1".into(),
            run: "r2".into(),
            ended: RunEnd::Done { finishes: true },
            pull: Some(pull),
        },
        false => Change::BoardDone {
            number: 1,
            forge: None,
            by: Some(task("r2")),
            opened: crate::issues::drive::Opened::Named(pull),
        },
    };
    change.apply(&mut issues, 8).unwrap();
    issues
}

/// Retry carries the pull request on: one from before the issue was opened
/// again is still what it stands on, and its merge closes nothing.
#[test]
fn a_retry_after_a_reopen_brings_no_old_merge_back() {
    for ended in [true, false] {
        for (at, closes) in [(0, false), (3, false), (7, true)] {
            let mut issues = retried(at, ended);
            assert_eq!(kept(&issues), (Some(81), closes), "{at} {ended}");
            let _ = merged(&mut issues, task("r2"), 81);
            assert_eq!(issues.get(1).unwrap().open(), !closes, "{at} {ended}");
        }
    }
    // The entry entering Done after the run's end was told asks for nothing.
    let mut issues = retried(3, true);
    let done = Change::BoardDone {
        number: 1,
        forge: None,
        by: Some(task("r2")),
        opened: crate::issues::drive::Opened::Named(pull(81).into()),
    };
    done.apply(&mut issues, 9).unwrap();
    assert_eq!(kept(&issues), (Some(81), false));
}

/// A later run that opened none keeps the earlier one's in the result, and
/// its entry entering Done asks for that merge only where a run had the pull
/// request since the issue was opened again.
#[test]
fn a_next_run_brings_no_old_merge_back() {
    for (had, closes) in [(vec![3, 3], false), (vec![3, 7], true)] {
        let mut issues = retried(3, true);
        issues.take(1, task("r3"), 9).unwrap();
        let ended = Change::Report {
            number: 1,
            task: "t1".into(),
            run: "r3".into(),
            ended: RunEnd::Done { finishes: false },
            pull: None,
        };
        ended.apply(&mut issues, 10).unwrap();
        let pulls = had.iter().map(|&at| crate::workflow::PrOpened {
            at,
            ..pull(81).into()
        });
        let done = Change::BoardDone {
            number: 1,
            forge: None,
            by: Some(task("r3")),
            opened: crate::issues::drive::Opened::Earlier(pulls.collect()),
        };
        done.apply(&mut issues, 11).unwrap();
        assert_eq!(kept(&issues), (Some(81), closes), "{had:?}");
        let _ = merged(&mut issues, task("r3"), 81);
        assert_eq!(issues.get(1).unwrap().open(), !closes, "{had:?}");
    }
}

#[test]
fn a_merge_of_another_pull_request_closes_nothing() {
    let mut issues = delivered(true);
    assert_eq!(merged(&mut issues, task("r1"), 80), Applied::Stale(1));
    // The same task went on without one of its own: #81 is still what it named.
    issues.take(1, task("r2"), 5).unwrap();
    let done = Change::Report {
        number: 1,
        task: "t1".into(),
        run: "r2".into(),
        ended: RunEnd::Done { finishes: true },
        pull: None,
    };
    done.apply(&mut issues, 6).unwrap();
    assert_eq!(merged(&mut issues, task("r1"), 81), Applied::Stale(1));
    assert_eq!(merged(&mut issues, task("r2"), 81), Applied::Named(1));
}

#[test]
fn a_lookup_fills_only_the_result_it_was_made_for() {
    let mut issues = issues();
    finished_by(&mut issues, "a");
    assert_eq!(kept(&issues), (None, false));
    let mut newer = issues.clone();
    finished_by(&mut newer, "b");
    let mut queued = issues.clone();
    queued.accept(1, None, 5).unwrap();
    let mut reopened = issues.clone();
    reopened.set_open(1, false, false, 5).unwrap();
    reopened.set_open(1, true, false, 6).unwrap();
    for moved in [&mut newer, &mut queued, &mut reopened] {
        assert_eq!(link(moved, session("a"), 81, None), Applied::Stale(1));
    }
    assert_eq!(link(&mut issues, session("a"), 81, None), Applied::Named(1));
    assert_eq!(kept(&issues), (Some(81), false), "and closes nothing");
    // One is named already: a lookup never replaces it, a person does.
    assert_eq!(link(&mut issues, session("a"), 82, None), Applied::Stale(1));
    assert_eq!(
        link(&mut issues, session("a"), 82, Some(true)),
        Applied::Named(1)
    );
    assert_eq!(kept(&issues), (Some(82), true));
    assert_eq!(merged(&mut issues, session("a"), 82), Applied::Named(1));
}

#[test]
fn whether_a_merge_closes_is_a_persons_to_change_on_a_local_issue() {
    let turn = |issues: &mut Issues, on| {
        let change = Change::CloseWhenMerged {
            number: 1,
            by: task("r1"),
            pull: pull(81),
            on,
        };
        change.apply(issues, 5).unwrap()
    };
    let mut issues = delivered(false);
    assert_eq!(turn(&mut issues, true), Applied::Named(1));
    assert_eq!(turn(&mut issues, true), Applied::Already(1));
    assert_eq!(kept(&issues), (Some(81), true));
    assert_eq!(turn(&mut issues, false), Applied::Named(1));

    let mut forges = delivered(false);
    linked(&mut forges);
    assert_eq!(turn(&mut forges, true), Applied::Stale(1));
    link(&mut forges, task("r1"), 82, Some(true));
    assert_eq!(kept(&forges), (Some(82), false), "its forge closes it");

    let mut queued = delivered(false);
    queued.accept(1, None, 4).unwrap();
    assert_eq!(turn(&mut queued, true), Applied::Stale(1));
}

#[test]
fn a_pull_request_is_typed_by_number_or_address() {
    let read = |text: &str| Typed::read(text).map(|t| (t.number, t.url));
    assert_eq!(read(" 81 "), Ok((81, None)));
    assert_eq!(read("#81"), Ok((81, None)));
    for at in [
        URL.to_string(),
        format!("{URL}/files?w=1"),
        format!("{URL}#c"),
    ] {
        assert_eq!(read(&at), Ok((81, Some(URL.into()))), "{at}");
    }
    let numbered = "https://forge.test/7/2048/pull/81";
    assert_eq!(read(numbered), Ok((81, Some(numbered.into()))));
    for wrong in [
        "",
        "fix",
        "https://forge.test/7/2048",
        "--web",
        "https://forge.test/o/r",
        "-1",
    ] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_pull_request_of_another_repository_is_refused() {
    static FORGE: Fake = Fake {
        pulls: &[("b", PrState::Merged, "81")],
        ..Fake::SERVING
    };
    static ALL: [&dyn Connector; 1] = [&FORGE];
    let find = |text: &str| {
        Typed::read(text)
            .unwrap()
            .find_blocking(&ALL, Path::new("/r"))
    };
    assert_eq!(find("81").unwrap().number, 81);
    assert!(find(URL).unwrap_err().contains("another repository"));
    assert!(find("82").is_err());
}

fn git(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(ok.status.success(), "{args:?}");
}

/// A worktree at `path`, its record saying `branch` was cut for `issue`.
fn worktree(path: &Path, branch: &str, issue: Option<u64>) -> Worktree {
    Worktree {
        path: path.into(),
        branch: branch.into(),
        issue,
        from: None,
        start: None,
        made_by: crate::project::MadeBy::Split,
        offload: None,
        build_pin: None,
    }
}

/// Which branch is an issue's is the worktree's record to say, else the
/// issue's number on its forge in the branch's name; never a title.
#[test]
fn a_branch_is_an_issues_by_its_record_or_its_forge_number() {
    let mut kept = issues();
    let folder = Path::new("/r-x");
    let cut = |issue: &LocalIssue, branch: &str, worktrees: &[Worktree]| {
        cut_for(issue, folder, branch, worktrees)
    };
    let local = kept.get(1).unwrap().clone();
    let titled = prompt::branch_for(&local);
    assert!(!cut(&local, &titled, &[]), "by its title alone");
    let of = |issue| [worktree(folder, "fix/any", issue)];
    assert!(cut(&local, "fix/any", &of(Some(1))));
    assert!(!cut(&local, "fix/any", &of(Some(2))), "another issue's");
    assert!(!cut(&local, "fix/other", &of(Some(1))), "switched since");
    assert!(!cut(&local, "fix/any", &of(None)));
    let elsewhere = [worktree(Path::new("/r-y"), "fix/any", Some(1))];
    assert!(!cut(&local, "fix/any", &elsewhere));
    // Renamed since: the record holds.
    kept.find_mut(1).unwrap().title = "Sign in again".into();
    assert!(cut(kept.get(1).unwrap(), "fix/any", &of(Some(1))));

    let mut linked = serde_json::to_value(&local).unwrap();
    linked["link"] = serde_json::json!({
        "connector": "GitHub", "key": "42", "reference": "#42", "synced_at": 0,
        "base": {"title": "", "body": "", "labels": [], "open": true},
    });
    let linked: LocalIssue = serde_json::from_value(linked).unwrap();
    for (branch, its) in [
        ("issue/42-an-older-title", true),
        ("issue/42", true),
        ("issue/421-fix", false),
        ("fix/42-login", false),
    ] {
        assert_eq!(cut(&linked, branch, &[]), its, "{branch}");
        assert_eq!(cut(&linked, branch, &of(None)), its, "{branch}");
    }
    assert!(!cut(&linked, "issue/42-fix", &of(Some(1))), "not that one");
}

/// One is linked only when nothing leaves a doubt; what is found otherwise is
/// offered, and nothing merged is ever either.
#[test]
fn a_lookup_links_a_sure_one_and_offers_the_rest() {
    const OWN: &str = "issue/fix-the-login";
    static ONE: Fake = Fake {
        pulls: &[
            (OWN, PrState::Merged, "80"),
            (OWN, PrState::Open, "81"),
            ("feat/x", PrState::Open, "9"),
        ],
        ..Fake::SERVING
    };
    static SEVERAL: Fake = Fake {
        pulls: &[
            (OWN, PrState::Open, "81"),
            (OWN, PrState::Open, "82"),
            (OWN, PrState::Merged, "80"),
        ],
        ..Fake::SERVING
    };
    static OLD: Fake = Fake {
        pulls: &[(OWN, PrState::Merged, "80")],
        ..Fake::SERVING
    };
    static DOWN: Fake = Fake {
        read_fails: Some("offline"),
        ..Fake::SERVING
    };
    static NOT: Fake = Fake {
        serves: Err("no remote"),
        ..Fake::SERVING
    };
    let dir = std::env::temp_dir().join(format!("onehand-pulls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("issues.json");
    std::fs::write(&file, serde_json::to_string(&issues()).unwrap()).unwrap();
    git(&dir, &["init", "-q", "-b", OWN]);
    let recorded = [worktree(&dir, OWN, Some(1))];
    let look = |forge: &'static [&'static dyn Connector], worktrees: &[Worktree]| {
        look_up_blocking(forge, (&dir, &file), 1, &dir, worktrees)
    };
    let offered = |found: Lookup| match found {
        Lookup::Offered(found) => found.iter().map(|pr| pr.number).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    static ONE_: [&dyn Connector; 1] = [&ONE];
    static SEVERAL_: [&dyn Connector; 1] = [&SEVERAL];
    static OLD_: [&dyn Connector; 1] = [&OLD];
    static DOWN_: [&dyn Connector; 1] = [&DOWN];
    static NOT_: [&dyn Connector; 1] = [&NOT];
    assert!(matches!(look(&ONE_, &recorded), Lookup::One(pull) if pull.number == 81));
    assert_eq!(offered(look(&ONE_, &[])), [81], "its title alone");
    assert_eq!(offered(look(&SEVERAL_, &recorded)), [81, 82]);
    assert_eq!(look(&OLD_, &recorded), Lookup::None);
    assert_eq!(look(&DOWN_, &recorded), Lookup::Failed("offline".into()));
    assert_eq!(look(&NOT_, &recorded), Lookup::None);
    // Switched to another branch since: that one's is a person's to confirm.
    git(&dir, &["symbolic-ref", "HEAD", "refs/heads/feat/x"]);
    assert_eq!(offered(look(&ONE_, &recorded)), [9]);
    let _ = std::fs::remove_dir_all(&dir);
}
