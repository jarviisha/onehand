use super::*;
use crate::base::Base;
use crate::changes::{Lines, Place, Seen, Totals, Version};
use crate::diff::Row;

fn drive() -> ChangesDrive {
    let mut drive = ChangesDrive::default();
    drive.set_root(Path::new("/p"));
    drive
}

fn listing(files: usize) -> Arc<Listing> {
    Arc::new(Listing {
        place: Place {
            top: "/p".into(),
            within: PathBuf::new(),
            default: None,
        },
        comparison: Comparison::Uncommitted,
        base: None,
        files: Vec::new(),
        totals: Totals {
            files,
            ..Totals::default()
        },
        seen: Seen {
            from: "c".into(),
            head: None,
            status: Vec::new(),
            stamps: HashMap::new(),
            settled: true,
            counted: HashMap::new(),
        },
    })
}

fn text(words: &str, settled: bool) -> Text {
    Text {
        version: Version {
            from: words.into(),
            was: None,
            modes: (0, 0),
            disk: None,
        },
        settled,
        rows: vec![Row::Added(words.into())],
    }
}

fn found(listing: Option<Arc<Listing>>, texts: &[(&str, Text)]) -> Result<Reading, Miss> {
    let texts = texts.iter().map(|(path, text)| (path.into(), text.clone()));
    Ok(Reading {
        listing,
        texts: texts.collect(),
    })
}

fn drawn(drive: &mut ChangesDrive, open: &[&str]) -> Vec<Effect> {
    let open = open.iter().map(PathBuf::from).collect();
    drive.drawn(true, StartFrom::Default, None, open)
}

/// The one read `effects` asks for.
fn reads(effects: Vec<Effect>) -> (u64, Ask) {
    let mut asked = effects.into_iter().filter_map(|effect| match effect {
        Effect::Read { token, ask } => Some((token, *ask)),
        Effect::Arm { .. } | Effect::Redraw => None,
    });
    let one = asked.next().expect("no read was asked for");
    assert!(asked.next().is_none(), "two reads at once");
    one
}

/// Whether `effects` draw the view, and the pause they arm.
fn landed(effects: Vec<Effect>) -> (bool, Option<(u64, Duration)>) {
    let mut said = (false, None);
    for effect in effects {
        match effect {
            Effect::Redraw => said.0 = true,
            Effect::Arm { token, after } => said.1 = Some((token, after)),
            Effect::Read { .. } => panic!("a read out of nowhere"),
        }
    }
    said
}

fn answer(drive: &mut ChangesDrive, token: u64, found: Result<Reading, Miss>) -> Vec<Effect> {
    let took = Duration::from_millis(20);
    drive.handle(Input::Read { token, found, took })
}

/// Read once, `files` found, and the clock's next ring.
fn settled(drive: &mut ChangesDrive, open: &[&str]) -> u64 {
    let (token, _) = reads(drawn(drive, open));
    let (_, armed) = landed(answer(drive, token, found(Some(listing(1)), &[])));
    armed.expect("the clock runs").0
}

/// A view nobody draws reads nothing: the clock only asks it to draw, once.
#[test]
fn a_read_is_made_as_the_view_is_drawn() {
    let mut drive = drive();
    assert!(drive.waiting());
    let token = settled(&mut drive, &[]);
    assert!(!drive.waiting());
    assert!(drawn(&mut drive, &[]).is_empty(), "nothing is due yet");
    let rung = drive.handle(Input::Elapsed { token });
    assert_eq!(landed(rung), (true, None));
    let (_, ask) = reads(drawn(&mut drive, &[]));
    assert!(ask.before.is_some(), "it carries what was found");
}

/// The pause runs from the read's end: two seconds in front, ten behind,
/// never under ten times what the read took.
#[test]
fn a_slow_repository_is_read_less_often() {
    for (front, took, pause) in [
        (true, 20, 2_000),
        (false, 20, 10_000),
        (true, 900, 9_000),
        (false, 1_500, 15_000),
    ] {
        let mut drive = drive();
        let (token, _) = reads(drive.drawn(front, StartFrom::Default, None, Vec::new()));
        let (_, armed) = landed(drive.handle(Input::Read {
            token,
            found: found(Some(listing(1)), &[]),
            took: Duration::from_millis(took),
        }));
        let armed = armed.map(|(_, after)| after);
        assert_eq!(armed, Some(Duration::from_millis(pause)));
    }
}

/// An answer that says nothing new draws nothing, and the clock goes on.
#[test]
fn an_answer_equal_to_the_last_draws_nothing() {
    let mut drive = drive();
    let token = settled(&mut drive, &[]);
    for next in [None, Some(listing(1))] {
        drive.look_again();
        let (token, _) = reads(drawn(&mut drive, &[]));
        let (redraw, armed) = landed(answer(&mut drive, token, found(next, &[])));
        assert!(!redraw && armed.is_some());
    }
    assert!(drive.handle(Input::Elapsed { token }).is_empty(), "stale");
    drive.look_again();
    let (token, _) = reads(drawn(&mut drive, &[]));
    let more = answer(&mut drive, token, found(Some(listing(2)), &[]));
    assert!(landed(more).0);
}

