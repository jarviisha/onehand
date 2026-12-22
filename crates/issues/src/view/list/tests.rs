use super::*;
use onehand_core::task::work::{Next, PrSeen, WorkFilter};

/// GitHub's #6 and #12, both open, and a closed draft, read the way the mode
/// reads them: from the file.
fn kept() -> Issues {
    let link = |n: u32| {
        format!(
            r##"{{"connector": "GitHub", "key": "{n}", "reference": "#{n}",
                "base": {{"title": "", "open": true}}}}"##
        )
    };
    let text = format!(
        r#"{{"next": 4, "issues": [
            {{"number": 1, "title": "Fix the footer", "labels": ["bug"], "link": {}}},
            {{"number": 2, "title": "Add search", "link": {}}},
            {{"number": 3, "title": "Old draft", "open": false}}
        ]}}"#,
        link(6),
        link(12)
    );
    load(&text)
}

/// The issues `text`, an issue file, holds.
fn load(text: &str) -> Issues {
    // One file per call: the tests run side by side, and one removing the
    // file another is reading fails that one.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!(
        "onehand-issues-list-{}-{call}.json",
        std::process::id()
    ));
    std::fs::write(&file, text).unwrap();
    let issues = issues::load_blocking(&file).unwrap();
    let _ = std::fs::remove_file(&file);
    issues
}

/// What an issue reads as with no work told of it.
fn reads(issue: &LocalIssue) -> Next {
    issue.next(None, &Default::default(), PrSeen::Unread, 0)
}

fn titles(rows: &[&LocalIssue]) -> Vec<String> {
    rows.iter().map(|issue| issue.title().to_string()).collect()
}

#[test]
fn a_hash_query_narrows_by_reference_and_names_the_exact_one() {
    let issues = kept();
    let by = |query| Narrowing {
        query,
        label: None,
        work: None,
        next: &reads,
    };
    let (rows, open, closed) = listed(&issues, &by("#1"), Showing::Open);
    assert_eq!(titles(&rows), ["Add search"]);
    assert_eq!((open, closed), (1, 0));
    // `#1` is the start of `#12`, not an issue of its own: onehand's own
    // number for the first issue is never matched.
    assert!(named(&issues, "#1").is_none());
    assert_eq!(named(&issues, " #6 ").unwrap().title(), "Fix the footer");
}

#[test]
fn a_word_narrows_by_title_and_the_counts_follow_it() {
    let issues = kept();
    let (rows, open, closed) = listed(
        &issues,
        &Narrowing {
            query: "DRAFT",
            label: None,
            work: None,
            next: &reads,
        },
        Showing::Open,
    );
    assert!(rows.is_empty());
    assert_eq!((open, closed), (0, 1));
}

#[test]
fn a_label_narrows_to_the_issues_carrying_it() {
    let issues = kept();
    let (rows, ..) = listed(
        &issues,
        &Narrowing {
            query: "",
            label: Some("bug"),
            work: None,
            next: &reads,
        },
        Showing::Open,
    );
    assert_eq!(titles(&rows), ["Fix the footer"]);
}

/// The work filter narrows the open issues, and the line under them counts
/// what it left of the open ones; the counts on the picker stay whole.
#[test]
fn the_work_filter_narrows_the_open_issues_and_the_line_counts_it() {
    let issues = load(
        r#"{"next": 5, "issues": [
            {"number": 1, "title": "Fix the build",
             "finished": {"by": {"kind": "session", "conversation": "c"}}},
            {"number": 2, "title": "Add search",
             "held": {"by": {"kind": "session", "conversation": "d"}, "since": 1}},
            {"number": 3, "title": "Tidy up"},
            {"number": 4, "title": "Old draft", "open": false}
        ]}"#,
    );
    let narrowing = Narrowing {
        query: "",
        label: None,
        work: Some(WorkFilter::ToReview),
        next: &reads,
    };
    let (rows, open, closed) = listed(&issues, &narrowing, Showing::Open);
    assert_eq!(titles(&rows), ["Fix the build"]);
    assert_eq!((open, closed), (3, 1));
    assert_eq!(
        showing_line(&issues, &narrowing, Showing::Open, rows.len()).as_deref(),
        Some("Showing 1 of 3 open issues")
    );
    // The closed ones take no work filter.
    let (rows, ..) = listed(&issues, &narrowing, Showing::Closed);
    assert_eq!(titles(&rows), ["Old draft"]);
    assert_eq!(showing_line(&issues, &narrowing, Showing::Closed, 1), None);
}

/// A jump to an issue the work filter would hide drops the filter; one to an
/// issue it lets through, or to a closed one, keeps it.
#[test]
fn a_jump_drops_a_work_filter_only_where_it_would_hide_the_issue() {
    let free = reads(kept().get(1).unwrap());
    let not_queued = Some(WorkFilter::NotQueued);
    assert_eq!(after_jump(Some(WorkFilter::AtWork), Some(&free)), None);
    assert_eq!(after_jump(not_queued, Some(&free)), not_queued);
    assert_eq!(after_jump(not_queued, None), not_queued);
    assert_eq!(after_jump(None, Some(&free)), None);
}

/// The filter bar drops its words under the threshold and keeps them at and
/// past it; a tab not measured yet draws as though there were room.
#[test]
fn the_filter_bar_drops_its_words_where_it_is_narrow() {
    assert!(!bar_worded(rems(24.)));
    assert!(!bar_worded(rems(BAR_WORDS_MIN.0 - 0.1)));
    assert!(bar_worded(BAR_WORDS_MIN));
    assert!(bar_worded(rems(f32::INFINITY)));
}
