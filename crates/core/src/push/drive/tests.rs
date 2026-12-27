use super::*;

fn plan(count: usize) -> Plan {
    Plan {
        branch: "x".into(),
        address: "https://forge.test/o/r".into(),
        commit: "c".into(),
        commits: Vec::new(),
        count,
        new: false,
        behind: 0,
        uncommitted: 0,
        base: false,
    }
}

/// The stop of the one effect asked for.
fn stop(effects: &[Effect]) -> Stop {
    match effects {
        [Effect::Read { stop, .. } | Effect::Send { stop, .. }] => stop.clone(),
        other => panic!("{other:?}"),
    }
}

fn read(drive: &mut PushDrive, stop: Stop, found: Result<Plan, String>) {
    assert_eq!(drive.handle(Input::Read { stop, found }), Vec::new());
}

/// A drive whose form shows `plan`.
fn shown(plan: Plan) -> PushDrive {
    let mut drive = PushDrive::default();
    let reading = stop(&drive.open(Path::new("/p"), StartFrom::Default));
    read(&mut drive, reading, Ok(plan));
    drive
}

#[test]
fn what_landed_is_said_and_the_form_goes() {
    let mut drive = shown(plan(3));
    let sending = stop(&drive.press());
    assert!(drive.press().is_empty(), "one push at a time");
    let sent = Sent::Landed { newer: 1 };
    let said = drive.handle(Input::Sent {
        stop: sending,
        sent,
    });
    let words = "Pushed 3 commits to origin/x · 1 newer commit stays here";
    assert_eq!(said, [Effect::Say(words.into())]);
    assert!(drive.form().is_none());
}

/// Closing the form calls the read off, and its answer is nobody's.
#[test]
fn a_form_closed_while_it_reads_takes_no_answer() {
    let mut drive = PushDrive::default();
    let first = stop(&drive.open(Path::new("/p"), StartFrom::Default));
    drive.cancel();
    assert!(drive.form().is_none() && first.load(Ordering::SeqCst));
    let _ = drive.open(Path::new("/p"), StartFrom::Default);
    read(&mut drive, first, Ok(plan(1)));
    assert!(drive.form().is_some_and(|form| form.reading()));
}

/// Stopped while it sends, the form stays to say what came of it.
#[test]
fn a_push_stopped_keeps_the_form_until_it_is_answered() {
    let mut drive = shown(plan(1));
    let sending = stop(&drive.press());
    drive.cancel();
    assert!(sending.load(Ordering::SeqCst));
    assert!(drive.form().is_some_and(|form| form.stopping()));
    let sent = Sent::Failed("It was stopped".into());
    let _ = drive.handle(Input::Sent {
        stop: sending,
        sent,
    });
    let form = drive.form().unwrap();
    assert_eq!(form.why(), Some("It was stopped"));
    assert!(!form.sending() && !form.stopping());
    assert!(matches!(&drive.press()[..], [Effect::Send { .. }]));
}

/// What stands in the way is on `origin`, so it is read again and shown.
#[test]
fn a_branch_that_moved_meanwhile_is_read_again() {
    let mut drive = shown(plan(1));
    let sending = stop(&drive.press());
    let again = drive.handle(Input::Sent {
        stop: sending,
        sent: Sent::Behind,
    });
    let behind = Plan {
        behind: 2,
        ..plan(1)
    };
    read(&mut drive, stop(&again), Ok(behind));
    assert!(drive.press().is_empty(), "refused");

    // With nothing in the way by then, it still says the last one failed.
    let mut drive = shown(plan(1));
    let sending = stop(&drive.press());
    let again = drive.handle(Input::Sent {
        stop: sending,
        sent: Sent::Behind,
    });
    read(&mut drive, stop(&again), Ok(plan(1)));
    assert_eq!(drive.form().unwrap().why(), Some(OVERTAKEN));
}

#[test]
fn a_read_that_failed_is_tried_again_by_the_button() {
    let mut drive = PushDrive::default();
    let first = stop(&drive.open(Path::new("/p"), StartFrom::Default));
    read(&mut drive, first, Err("no network".into()));
    assert_eq!(drive.form().unwrap().why(), Some("no network"));
    assert!(matches!(&drive.press()[..], [Effect::Read { .. }]));
}
