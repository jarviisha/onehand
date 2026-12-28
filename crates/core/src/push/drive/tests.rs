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
        into: Some("main".into()),
        chosen: None,
    }
}

/// The stop of the one effect asked for.
fn stop(effects: &[Effect]) -> Stop {
    match effects {
        [Effect::Read { stop, .. } | Effect::Send { stop, .. } | Effect::Open { stop, .. }] => {
            stop.clone()
        }
        other => panic!("{other:?}"),
    }
}

fn press(drive: &mut PushDrive) -> Vec<Effect> {
    drive.press("Title".into(), "Body".into())
}

/// The reading of its pull request that what is found asks for.
fn read(drive: &mut PushDrive, stop: Stop, found: Result<Plan, String>) -> Option<Stop> {
    match &drive.handle(Input::Read { stop, found })[..] {
        [Effect::Look { stop, .. }] => Some(stop.clone()),
        [] => None,
        other => panic!("{other:?}"),
    }
}

/// A form showing `plan`, with no pull request open and one wanted.
fn wanting(plan: Plan) -> PushDrive {
    let mut drive = PushDrive::default();
    let reading = stop(&drive.open(Path::new("/p"), StartFrom::Default));
    let looking = read(&mut drive, reading, Ok(plan)).unwrap();
    let standing = Standing::None {
        title: "Title".into(),
        body: String::new(),
    };
    let filled = drive.handle(Input::Looked {
        stop: looking,
        standing,
    });
    assert!(matches!(&filled[..], [Effect::Fill { .. }]));
    assert!(!drive.form().unwrap().wanted(), "off until asked for");
    drive.want(true);
    drive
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
    let sending = stop(&press(&mut drive));
    assert!(press(&mut drive).is_empty(), "one push at a time");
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
    let sending = stop(&press(&mut drive));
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
    assert!(matches!(&press(&mut drive)[..], [Effect::Send { .. }]));
}

/// What stands in the way is on `origin`, so it is read again and shown.
#[test]
fn a_branch_that_moved_meanwhile_is_read_again() {
    let mut drive = shown(plan(1));
    let sending = stop(&press(&mut drive));
    let again = drive.handle(Input::Sent {
        stop: sending,
        sent: Sent::Behind,
    });
    let behind = Plan {
        behind: 2,
        ..plan(1)
    };
    read(&mut drive, stop(&again), Ok(behind));
    assert!(press(&mut drive).is_empty(), "refused");

    // With nothing in the way by then, it still says the last one failed.
    let mut drive = shown(plan(1));
    let sending = stop(&press(&mut drive));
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
    assert!(matches!(&press(&mut drive)[..], [Effect::Read { .. }]));
}

/// The push first, then its draft, both said at once.
#[test]
fn the_draft_wanted_is_opened_once_the_push_landed() {
    let mut drive = wanting(plan(2));
    let sending = stop(&press(&mut drive));
    let opening = drive.handle(Input::Sent {
        stop: sending,
        sent: Sent::Landed { newer: 0 },
    });
    let form = drive.form().unwrap();
    assert!(form.opening());
    drive.cancel();
    assert!(drive.form().is_some(), "nothing calls it off");
    let said = drive.handle(Input::Opened {
        stop: stop(&opening),
        opened: Ok(12),
    });
    let words = "Pushed 2 commits to origin/x · pull request #12 is open";
    assert_eq!(said, [Effect::Say(words.into())]);
    assert!(drive.form().is_none());
}

/// Landed and not opened, the form stays to open it, and sends nothing again.
#[test]
fn a_draft_not_opened_is_tried_again_alone() {
    let mut drive = wanting(plan(2));
    let sending = stop(&press(&mut drive));
    let opening = drive.handle(Input::Sent {
        stop: sending,
        sent: Sent::Landed { newer: 0 },
    });
    let _ = drive.handle(Input::Opened {
        stop: stop(&opening),
        opened: Err("It was not opened".into()),
    });
    let form = drive.form().unwrap();
    assert_eq!(
        form.why(),
        Some("Pushed 2 commits to origin/x. It was not opened")
    );
    assert!(matches!(&press(&mut drive)[..], [Effect::Open { .. }]));
}

/// A push lands with no draft when none is wanted, or none can be.
#[test]
fn a_draft_is_opened_only_where_it_is_wanted_and_can_be() {
    let mut drive = wanting(plan(1));
    assert_eq!(
        drive.form().unwrap().refuses(" ").as_deref(),
        Some("Give the pull request a title")
    );
    drive.want(false);
    assert_eq!(drive.form().unwrap().refuses(" "), None);
    // Wanted before it was read, and one turned out to be open.
    let mut drive = PushDrive::default();
    let reading = stop(&drive.open(Path::new("/p"), StartFrom::Default));
    let looking = read(&mut drive, reading, Ok(plan(1))).unwrap();
    drive.want(true);
    let _ = drive.handle(Input::Looked {
        stop: looking,
        standing: Standing::Several(2),
    });
    let sending = stop(&press(&mut drive));
    let said = drive.handle(Input::Sent {
        stop: sending,
        sent: Sent::Landed { newer: 0 },
    });
    assert!(matches!(&said[..], [Effect::Say(_)]));
}

/// Read again after `origin` moved, the fields keep what the person wrote;
/// and a button that said *Push* only pushes, whatever is read meanwhile.
#[test]
fn a_form_read_again_keeps_the_words_and_the_press() {
    let mut drive = wanting(plan(1));
    let sending = stop(&press(&mut drive));
    let again = drive.handle(Input::Sent {
        stop: sending,
        sent: Sent::Behind,
    });
    let looking = read(&mut drive, stop(&again), Ok(plan(1))).unwrap();
    assert!(!drive.form().unwrap().wanted(), "not known yet");
    let sending = stop(&press(&mut drive));
    let standing = Standing::None {
        title: "Other".into(),
        body: String::new(),
    };
    let filled = drive.handle(Input::Looked {
        stop: looking,
        standing,
    });
    assert_eq!(filled, []);
    let said = drive.handle(Input::Sent {
        stop: sending,
        sent: Sent::Landed { newer: 0 },
    });
    assert!(matches!(&said[..], [Effect::Say(_)]), "{said:?}");
}
