use super::*;
use crate::project::MadeBy;
use std::sync::atomic::Ordering;

fn p(path: &str) -> PathBuf {
    PathBuf::from(path)
}

fn point() -> Point {
    Point {
        name: "origin/main".into(),
        commit: "1f2e3d".into(),
        into: None,
    }
}

fn worktree() -> Worktree {
    Worktree {
        path: p("/a-x"),
        branch: "feat/x".into(),
        issue: None,
        from: Some("origin/main".into()),
        start: Some("1f2e3d".into()),
        made_by: MadeBy::Split,
        offload: None,
        build_pin: None,
    }
}

fn made() -> Made {
    Made {
        folders: vec![p("/a-w")],
        branch: "feat/x".into(),
        start: point(),
        failed: None,
    }
}

/// The form up for the project at `/a`.
fn split() -> SplitDrive {
    let mut drive = SplitDrive::default();
    drive.open(p("/a"), "a".into(), Some(p("/w")), None);
    drive
}

/// The form up for the worktree at hand `/a-w`.
fn here() -> SplitDrive {
    let mut drive = SplitDrive::default();
    drive.open(p("/a"), "a".into(), None, Some((p("/a-w"), "w".into())));
    drive
}

/// Press for `feat/x`, and what stops what it fetches.
fn press(drive: &mut SplitDrive) -> Stop {
    let effect = drive.commit("feat/x".into(), StartFrom::Default);
    match effect.expect("settles first") {
        Effect::Settle { stop, .. } | Effect::SettleHere { stop, .. } => stop,
        other @ (Effect::Cut { .. }
        | Effect::Switch { .. }
        | Effect::Keep { .. }
        | Effect::Open { .. }
        | Effect::Switched(_)) => panic!("{other:?}"),
    }
}

fn refused(way: Option<WayOn>) -> Result<Point, Unsettled> {
    let why = "no".into();
    Err(Unsettled::Refused { why, way })
}

fn error(drive: &SplitDrive) -> Option<&str> {
    drive.form().expect("up").error.as_deref()
}

#[test]
fn a_press_settles_then_cuts_then_opens() {
    let mut drive = split();
    drive.pick_base(StartFrom::Current);
    let effect = drive.commit("feat/x".into(), StartFrom::Default);
    let Some(Effect::Settle {
        root,
        branch,
        parent,
        from,
        stop,
    }) = effect
    else {
        panic!("{effect:?}");
    };
    assert_eq!((root, branch.as_str()), (p("/a"), "feat/x"));
    assert_eq!((parent, from), (Some(p("/w")), StartFrom::Current));
    assert_eq!(drive.commit("feat/x".into(), StartFrom::Default), None);
    // What is under way was asked for as the form then stood.
    drive.pick_parent(p("/elsewhere"));
    drive.pick_base(StartFrom::Default);
    let cut = Effect::Cut {
        root: p("/a"),
        branch: "feat/x".into(),
        parent: Some(p("/w")),
        start: Some(point()),
    };
    assert_eq!(drive.settled(&stop, Ok(point())), Some(cut));
    assert_eq!(drive.form().unwrap().from, Some(StartFrom::Current));
    let opened = Effect::Open {
        root: p("/a"),
        worktree: worktree(),
    };
    assert_eq!(drive.cut(&p("/a"), Ok(worktree()), true), Some(opened));
    assert!(drive.form().is_none(), "and it closes");
}

#[test]
fn one_here_settles_then_switches_there() {
    let mut drive = here();
    let stop = press(&mut drive);
    let switch = Effect::Switch {
        folder: p("/a-w"),
        branch: "feat/x".into(),
        start: point(),
    };
    assert_eq!(drive.settled(&stop, Ok(point())), Some(switch));
    // Another folder's answer is said, and closes nothing here.
    let other = drive.switched(&p("/b-w"), Ok(made()));
    assert_eq!(other, Some(Effect::Switched(made())));
    assert_eq!(drive.switched(&p("/b-w"), Err("no".into())), None);
    assert_eq!(error(&drive), None);
    let said = drive.switched(&p("/a-w"), Ok(made()));
    assert_eq!(said, Some(Effect::Switched(made())));
    assert!(drive.form().is_none());
}

