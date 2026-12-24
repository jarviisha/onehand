//! What of the list is replaced as a checkout changes, and where the line
//! being read goes.

use super::{Body, Item, Lines, Plan, Section};
use crate::view::tests::repository;
use onehand_core::base::StartFrom;
use onehand_core::changes::drive::{ChangesDrive, Effect, Input};
use onehand_core::changes::{File, Text, read_blocking};
use onehand_core::diff::Row;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// One file and its lines as a read finds them, to be made others of: what a
/// version holds is core's alone.
fn sample() -> (File, Text) {
    static SAMPLE: OnceLock<(File, Text)> = OnceLock::new();
    SAMPLE.get_or_init(read_sample).clone()
}

fn read_sample() -> (File, Text) {
    let repo = repository("plan", &[("a.txt", "one\n")]);
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    let mut drive = ChangesDrive::default();
    drive.set_root(&repo);
    let path = PathBuf::from("a.txt");
    for open in [vec![], vec![path.clone()]] {
        for effect in drive.drawn(true, StartFrom::Default, None, open) {
            let Effect::Read { token, ask } = effect else {
                panic!("a read is asked for");
            };
            let (found, took) = read_blocking(&ask);
            let _ = drive.handle(Input::Read { token, found, took });
        }
    }
    let file = drive.listing().expect("read").files[0].clone();
    (file, drive.text(&path).expect("its lines").clone())
}

/// A plan of files, each shut or open on its lines.
fn plan(sample: &(File, Text), files: &[(&str, Option<&[&str]>)]) -> Plan {
    let section = |(path, lines): &(&str, Option<&[&str]>)| Section {
        file: File {
            path: path.into(),
            ..sample.0.clone()
        },
        body: match lines {
            None => Body::Shut,
            Some(lines) => {
                let mut text = sample.1.clone();
                text.rows = lines.iter().map(|l| Row::Context(l.to_string())).collect();
                Body::Open(Lines::of(&text))
            }
        },
    };
    Plan::new(files.iter().map(section).collect())
}

fn line(plan: &Plan, at: usize) -> String {
    match plan.item(at) {
        Some(Item::Line(Row::Context(words))) => words.clone(),
        Some(Item::File) => {
            let path = &plan.file_at(at).expect("a file's row").path;
            path.display().to_string()
        }
        other => format!("{other:?}"),
    }
}

/// Every item of `old`, told `next`'s splices as the list is.
fn spliced(old: &Plan, next: &Plan) -> Vec<String> {
    let all = |plan: &Plan| -> Vec<String> { (0..plan.items).map(|at| line(plan, at)).collect() };
    let (mut items, new) = (all(old), all(next));
    for (gone, come) in old.splices(next) {
        items.splice(gone, new[come].to_vec());
    }
    assert_eq!(items, new);
    items
}

/// Told of the items that differ alone, the list comes to the next plan.
#[test]
fn the_splices_make_one_plan_the_other() {
    let sample = sample();
    let plans = [
        plan(&sample, &[]),
        plan(&sample, &[("b", None)]),
        plan(
            &sample,
            &[("a", None), ("b", Some(&["1", "2", "3"])), ("d", None)],
        ),
        plan(
            &sample,
            &[("b", Some(&["1", "x", "2", "3"])), ("c", Some(&[]))],
        ),
        plan(&sample, &[("b", None), ("c", Some(&["9"])), ("e", None)]),
    ];
    for old in &plans {
        for next in &plans {
            spliced(old, next);
        }
        assert!(old.splices(old).is_empty(), "nothing changed, nothing told");
    }
}

/// The line being read stays the one at the top, wherever it moved.
#[test]
fn a_line_is_followed_through_a_change() {
    let sample = sample();
    let was = ["1", "", "2", "", "3", "", "4", "", "5"];
    let old = plan(&sample, &[("b", Some(&was)), ("c", None)]);
    // The blank before `4`, equal to every other blank.
    let at = 2 + 5;
    let to = |files: &[(&str, Option<&[&str]>)]| {
        let next = plan(&sample, files);
        let (to, same) = old.carried(&next, &old.splices(&next), at);
        (
            line(&next, to),
            next.item(to + 1).map(|_| line(&next, to + 1)),
            same,
        )
    };
    let four = (String::new(), Some("4".to_string()), true);
    // Files come in above, and lines above it in its own file.
    let long = ["0", "1", "", "2", "", "3", "", "4", "", "5"];
    assert_eq!(to(&[("a", None), ("b", Some(&was)), ("c", None)]), four);
    assert_eq!(to(&[("b", Some(&long)), ("c", None)]), four);
    // Changed on both sides at once, so it lies inside what is replaced.
    let both = ["0", "", "2", "", "3", "", "4", "", "6"];
    assert_eq!(to(&[("b", Some(&both)), ("c", None)]), four);
}

/// Gone, it gives its place to what its file has nearest; its file gone or
/// shut, to the next file's row or its own.
#[test]
fn a_line_that_is_gone_gives_its_place_to_the_nearest() {
    let sample = sample();
    let old = plan(&sample, &[("b", Some(&["1", "2", "3", "4"])), ("c", None)]);
    let to = |at: usize, files: &[(&str, Option<&[&str]>)]| {
        let next = plan(&sample, files);
        let (to, same) = old.carried(&next, &old.splices(&next), at);
        assert!(!same);
        line(&next, to)
    };
    let (two, four) = (3, 5);
    assert_eq!(to(two, &[("b", Some(&["1", "3", "4"])), ("c", None)]), "3");
    assert_eq!(to(four, &[("b", Some(&["1", "2", "3"])), ("c", None)]), "3");
    assert_eq!(to(two, &[("b", None), ("c", None)]), "b");
    assert_eq!(to(two, &[("a", None), ("c", None)]), "c");
    assert_eq!(to(two, &[("a", None), ("b", None)]), "b");
}

/// What an open file holds, item by item, past the cap too.
#[test]
fn an_open_file_shows_its_lines_and_what_the_cap_left_out() {
    let sample = sample();
    let empty = plan(&sample, &[("b", Some(&[]))]);
    let items: Vec<_> = (0..empty.items).filter_map(|at| empty.item(at)).collect();
    assert_eq!(items, [Item::File, Item::Tools, Item::Nothing]);
    assert_eq!(empty.item(3), None);

    let many = vec!["x"; onehand_core::changes::LINES_SHOWN + 3];
    let long = plan(&sample, &[("b", Some(&many)), ("c", None)]);
    let cut = 2 + onehand_core::changes::LINES_SHOWN;
    assert_eq!(long.item(cut), Some(Item::Cut(3)));
    assert_eq!(
        long.file_at(cut + 1).map(|f| f.path.as_path()),
        Some(Path::new("c"))
    );
    assert_eq!(long.row_of(Path::new("c")), Some(cut + 1));
}
