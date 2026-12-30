use super::model::{
    Filter, Item, Place, Row, SESSION_CAP, Shape, age_label, attention_count, badge, meta, order,
    rows, toggle_attention, visible,
};
use super::model::{emptied, nest_workers};
use super::project::{GitLine, project_hint};
use super::row::project_key;
use super::search::workspace_hint;
use super::session::{LABEL_SHAPE_CAP, session_label, signal_hint};
use super::workspace::new_session_hint;
use crate::chat::pane::SessionSignal;
use gpui::SharedString;
use onehand_core::config::PanelLayout;
use std::path::Path;

/// Six sessions over three projects, in tree order, each `uid` its start.
fn seed() -> Vec<Item> {
    use SessionSignal::*;
    let s = |root, session, uid, title: &str, signal, age| Item {
        root,
        session,
        uid,
        title: title.into(),
        agent: "claude".into(),
        signal,
        workers: None,
        since: since(age),
        age,
        background: 0,
        subagents: 0,
        in_turn: false,
        lead: None,
        waiting: 0,
        under: None,
        host: None,
        branch: None,
        task_lane: false,
    };
    vec![
        s(0, 0, 1, "Inspect dashboard", Some(AwaitingUser), 4),
        s(0, 1, 2, "Fix flaky retry test", Some(Busy), 1),
        s(0, 2, 6, "Audit interface", Some(Failed), 25),
        s(0, 3, 3, "Rename the retry keys", None, 2 * 60 * 24),
        s(1, 0, 4, "Reconcile ledger totals", Some(UnseenTurn), 90),
        s(1, 1, 5, "Backfill ledger exports", Some(Busy), 12),
    ]
}

/// A moment `age` minutes before a fixed one, ahead of now so no
/// subtraction can run past the clock's start.
fn since(age: u64) -> std::time::Instant {
    let base = std::time::Instant::now() + std::time::Duration::from_secs(60 * 60 * 24 * 7);
    base - std::time::Duration::from_secs(age * 60)
}

fn shape<'a>(
    filter: Filter,
    open: &'a dyn Fn(usize) -> bool,
    uncapped: &'a dyn Fn(Option<usize>) -> bool,
) -> Shape<'a> {
    Shape {
        order: &[0, 1, 2],
        filter,
        open,
        uncapped,
    }
}

#[test]
fn a_filter_keeps_what_it_says() {
    let s = seed();
    assert_eq!(visible(&s, Filter::ByProject), vec![0, 1, 2, 3, 4, 5]);
    // Started order, by uid.
    assert_eq!(visible(&s, Filter::All), vec![0, 1, 3, 4, 5, 2]);
    assert_eq!(visible(&s, Filter::NeedsAttention), vec![0, 2]);
    // The latest change of state first: 1m, 4m, 12m, 25m, 90m, two days.
    assert_eq!(visible(&s, Filter::Recent), vec![1, 0, 5, 2, 4, 3]);
    // Within one minute the later moment still comes first.
    let mut s = s;
    s[3].since = s[1].since + std::time::Duration::from_secs(1);
    assert_eq!(visible(&s, Filter::Recent)[0], 3);
}

#[test]
fn attention_counts_input_failures_and_lost_agents() {
    let mut s = seed();
    assert_eq!(attention_count(&s), 2);
    s[1].signal = Some(SessionSignal::Lost);
    assert_eq!(attention_count(&s), 3);
}

/// A task at work's session waiting on an answer is the task's to count:
/// the rail's Sessions count leaves it out, yet still counts it lost.
#[test]
fn a_task_lanes_card_is_counted_once() {
    let mut s = seed();
    s[0].task_lane = true;
    assert_eq!(attention_count(&s), 1);
    s[0].signal = Some(SessionSignal::Lost);
    assert_eq!(attention_count(&s), 2);
}

#[test]
fn the_meta_line_keeps_one_order() {
    use SessionSignal::*;
    assert_eq!(
        meta(Some(Busy), None, 0, 0, 0, "claude", 1),
        "Running · claude · 1m"
    );
    assert_eq!(
        meta(Some(AwaitingUser), None, 0, 0, 0, "claude", 4),
        "Needs input · claude · waiting 4m"
    );
    assert_eq!(
        meta(Some(Failed), None, 0, 0, 0, "codex", 25),
        "Failed · codex · 25m"
    );
    // A session waiting for its host names it, calm.
    assert_eq!(
        meta(Some(HostWait), Some("vps"), 0, 0, 0, "claude", 3),
        "Waiting for vps · claude · 3m"
    );
    assert_eq!(
        meta(Some(Lost), None, 0, 0, 0, "codex", 0),
        "Disconnected · codex · now"
    );
    assert_eq!(
        meta(None, None, 0, 0, 0, "claude", 2 * 60 * 24),
        "Idle · claude · 2d"
    );
}

