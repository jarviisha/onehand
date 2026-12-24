use super::*;

fn p(path: &str) -> PathBuf {
    PathBuf::from(path)
}

#[test]
fn a_send_is_taken_from_the_page_on_screen_once() {
    let mut starts = PageStarts::default();
    assert!(
        !starts.take(&p("/a"), Some(&p("/b"))),
        "a page left is not taken"
    );
    assert!(!starts.take(&p("/a"), None));
    assert!(starts.take(&p("/a"), Some(&p("/a"))));
    assert!(!starts.take(&p("/a"), Some(&p("/a"))), "one at a time");
    starts.gave_up(&p("/a"), "no".into());
    assert!(
        starts.take(&p("/a"), Some(&p("/a"))),
        "taken again once it ended"
    );
}

#[test]
fn an_agent_up_shows_its_session_where_the_person_stands() {
    let mut starts = PageStarts::default();
    starts.take(&p("/a"), Some(&p("/a")));
    assert_eq!(
        starts.started(&p("/a"), 7, "Claude"),
        [Effect::Busy {
            root: p("/a"),
            said: Some("Starting Claude…".into()),
            stops: false,
        }]
    );
    assert!(starts.link(7, Link::Connecting, None, true).is_empty());
    assert_eq!(
        starts.link(7, Link::Connected, None, true),
        [
            Effect::Busy {
                root: p("/a"),
                said: None,
                stops: false,
            },
            Effect::Sent { root: p("/a") },
            Effect::Show { uid: 7 }
        ]
    );
    assert!(!starts.waits_on(7));
    assert!(
        starts.take(&p("/a"), Some(&p("/a"))),
        "the page sends again"
    );
}

#[test]
fn a_person_gone_elsewhere_is_not_pulled_to_the_session() {
    let mut starts = PageStarts::default();
    starts.take(&p("/a"), Some(&p("/a")));
    starts.started(&p("/a"), 7, "Claude");
    let fx = starts.link(7, Link::Connected, None, false);
    assert!(!fx.contains(&Effect::Show { uid: 7 }));
}

#[test]
fn an_agent_never_up_leaves_no_session_and_says_why() {
    let mut starts = PageStarts::default();
    starts.take(&p("/a"), Some(&p("/a")));
    starts.started(&p("/a"), 7, "Claude");
    assert_eq!(
        starts.link(7, Link::Lost, Some("not found".into()), true),
        [
            Effect::Close { uid: 7 },
            Effect::Failed {
                root: p("/a"),
                why: "not found".into(),
                way: None,
            }
        ]
    );
    assert!(
        starts.link(7, Link::Lost, None, true).is_empty(),
        "said once"
    );
}

/// A session closed while it waits ends its page's send: the page takes
/// words and sends again.
#[test]
fn a_session_closed_while_it_waits_frees_its_page() {
    let mut starts = PageStarts::default();
    starts.take(&p("/a"), Some(&p("/a")));
    starts.started(&p("/a"), 7, "Claude");
    assert_eq!(
        starts.closed(7),
        [Effect::Busy {
            root: p("/a"),
            said: None,
            stops: false,
        }]
    );
    assert!(!starts.waits_on(7));
    assert!(starts.take(&p("/a"), Some(&p("/a"))));
    assert!(starts.closed(8).is_empty(), "a session no page waits on");
}

fn failed(why: &str) -> Effect {
    Effect::Failed {
        root: p("/a"),
        why: why.into(),
        way: None,
    }
}

fn given_back() -> Effect {
    Effect::GiveBack { root: p("/a") }
}

fn starts_in_the_cut() -> Effect {
    Effect::StartIn {
        root: p("/a"),
        folder: p("/a-cut"),
    }
}

#[test]
fn a_send_given_up_before_its_session_gives_the_issue_back_once() {
    let mut starts = PageStarts::default();
    starts.take(&p("/a"), Some(&p("/a")));
    starts.issue_taken(&p("/a"), 4, false);
    assert_eq!(
        starts.gave_up(&p("/a"), "no".into()),
        [given_back(), failed("no")]
    );
    assert_eq!(starts.gave_up(&p("/a"), "no".into()), [failed("no")]);
}

#[test]
fn a_send_refused_its_issue_gives_nothing_back() {
    let mut starts = PageStarts::default();
    starts.take(&p("/a"), Some(&p("/a")));
    assert_eq!(
        starts.taking(&p("/a"), "#42"),
        [Effect::Busy {
            root: p("/a"),
            said: Some("Taking #42…".into()),
            stops: false,
        }]
    );
    assert_eq!(starts.gave_up(&p("/a"), "held".into()), [failed("held")]);
}

