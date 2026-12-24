use super::*;
use crate::task::Origin;
use crate::workflow::{Brief, Setup, Template};
use std::path::PathBuf;

fn board(team: u8, todo: &[u64]) -> Board {
    Board::made("builtin:branch".into(), team, todo, 0)
}

fn numbers(issues: Vec<&LocalIssue>) -> Vec<u64> {
    issues.iter().map(|i| i.number()).collect()
}

fn issues(json: &str) -> Issues {
    serde_json::from_str(json).unwrap()
}

fn five() -> Issues {
    issues(
        r#"{"next":6,"issues":[
        {"number":1,"title":"a"},{"number":2,"title":"b"},{"number":3,"title":"c"},
        {"number":4,"title":"d"},{"number":5,"title":"e"}]}"#,
    )
}

#[test]
fn addable_leaves_out_what_is_on_the_board() {
    let kept = five();
    let mut on = board(2, &[2]);
    on.backlog.push(Entry {
        issue: 3,
        ..Entry::default()
    });
    on.done.push(Entry {
        issue: 4,
        task: Some("t".into()),
        ..Entry::default()
    });
    assert_eq!(numbers(addable(&kept, None, &on)), [5, 1]);
    assert_eq!(
        numbers(addable(&kept, None, &board(2, &[]))),
        [5, 4, 3, 2, 1]
    );
}

#[test]
fn addable_leaves_out_closed_and_unworkable() {
    let kept = issues(
        r#"{"next":4,"issues":[
        {"number":1,"title":"mine"},
        {"number":2,"title":"theirs","imported_from":"github"},
        {"number":3,"title":"closed","open":false}]}"#,
    );
    assert_eq!(numbers(addable(&kept, None, &board(2, &[]))), [1]);
    assert_eq!(addable_issue(&kept, None, 1), Ok(()));
    let closed = Err("Only an open issue can go on the board".to_string());
    assert_eq!(addable_issue(&kept, None, 3), closed);
    assert_eq!(addable_issue(&kept, None, 9), closed, "gone");
    assert_eq!(
        addable_issue(&kept, None, 2),
        Err("An issue brought in from a forge no longer in step cannot be worked here".to_string())
    );
}

fn template(place: Place) -> Template {
    let mut template = crate::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    template.place = place;
    template
}

#[test]
fn usable_refuses_checkout_and_missing() {
    assert!(usable(Some(&template(Place::Worktree))).is_ok());
    assert!(usable(None).unwrap_err().contains("gone"));
    let why = usable(Some(&template(Place::Checkout))).unwrap_err();
    assert_eq!(
        why,
        "A board needs a workflow that works on a worktree: Implement on a branch works in the checkout"
    );
}

fn task(id: &str, project: &str, step: usize, outcome: Option<Outcome>) -> Task {
    let brief = Brief {
        title: id.into(),
        body: String::new(),
        instructions: None,
        closes: None,
    };
    let setup = Setup {
        repo: PathBuf::from("/a"),
        dir: PathBuf::from("/a"),
        branch: None,
        agent: None,
        check: None,
        permissions: None,
        plan: None,
        mode: None,
        forge: None,
        into: None,
    };
    let mut task = Task::new(id.into(), template(Place::Worktree), brief, setup);
    task.origin = Some(Origin::Board {
        project: serde_json::from_str(&format!("\"{project}\"")).unwrap(),
        issue: 1,
    });
    let run = task.runs.last_mut().unwrap();
    run.step = step;
    run.outcome = outcome;
    task
}

/// A board whose work column names `work` and whose Done names `done`.
fn holding(work: &[(&str, u64)], done: &[(&str, u64)]) -> Board {
    let entry = |&(task, issue): &(&str, u64)| Entry {
        issue,
        task: Some(task.into()),
        run: Some(task.into()),
        since: 0,
        done: false,
    };
    board(2, &[]).holding(
        work.iter().map(entry).collect(),
        done.iter().map(entry).collect(),
    )
}

#[test]
fn running_counts_only_entries_tasks() {
    let tasks = [
        task("1", "p", 0, None),
        task("2", "p", 0, None),
        task("3", "p", 0, None),
    ];
    let on = holding(&[("1", 1), ("2", 2)], &[]);
    let holds = |id: &str| id == "1" || id == "3";
    assert_eq!(running(tasks.iter(), &on, &holds), 1);
}

/// Places go to extends waiting, the one that asked first first, never past
/// the team.
#[test]
fn returns_waiting_take_places_oldest_first() {
    let waiting = ["a".to_string(), "b".to_string()];
    assert_eq!(returns_given(&board(2, &[]), 1, &waiting), ["a"]);
    assert_eq!(returns_given(&board(3, &[]), 0, &waiting), ["a", "b"]);
    assert!(returns_given(&board(2, &[]), 2, &waiting).is_empty());
}