#[test]
fn meta_counts_background_work() {
    use SessionSignal::*;
    assert_eq!(
        meta(Some(Busy), None, 2, 0, 0, "Claude Code", 1),
        "Running · 2 in background · Claude Code · 1m"
    );
    assert_eq!(
        meta(Some(Busy), None, 0, 0, 0, "claude", 1),
        "Running · claude · 1m"
    );
}

#[test]
fn meta_counts_subagents() {
    use SessionSignal::*;
    assert_eq!(
        meta(Some(Busy), None, 0, 2, 0, "Claude Code", 1),
        "Running · 2 subagents · Claude Code · 1m"
    );
    assert_eq!(
        meta(Some(Busy), None, 1, 1, 0, "Claude Code", 1),
        "Running · 1 in background · 1 subagent · Claude Code · 1m"
    );
    assert_eq!(
        meta(Some(Busy), None, 0, 0, 0, "claude", 1),
        "Running · claude · 1m"
    );
}

#[test]
fn an_age_is_said_in_its_largest_whole_unit() {
    assert_eq!(age_label(0), "now");
    assert_eq!(age_label(59), "59m");
    assert_eq!(age_label(60), "1h");
    assert_eq!(age_label(60 * 24 - 1), "23h");
    assert_eq!(age_label(60 * 24 * 3), "3d");
}

#[test]
fn a_folded_project_shows_its_most_urgent_state() {
    let mut s = seed();
    assert_eq!(badge(&s, 0), Some(SessionSignal::Failed));
    s[2].signal = None;
    assert_eq!(badge(&s, 0), Some(SessionSignal::AwaitingUser));
    s[0].signal = Some(SessionSignal::Lost);
    assert_eq!(badge(&s, 0), Some(SessionSignal::Lost));
    // Done and running only: the run shows.
    assert_eq!(badge(&s, 1), Some(SessionSignal::Busy));
    s[5].signal = None;
    // Done is not waiting on anyone and nothing runs.
    assert_eq!(badge(&s, 1), None);
    assert_eq!(badge(&s, 2), None);
}

#[test]
fn the_attention_chip_toggles_back_to_the_filter_it_replaced() {
    assert_eq!(
        toggle_attention(Filter::Recent, Filter::Recent),
        Filter::NeedsAttention
    );
    assert_eq!(
        toggle_attention(Filter::NeedsAttention, Filter::Recent),
        Filter::Recent
    );
}

#[test]
fn the_tree_draws_open_projects_with_their_sessions_and_ends_on_the_add_rows() {
    let s = seed();
    let open = |root: usize| root != 0;
    assert_eq!(
        rows(&s, &shape(Filter::ByProject, &open, &|_| false)),
        vec![
            Row::Project {
                root: 0,
                open: false
            },
            Row::Gap,
            Row::Project {
                root: 1,
                open: true
            },
            session(4, false, false),
            session(5, false, false),
            Row::Gap,
            Row::Project {
                root: 2,
                open: true
            },
            Row::Empty,
            Row::AddProject,
            Row::AddHostProject,
        ]
    );
}

#[test]
fn a_flat_list_names_no_projects_and_says_when_nothing_matches() {
    let s = seed();
    let rows = rows(&s, &shape(Filter::NeedsAttention, &|_| true, &|_| false));
    assert_eq!(
        rows,
        vec![
            session(0, true, false),
            session(2, true, false),
            Row::AddProject,
            Row::AddHostProject,
        ]
    );
    let quiet: Vec<Item> = seed()
        .into_iter()
        .map(|mut item| {
            item.signal = None;
            item
        })
        .collect();
    assert_eq!(
        super::model::rows(
            &quiet,
            &shape(Filter::NeedsAttention, &|_| true, &|_| false)
        ),
        vec![Row::NoMatch, Row::AddProject, Row::AddHostProject]
    );
}