#[test]
fn a_name_git_refuses_is_said_before_anything_is_fetched() {
    let mut drive = split();
    assert_eq!(drive.commit(String::new(), StartFrom::Default), None);
    assert_eq!(error(&drive), Some("Give the branch a name."));
    assert!(!drive.form().unwrap().press.under_way());
    drive.typed();
    assert_eq!(error(&drive), None);
}

/// The first cancel calls the fetch off and keeps the form; what comes back
/// after it is not the next press's.
#[test]
fn a_cancel_calls_the_fetch_off_and_the_next_closes() {
    for mut drive in [split(), here()] {
        let first = press(&mut drive);
        drive.cancel();
        assert!(first.load(Ordering::SeqCst), "stopped");
        assert!(!drive.form().expect("still up").press.under_way());
        assert_eq!(drive.settled(&first, refused(None)), None);
        assert_eq!(error(&drive), None);
        let second = press(&mut drive);
        assert_eq!(drive.settled(&first, Ok(point())), None);
        assert!(drive.form().unwrap().press.settling());
        assert!(drive.settled(&second, Ok(point())).is_some());
        drive.cancel();
        assert!(drive.form().is_some(), "git cannot be called back");
        assert!(drive.form().unwrap().press.making());
    }
    let mut drive = split();
    drive.cancel();
    assert!(drive.form().is_none());
}

#[test]
fn a_refusal_offers_its_way_on_until_it_is_answered() {
    let stands = Some(WayOn::AsItStands);
    let mut drive = split();
    let stop = press(&mut drive);
    assert_eq!(drive.settled(&stop, refused(stands.clone())), None);
    assert_eq!(error(&drive), Some("no"));
    assert_eq!(drive.form().unwrap().way, stands);
    let cut = Effect::Cut {
        root: p("/a"),
        branch: "feat/x".into(),
        parent: Some(p("/w")),
        start: None,
    };
    assert_eq!(drive.take_way("feat/x".into()), Some(cut));
    assert_eq!(error(&drive), None);
    // Git failing says so on the form, which takes a press again.
    assert_eq!(drive.cut(&p("/a"), Err("no room".into()), true), None);
    assert_eq!(error(&drive), Some("no room"));
    let stop = press(&mut drive);
    drive.settled(&stop, refused(stands));
    drive.pick_parent(p("/v"));
    assert_eq!(error(&drive), None);
    assert_eq!(drive.take_way("feat/x".into()), None, "gone with it");
}

/// The project left while git worked: what it made stands and is recorded.
#[test]
fn what_is_made_for_a_project_gone_is_kept() {
    let mut drive = split();
    let stop = press(&mut drive);
    drive.settled(&stop, Ok(point()));
    drive.forget(&p("/b"));
    assert!(drive.form().is_some());
    drive.forget(&p("/a"));
    assert!(drive.form().is_none());
    let kept = Effect::Keep {
        root: p("/a"),
        worktree: worktree(),
    };
    assert_eq!(drive.cut(&p("/a"), Ok(worktree()), false), Some(kept));
}

/// What was read of one repository is not said of another, and the branch
/// said to stay is the one checked out there now.
#[test]
fn only_the_form_it_was_read_for_takes_what_was_read() {
    let on = |branch: &str| Choices {
        current: Some(branch.into()),
        ..Choices::default()
    };
    let mut drive = here();
    drive.read(&p("/a"), None, None, on("main"));
    drive.read(&p("/b"), Some(&p("/a-w")), None, on("main"));
    assert!(drive.form().unwrap().bases.is_none());
    drive.read(&p("/a"), Some(&p("/a-w")), Some(p("/top")), on("w2"));
    let form = drive.form().unwrap();
    assert_eq!(form.here, Some((p("/a-w"), "w2".into())));
    assert_eq!(form.top, Some(p("/top")));
}