/// The waiting extends of a board, by when each asked.
#[test]
fn returns_waiting_are_listed_by_when_they_asked() {
    let tasks = [
        task("1", "p", 0, None),
        task("2", "p", 0, None),
        task("3", "p", 0, None),
        task("4", "p", 0, None),
    ];
    let asked = |id: &str| match id {
        "1" => Some(20),
        "2" => Some(10),
        "3" => Some(5),
        _ => None,
    };
    let on = holding(&[("1", 1), ("2", 2), ("4", 4)], &[]);
    assert_eq!(returns_waiting(tasks.iter(), &on, &asked), ["2", "1"]);
}

#[test]
fn a_board_works_only_on_a_project_here() {
    let mut project = Project::new(ProjectId::mint(1), None, "/code/a".into());
    let (root, file) = local(&project).unwrap();
    assert_eq!(root, PathBuf::from("/code/a"));
    assert_eq!(file, crate::project::file::issues_file(&project.id));
    project.host = Some(crate::workspace::HostName("vps".into()));
    assert_eq!(
        local(&project).unwrap_err(),
        "A board works on a project on this machine"
    );
}

/// A board's task out of time at rest waits for a place; one still holding
/// its place, or off its board, goes on.
#[test]
fn an_extend_waits_for_a_place_only_on_a_board_and_at_rest() {
    let on_board = task("1", "p", 0, None);
    let project: ProjectId = serde_json::from_str("\"p\"").unwrap();
    assert_eq!(
        return_way(&on_board, true, false, false),
        ReturnWay::WaitForPlace(project)
    );
    assert_eq!(return_way(&on_board, true, true, false), ReturnWay::Now);
    assert_eq!(
        return_way(&on_board, false, false, false),
        ReturnWay::Now,
        "off the board"
    );
    assert_eq!(
        return_way(&on_board, true, false, true),
        ReturnWay::Now,
        "a free place is taken at once"
    );
}

/// Only an end that left the board pulls the next, done or stopped by a
/// person; one that failed would most likely fail the next the same way.
#[test]
fn pulls_next_only_after_an_end_that_left_the_board() {
    for (outcome, pull) in [
        (Outcome::Done, true),
        (Outcome::Failed("no".into()), false),
        (Outcome::Stopped(Stop::ByPerson), true),
        (Outcome::Stopped(Stop::TakenOver), true),
        (Outcome::Stopped(Stop::TimedOut), false),
        (Outcome::Stopped(Stop::LinkLost), false),
        (Outcome::Stopped(Stop::Closed), false),
        (
            Outcome::Exhausted {
                step: "Verify".into(),
                unanswered: false,
            },
            false,
        ),
    ] {
        assert_eq!(pulls_next(Some(&outcome)), pull, "{outcome:?}");
    }
    assert!(!pulls_next(None));
}

/// What an end pulls and where it leaves the task are read from one
/// answer: an end pulls the next exactly when it leaves the task in Done or
/// off the board, never while it stands in its column for a person.
#[test]
fn an_end_pulls_the_next_exactly_when_it_leaves_its_column() {
    let every = [
        Outcome::Done,
        Outcome::Failed("no".into()),
        Outcome::Stopped(Stop::ByPerson),
        Outcome::Stopped(Stop::TakenOver),
        Outcome::Stopped(Stop::TimedOut),
        Outcome::Stopped(Stop::LinkLost),
        Outcome::Stopped(Stop::Closed),
        Outcome::Exhausted {
            step: "Verify".into(),
            unanswered: false,
        },
    ];
    for outcome in every {
        let stands = super::standing(Some(&outcome));
        let left = matches!(stands, Some(true) | None);
        assert_eq!(pulls_next(Some(&outcome)), left, "{outcome:?}");
    }
    assert_eq!(
        super::standing(None),
        Some(false),
        "not ended: in its column"
    );
    assert!(!pulls_next(None));
}

/// Only the work column holds its tasks: one in Done is the person's.
#[test]
fn a_board_holds_only_its_work_columns_tasks() {
    let on = holding(&[("1", 1)], &[("2", 2)]);
    assert!(on.holds("1"));
    assert!(!on.holds("2"));
    assert!(!on.holds("3"));
}

/// A run waiting on a person gives its place up only in a column with a
/// limit; in one with none it keeps it, so the column never takes in a new
/// run for each that waits.
#[test]
fn a_waiting_run_gives_its_place_up_only_in_a_column_with_a_limit() {
    let mut bounded = holding(&[("1", 1)], &[]);
    for column in &mut bounded.columns {
        column.limit = Some(4);
    }
    let mut unbounded = bounded.clone();
    for column in &mut unbounded.columns {
        column.limit = None;
    }
    assert!(!holds_place(Some(&bounded), "1", true, true));
    assert!(holds_place(Some(&unbounded), "1", true, true));
    assert!(
        holds_place(Some(&bounded), "1", true, false),
        "at work it holds one"
    );
    assert!(
        !holds_place(Some(&unbounded), "1", false, false),
        "cut off it holds none"
    );
    assert!(
        !holds_place(None, "1", true, true),
        "off a board the run's own word"
    );
}