#[test]
fn a_group_past_the_cap_says_how_many_more_until_shown_whole() {
    let many: Vec<Item> = (0..SESSION_CAP + 2)
        .map(|i| Item {
            root: 0,
            session: i,
            uid: i as u64,
            title: format!("session {i}"),
            agent: "claude".into(),
            signal: None,
            workers: None,
            since: since(0),
            age: 0,
            background: 0,
            subagents: 0,
            in_turn: false,
            lead: None,
            waiting: 0,
            under: None,
            host: None,
            branch: None,
            task_lane: false,
        })
        .collect();
    let capped = rows(&many, &shape(Filter::ByProject, &|_| true, &|_| false));
    assert_eq!(order(&capped).len(), SESSION_CAP);
    assert!(capped.contains(&Row::More {
        group: Some(0),
        hidden: 2
    }));
    let whole = rows(
        &many,
        &shape(Filter::ByProject, &|_| true, &|group| group == Some(0)),
    );
    assert_eq!(order(&whole).len(), SESSION_CAP + 2);
    assert!(!whole.iter().any(|row| matches!(row, Row::More { .. })));
    let flat = rows(&many, &shape(Filter::All, &|_| true, &|_| false));
    assert!(flat.contains(&Row::More {
        group: None,
        hidden: 2
    }));
}

/// A project's row has to be named by the project, because the window
/// keys a row's state by whatever name the row is rendered under — and a
/// row named by its *position* is renamed when a project is pinned or
/// another one is removed. What moved
/// with it was the wrong project's expanded state.
///
/// The folder name is not enough on its own: two checkouts of one
/// repository are two projects sharing one folder name, and a worktree
/// made from the rail is exactly that.
#[test]
fn two_projects_with_one_folder_name_are_two_different_rows() {
    assert_ne!(
        project_key(Path::new("/work/alpha/onehand")),
        project_key(Path::new("/work/beta/onehand")),
    );
}

/// The other half: the same project is the same row wherever it is drawn,
/// which is what makes pinning safe to reorder the list.
#[test]
fn one_project_keeps_one_row_wherever_it_is_drawn() {
    assert_eq!(
        project_key(Path::new("/work/alpha/onehand")),
        project_key(Path::new("/work/alpha/onehand")),
    );
}

/// The button is one click and carries no visible target, so the project it
/// would start in has to be said somewhere. This is that somewhere.
#[test]
fn the_primary_action_names_the_project_it_would_start_in() {
    let hint = new_session_hint(Some("foxai-pos-web"), Some("Claude Code"));
    assert!(hint.contains("foxai-pos-web"), "{hint}");
    assert!(hint.contains("Claude Code"), "{hint}");
}

/// With no project there is nothing to start a session in, and a tooltip
/// promising one would be describing a click that cannot happen.
#[test]
fn with_no_project_the_hint_asks_for_one() {
    let hint = new_session_hint(None, Some("Claude Code"));
    assert!(hint.contains("Add a project"), "{hint}");
}

/// Every state says something on hover and is called something on its row,
/// and no two say the same thing: the words are the half of a mark that
/// survives a reader who cannot separate the inks.
#[test]
fn each_state_names_itself_and_no_two_alike() {
    use SessionSignal::*;
    let all = [Lost, Failed, AwaitingUser, Busy, UnseenTurn];
    for words in [
        all.iter()
            .map(|s| signal_hint(Some(*s)))
            .collect::<Vec<_>>(),
        all.iter().map(|s| s.word()).collect(),
    ] {
        assert!(words.iter().all(|w| !w.trim().is_empty()));
        let mut unique = words.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), words.len(), "two states say the same thing");
    }
}

#[test]
fn a_session_row_prefers_the_conversations_own_name() {
    assert_eq!(
        session_label(Some("Fix the login flow"), "Claude Code"),
        "Fix the login flow"
    );
}

/// Until a conversation has been prompted it has no name of its own, and a
/// blank row would be worse than a repeated one.
#[test]
fn an_unprompted_session_falls_back_to_its_agent() {
    assert_eq!(session_label(None, "Claude Code"), "Claude Code");
}

/// A first prompt is free text and users paste paragraphs into it. What
/// fits the row is the fade's business, in pixels — this bound is the cost
/// one, keeping a pasted essay from being shaped whole on every frame the
/// rail draws. It has to sit past what the widest rail can show, or the
/// ellipsis it writes would reach the screen and the fade would be a lie.
#[test]
fn a_long_title_is_bounded_for_cost_not_for_fit() {
    let label = session_label(Some(&"a".repeat(LABEL_SHAPE_CAP * 3)), "Claude Code");
    assert_eq!(label.chars().count(), LABEL_SHAPE_CAP);
    assert!(label.ends_with('…'));
}

/// The other end of that rope, and the load-bearing half: the cost bound
/// has to sit past what the widest rail can draw, or the ellipsis it
/// writes reaches the screen and the fade it replaced becomes a lie.
///
/// The width tests that used to hold this end went with `label_cap`. The
/// figure is a *narrowest*-glyph width rather than an average one, because
/// what has to be impossible is the cap biting first for any string at
/// all — a column of `i`s is the worst case and roughly this wide at the
/// size a rail row is drawn.
#[test]
fn the_cost_bound_can_never_be_the_visible_cut() {
    const NARROWEST_GLYPH: f32 = 4.;
    let widest = PanelLayout::RAIL_MAX;
    assert!(
        LABEL_SHAPE_CAP as f32 * NARROWEST_GLYPH >= widest,
        "{LABEL_SHAPE_CAP} characters can be drawn inside a {widest}px rail, \
             so the cost cap cuts a name the fade was supposed to"
    );
}

