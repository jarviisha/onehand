use super::*;
use crate::connector::memory::Forge;
use crate::issues::Draft;

fn snap(title: &str, open: bool, labels: &[&str]) -> Snapshot {
    Snapshot {
        title: title.to_string(),
        body: String::new(),
        open,
        labels: labels.iter().map(|l| l.to_string()).collect(),
    }
}

#[test]
fn a_field_only_one_side_changed_takes_that_side() {
    let base = snap("a", true, &[]);
    let ours = snap("mine", true, &[]);
    let theirs = snap("a", false, &[]);
    let m = merge(&base, &ours, &theirs);
    assert_eq!(m.merged, snap("mine", false, &[]));
    assert!(m.conflicts.is_empty());
}

#[test]
fn a_field_both_sides_changed_differently_is_a_conflict_and_keeps_ours() {
    let base = snap("a", true, &[]);
    let m = merge(&base, &snap("mine", true, &[]), &snap("theirs", true, &[]));
    assert_eq!(m.conflicts, [Field::Title]);
    assert_eq!(m.merged.title, "mine");
    let same = merge(&base, &snap("x", true, &[]), &snap("x", true, &[]));
    assert!(
        same.conflicts.is_empty(),
        "the same change on both sides agrees"
    );
}

#[test]
fn labels_merge_as_a_set_and_never_conflict() {
    let base = snap("a", true, &["bug", "ui", "old"]);
    let ours = snap("a", true, &["bug", "ui", "mine"]);
    let theirs = snap("a", true, &["bug", "old", "theirs"]);
    let m = merge(&base, &ours, &theirs);
    assert_eq!(m.merged.labels, ["bug", "mine", "theirs"]);
    assert!(m.conflicts.is_empty());
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("onehand-sync-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("issues.json")
}

fn load(file: &Path) -> Issues {
    crate::issues::load_blocking(file).unwrap()
}

fn edit(file: &Path, number: u64, title: &str) {
    crate::issues::update_blocking(file, |issues| {
        let labels = issues.get(number).unwrap().labels.clone();
        issues.edit(
            number,
            Draft {
                title: title.into(),
                labels,
                ..Draft::default()
            },
            5,
        )
    })
    .unwrap();
}

#[test]
fn open_issues_come_in_linked_and_a_second_sync_changes_nothing() {
    let file = scratch("import");
    let root = Path::new("/");
    let forge = Forge::with(vec![
        (7, snap("Crash", true, &["bug"])),
        (8, snap("Closed long ago", false, &[])),
    ]);
    let report = sync_blocking(&file, root, &forge, 1).unwrap().1;
    assert_eq!((report.imported, report.pushed), (1, 0));
    let kept = load(&file);
    let issue = kept.get(1).unwrap();
    assert_eq!(issue.title, "Crash");
    assert_eq!(issue.link.as_ref().unwrap().reference, "#7");

    let again = sync_blocking(&file, root, &forge, 2).unwrap().1;
    assert_eq!(again, Report::default());
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_change_on_either_side_crosses_to_the_other() {
    let file = scratch("cross");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();

    edit(&file, 1, "changed here");
    let report = sync_blocking(&file, root, &forge, 2).unwrap().1;
    assert_eq!(report.pushed, 1);
    assert_eq!(forge.said("7").title, "changed here");

    forge.set("7", snap("changed there", false, &[]));
    let report = sync_blocking(&file, root, &forge, 3).unwrap().1;
    assert_eq!(report.pulled, 1);
    let kept = load(&file);
    assert_eq!(kept.get(1).unwrap().title, "changed there");
    assert!(!kept.get(1).unwrap().open, "closing there closes here");
    // And the history says where and when it closed.
    let last = kept.get(1).unwrap().notes.last().unwrap();
    assert_eq!((last.at, last.text.as_str()), (3, "Closed on Forge"));
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_conflict_moves_nothing_until_a_side_is_picked() {
    let file = scratch("conflict");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();

    edit(&file, 1, "mine");
    forge.set("7", snap("theirs", true, &[]));
    let report = sync_blocking(&file, root, &forge, 2).unwrap().1;
    assert_eq!((report.conflicts, report.pushed, report.pulled), (1, 0, 0));
    assert_eq!(forge.said("7").title, "theirs");
    assert_eq!(load(&file).get(1).unwrap().title, "mine");

    // Keeping mine sends mine on the next sync.
    crate::issues::update_blocking(&file, |issues| issues.resolve(1, true, 3)).unwrap();
    let report = sync_blocking(&file, root, &forge, 4).unwrap().1;
    assert_eq!((report.conflicts, report.pushed), (0, 1));
    assert_eq!(forge.said("7").title, "mine");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn taking_theirs_settles_without_sending_anything() {
    let file = scratch("theirs");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    edit(&file, 1, "mine");
    forge.set("7", snap("theirs", true, &[]));
    sync_blocking(&file, root, &forge, 2).unwrap();

    crate::issues::update_blocking(&file, |issues| issues.resolve(1, false, 3)).unwrap();
    assert_eq!(load(&file).get(1).unwrap().title, "theirs");
    let report = sync_blocking(&file, root, &forge, 4).unwrap().1;
    assert_eq!(report, Report::default());
    assert_eq!(*forge.updates.lock().unwrap(), 0);
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_push_that_fails_is_tried_again_and_never_read_as_their_change() {
    let file = scratch("retry");
    let root = Path::new("/");
    let mut forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    edit(&file, 1, "mine");

    forge.refuse_updates = true;
    let report = sync_blocking(&file, root, &forge, 2).unwrap().1;
    assert_eq!(report.failures.len(), 1);
    assert_eq!(
        load(&file).get(1).unwrap().title,
        "mine",
        "our change is kept"
    );

    forge.refuse_updates = false;
    let report = sync_blocking(&file, root, &forge, 3).unwrap().1;
    assert_eq!(report.pushed, 1);
    assert_eq!(forge.said("7").title, "mine");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn an_issue_gone_from_the_forge_is_kept_here_unlinked_and_said() {
    let file = scratch("gone");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    forge.issues.lock().unwrap().clear();
    sync_blocking(&file, root, &forge, 2).unwrap();
    let kept = load(&file);
    let issue = kept.get(1).unwrap();
    assert!(issue.link.is_none());
    assert!(issue.notes[0].text.contains("no longer on Forge"));
    // Unlinked, it still says where it came from.
    assert_eq!(issue.arrival(), "Brought in from Forge");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn nothing_written_here_leaves_until_it_is_published() {
    let file = scratch("publish");
    let root = Path::new("/");
    let forge = Forge::with(vec![]);
    crate::issues::update_blocking(&file, |issues| {
        issues.create(
            Draft {
                title: "private".into(),
                ..Draft::default()
            },
            1,
        )
    })
    .unwrap();
    sync_blocking(&file, root, &forge, 2).unwrap();
    assert!(forge.issues.lock().unwrap().is_empty());

    assert_eq!(
        publish_blocking(&file, root, &forge, 1),
        Ok("#100".to_string())
    );
    assert_eq!(forge.said("100").title, "private");
    assert!(
        publish_blocking(&file, root, &forge, 1).is_err(),
        "published once"
    );
    let report = sync_blocking(&file, root, &forge, 3).unwrap().1;
    assert_eq!(
        report,
        Report::default(),
        "a published issue is not imported back"
    );
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_forge_line_ending_is_not_an_edit() {
    let theirs = Snapshot {
        body: "one\r\ntwo\r\n".into(),
        ..snap(" a ", true, &[])
    }
    .normalized();
    assert_eq!(theirs.body, "one\ntwo");
    assert_eq!(theirs.title, "a");
}

#[test]
fn taking_theirs_takes_only_what_was_in_conflict() {
    let file = scratch("take-part");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    // Here: a new title and a description. There: another title.
    crate::issues::update_blocking(&file, |issues| {
        issues.edit(
            1,
            Draft {
                title: "mine".into(),
                body: "written here".into(),
                ..Draft::default()
            },
            2,
        )
    })
    .unwrap();
    forge.set("7", snap("theirs", true, &[]));
    sync_blocking(&file, root, &forge, 3).unwrap();

    crate::issues::update_blocking(&file, |issues| issues.resolve(1, false, 4)).unwrap();
    let kept = load(&file);
    let issue = kept.get(1).unwrap();
    assert_eq!(issue.title, "theirs");
    assert_eq!(
        issue.body, "written here",
        "a field nobody disagreed about stays"
    );
    let report = sync_blocking(&file, root, &forge, 5).unwrap().1;
    assert_eq!(report.pushed, 1);
    assert_eq!(forge.said("7").body, "written here");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn labels_in_another_order_are_not_a_change() {
    let file = scratch("order");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &["bug", "ui"]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    forge.set("7", snap("a", true, &["ui", "bug"]));
    assert_eq!(
        sync_blocking(&file, root, &forge, 2).unwrap().1,
        Report::default()
    );
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn an_issue_closed_on_both_sides_is_still_followed() {
    let file = scratch("closed");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    forge.set("7", snap("a", false, &[]));
    sync_blocking(&file, root, &forge, 2).unwrap();
    assert!(!load(&file).get(1).unwrap().open);

    // Renamed there while closed: it still comes across.
    forge.set("7", snap("renamed there", false, &[]));
    sync_blocking(&file, root, &forge, 3).unwrap();
    assert_eq!(load(&file).get(1).unwrap().title, "renamed there");
    // Renamed here while closed: it still goes across.
    edit(&file, 1, "renamed here");
    sync_blocking(&file, root, &forge, 4).unwrap();
    assert_eq!(forge.said("7").title, "renamed here");
    // A closed issue never linked is not brought in.
    forge.issues.lock().unwrap().push(RemoteIssue {
        key: "9".into(),
        reference: "#9".into(),
        snapshot: snap("closed long ago", false, &[]),
    });
    assert_eq!(sync_blocking(&file, root, &forge, 5).unwrap().1.imported, 0);
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn every_write_moves_the_revision_on() {
    let file = scratch("revision");
    let forge = Forge::with(vec![]);
    let (first, _) = crate::issues::update_blocking(&file, |i| {
        i.create(
            Draft {
                title: "a".into(),
                ..Draft::default()
            },
            1,
        )
    })
    .unwrap();
    let (second, _) = sync_blocking(&file, Path::new("/"), &forge, 2).unwrap();
    assert!(second.revision() > first.revision());
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

/// Issue 7, linked and then closed on both sides, with the sync that saw
/// it close settled.
fn closed_and_settled(file: &Path, forge: &Forge) {
    let root = Path::new("/");
    sync_blocking(file, root, forge, 1).unwrap();
    forge.set("7", snap("a", false, &[]));
    sync_blocking(file, root, forge, 2).unwrap();
    assert!(!load(file).get(1).unwrap().open);
}

#[test]
fn a_file_with_no_sync_point_asks_about_a_closed_issue_before_sending_to_it() {
    let file = scratch("no-point");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    closed_and_settled(&file, &forge);
    // As a file written before the sync point existed would read.
    crate::issues::update_blocking(&file, |issues| {
        issues.last_synced = 0;
        Ok(())
    })
    .unwrap();
    forge.set("7", snap("there", false, &[]));
    edit(&file, 1, "here");

    let report = sync_blocking(&file, root, &forge, 3).unwrap().1;
    assert_eq!((report.conflicts, report.pushed), (1, 0));
    assert_eq!(
        forge.said("7").title,
        "there",
        "the forge's edit is not written over"
    );
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_full_open_list_neither_hides_a_closed_edit_nor_stays_cut() {
    let file = scratch("full");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    closed_and_settled(&file, &forge);
    forge
        .issues
        .lock()
        .unwrap()
        .extend((1000..1000 + SYNC_CAP as u64 + 1).map(|n| RemoteIssue {
            key: n.to_string(),
            reference: format!("#{n}"),
            snapshot: snap("x", true, &[]),
        }));
    forge.set("7", snap("renamed there", false, &[]));

    let report = sync_blocking(&file, root, &forge, 3).unwrap().1;
    assert!(report.cut, "more open issues than the cap is said");
    assert_eq!(load(&file).get(1).unwrap().title, "renamed there");
    assert_eq!(
        load(&file).last_synced,
        3,
        "the point moves on, so the next sync is not cut too"
    );
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn labels_that_repeat_are_not_the_same_as_labels_that_differ() {
    let a = snap("t", true, &["a", "a"]);
    let b = snap("t", true, &["a", "b"]);
    assert!(!a.same_as(&b) && !b.same_as(&a));
}

#[test]
fn a_push_that_keeps_failing_does_not_hold_the_sync_point_back() {
    let file = scratch("stuck");
    let root = Path::new("/");
    let mut forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    edit(&file, 1, "mine");
    forge.refuse_updates = true;
    let report = sync_blocking(&file, root, &forge, 2).unwrap().1;
    assert_eq!(report.failures.len(), 1);
    assert_eq!(
        load(&file).last_synced,
        2,
        "a failed push is retried from `base`, not from the point"
    );
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_complete_change_list_spares_asking_about_a_closed_issue_that_did_not_change() {
    let file = scratch("complete");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    closed_and_settled(&file, &forge);
    forge.unchanged.lock().unwrap().push("7".into());
    edit(&file, 1, "renamed here");
    let asked = *forge.lookups.lock().unwrap();

    let report = sync_blocking(&file, root, &forge, 3).unwrap().1;
    assert_eq!(report.pushed, 1);
    assert_eq!(forge.said("7").title, "renamed here");
    assert_eq!(
        *forge.lookups.lock().unwrap(),
        asked,
        "nothing was asked one by one"
    );
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_conflict_settled_keeps_the_result_here() {
    let file = scratch("conflict-state");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    let session = crate::issues::Holder::Session {
        conversation: Some("c1".into()),
    };
    crate::issues::update_blocking(&file, |issues| {
        issues
            .find_mut(1)
            .map(|issue| issue.finish(session, None, false))
    })
    .unwrap();
    let delivered = load(&file).get(1).unwrap().finished().cloned();
    assert!(delivered.is_some());

    edit(&file, 1, "mine");
    forge.set("7", snap("theirs", true, &[]));
    sync_blocking(&file, root, &forge, 3).unwrap();
    assert_eq!(load(&file).get(1).unwrap().finished(), delivered.as_ref());
    crate::issues::update_blocking(&file, |issues| issues.resolve(1, true, 4)).unwrap();
    assert_eq!(load(&file).get(1).unwrap().finished(), delivered.as_ref());
    sync_blocking(&file, root, &forge, 5).unwrap();
    assert_eq!(load(&file).get(1).unwrap().finished(), delivered.as_ref());
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

/// Taking the forge's side of a conflict over the title takes the title
/// alone: what was delivered here stays.
#[test]
fn a_conflict_settled_with_theirs_keeps_the_result_here() {
    let file = scratch("conflict-state-theirs");
    let root = Path::new("/");
    let forge = Forge::with(vec![(7, snap("a", true, &[]))]);
    sync_blocking(&file, root, &forge, 1).unwrap();
    let session = crate::issues::Holder::Session {
        conversation: Some("c1".into()),
    };
    crate::issues::update_blocking(&file, |issues| {
        issues
            .find_mut(1)
            .map(|issue| issue.finish(session, None, false))
    })
    .unwrap();
    let delivered = load(&file).get(1).unwrap().finished().cloned();
    assert!(delivered.is_some());

    edit(&file, 1, "mine");
    forge.set("7", snap("theirs", true, &[]));
    sync_blocking(&file, root, &forge, 3).unwrap();
    crate::issues::update_blocking(&file, |issues| issues.resolve(1, false, 4)).unwrap();
    let kept = load(&file);
    let issue = kept.get(1).unwrap();
    assert_eq!(
        (issue.title.as_str(), issue.finished()),
        ("theirs", delivered.as_ref())
    );
    sync_blocking(&file, root, &forge, 5).unwrap();
    assert_eq!(load(&file).get(1).unwrap().finished(), delivered.as_ref());
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}