/// Another folder or comparison is read at once, and the answer to the
/// question before it is dropped.
#[test]
fn an_answer_to_the_question_before_is_dropped() {
    let mut drive = drive();
    let (first, _) = reads(drawn(&mut drive, &[]));
    assert!(drawn(&mut drive, &[]).is_empty(), "one at a time");
    drive.compare(Comparison::Base);
    let (second, ask) = reads(drawn(&mut drive, &[]));
    assert_eq!(ask.comparison, Comparison::Base);
    assert!(answer(&mut drive, first, found(Some(listing(9)), &[])).is_empty());
    assert!(drive.listing().is_none());
    drive.set_root(Path::new("/q"));
    assert!(answer(&mut drive, second, found(Some(listing(9)), &[])).is_empty());
    let (_, ask) = reads(drawn(&mut drive, &[]));
    assert_eq!(ask.root, Path::new("/q"));
    assert_eq!(drive.comparison(), Comparison::Base, "the pick is kept");
    drive.forget_root(Path::new("/q"));
    assert!(drawn(&mut drive, &[]).is_empty());
}

/// The base chosen anew asks anew only where it is compared with.
#[test]
fn another_base_is_read_only_where_it_counts() {
    let base = |branch: &str| {
        StartFrom::Branch(Base {
            remote: None,
            branch: branch.into(),
        })
    };
    let mut drive = drive();
    settled(&mut drive, &[]);
    assert!(drive.drawn(true, base("dev"), None, Vec::new()).is_empty());
    assert_eq!(drive.base().as_deref(), Some("dev"));
    drive.compare(Comparison::Base);
    let (token, _) = reads(drive.drawn(true, base("dev"), None, Vec::new()));
    let _ = answer(&mut drive, token, found(Some(listing(1)), &[]));
    let (_, ask) = reads(drive.drawn(true, base("next"), None, Vec::new()));
    assert_eq!(ask.base, base("next"));
    assert!(ask.before.is_none());
}

/// A file opened is read at once, or as soon as the read under way ends;
/// what is held of it is told to the next read while it can be told from a
/// later version, and let go once the file is shut.
#[test]
fn an_opened_file_is_read_at_once() {
    let mut drive = drive();
    let (token, _) = reads(drawn(&mut drive, &[]));
    assert!(drawn(&mut drive, &["a"]).is_empty());
    let (redraw, _) = landed(answer(&mut drive, token, found(None, &[])));
    assert!(redraw, "so that it is read");
    let (token, ask) = reads(drawn(&mut drive, &["a"]));
    assert_eq!(ask.open, [(PathBuf::from("a"), None)]);
    let texts = [("a", text("one", false))];
    assert!(landed(answer(&mut drive, token, found(None, &texts))).0);
    assert!(drawn(&mut drive, &["a"]).is_empty());

    drive.look_again();
    let (token, ask) = reads(drawn(&mut drive, &["a"]));
    assert_eq!(ask.open[0].1, None, "it cannot be told from a later one");
    let texts = [("a", text("one", true))];
    let same = answer(&mut drive, token, found(None, &texts));
    assert!(!landed(same).0, "read again, and the same");

    drive.look_again();
    let (token, ask) = reads(drawn(&mut drive, &["a"]));
    assert!(ask.open[0].1.is_some());
    let _ = answer(&mut drive, token, found(None, &[]));
    assert!(drawn(&mut drive, &[]).is_empty());
    assert!(drive.text(Path::new("a")).is_none());
}

/// A read that fails keeps the last answer and is said the third time
/// running, or at once where there is nothing to keep or the person asked.
#[test]
fn a_failure_is_said_once_it_stands() {
    let failed = || Err(Miss::Failed("gone".into()));
    let again = |drive: &mut ChangesDrive| {
        drive.look_again();
        let (token, _) = reads(drawn(drive, &[]));
        landed(answer(drive, token, failed())).0
    };
    let mut first = drive();
    assert!(again(&mut first));
    assert_eq!(first.failed(), Some("gone"));

    let mut drive = drive();
    settled(&mut drive, &[]);
    assert!(!again(&mut drive) && !again(&mut drive));
    assert_eq!(drive.failed(), None);
    assert!(again(&mut drive));
    assert_eq!(drive.failed(), Some("gone"));
    assert!(drive.listing().is_some());
    drive.look_again();
    let (token, _) = reads(drawn(&mut drive, &[]));
    assert!(landed(answer(&mut drive, token, found(None, &[]))).0);
    assert_eq!(drive.failed(), None);

    drive.refresh();
    let (token, ask) = reads(drawn(&mut drive, &[]));
    assert!(ask.before.is_none(), "it keeps nothing");
    assert!(landed(answer(&mut drive, token, failed())).0);
    assert_eq!(drive.failed(), Some("gone"));
}