/// What a project row says on hover, in the order it says it.
///
/// Every line here is one the row itself cuts -- the name, the branch and
/// the count are all capped in the row, and the path is not on the row at
/// all -- so this is the only place any of them is readable whole. The
/// path goes last because it is the longest and the least often wanted,
/// and the count is written in words because a bare figure beside a branch
/// name reads as part of it.
#[test]
fn a_projects_hover_carries_every_part_the_row_cut() {
    let path = SharedString::from("/work/onehand");
    let git = GitLine {
        branch: "feat/rail".into(),
        changed: 3,
        ahead: 2,
        behind: 0,
    };
    let hint = project_hint("onehand", Some(&git), &path);
    assert_eq!(
        hint,
        vec![
            SharedString::from("onehand"),
            SharedString::from("Branch: feat/rail"),
            SharedString::from("3 uncommitted changes"),
            SharedString::from("2 commits ahead of the remote"),
            path.clone(),
        ]
    );

    // One is one. A count is read as prose here, so the plural follows it,
    // and a part at zero is not said at all.
    let one = GitLine {
        changed: 1,
        ahead: 0,
        behind: 1,
        ..git
    };
    let hint = project_hint("onehand", Some(&one), &path);
    assert!(hint.contains(&SharedString::from("1 uncommitted change")));
    assert!(hint.contains(&SharedString::from("1 commit behind the remote")));
    assert!(!hint.iter().any(|line| line.contains("ahead")));
}

/// A project that is neither a repository nor changed is the row the old
/// tooltip could not reach at all: it hung off the git suffix, and that
/// row draws none. It still has a name and a path, and those are what the
/// hover is for.
#[test]
fn a_plain_folder_still_answers_on_hover() {
    let path = SharedString::from("/work/notes");
    let hint = project_hint("notes", None, &path);
    assert_eq!(hint, vec![SharedString::from("notes"), path]);
}

/// The Tasks row's pill is there only when something needs a person, and
/// then says how many.
#[test]
fn the_tasks_pill_shows_only_a_count_above_zero() {
    assert_eq!(super::pages::attention_pill(0), None);
    assert_eq!(super::pages::attention_pill(3).as_deref(), Some("3"));
}

/// The seed with session 1 the lead of 2 (running) and of 7 (failed, in
/// project 2, a worktree holding nothing else).
fn with_workers() -> Vec<Item> {
    let mut items = seed();
    items[1].lead = Some(1);
    items.push(Item {
        root: 2,
        session: 0,
        uid: 7,
        title: "Worker".into(),
        agent: "claude".into(),
        signal: Some(SessionSignal::Failed),
        workers: None,
        since: since(3),
        age: 3,
        background: 0,
        subagents: 0,
        in_turn: false,
        lead: Some(1),
        waiting: 0,
        under: None,
        host: None,
        branch: None,
        task_lane: false,
    });
    items
}

/// Workers linked to their listed lead, as the rail builds them.
fn nested(mut items: Vec<Item>) -> Vec<Item> {
    nest_workers(&mut items);
    items
}

fn session(item: usize, flat: bool, nested: bool) -> Row {
    Row::Session {
        item,
        place: Place { flat, nested },
    }
}

#[test]
fn workers_are_listed_under_their_lead_whatever_their_project() {
    let items = nested(with_workers());
    let rows = rows(&items, &shape(Filter::ByProject, &|_| true, &|_| false));
    // Under project 0: the lead (item 0), then its workers by uid: 2 (item
    // 1, its own project) and 7 (item 6, in project 2).
    assert_eq!(
        rows[1..5],
        [
            session(0, false, false),
            session(1, false, true),
            session(6, false, true),
            session(2, false, false),
        ]
    );
    // Project 2 holds only a nested worker: nothing of it is drawn there.
    assert!(!rows.contains(&session(6, false, false)));
    let flat = super::model::rows(&items, &shape(Filter::All, &|_| true, &|_| false));
    assert_eq!(
        flat[..3],
        [
            session(0, true, false),
            session(1, true, true),
            session(6, true, true)
        ]
    );
}

