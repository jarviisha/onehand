use super::*;
use crate::connector::fake::{pull as answer, Fake};

static FORGE: Fake = Fake::SERVING;

fn id() -> ProjectId {
    serde_json::from_str("\"p1\"").unwrap()
}

fn at(secs: u64) -> Now {
    Now {
        secs,
        at: std::time::Instant::now(),
    }
}

fn url(number: u64) -> String {
    format!("https://forge.test/o/r/pull/{number}")
}

fn pull(number: u64) -> PullRef {
    PullRef {
        number,
        url: url(number),
    }
}

fn by() -> Holder {
    Holder::Session {
        conversation: Some("s".into()),
    }
}

fn of(issue: u64, asks: bool, linked: bool) -> Delivery {
    Delivery {
        issue,
        by: by(),
        pull: pull(issue),
        asks,
        linked,
    }
}

fn project(deliveries: Vec<Delivery>, tasks: Vec<PullRef>) -> Input {
    let read = vec![Project {
        id: id(),
        root: PathBuf::from("/r"),
        forge: Some(&FORGE),
        deliveries,
        tasks,
    }];
    let unread = Vec::new();
    Input::Gathered { read, unread }
}

fn said(fx: &[Effect]) -> Vec<String> {
    fx.iter()
        .map(|effect| match effect {
            Effect::Gather => "gather".into(),
            Effect::Read(asks) => {
                let all: Vec<_> = asks
                    .iter()
                    .map(|a| a.url.rsplit('/').next().unwrap())
                    .collect();
                format!("read {}", all.join(" "))
            }
            Effect::Arm { token, .. } => format!("arm {token}"),
            Effect::Write { change, .. } => match change {
                Change::Merged { number, .. } => format!("merged {number}"),
                Change::LinkPull { number, .. } => format!("link {number}"),
                other => panic!("{other:?}"),
            },
            Effect::Sync { .. } => "sync".into(),
            Effect::Changed => "changed".into(),
        })
        .collect()
}

fn land(d: &mut PullsDrive, number: u64, state: PrState, secs: u64) -> Vec<String> {
    let read = Ok(Some(answer(state, &url(number))));
    said(&d.handle(Input::Answered {
        url: url(number),
        read,
        now: at(secs),
    }))
}

/// A drive that read `deliveries` once, each in `state`, its next turn armed.
fn turned(deliveries: &[Delivery], state: PrState) -> PullsDrive {
    let mut d = PullsDrive::default();
    let _ = d.look();
    let _ = d.handle(project(deliveries.to_vec(), Vec::new()));
    for of in deliveries {
        let _ = land(&mut d, of.issue, state, 10);
    }
    assert_eq!(said(&d.handle(Input::TurnRead)), ["arm 1"]);
    d
}

#[test]
fn a_merge_closes_a_local_issue_that_asked_and_syncs_a_linked_one() {
    let mut d = PullsDrive::default();
    assert_eq!(said(&d.look()), ["gather"]);
    let all = vec![of(1, true, false), of(2, false, false), of(3, false, true)];
    assert_eq!(said(&d.handle(project(all, vec![]))), ["read 1 2 3"]);
    assert_eq!(land(&mut d, 1, PrState::Merged, 1), ["changed", "merged 1"]);
    assert_eq!(land(&mut d, 2, PrState::Merged, 1), ["changed"]);
    assert_eq!(land(&mut d, 3, PrState::Merged, 1), ["changed", "sync"]);
    assert_eq!(land(&mut d, 3, PrState::Open, 1), ["changed"]);
}

#[test]
fn a_linked_issue_is_synced_until_one_lands_then_said_still_open() {
    let mut d = turned(&[of(3, false, true)], PrState::Merged);
    let landed = |landed| Input::Synced { id: id(), landed };
    let turn = |d: &mut PullsDrive| {
        let _ = d.look();
        said(&d.handle(project(vec![of(3, false, true)], vec![])))
    };
    assert!(turn(&mut d).is_empty(), "one sync at a time");
    let _ = d.handle(landed(false));
    assert!(!d.known(&url(3)).unwrap().synced);
    assert_eq!(turn(&mut d), ["sync"], "a failed one is asked again");
    let _ = d.handle(landed(true));
    assert!(d.known(&url(3)).unwrap().synced);
    assert!(turn(&mut d).is_empty());
}

#[test]
fn a_merge_already_read_closes_once_the_issue_asks() {
    let mut d = turned(&[of(1, false, false)], PrState::Merged);
    let _ = d.look();
    let fx = d.handle(project(vec![of(1, true, false)], vec![]));
    assert_eq!(said(&fx), ["merged 1"], "and it is not read again");
}

