use super::*;
use crate::workflow::{builtin, Brief, Place};
use std::path::Path;
use std::sync::atomic::Ordering;

/// A run titled `title`, working in `place`.
fn described(title: &str, place: Place) -> Result<Launch, String> {
    let mut template = builtin::all().remove(0);
    template.place = place;
    let brief = Brief {
        title: title.into(),
        body: String::new(),
        instructions: None,
        closes: None,
    };
    Launch::new(&[], Ok(template), brief, Path::new("/a"), None, None)
}

fn cuts(title: &str) -> Launch {
    described(title, Place::Worktree).unwrap()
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
        dir: "/a-go".into(),
        branch: "workflow/go".into(),
        forge: None,
        start: point(),
    }
}

fn opened() -> LaunchDrive {
    let mut drive = LaunchDrive::default();
    drive.open("/a".into());
    drive
}

/// What stops the settling that is all `fx` asks for.
fn stop_of(fx: &[Effect]) -> Stop {
    assert_eq!(fx.len(), 1, "{fx:?}");
    match &fx[0] {
        Effect::Settle { stop, .. } => stop.clone(),
        Effect::Cut { .. }
        | Effect::Close
        | Effect::Keep { .. }
        | Effect::Start(_)
        | Effect::NotCut(_) => panic!("{fx:?}"),
    }
}

fn press(drive: &mut LaunchDrive) -> Stop {
    stop_of(&drive.commit(Ok(cuts("Go")), StartFrom::Default))
}

#[test]
fn one_working_in_the_checkout_starts_at_once() {
    let mut drive = opened();
    let launch = described("Go", Place::Checkout).unwrap();
    let start = Effect::Start(Box::new(launch.clone()));
    let fx = drive.commit(Ok(launch), StartFrom::Default);
    assert_eq!(fx, [Effect::Close, start]);
    assert!(!drive.press().under_way());
}

/// What was written while the base was fetched is what runs.
#[test]
fn one_on_a_branch_settles_then_cuts_then_starts_as_written_last() {
    let mut drive = opened();
    drive.pick_base(StartFrom::Current);
    let fx = drive.commit(Ok(cuts("Go")), StartFrom::Default);
    let stop = &stop_of(&fx);
    let settle = Effect::Settle {
        root: "/a".into(),
        from: StartFrom::Current,
        stop: stop.clone(),
    };
    assert_eq!(fx, [settle]);
    assert!(drive.commit(Ok(cuts("Go")), StartFrom::Default).is_empty());
    assert!(!drive.picks_workflow());
    drive.pick_base(StartFrom::Default);
    assert_eq!(drive.from(), Some(&StartFrom::Current));
    let cut = Effect::Cut {
        root: "/a".into(),
        launch: Box::new(cuts("Better")),
        start: point(),
    };
    assert_eq!(drive.settled(stop, Ok(point()), Ok(cuts("Better"))), [cut]);
    assert!(drive.cancel().is_empty(), "git cannot be called back");
    assert!(drive.press().making());
    let keep = Effect::Keep {
        root: "/a".into(),
        cut: worktree(),
        issue: None,
    };
    let start = Effect::Start(Box::new(cuts("Better").on_worktree(worktree())));
    assert_eq!(
        drive.cut("/a".into(), cuts("Better"), Ok(worktree())),
        [Effect::Close, keep, start]
    );
}

#[test]
fn a_cancel_calls_the_fetch_off_and_the_next_closes() {
    let mut drive = opened();
    let first = press(&mut drive);
    assert!(drive.cancel().is_empty());
    assert!(first.load(Ordering::SeqCst), "stopped");
    let late = Err(Refusal::CalledOff);
    assert!(drive.settled(&first, late, Ok(cuts("Go"))).is_empty());
    assert_eq!(drive.error(), None);
    let second = press(&mut drive);
    assert!(drive
        .settled(&first, Ok(point()), Ok(cuts("Go")))
        .is_empty());
    assert!(drive.press().settling(), "the second still is");
    assert!(!second.load(Ordering::SeqCst));
    drive.cancel();
    assert_eq!(drive.cancel(), [Effect::Close]);
}

#[test]
fn what_cannot_go_is_said_and_starts_nothing() {
    let mut drive = opened();
    let no_title = || described("", Place::Worktree);
    assert!(drive.commit(no_title(), StartFrom::Default).is_empty());
    assert_eq!(drive.error(), Some("Say what to do in the title"));
    // Its title rubbed out while the base was fetched.
    let stop = press(&mut drive);
    assert_eq!(drive.error(), None);
    assert!(drive.settled(&stop, Ok(point()), no_title()).is_empty());
    assert_eq!(drive.error(), Some("Say what to do in the title"));
    assert!(!drive.press().under_way());
    // git failing leaves the launcher up, to be pressed again; what was said
    // of it while the base was fetched is over once it is cut.
    let stop = press(&mut drive);
    drive.commit(no_title(), StartFrom::Default);
    assert!(drive.error().is_some());
    drive.settled(&stop, Ok(point()), Ok(cuts("Go")));
    assert_eq!(drive.error(), None);
    let fx = drive.cut("/a".into(), cuts("Go"), Err("no room".into()));
    assert_eq!(fx, [Effect::NotCut("no room".into())]);
    press(&mut drive);
}

#[test]
fn the_last_copy_is_started_from_only_once_it_is_taken() {
    let mut drive = opened();
    let kept = Kept::of(point(), "1f2e3d, 2d ago");
    let away = || {
        Err(Refusal::NotFetched {
            name: "origin/main".into(),
            why: "no network".into(),
            kept: Some(Box::new(kept.clone())),
        })
    };
    let stop = press(&mut drive);
    assert!(drive.settled(&stop, away(), Ok(cuts("Go"))).is_empty());
    let said = drive.error().unwrap();
    assert!(said.starts_with("origin/main could not"), "{said}");
    assert_eq!(drive.kept(), Some(&kept));
    // Another workflow is not what it was offered for.
    assert!(drive.picks_workflow());
    assert_eq!((drive.error(), drive.kept()), (None, None));
    assert!(!drive.take_kept());
    let stop = press(&mut drive);
    drive.settled(&stop, away(), Ok(cuts("Go")));
    assert!(drive.take_kept());
    assert_eq!(drive.from(), Some(&StartFrom::Kept(kept)));
    drive.open("/b".into());
    assert_eq!(drive.from(), None, "one put up anew is as its project says");
}