#[test]
fn the_lead_row_keeps_its_own_state_and_counts_its_waiting_workers() {
    let items = nested(with_workers());
    let lead = &items[0];
    assert_eq!(lead.signal, Some(SessionSignal::AwaitingUser));
    assert_eq!(lead.age, 4, "its own age, not a worker's");
    assert_eq!(lead.rolled(), Some(SessionSignal::Failed));
    assert_eq!(
        lead.waiting, 1,
        "the failed worker; the running one waits on nobody"
    );
}

#[test]
fn meta_counts_waiting_workers() {
    assert_eq!(
        meta(None, None, 0, 0, 2, "claude", 60),
        "Idle · 2 workers need you · claude · 1h"
    );
    assert_eq!(
        meta(None, None, 0, 0, 1, "claude", 60),
        "Idle · 1 worker needs you · claude · 1h"
    );
}

#[test]
fn the_waiting_ink_lands_on_the_count_for_every_state() {
    use super::model::{waiting_span, workers_said};
    use SessionSignal::*;
    for (signal, host) in [
        (None, None),
        (Some(Busy), None),
        (Some(AwaitingUser), None),
        (Some(Failed), None),
        (Some(Lost), None),
        (Some(UnseenTurn), None),
        // Its word names the host, so the count starts further on.
        (Some(HostWait), Some("vps")),
        (Some(HostWait), None),
    ] {
        for waiting in [1, 3] {
            let line = meta(signal, host, 2, 1, waiting, "claude", 5);
            let span = waiting_span(signal, host, waiting).unwrap();
            assert_eq!(line[span].to_string(), workers_said(waiting).unwrap());
        }
        assert_eq!(waiting_span(signal, host, 0), None);
    }
}

#[test]
fn a_folded_project_hides_the_tree_and_badges_it_once() {
    let mut items = seed();
    items[0].signal = None;
    items[1].lead = Some(1);
    items[1].signal = Some(SessionSignal::AwaitingUser);
    items[2].signal = None;
    // A worker of the lead's in project 1, which is otherwise quiet.
    items[4].lead = Some(1);
    items[4].signal = Some(SessionSignal::Failed);
    items[5].signal = None;
    let items = nested(items);
    assert_eq!(badge(&items, 0), Some(SessionSignal::Failed));
    assert_eq!(badge(&items, 1), None, "counted through its lead only");
    let rows = rows(&items, &shape(Filter::ByProject, &|r| r != 0, &|_| false));
    assert!(
        !rows
            .iter()
            .any(|row| matches!(row, Row::Session { place, .. } if place.nested))
    );
}

#[test]
fn a_lead_more_urgent_than_its_workers_keeps_its_own() {
    let mut items = seed();
    items[0].signal = Some(SessionSignal::Lost);
    items[1].lead = Some(1);
    let items = nested(items);
    assert_eq!(items[0].signal, Some(SessionSignal::Lost));
    assert_eq!(items[0].age, 4);
    assert_eq!(items[0].waiting, 0);
}

#[test]
fn a_waiting_worker_counts_as_needing_attention() {
    assert_eq!(attention_count(&nested(with_workers())), 3);
    assert_eq!(attention_count(&seed()), 2);
}

/// A worker whose lead is not in this list (another window's) is a row of
/// its own.
#[test]
fn a_worker_of_a_lead_not_listed_stays() {
    let mut items = seed();
    items[1].lead = Some(99);
    let items = nested(items);
    assert_eq!(items[1].under, None);
    assert!(
        rows(&items, &shape(Filter::ByProject, &|_| true, &|_| false))
            .contains(&session(1, false, false))
    );
}

/// A worker that leads workers of its own stays under its lead; its own
/// workers are rows of their own rather than lost a level down.
#[test]
fn nesting_is_one_level_deep() {
    let mut items = with_workers();
    items[2].lead = Some(2);
    let items = nested(items);
    assert_eq!(items[1].under, Some(0));
    assert_eq!(items[2].under, None);
}

#[test]
fn a_project_holding_only_nested_workers_is_emptied() {
    assert_eq!(emptied(&nested(with_workers())), vec![2]);
}

#[test]
fn the_cap_counts_a_lead_and_its_workers_as_one() {
    // All in project 0, session 1 the lead of 2 and 6; `extra` more on top.
    let tree = |extra: u64| {
        let mut items = seed();
        for item in &mut items {
            item.root = 0;
        }
        items[1].lead = Some(1);
        items[2].lead = Some(1);
        for uid in 10..10 + extra {
            let mut more = seed().remove(3);
            more.uid = uid;
            more.root = 0;
            items.push(more);
        }
        nested(items)
    };
    let all = |items: &[Item]| rows(items, &shape(Filter::ByProject, &|_| true, &|_| false));
    // Four top sessions and two workers: six rows, no cap.
    assert!(
        !all(&tree(0))
            .iter()
            .any(|row| matches!(row, Row::More { .. }))
    );
    // Seven top sessions pass the cap of six by one, after a whole tree.
    let capped = all(&tree(3));
    assert_eq!(
        capped[1..4],
        [
            session(0, false, false),
            session(1, false, true),
            session(2, false, true)
        ]
    );
    assert!(capped.contains(&Row::More {
        group: Some(0),
        hidden: 1
    }));
}

