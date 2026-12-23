use super::*;
use crate::git::worktree::validate_branch;
use crate::issues::{Draft, Issues, Link};

fn issue(title: &str, body: &str, reference: Option<&str>) -> LocalIssue {
    let mut issues = Issues::default();
    let draft = Draft {
        title: title.into(),
        body: body.into(),
        ..Draft::default()
    };
    let n = issues.create(draft, 1).unwrap();
    let mut issue = issues.get(n).unwrap().clone();
    issue.link = reference.map(|reference| Link {
        connector: "GitHub".into(),
        key: "42".into(),
        reference: reference.into(),
        base: issue.snapshot(),
        conflict: None,
    });
    issue
}

#[test]
fn each_place_says_what_may_be_committed() {
    let issue = issue("Fix the footer", "It is cut", Some("#42"));
    let branch = "fix/other".to_string();
    for place in [Place::Folder, Place::Worktree { branch }] {
        let prompt = work_prompt(&issue, &place, "");
        assert!(prompt.contains("Work GitHub issue #42"));
        assert!(prompt.contains("Title: Fix the footer\n\nIt is cut"));
        assert!(prompt.contains("Do not create a branch or a worktree"));
        assert!(prompt.contains("do not commit, push or open a pull request"));
    }
    let cut = work_prompt(&issue, &Place::Cut, "");
    assert!(cut.contains("Commit your work on this branch"));
    assert!(cut.contains("do not push or open a pull request"));
    assert!(!cut.contains("uncommitted"));
}

#[test]
fn the_persons_words_come_last_and_win() {
    let prompt = work_prompt(&issue("a", "b", None), &Place::Folder, " only analyse\n");
    assert!(prompt
        .ends_with("These instructions from the person win over the rules above:\n\nonly analyse"));
}

#[test]
fn nothing_added_and_an_empty_body_leave_no_gap() {
    let prompt = work_prompt(&issue("a", "", None), &Place::Cut, "  ");
    assert!(!prompt.contains("from the person win"));
    assert!(!prompt.contains("\n\n\n"));
}

#[test]
fn a_branch_names_the_issue() {
    let title = "Crash when the config is missing";
    assert_eq!(
        branch_for(&issue(title, "", Some("#42"))),
        "issue/42-crash-when-the-config-is-missing"
    );
    assert_eq!(
        branch_for(&issue(title, "", None)),
        "issue/crash-when-the-config-is-missing"
    );
}

#[test]
fn every_title_gives_a_valid_branch() {
    assert_eq!(branch_for(&issue("???", "", Some("#42"))), "issue/42");
    assert_eq!(branch_for(&issue("???", "", None)), "issue/work");
    let (long, words) = ("a".repeat(500), "word ".repeat(100));
    for title in ["Lỗi khi mở", "foo.lock", "..", "-x-", "a/b", &long, &words] {
        for reference in [None, Some("#42")] {
            let branch = branch_for(&issue(title, "", reference));
            assert_eq!(validate_branch(&branch), Ok(()), "{branch}");
            assert!(branch.chars().count() <= BRANCH_MAX, "{branch}");
        }
    }
}

/// Only a worktree cut for the issue is said to be committed to.
#[test]
fn a_place_says_what_becomes_of_the_changes() {
    let branch = "feat".into();
    let said = [Place::Folder, Place::Cut, Place::Worktree { branch }].map(|place| place.line());
    assert_eq!(
        said,
        [
            "Changes stay uncommitted in the project folder",
            "Commits on its branch; pushing is yours",
            "Changes stay uncommitted in feat",
        ]
    );
}