/// Asked for while a read is out, a read afresh is made after it, and the
/// one that was out does not stand for it.
#[test]
fn a_refresh_during_a_read_is_not_lost() {
    let mut drive = drive();
    settled(&mut drive, &[]);
    drive.look_again();
    let (token, ask) = reads(drawn(&mut drive, &[]));
    assert!(ask.before.is_some() && !drive.refreshing());
    drive.refresh();
    let (redraw, _) = landed(answer(&mut drive, token, found(None, &[])));
    assert!(redraw && drive.refreshing(), "drawn, to be read again");
    let (token, ask) = reads(drawn(&mut drive, &[]));
    assert!(ask.before.is_none() && drive.refreshing());
    drive.refresh();
    let _ = answer(&mut drive, token, found(Some(listing(1)), &[]));
    assert!(!drive.refreshing());
    assert!(drawn(&mut drive, &[]).is_empty(), "asked twice, read once");
}

/// One that ran long is no file taken away as git looked, and the next is
/// long in coming: it is said the first time.
#[test]
fn a_slow_reads_failure_is_said_at_once() {
    let mut drive = drive();
    settled(&mut drive, &[]);
    drive.look_again();
    let (token, _) = reads(drawn(&mut drive, &[]));
    let took = Duration::from_secs(30);
    let found = Err(Miss::Failed("git took too long".into()));
    let _ = drive.handle(Input::Read { token, found, took });
    assert_eq!(drive.failed(), Some("git took too long"));
}

/// The default branch keeps its name while another comparison is read.
#[test]
fn the_bases_name_stands_over_a_change_of_comparison() {
    let mut drive = drive();
    let (token, _) = reads(drawn(&mut drive, &[]));
    let mut known = listing(1);
    Arc::make_mut(&mut known).place.default = Some(Base::origin("main".into()));
    let _ = answer(&mut drive, token, found(Some(known), &[]));
    // Another base chosen, and let go again, leaves it known.
    let chosen = StartFrom::Branch(Base::origin("dev".into()));
    let _ = drive.drawn(true, chosen, None, Vec::new());
    assert_eq!(drive.base().as_deref(), Some("origin/dev"));
    let _ = drawn(&mut drive, &[]);
    assert_eq!(drive.base().as_deref(), Some("origin/main"));
    drive.compare(Comparison::Base);
    assert!(drive.listing().is_none());
    assert_eq!(drive.base().as_deref(), Some("origin/main"));
    drive.set_root(Path::new("/elsewhere"));
    assert_eq!(drive.base(), None);
}

/// A refusal stands in the list's place until a read finds otherwise.
#[test]
fn a_refusal_takes_the_lists_place() {
    let mut drive = drive();
    settled(&mut drive, &[]);
    drive.look_again();
    let (token, _) = reads(drawn(&mut drive, &[]));
    let refused = Err(Miss::Refused(Refusal::NoBase));
    assert!(landed(answer(&mut drive, token, refused)).0);
    assert_eq!(drive.refused(), Some(&Refusal::NoBase));
    assert!(drive.listing().is_none() && !drive.waiting());
    drive.look_again();
    let (token, _) = reads(drawn(&mut drive, &[]));
    let _ = answer(&mut drive, token, found(Some(listing(1)), &[]));
    assert!(drive.refused().is_none());
}

/// Counts are said as a floor while a file is not counted.
#[test]
fn what_the_counts_leave_out_is_said() {
    let totals = Totals {
        files: 9,
        unread: 2,
        not_yet: 1,
        ..Totals::default()
    };
    let said = totals.left_out();
    assert_eq!(
        said.as_deref(),
        Some("2 binary or too large, 1 not counted yet")
    );
    assert_eq!(Totals::default().left_out(), None);
    assert_eq!(Lines::NotYet.words(), None);
}

/// Another session on screen is another question where the comparison is with
/// its start, and none anywhere else.
#[test]
fn another_session_is_read_only_where_it_counts() {
    let at = |at| Some(Began::At(crate::git::start::Start { at, stood: None }));
    let draw = |drive: &mut ChangesDrive, session| {
        drive.drawn(true, StartFrom::Default, session, Vec::new())
    };
    let mut drive = drive();
    settled(&mut drive, &[]);
    assert!(draw(&mut drive, at(1)).is_empty());
    drive.compare(Comparison::Session);
    let (token, ask) = reads(draw(&mut drive, at(1)));
    assert_eq!(ask.session, at(1));
    let _ = answer(&mut drive, token, found(Some(listing(1)), &[]));
    assert!(draw(&mut drive, at(1)).is_empty());
    let (_, ask) = reads(draw(&mut drive, at(2)));
    assert_eq!(ask.session, at(2));
    assert!(ask.before.is_none(), "what was found was of the one before");
}