#[test]
fn the_needs_attention_filter_lists_the_lead_with_its_tree() {
    let mut items = seed();
    items[0].signal = None;
    items[1].lead = Some(1);
    items[1].signal = Some(SessionSignal::AwaitingUser);
    let items = nested(items);
    let rows = rows(
        &items,
        &shape(Filter::NeedsAttention, &|_| true, &|_| false),
    );
    assert_eq!(rows[..2], [session(0, true, false), session(1, true, true)]);
}

#[test]
fn a_row_s_place_sets_its_indent_its_name_and_its_drag() {
    let place = |flat, nested| Place { flat, nested };
    assert_eq!(
        [
            place(false, false),
            place(false, true),
            place(true, false),
            place(true, true)
        ]
        .map(|p| (p.depth(), p.names_project(), p.drags())),
        [
            (1, false, true),
            (2, false, false),
            (0, true, false),
            (1, false, false)
        ]
    );
}

#[test]
fn a_session_in_a_worktree_is_marked_with_its_branch() {
    use onehand_core::project::{MadeBy, Project, ProjectId, Worktree};
    let mut p = Project::new(ProjectId::mint(1), None, "/a".into());
    p.worktrees.push(Worktree {
        path: "/a-x".into(),
        branch: "feat".into(),
        issue: None,
        from: None,
        start: None,
        made_by: MadeBy::Split,
        offload: None,
        build_pin: None,
    });
    let root = onehand_core::workspace::ProjectRoot::of(&p);
    assert_eq!(
        super::model::branch_mark(&root, Path::new("/a-x")).as_deref(),
        Some("feat")
    );
    assert_eq!(super::model::branch_mark(&root, Path::new("/a")), None);
}

/// The workspace control is named with the workspace's name whole, short
/// or long, before what a press does.
#[test]
fn the_workspace_hint_says_the_name_whole_before_what_a_press_does() {
    for name in ["Notes".to_string(), "word ".repeat(40)] {
        let hint = workspace_hint(&name);
        let what = hint
            .strip_prefix(name.as_str())
            .unwrap_or_else(|| panic!("{hint:?} does not start with the name whole"));
        assert!(
            what.contains("Open another workspace"),
            "{hint:?} does not say what a press does after the name"
        );
    }
}