/// Started, the issue is its session's: a close gives it back by itself, one
/// that came up keeps it. An agent lost gives it back whether or not its
/// session goes, as the person may be looking at it.
#[test]
fn a_started_send_gives_the_issue_back_once_its_agent_is_lost() {
    let started = || {
        let mut starts = PageStarts::default();
        starts.take(&p("/a"), Some(&p("/a")));
        starts.issue_taken(&p("/a"), 4, false);
        starts.started(&p("/a"), 7, "Claude");
        starts
    };
    let mut lost = started();
    assert!(lost.link(7, Link::Lost, None, true).contains(&given_back()));
    let mut up = started();
    let fx = up.link(7, Link::Connected, None, true);
    assert!(!fx.contains(&given_back()));
    assert!(!started().closed(7).contains(&given_back()));
}

#[test]
fn a_cut_worktree_is_started_in_next() {
    let cut = || {
        let mut starts = PageStarts::default();
        starts.take(&p("/a"), Some(&p("/a")));
        starts.cut(&p("/a"), "feat/x".into(), Wanted::Standing, None, None);
        starts.made(&p("/a"), Ok(worktree(false)), true);
        starts
    };
    assert_eq!(
        cut().gave_up(&p("/a"), "no".into()),
        [starts_in_the_cut(), failed("no")]
    );
    let mut starts = cut();
    starts.started(&p("/a"), 7, "Claude");
    assert!(starts.closed(7).contains(&starts_in_the_cut()));
    starts.take(&p("/a"), Some(&p("/a")));
    assert_eq!(
        starts.gave_up(&p("/a"), "no".into()),
        [failed("no")],
        "the next send cut none"
    );
    for (link, moves) in [(Link::Lost, true), (Link::Connected, false)] {
        let mut starts = cut();
        starts.started(&p("/a"), 7, "Claude");
        let fx = starts.link(7, link, None, true);
        assert_eq!(fx.contains(&starts_in_the_cut()), moves);
    }
}

/// An issue let go that a board waits to start says so, whichever way the
/// send came to nothing; one that was never taken says only why.
#[test]
fn a_failed_send_says_the_board_may_start_its_issue() {
    let taken = |on_board| {
        let mut starts = PageStarts::default();
        starts.take(&p("/a"), Some(&p("/a")));
        starts.issue_taken(&p("/a"), 4, on_board);
        starts
    };
    let both = failed("It broke. The board may start it next");
    let fx = taken(true).gave_up(&p("/a"), "It broke.".into());
    assert_eq!(fx, [given_back(), both.clone()]);
    let mut starts = taken(true);
    starts.started(&p("/a"), 7, "Claude");
    let fx = starts.link(7, Link::Lost, Some("It broke".into()), true);
    assert_eq!(fx, [Effect::Close { uid: 7 }, given_back(), both]);
    let fx = taken(false).gave_up(&p("/a"), "It broke".into());
    assert_eq!(fx, [given_back(), failed("It broke")]);
}

fn point() -> Point {
    Point {
        name: "origin/main".into(),
        commit: "1f2e3d".into(),
        into: None,
    }
}

/// The worktree a send cut, on a branch of its own when `new`.
fn worktree(new: bool) -> Worktree {
    Worktree {
        path: p("/a-cut"),
        branch: "feat/x".into(),
        issue: None,
        from: None,
        start: new.then(|| "1f2e3d".into()),
        made_by: crate::project::MadeBy::Split,
        offload: None,
        build_pin: None,
    }
}

fn says(said: &str, stops: bool) -> Effect {
    Effect::Busy {
        root: p("/a"),
        said: Some(said.into()),
        stops,
    }
}

/// A send of `/a` for a new branch, its base being fetched, and what stops
/// that; its issue is taken first when `issue` says how its board stands.
fn fetching(issue: Option<bool>) -> (PageStarts, Stop) {
    let mut starts = PageStarts::default();
    let fx = send_again(&mut starts, issue);
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], says("Fetching origin/main…", true));
    let stop = match &fx[1] {
        Effect::Settle { stop, .. } => stop.clone(),
        Effect::Busy { .. }
        | Effect::Failed { .. }
        | Effect::Sent { .. }
        | Effect::Show { .. }
        | Effect::Close { .. }
        | Effect::GiveBack { .. }
        | Effect::Cut { .. }
        | Effect::Keep { .. }
        | Effect::Open { .. }
        | Effect::Start { .. }
        | Effect::StartIn { .. } => panic!("{fx:?}"),
    };
    (starts, stop)
}

fn send_again(starts: &mut PageStarts, issue: Option<bool>) -> Vec<Effect> {
    assert!(starts.take(&p("/a"), Some(&p("/a"))), "takes words");
    if let Some(on_board) = issue {
        starts.issue_taken(&p("/a"), 4, on_board);
    }
    let new = Wanted::New(StartFrom::Default);
    let fetches = Some("origin/main");
    starts.cut(&p("/a"), "feat/x".into(), new, Some(p("/w")), fetches)
}

