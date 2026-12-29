use super::super::tests::merging;
use super::*;

const URL: &str = "https://forge.test/o/r/pull/7";

fn stop(effects: &[Effect]) -> Stop {
    match effects {
        [Effect::Read { stop, .. } | Effect::Merge { stop, .. }] => stop.clone(),
        other => panic!("{other:?}"),
    }
}

fn read(drive: &mut MergeDrive, stop: Stop, found: Result<Merging, String>) {
    assert_eq!(drive.handle(Input::Read { stop, found }), Vec::new());
}

/// A drive whose form shows `shown`.
fn showing(shown: Merging) -> MergeDrive {
    let mut drive = MergeDrive::default();
    let reading = stop(&drive.open(Path::new("/p"), URL));
    read(&mut drive, reading, Ok(shown));
    drive
}

#[test]
fn one_merged_is_said_and_read_again_by_who_shows_it() {
    let mut drive = showing(merging());
    assert_eq!(drive.form().unwrap().way(), Some(Way::Squash));
    drive.pick(Way::Merge);
    assert_eq!(
        drive.form().unwrap().way(),
        Some(Way::Squash),
        "not allowed"
    );
    drive.pick(Way::Rebase);
    let pressed = drive.press();
    assert!(matches!(
        &pressed[..],
        [Effect::Merge {
            way: Way::Rebase,
            ..
        }]
    ));
    drive.cancel();
    assert!(drive.form().is_some() && drive.press().is_empty());
    let said = drive.handle(Input::Came {
        stop: stop(&pressed),
        came: Came::Merged,
    });
    let words = "Merged #7 Fix login".to_string();
    assert_eq!(
        said,
        [Effect::Say(Say::Merged(words)), Effect::Refresh(URL.into())]
    );
    assert!(drive.form().is_none());
}

/// Its branch having moved on, what it is now is shown before anything else
/// is merged, the way picked kept.
#[test]
fn one_that_moved_on_is_shown_again_first() {
    let mut drive = showing(merging());
    drive.pick(Way::Rebase);
    let merging_it = stop(&drive.press());
    let again = drive.handle(Input::Came {
        stop: merging_it,
        came: Came::Moved,
    });
    let mut moved = merging();
    moved.pull.head = "d".into();
    read(&mut drive, stop(&again), Ok(moved));
    let form = drive.form().unwrap();
    assert_eq!((form.why(), form.way()), (Some(MOVED), Some(Way::Rebase)));
    let pressed = drive.press();
    assert!(matches!(&pressed[..], [Effect::Merge { shown, .. }] if shown.pull.head == "d"));
}

#[test]
fn what_refuses_or_fails_keeps_the_form() {
    let mut conflicting = merging();
    conflicting.pull.conflicting = true;
    assert!(showing(conflicting).press().is_empty());

    let mut drive = showing(merging());
    let sent = stop(&drive.press());
    let again = drive.handle(Input::Came {
        stop: sent,
        came: Came::Failed("no".into()),
    });
    // Closed meanwhile, it is shown so, with nothing left to press.
    let mut closed = merging();
    closed.pull.state = PrState::Closed;
    let found = Input::Read {
        stop: stop(&again),
        found: Ok(closed),
    };
    assert_eq!(drive.handle(found), [Effect::Refresh(URL.into())]);
    assert_eq!(drive.form().unwrap().why(), Some("no"));
    assert!(drive.press().is_empty());

    let mut drive = MergeDrive::default();
    let first = stop(&drive.open(Path::new("/p"), URL));
    read(&mut drive, first.clone(), Err("no network".into()));
    assert!(matches!(&drive.press()[..], [Effect::Read { .. }]));
    drive.cancel();
    read(&mut drive, first, Ok(merging()));
    assert!(drive.form().is_none(), "closed, it takes no answer");
}

/// One a queue took is said to wait there, not to be merged.
#[test]
fn one_queued_is_said_to_wait() {
    let mut queued = merging();
    queued.queue = true;
    queued.ways.clear();
    let mut drive = showing(queued);
    let sent = stop(&drive.press());
    let said = drive.handle(Input::Came {
        stop: sent,
        came: Came::Taken,
    });
    let words = "Queued to merge: #7 Fix login".to_string();
    assert_eq!(said[0], Effect::Say(Say::Waits(words)));
}

/// A draft's press marks it ready and merges nothing; read again, the next
/// press merges it, the way picked before kept.
#[test]
fn a_draft_is_marked_ready_first_and_merged_by_a_press_of_its_own() {
    let mut draft = merging();
    draft.pull.draft = true;
    let mut drive = showing(draft.clone());
    drive.pick(Way::Rebase);
    for (readied, found, why) in [
        (Err("no".to_string()), draft, Some("no")),
        // Said not to be, and read as ready since.
        (Err("no".to_string()), merging(), None),
    ] {
        let pressed = drive.press();
        let [Effect::Ready { url, stop, .. }] = &pressed[..] else {
            panic!("{pressed:?}");
        };
        assert_eq!(url, URL);
        assert!(drive.press().is_empty());
        drive.cancel();
        let late = Input::Readied {
            stop: Stop::default(),
            readied: Ok(()),
        };
        assert!(drive.handle(late).is_empty(), "another form's");
        let again = drive.handle(Input::Readied {
            stop: stop.clone(),
            readied,
        });
        let [Effect::Read { stop, .. }, Effect::Refresh(at)] = &again[..] else {
            panic!("{again:?}");
        };
        assert_eq!(at, URL);
        assert!(drive.press().is_empty(), "not until it is read");
        read(&mut drive, stop.clone(), Ok(found));
        assert_eq!(drive.form().unwrap().why(), why);
    }
    let pressed = drive.press();
    assert!(matches!(
        &pressed[..],
        [Effect::Merge {
            way: Way::Rebase,
            ..
        }]
    ));
}