#[test]
fn a_failed_read_changes_no_fact() {
    let mut d = turned(&[of(1, true, false)], PrState::Open);
    for read in [Err("offline".into()), Ok(None)] {
        let fx = d.handle(Input::Answered {
            url: url(1),
            read,
            now: at(50),
        });
        assert_eq!(said(&fx), ["changed"]);
        let known = d.known(&url(1)).unwrap();
        assert!(known.failed.is_some());
        assert_eq!(
            known.last.as_ref().map(|(pr, at)| (pr.state, *at)),
            Some((PrState::Open, 10))
        );
    }
    let _ = land(&mut d, 1, PrState::Open, 60);
    assert_eq!(d.known(&url(1)).unwrap().failed, None);
}

#[test]
fn a_look_reads_only_what_is_new_or_asked_for_and_a_turn_everything() {
    let mut d = turned(&[of(1, false, false), of(2, false, false)], PrState::Open);
    let now = || {
        project(
            vec![
                of(1, false, false),
                of(2, false, false),
                of(3, false, false),
            ],
            vec![pull(4), pull(3)],
        )
    };
    let _ = d.look();
    assert_eq!(said(&d.handle(now())), ["read 3 4"]);
    let _ = land(&mut d, 3, PrState::Merged, 20);
    let _ = land(&mut d, 4, PrState::Closed, 30);
    assert!(d.handle(Input::TurnRead).is_empty(), "the wait stands");
    assert_eq!(said(&d.refresh(&url(2))), ["gather"]);
    assert_eq!(said(&d.handle(now())), ["read 2"]);
    let _ = land(&mut d, 2, PrState::Open, 40);
    let _ = d.handle(Input::TurnRead);
    assert!(d.handle(Input::Elapsed { token: 0 }).is_empty());
    assert_eq!(said(&d.handle(Input::Elapsed { token: 1 })), ["gather"]);
    // The least recently read first, the merged one never again.
    assert_eq!(said(&d.handle(now())), ["read 1 4 2"]);
    assert_eq!(said(&d.handle(Input::TurnRead)), ["arm 2"]);
}

#[test]
fn a_turn_due_while_a_look_reads_follows_it() {
    let mut d = turned(&[of(1, false, false)], PrState::Open);
    let _ = d.look();
    let _ = d.handle(project(
        vec![of(1, false, false), of(2, false, false)],
        vec![],
    ));
    assert!(d.handle(Input::Elapsed { token: 1 }).is_empty());
    assert_eq!(said(&d.handle(Input::TurnRead)), ["gather"]);
    let fx = d.handle(project(vec![of(1, false, false)], vec![]));
    assert_eq!(said(&fx), ["read 1"]);
}

#[test]
fn a_turn_reads_no_more_than_its_cap_and_the_rest_come_next() {
    let many: Vec<_> = (1..=TURN_READS as u64 + 3)
        .map(|n| of(n, false, false))
        .collect();
    let mut d = PullsDrive::default();
    let _ = d.look();
    let fx = d.handle(project(many.clone(), vec![]));
    let [Effect::Read(asks)] = &fx[..] else {
        panic!("{:?}", said(&fx));
    };
    assert_eq!(asks.len(), TURN_READS);
    let read: Vec<_> = asks.iter().map(|ask| ask.url.clone()).collect();
    for url in &read {
        let read = Ok(Some(answer(PrState::Open, url)));
        let (url, now) = (url.clone(), at(10));
        let _ = d.handle(Input::Answered { url, read, now });
    }
    let _ = d.handle(Input::TurnRead);
    let _ = d.handle(Input::Elapsed { token: 1 });
    let fx = d.handle(project(many, vec![]));
    let [Effect::Read(asks)] = &fx[..] else {
        panic!("{:?}", said(&fx));
    };
    assert!(asks[..3].iter().all(|ask| !read.contains(&ask.url)));
}

#[test]
fn a_lookup_links_one_and_leaves_several_for_a_person() {
    let mut d = PullsDrive::default();
    let mut found = |found| {
        let told = Input::LookedUp {
            id: id(),
            issue: 1,
            by: by(),
            found,
        };
        said(&d.handle(told))
    };
    assert_eq!(found(Lookup::One(pull(81))), ["link 1"]);
    assert_eq!(found(Lookup::None), ["changed"]);
    let several = Lookup::Several([81, 82].map(|n| answer(PrState::Open, &url(n))).into());
    assert_eq!(found(several.clone()), ["changed"]);
    assert_eq!(d.looked(&id(), 1, &by()), Some(&several));
    let other = Holder::Session {
        conversation: Some("newer".into()),
    };
    assert_eq!(d.looked(&id(), 1, &other), None);
    // Looked up again and none found, the older word goes.
    let (id, by) = (id(), by());
    let _ = d.handle(Input::LookedUp {
        id: id.clone(),
        issue: 1,
        by: by.clone(),
        found: Lookup::None,
    });
    assert_eq!(d.looked(&id, 1, &by), None);
}