/// The fetch is the one wait that can be called off; its answer is what is
/// cut, and the session starts in what was cut.
#[test]
fn a_new_branch_is_fetched_then_cut_then_started_in() {
    let (mut starts, stop) = fetching(Some(false));
    let cut = Effect::Cut {
        root: p("/a"),
        branch: "feat/x".into(),
        parent: Some(p("/w")),
        start: Some(point()),
    };
    assert_eq!(
        starts.settled(&p("/a"), &stop, Ok(point())),
        [says("Making worktree feat/x…", false), cut]
    );
    assert!(starts.call_off(&p("/a")).is_empty(), "past calling off");
    let opened = Effect::Open {
        root: p("/a"),
        worktree: Worktree {
            issue: Some(4),
            ..worktree(true)
        },
    };
    let made = starts.made(&p("/a"), Ok(worktree(true)), true);
    assert_eq!(made, [opened]);
    let start = Effect::Start {
        root: p("/a"),
        folder: p("/a-cut"),
    };
    assert_eq!(starts.opened(&p("/a"), &p("/a-cut"), true), [start]);
}

#[test]
fn a_branch_that_stands_is_cut_at_once_and_works_no_issue() {
    let mut starts = PageStarts::default();
    starts.take(&p("/a"), Some(&p("/a")));
    starts.issue_taken(&p("/a"), 4, false);
    let fetches = Some("origin/main");
    let standing = Wanted::Standing;
    let fx = starts.cut(&p("/a"), "feat/x".into(), standing, None, fetches);
    let cut = Effect::Cut {
        root: p("/a"),
        branch: "feat/x".into(),
        parent: None,
        start: None,
    };
    assert_eq!(fx, [says("Making worktree feat/x…", false), cut]);
    let opened = Effect::Open {
        root: p("/a"),
        worktree: worktree(false),
    };
    let made = starts.made(&p("/a"), Ok(worktree(false)), true);
    assert_eq!(made, [opened]);
}

/// What was called off answers for nobody, not even the send made since.
#[test]
fn a_late_answer_is_not_the_next_sends() {
    let (mut starts, first) = fetching(None);
    assert_eq!(starts.call_off(&p("/a")), [done(p("/a"))]);
    assert!(starts.settled(&p("/a"), &first, Ok(point())).is_empty());
    send_again(&mut starts, None);
    assert!(starts.settled(&p("/a"), &first, Ok(point())).is_empty());
    assert_eq!(starts.call_off(&p("/a")), [done(p("/a"))], "still fetching");
}

/// The worktree stands whatever became of its project, which keeps it.
#[test]
fn a_worktree_with_nowhere_to_open_is_kept_and_said() {
    let cut = || {
        let (mut starts, stop) = fetching(None);
        starts.settled(&p("/a"), &stop, Ok(point()));
        starts
    };
    let kept = Effect::Keep {
        root: p("/a"),
        worktree: worktree(true),
    };
    assert_eq!(
        cut().made(&p("/a"), Ok(worktree(true)), false),
        [kept, starts_in_the_cut(), failed(PROJECT_GONE)]
    );
    let mut starts = cut();
    starts.made(&p("/a"), Ok(worktree(true)), true);
    let why = "/a-cut was made, but its project could not take it";
    assert_eq!(
        starts.opened(&p("/a"), &p("/a-cut"), false),
        [starts_in_the_cut(), failed(why)]
    );
    let failed_cut = cut().made(&p("/a"), Err("no room".into()), true);
    assert_eq!(failed_cut, [failed("no room")]);
}

/// Called off, the page says nothing went wrong and takes words again; an
/// issue its board may start next is said all the same.
#[test]
fn a_send_called_off_gives_its_issue_back_and_leaves_the_page() {
    let called_off = |taken: Option<bool>| {
        let (mut starts, _) = fetching(taken);
        let fx = starts.call_off(&p("/a"));
        assert!(starts.take(&p("/a"), Some(&p("/a"))), "sends again");
        fx
    };
    assert_eq!(called_off(None), [done(p("/a"))]);
    assert_eq!(called_off(Some(false)), [given_back(), done(p("/a"))]);
    assert_eq!(
        called_off(Some(true)),
        [
            given_back(),
            failed("Called off. The board may start it next")
        ]
    );
}

#[test]
fn a_refusal_carries_its_way_on_to_the_page() {
    let (mut starts, stop) = fetching(None);
    let way = Some(WayOn::AsItStands);
    let refused = Unsettled::Refused {
        why: "feat/x exists already".into(),
        way: way.clone(),
    };
    let said = Effect::Failed {
        root: p("/a"),
        why: "feat/x exists already".into(),
        way,
    };
    assert_eq!(starts.settled(&p("/a"), &stop, Err(refused)), [said]);
}
