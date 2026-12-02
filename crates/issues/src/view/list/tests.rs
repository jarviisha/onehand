use super::*;
use onehand_core::issues::{OpenAs, State};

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

fn titles(rows: &[&LocalIssue]) -> Vec<String> {
    rows.iter().map(|issue| issue.title().to_string()).collect()
}

#[test]
fn a_hash_query_narrows_by_reference_and_names_the_exact_one() {
    let issues = kept();
    let by = |query| Narrowing {
        query,
        label: None,
        state: None,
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
            state: None,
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
            state: None,
        },
        Showing::Open,
    );
    assert_eq!(titles(&rows), ["Fix the footer"]);
}

/// The state narrows the open issues, and the line under them counts what
/// it left of the open ones; the counts on the switch stay whole.
#[test]
fn a_state_narrows_the_open_issues_and_the_line_counts_it() {
    let issues = load(
        r#"{"next": 5, "issues": [
            {"number": 1, "title": "Fix the build", "open_as": "in_review"},
            {"number": 2, "title": "Add search", "open_as": "ready"},
            {"number": 3, "title": "Tidy up"},
            {"number": 4, "title": "Old draft", "open": false}
        ]}"#,
    );
    let narrowing = Narrowing {
        query: "",
        label: None,
        state: Some(OpenAs::InReview),
    };
    let (rows, open, closed) = listed(&issues, &narrowing, Showing::Open);
    assert_eq!(titles(&rows), ["Fix the build"]);
    assert_eq!((open, closed), (3, 1));
    assert_eq!(
        showing_line(&issues, &narrowing, Showing::Open, rows.len()).as_deref(),
        Some("Showing 1 of 3 open issues")
    );
    // The closed ones take no state.
    let (rows, ..) = listed(&issues, &narrowing, Showing::Closed);
    assert_eq!(titles(&rows), ["Old draft"]);
    assert_eq!(showing_line(&issues, &narrowing, Showing::Closed, 1), None);
}

/// A jump to an issue the state filter would hide drops the filter; one to
/// an issue in it, or to a closed one, keeps it.
#[test]
fn a_jump_drops_a_state_filter_only_where_it_would_hide_the_issue() {
    use onehand_core::issues::ClosedAs;
    let ready = Some(OpenAs::Ready);
    assert_eq!(after_jump(ready, State::Open(OpenAs::New)), None);
    assert_eq!(after_jump(ready, State::Open(OpenAs::Ready)), ready);
    assert_eq!(after_jump(ready, State::Closed(ClosedAs::Done)), ready);
    assert_eq!(after_jump(None, State::Open(OpenAs::New)), None);
}

/// *New issue* drops its word under the threshold and keeps it at and past
/// it; a tab not measured yet draws as though there were room.
#[test]
fn new_issue_drops_its_word_where_the_bar_is_narrow() {
    assert!(!new_issue_worded(rems(24.)));
    assert!(!new_issue_worded(rems(NEW_ISSUE_WORD_MIN.0 - 0.1)));
    assert!(new_issue_worded(NEW_ISSUE_WORD_MIN));
    assert!(new_issue_worded(rems(f32::INFINITY)));
}

/// A row's mark and its words follow how the work in hand stands, for
/// every group: at work, waiting for its place, needing a person, or none;
/// and a closed issue whose work is over carries none, while one whose task
/// still works keeps its mark.
#[test]
fn a_row_is_marked_by_how_its_work_stands() {
    use super::super::detail::work::mark_said;
    use onehand_core::issues::work::{OnIssue, fixture};
    use onehand_core::task::Group;
    let on = |group| {
        let mut worked = fixture::running("1");
        worked.work.group = group;
        OnIssue {
            in_hand: Some(worked),
            earlier: Vec::new(),
            earlier_left_out: 0,
        }
    };
    let said = |group, open| on(group).mark(open).map(mark_said);
    let at_work = Some("A task is at work on it");
    let queued = Some("Its task waits for its place");
    let needs = Some("Its task needs you");
    assert_eq!(said(Group::Running, true), at_work);
    assert_eq!(said(Group::Queued, true), queued);
    assert_eq!(said(Group::Waiting, true), needs);
    assert_eq!(said(Group::Ended, true), needs);
    assert_eq!(said(Group::Finished, true), None);
    assert_eq!(said(Group::Running, false), at_work);
    assert_eq!(said(Group::Ended, false), None);
    assert_eq!(said(Group::Finished, false), None);
    let none = OnIssue {
        in_hand: None,
        earlier: Vec::new(),
        earlier_left_out: 0,
    };
    assert_eq!(none.mark(true), None);
}