/// Those that always fail take their turn as the others do, and keep none
/// from theirs.
#[test]
fn reads_that_always_fail_starve_no_other() {
    let all: Vec<_> = (1..=TURN_READS as u64 + 1)
        .map(|n| of(n, false, false))
        .collect();
    let mut d = PullsDrive::default();
    let mut read = BTreeSet::new();
    for turn in 1..=2 {
        let _ = match turn {
            1 => d.look(),
            _ => d.handle(Input::Elapsed { token: 1 }),
        };
        let fx = d.handle(project(all.clone(), vec![]));
        let [Effect::Read(asks)] = &fx[..] else {
            panic!("{:?}", said(&fx));
        };
        for Ask { url, .. } in asks {
            read.insert(url.clone());
            let _ = d.handle(Input::Answered {
                url: url.clone(),
                read: Err("gone".into()),
                now: at(turn * 200),
            });
        }
        let _ = d.handle(Input::TurnRead);
    }
    assert_eq!(read.len(), all.len());
}

/// A project whose issues could not be read keeps what was known of it, and a
/// person's *Refresh* on it still reads.
#[test]
fn a_project_not_read_keeps_what_is_known() {
    let mut d = turned(&[of(1, true, false)], PrState::Open);
    let _ = d.refresh(&url(1));
    let fx = d.handle(Input::Gathered {
        read: vec![],
        unread: vec![id()],
    });
    assert_eq!(said(&fx), ["read 1"]);
    assert!(d.open(&url(1)));
    let _ = d.handle(Input::TurnRead);
    let _ = d.look();
    let _ = d.handle(Input::Gathered {
        read: vec![],
        unread: vec![],
    });
    assert!(d.known(&url(1)).is_none(), "closed, it is let go");
}

#[test]
fn none_to_review_is_sure_only_once_all_were_read() {
    let roots = [PathBuf::from("/r")];
    let mut d = PullsDrive::default();
    assert_eq!(d.unsure(&roots), Some(Unsure::Reading));
    let _ = d.look();
    // A session's, never read, is no task's to list.
    let _ = d.handle(project(vec![of(1, true, false)], vec![pull(2)]));
    assert_eq!(d.unsure(&roots), Some(Unsure::Reading));
    assert_eq!(d.unsure(&[]), None, "of no project shown");
    let _ = d.handle(Input::Answered {
        url: url(2),
        read: Err("offline".into()),
        now: at(6),
    });
    assert_eq!(d.unsure(&roots), Some(Unsure::Unread(1)));
    let _ = land(&mut d, 2, PrState::Closed, 7);
    assert_eq!(d.unsure(&roots), None);
}

/// Open, what a task on no issue delivered waits for a review; a task on an
/// issue only while that issue still stands on it, by whatever pull request
/// it names now.
#[test]
fn an_open_one_waits_for_a_review_while_it_is_what_stands() {
    use crate::issues::work::fixture;
    let mut alone = fixture::done_task("t1", "b", "Forge");
    alone.runs[0].pull_request = Some(crate::workflow::PrOpened {
        number: 7,
        url: url(7),
        at: 0,
    });
    let on = |number| crate::task::IssueRef {
        project: id(),
        number,
    };
    let issue = fixture::on_issue(alone.clone(), on(7), None);
    let another = fixture::on_issue(alone.clone(), on(8), None);
    let by_task = |pull_request| Delivery {
        by: Holder::Task {
            task: "t1".into(),
            run: "r9".into(),
        },
        pull: pull(pull_request),
        ..of(7, false, false)
    };
    let read = |of: Delivery, state| {
        let mut d = PullsDrive::default();
        let _ = d.look();
        let _ = d.handle(project(vec![of], vec![pull(7)]));
        for number in [7, 9] {
            let _ = land(&mut d, number, state, 10);
        }
        d
    };
    let d = read(by_task(7), PrState::Open);
    assert_eq!(d.to_review(&alone), Some(pull(7)));
    assert_eq!(d.to_review(&issue), Some(pull(7)));
    assert_eq!(d.to_review(&another), None, "its issue stands on none");
    // Linked to another by hand, or its last run having opened none.
    let mut later = issue.clone();
    later.runs[0].pull_request = None;
    let d = read(by_task(9), PrState::Open);
    assert_eq!(d.to_review(&issue), Some(pull(9)));
    assert_eq!(d.to_review(&later), Some(pull(9)));
    let mut failed = later.clone();
    failed.runs[0].outcome = Some(crate::workflow::Outcome::Failed("no".into()));
    assert_eq!(d.to_review(&failed), None, "it needs attention");
    // Newer work, a session's, is what the issue stands on.
    let d = read(of(7, false, false), PrState::Open);
    assert_eq!(d.to_review(&issue), None);
    for mut gone in [alone.clone(), issue.clone()] {
        gone.dismissed = true;
        assert_eq!(read(by_task(7), PrState::Open).to_review(&gone), None);
    }
    for state in [PrState::Merged, PrState::Closed] {
        assert_eq!(read(by_task(7), state).to_review(&alone), None, "{state:?}");
    }
    assert_eq!(PullsDrive::default().to_review(&alone), None, "not read");
}