mod strain {
    use crate::shell::rig::strain::{
        SHORT, SLACK, assert_inside, assert_one_height, bounds, long, same, selector, unbroken,
    };
    use crate::shell::rig::{folder, git, shell_on};
    use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext};
    use onehand_core::config::PanelLayout;
    use onehand_core::workspace::{ProjectRoot, Workspace};
    use std::time::Duration;

    /// A project row's parts, by the row's place.
    struct Row {
        row: Bounds<Pixels>,
        name: Bounds<Pixels>,
        tail: Bounds<Pixels>,
        actions: Bounds<Pixels>,
    }

    fn row(i: usize, cx: &mut VisualTestContext) -> Row {
        let part = |p: &str| selector(format!("rail-project-{p}{i}"));
        Row {
            row: bounds(cx, part("")),
            name: bounds(cx, part("name-")),
            tail: bounds(cx, part("tail-")),
            actions: bounds(cx, part("actions-")),
        }
    }

    /// A rail `rail_w` wide over three projects, each a repository on
    /// `main`, named short, long and with nowhere to break, once their
    /// branches are read.
    fn rail<'a>(name: &str, rail_w: f32, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
        let dir = folder(&format!("strain-rail-{name}-{rail_w}"));
        let names = [SHORT.to_string(), long(), unbroken()];
        let roots = names.iter().enumerate().map(|(i, name)| {
            let path = dir.join(format!("p{i}"));
            std::fs::create_dir_all(&path).unwrap();
            git(&path, &["init", "-q", "-b", "main"]);
            git(
                &path,
                &[
                    "-c",
                    "user.email=t@example.com",
                    "-c",
                    "user.name=T",
                    "commit",
                    "-q",
                    "--allow-empty",
                    "-m",
                    "one",
                ],
            );
            let mut root = ProjectRoot::new(std::fs::canonicalize(&path).unwrap());
            root.label = name.clone();
            root
        });
        let mut ws = Workspace::seeded("/tmp");
        ws.roots = roots.collect();
        ws.layout.rail_w = rail_w;
        let (_, shell, cx) = shell_on(cx, dir.join("tasks"), Vec::new(), ws);
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.refresh_git(cx)));
        // The branch is read off the UI thread; the row is drawn again when it lands.
        for _ in 0..200 {
            cx.run_until_parked();
            if (0..3).all(|i| row(i, cx).tail.size.width > Pixels::ZERO) {
                return cx;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!(
            "the projects' branches were never drawn: {:?}",
            (0..3).map(|i| row(i, cx).tail).collect::<Vec<_>>()
        );
    }

    /// How wide `text` is in the rail's own size, laid out on one line.
    fn text_width(text: &str, cx: &mut VisualTestContext) -> Pixels {
        cx.update(|window, _| {
            let size = crate::tokens::CHROME_TEXT.to_pixels(window.rem_size());
            let run = window.text_style().to_run(text.len());
            window
                .text_system()
                .shape_line(text.to_string().into(), size, &[run], None)
                .width
        })
    }

    #[gpui::test]
    fn a_long_project_name_truncates_and_its_tail_keeps_its_width(cx: &mut TestAppContext) {
        let names = [SHORT.to_string(), long(), unbroken()];
        let cx = rail("cut", PanelLayout::RAIL_MIN, cx);
        let short = row(0, cx);
        for (i, name) in names.iter().enumerate().skip(1) {
            let named = row(i, cx);
            assert!(
                named.name.size.width < text_width(name, cx),
                "row {i}'s name of {} chars is not cut: {:?}",
                name.len(),
                named.name
            );
            assert!(
                same(named.tail.size.width, short.tail.size.width),
                "row {i}'s tail gave way to its name: {:?} against {:?}",
                named.tail,
                short.tail
            );
            assert!(
                same(named.actions.size.width, short.actions.size.width),
                "row {i}'s actions gave way to its name"
            );
            assert!(
                named.name.right() <= named.tail.left() + SLACK,
                "row {i}'s name runs into its tail: {:?} {:?}",
                named.name,
                named.tail
            );
        }
    }

    /// Every row of the rail `cx` draws stands inside it, at a row's height,
    /// its name and its tail inside it.
    fn inside(cx: &mut VisualTestContext) {
        let rem = cx.update(|window, _| window.rem_size());
        let rail = bounds(cx, "rail");
        let rows: Vec<Row> = (0..3).map(|i| row(i, cx)).collect();
        for (i, named) in rows.iter().enumerate() {
            assert!(
                same(named.row.size.height, crate::tokens::ROW_H.to_pixels(rem)),
                "row {i} is {:?} tall",
                named.row.size.height
            );
            assert_inside(named.row, rail, "a project row");
            assert_inside(named.name, named.row, "a project's name");
            assert_inside(named.tail, named.row, "a project's tail");
        }
        assert_one_height(&rows.iter().map(|r| r.row).collect::<Vec<_>>(), "the rows");
        // The rows the app names itself are never cut, so they fit whole.
        for (key, label) in [
            ("new-session", "new-session-label"),
            ("rail-schedules", "rail-schedules-label"),
            ("rail-add-project", "rail-add-project-label"),
            ("rail-add-host-project", "rail-add-host-project-label"),
        ] {
            let row = bounds(cx, key);
            assert_inside(row, rail, key);
            assert_inside(bounds(cx, label), row, label);
        }
    }

    /// The Tasks row holds both its counts, three figures each, on one line
    /// inside the narrowest rail, its name whole beside them.
    #[gpui::test]
    fn the_tasks_row_holds_both_its_counts(cx: &mut TestAppContext) {
        use onehand_core::connector::{PrState, fake};
        use onehand_core::issues::pulls::drive::Input;
        use onehand_core::issues::work::fixture;
        let dir = folder("strain-rail-counts");
        let mut ws = Workspace::seeded("/tmp");
        ws.roots = vec![ProjectRoot::new("/repo")];
        ws.layout.rail_w = PanelLayout::RAIL_MIN;
        let (_, _, cx) = shell_on(cx, dir.join("tasks"), Vec::new(), ws);
        use gpui::BorrowAppContext as _;
        cx.update(|_, cx| {
            for i in 0..120 {
                let done = fixture::done_task(&format!("d{i}"), "b", "Forge");
                // Its one run never ended: cut off, which needs a person.
                let cut = onehand_core::task::Task::new(
                    format!("c{i}"),
                    onehand_core::workflow::Template::blank("Issue"),
                    done.brief().clone(),
                    done.setup().clone(),
                );
                crate::task::add(done, cx);
                crate::task::add(cut, cx);
            }
        });
        // The look those ask for, first: it knows no project at `/repo`, so
        // it keeps nothing of what is answered before it.
        cx.run_until_parked();
        cx.update(|_, cx| {
            let url = fixture::done_task("d", "b", "Forge")
                .delivered_pull()
                .unwrap()
                .url;
            let read = Ok(Some(fake::pull(PrState::Open, &url)));
            let now = onehand_core::Now::read();
            cx.update_global::<crate::state::Shared, _>(|shared, _| {
                let _ = shared.pulls.handle(Input::Answered { url, read, now });
            });
            assert_eq!(crate::task::needing(&["/repo".into()], cx), (120, 120));
            cx.refresh_windows();
        });
        cx.run_until_parked();
        let rail = bounds(cx, "rail");
        let row = bounds(cx, "rail-tasks");
        let label = bounds(cx, "rail-tasks-label");
        let counts = [
            bounds(cx, "rail-tasks-count-0"),
            bounds(cx, "rail-tasks-count-1"),
        ];
        assert_inside(row, rail, "the Tasks row");
        assert!(label.size.width >= text_width("Tasks", cx), "{label:?}");
        for count in counts {
            assert_inside(count, row, "a count");
        }
        assert!(label.right() <= counts[0].left() + SLACK);
        assert!(counts[0].right() <= counts[1].left() + SLACK);
        assert_one_height(&counts, "the counts");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[gpui::test]
    fn a_project_row_stays_inside_the_rail(cx: &mut TestAppContext) {
        inside(rail("inside", PanelLayout::RAIL_MIN, cx));
        let mut wide = TestAppContext::single();
        inside(rail("inside", PanelLayout::RAIL_MAX, &mut wide));
        wide.quit();
    }
}

/// Tab from *New session* walks each page's row in turn and then lands on the
/// session list, where the arrows take over: none is reached by the pointer
/// alone.
#[gpui::test]
fn tab_walks_the_page_rows_then_the_list(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::{folder, shell};
    let dir = folder("rail-tab");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let draw = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    draw(cx);
    let (new, pages, list) = cx.update(|_, cx| {
        let rail = shell.read(cx).rail_state();
        (
            rail.new_focus.clone(),
            rail.page_focus.clone(),
            rail.focus.clone(),
        )
    });
    cx.update(|window, cx| new.focus(window, cx));
    draw(cx);
    let mut reached = Vec::new();
    for _ in 0..40 {
        cx.simulate_keystrokes("tab");
        draw(cx);
        let at = cx.update(|window, _| {
            pages
                .iter()
                .position(|f| f.is_focused(window))
                .or_else(|| list.is_focused(window).then_some(pages.len()))
        });
        if let Some(at) = at {
            reached.push(at);
            if at == pages.len() {
                break;
            }
        }
    }
    assert_eq!(
        reached,
        (0..=pages.len()).collect::<Vec<_>>(),
        "Tab reaches each page's row in order, then the list"
    );
    // Then the ways to grow the list, each pressed by Enter as itself: the
    // list they stand in leaves the key to them.
    let add = cx.update(|_, cx| shell.read(cx).rail_state().add_focus.clone());
    for (i, focus) in add.iter().enumerate() {
        let on = (0..40).any(|_| {
            cx.simulate_keystrokes("tab");
            draw(cx);
            cx.update(|window, _| focus.is_focused(window))
        });
        assert!(on, "Tab reaches way {i} to add a project");
    }
    // The list's own keys change nothing its cursor is not drawn for.
    let cursor = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| shell.read(cx).rail_state().cursor.clone())
    };
    let before = cursor(cx);
    for _ in 0..2 {
        cx.dispatch_action(super::RailFold);
        cx.dispatch_action(super::RailUp);
        cx.dispatch_action(super::RailDown);
        cx.dispatch_action(super::RailDown);
        cx.dispatch_action(super::RailUnfold);
        draw(cx);
        assert!(cursor(cx) == before);
    }
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").expect("a key"),
    });
    draw(cx);
    assert!(
        !cx.update(|window, _| add[1].is_focused(window)),
        "Enter on it opens the form that adds a project on a host"
    );
    // With a page on screen there is no session or project showing; the
    // list still rings a row it draws, so the keys can see where they are.
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_tasks(None, window, cx)));
    cx.update(|window, cx| list.focus(window, cx));
    draw(cx);
    let at = cx.update(|_, cx| shell.read(cx).rail_cursor(cx));
    assert!(at.is_some(), "the list rings a row while a page shows");
    let _ = std::fs::remove_dir_all(dir);
}
