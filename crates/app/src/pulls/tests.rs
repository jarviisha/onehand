use super::*;
use crate::holds::tests::{project, until};
use crate::shell::rig::{folder, shell};
use gpui::VisualTestContext;
use onehand_core::connector::{PrState, fake};
use onehand_core::issues::work::fixture;
use onehand_core::task::Section;

const URL: &str = "https://forge.test/o/r/pull/8";

/// The forge's answer for [`URL`], as a read of it lands.
fn answered(state: PrState, cx: &mut VisualTestContext) {
    let read = fake::pull(state, URL);
    let input = Input::Answered {
        url: URL.into(),
        read: Ok(Some(read)),
        now: onehand_core::Now::read(),
    };
    cx.update(|_, cx| handle(input, cx));
}

/// Issue 4 of `file` standing on [`URL`], delivered by a session.
fn deliver(file: &Path, asks: bool) {
    let issues = serde_json::json!({"next": 5, "issues": [{
        "number": 4, "title": "Ship it", "open": true,
        "finished": {
            "by": {"kind": "session", "conversation": "s1"},
            "pull": {"number": 8, "url": URL},
            "close_on_merge": asks,
        },
    }]});
    std::fs::write(file, issues.to_string()).unwrap();
}

fn open(file: &Path) -> bool {
    let kept = onehand_core::issues::load_blocking(file).unwrap();
    kept.get(4).unwrap().open()
}

/// Read merged, the pull request a local issue stands on closes it on disk,
/// its result having asked for that.
#[gpui::test]
fn a_merge_closes_the_issue_that_asked(cx: &mut gpui::TestAppContext) {
    let dir = folder("pulls-merged");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, file) = project(90, &dir, None, window, &shell, cx);
    deliver(&file, true);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.open_root(root, window, cx));
        look(cx);
    });
    // The gather lands from a thread of its own, the answer after it.
    until(cx, |cx| {
        answered(PrState::Merged, cx);
        !open(&file)
    });
    let kept = onehand_core::issues::load_blocking(&file).unwrap();
    let last = kept.get(4).unwrap().notes().last().unwrap();
    assert_eq!(last.text, "Closed: pull request #8 merged");
    let _ = std::fs::remove_dir_all(dir);
}

/// A done task is listed under *To review* while its pull request is read
/// open, and offers it and its merge there; under *Finished* before the read and after the
/// merge.
#[gpui::test]
fn a_done_task_is_to_review_while_its_pull_request_is_open(cx: &mut gpui::TestAppContext) {
    let dir = folder("pulls-to-review");
    let (_, _, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let task = fixture::done_task("t1", "b", "Forge");
    let (root, url) = (
        task.setup().repo.clone(),
        task.delivered_pull().unwrap().url,
    );
    cx.update(|_, cx| crate::task::add(task, cx));
    let read = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let row = crate::task::rows(std::slice::from_ref(&root), cx).remove(0);
            let acts = crate::tasks_page::task_acts(&row, false);
            let counts = crate::task::needing(std::slice::from_ref(&root), cx);
            (row.section(), acts.len(), counts)
        })
    };
    assert_eq!(read(cx), (Section::Finished, 0, (0, 0)));
    for (state, section, acts, counts) in [
        (PrState::Open, Section::ToReview, 3, (0, 1)),
        (PrState::Merged, Section::Finished, 0, (0, 0)),
    ] {
        let pr = fake::pull(state, &url);
        let input = Input::Answered {
            url: url.clone(),
            read: Ok(Some(pr)),
            now: onehand_core::Now::read(),
        };
        cx.update(|_, cx| handle(input, cx));
        assert_eq!(read(cx), (section, acts, counts), "{state:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// *To review* tells waiting, nothing, not read and read of old apart, on the
/// page as drawn: *Nothing to review* only once everything was read.
#[gpui::test]
fn to_review_draws_each_state_as_its_own(cx: &mut gpui::TestAppContext) {
    let dir = folder("pulls-states");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, root, _) = project(92, &dir, None, window, &shell, cx);
    // Another task, so the page draws its boxes.
    let here = |id: &str, pulled: bool| -> onehand_core::task::Task {
        let mut said = serde_json::to_value(fixture::done_task(id, id, "Forge")).unwrap();
        said["setup"]["repo"] = root.to_str().unwrap().into();
        for run in said["runs"].as_array_mut().unwrap() {
            run["setup"]["repo"] = root.to_str().unwrap().into();
            if !pulled {
                run["pull_request"] = serde_json::Value::Null;
            }
        }
        serde_json::from_value(said).unwrap()
    };
    let (plain, task) = (here("t0", false), here("t1", true));
    let url = task.delivered_pull().unwrap().url;
    cx.update(|window, cx| {
        crate::task::add(plain, cx);
        crate::task::add(task.clone(), cx);
        shell.update(cx, |shell, cx| shell.open_root(root.clone(), window, cx));
    });
    until(cx, |cx| {
        cx.update(|_, cx| shell.read(cx).page_roots().contains(&root))
    });
    cx.update(|window, cx| {
        // Narrowed to it, the rig's own folder being a project too.
        shell.update(cx, |shell, cx| {
            shell.show_tasks(Some(root.clone()), window, cx)
        })
    });
    let forge: &'static dyn onehand_core::connector::Connector =
        Box::leak(Box::new(fake::Fake::SERVING));
    let gathered = |failed: bool, cx: &mut VisualTestContext| {
        let read = Project {
            id: id.clone(),
            root: root.clone(),
            forge: Some(forge),
            deliveries: Vec::new(),
            tasks: vec![task.delivered_pull().unwrap()],
        };
        let input = match failed {
            true => Input::Gathered {
                read: Vec::new(),
                unread: vec![(id.clone(), root.clone())],
            },
            false => Input::Gathered {
                read: vec![read],
                unread: Vec::new(),
            },
        };
        // The drive alone: nothing is carried to a real forge.
        cx.update(|_, cx| {
            cx.update_global::<Shared, _>(|shared, _| drop(shared.pulls.handle(input)))
        });
    };
    let answer = |read: Result<PrState, &str>, cx: &mut VisualTestContext| {
        let input = Input::Answered {
            url: url.clone(),
            read: read
                .map(|state| Some(fake::pull(state, &url)))
                .map_err(str::to_string),
            now: onehand_core::Now::read(),
        };
        cx.update(|_, cx| {
            cx.update_global::<Shared, _>(|shared, _| drop(shared.pulls.handle(input)))
        });
    };
    let fresh = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            cx.update_global::<Shared, _>(|shared, _| shared.pulls = Default::default())
        });
    };
    // Which of its lines the box draws: waiting, empty, failed.
    let marks = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        ["To review-waiting", "To review-empty", "To review-failed"]
            .map(|mark| cx.debug_bounds(mark).is_some())
    };
    // Tried a while: a waiting line once shown stands its least.
    let drawn = |lines: [bool; 3], why: &str, cx: &mut VisualTestContext| {
        for _ in 0..100 {
            if marks(cx) == lines {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("{why}: {:?}", marks(cx));
    };
    fresh(cx);
    drawn([true, false, false], "never read: loading", cx);
    gathered(true, cx);
    drawn([false, false, true], "its issues never read", cx);
    gathered(false, cx);
    drawn([true, false, false], "its pull request on its way", cx);
    answer(Err("offline"), cx);
    drawn([false, false, true], "never read: failed", cx);
    answer(Ok(PrState::Closed), cx);
    drawn([false, true, false], "read, and none to review", cx);
    answer(Err("offline"), cx);
    drawn([false, true, true], "none as last read", cx);
    answer(Ok(PrState::Open), cx);
    drawn([false, false, false], "its row alone", cx);
    answer(Err("offline"), cx);
    drawn([false, false, true], "its row, as last read", cx);
    // Another delivered meanwhile: the row stays, and a note under it says
    // more are read until that one is.
    answer(Ok(PrState::Open), cx);
    let other = "https://forge.test/o/r/pull/9";
    let mut said = serde_json::to_value(here("t2", true)).unwrap();
    for run in said["runs"].as_array_mut().unwrap() {
        run["pull_request"]["url"] = other.into();
    }
    let second = serde_json::from_value(said).unwrap();
    cx.update(|_, cx| crate::task::add(second, cx));
    // Adding it looks, as a delivery does: what the look finds is dropped.
    fresh(cx);
    gathered(false, cx);
    answer(Ok(PrState::Open), cx);
    let noted = |shown: bool, cx: &mut VisualTestContext| {
        for _ in 0..100 {
            let lines = marks(cx);
            let note = cx.debug_bounds("To review-note").is_some();
            if (lines, note) == ([false; 3], shown) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the note under the rows, wanted: {shown}");
    };
    noted(true, cx);
    let input = Input::Answered {
        url: other.into(),
        read: Ok(Some(fake::pull(PrState::Closed, other))),
        now: onehand_core::Now::read(),
    };
    cx.update(|_, cx| cx.update_global::<Shared, _>(|shared, _| drop(shared.pulls.handle(input))));
    noted(false, cx);
    // The last read landing under the waiting line: the row takes its place,
    // and never with a note that more are read.
    fresh(cx);
    gathered(false, cx);
    drawn([true, false, false], "both on their way", cx);
    // Past the line's delay, so it shows and is owed its least.
    std::thread::sleep(std::time::Duration::from_millis(250));
    drawn([true, false, false], "the line shown", cx);
    for (at, state) in [(other, PrState::Closed), (url.as_str(), PrState::Open)] {
        let input = Input::Answered {
            url: at.into(),
            read: Ok(Some(fake::pull(state, at))),
            now: onehand_core::Now::read(),
        };
        cx.update(|_, cx| {
            cx.update_global::<Shared, _>(|shared, _| drop(shared.pulls.handle(input)))
        });
    }
    let mut waited = true;
    for _ in 0..100 {
        waited = marks(cx)[0];
        let note = cx.debug_bounds("To review-note").is_some();
        assert!(!note, "nothing more is read");
        if !waited {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!waited, "the row takes the line's place");
    let _ = std::fs::remove_dir_all(dir);
}

/// A forge with #8 and #9 open, this test's own.
static LINKS: fake::Fake = fake::Fake {
    pulls: &[
        ("b", PrState::Open, URL),
        ("c", PrState::Open, "https://forge.test/o/r/pull/9"),
    ],
    ..fake::Fake::SERVING
};

/// *Link pull request…* opens on what is linked now, and Enter in its field
/// links the one typed, its merge to do what the tick says, and closes.
#[gpui::test]
fn a_link_made_on_the_dialog_is_written(cx: &mut gpui::TestAppContext) {
    static CONNECTORS: [&dyn onehand_core::connector::Connector; 1] = [&LINKS];
    let dir = folder("pulls-linked");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, file) = project(93, &dir, None, window, &shell, cx);
    deliver(&file, true);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let on = crate::shell::Linked {
                root: root.clone(),
                number: 4,
                title: "Ship it".into(),
                by: Holder::Session {
                    conversation: Some("s1".into()),
                },
                current: Some(PullRef {
                    number: 8,
                    url: URL.into(),
                }),
                closes: true,
                closes_itself: false,
            };
            shell.open_link_pull(on, Vec::new(), window, cx);
            let draft = shell.link_pull_draft_mut().unwrap();
            draft.connectors = &CONNECTORS;
            draft.typed.clone().set_value("#9", window, cx);
            shell.tick_link_closes(false, cx);
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    until(cx, |cx| {
        cx.update(|_, cx| shell.read(cx).link_pull_draft().is_none())
    });
    let kept = onehand_core::issues::load_blocking(&file).unwrap();
    let finished = kept.get(4).unwrap().finished().unwrap();
    let pull = finished.pull.as_ref().unwrap();
    assert_eq!(pull.number, 9);
    assert_eq!(pull.url, "https://forge.test/o/r/pull/9");
    assert!(!finished.close_on_merge, "as the tick was left");
    let _ = std::fs::remove_dir_all(dir);
}

/// *Link* says on the dialog what it cannot read, and keeps it up.
#[gpui::test]
fn a_link_refused_is_said_on_the_dialog(cx: &mut gpui::TestAppContext) {
    let dir = folder("pulls-link");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, file) = project(91, &dir, None, window, &shell, cx);
    deliver(&file, false);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let on = crate::shell::Linked {
                root: root.clone(),
                number: 4,
                title: "Ship it".into(),
                by: Holder::Session {
                    conversation: Some("s1".into()),
                },
                current: Some(PullRef {
                    number: 8,
                    url: URL.into(),
                }),
                closes: true,
                closes_itself: false,
            };
            shell.open_link_pull(on, Vec::new(), window, cx);
            let draft = shell.link_pull_draft().unwrap();
            // Linking again keeps what a merge was to do.
            assert!(draft.closes);
            assert_eq!(draft.typed.value(cx), "8");
            draft.typed.clone().set_value("soon", window, cx);
            shell.commit_link_pull(cx);
            let draft = shell.link_pull_draft().unwrap();
            let refused = Some("Type its number or its address");
            assert_eq!(draft.error.as_deref(), refused);
            // The project is served by no forge, so none is asked.
            draft.typed.clone().set_value("#8", window, cx);
            shell.commit_link_pull(cx);
            shell.cancel_link_pull(cx);
            assert!(shell.link_pull_draft().is_some_and(|d| d.linking));
        })
    });
    until(cx, |cx| {
        cx.update(|_, cx| {
            (shell.read(cx).link_pull_draft()).is_some_and(|d| !d.linking && d.error.is_some())
        })
    });
    let _ = std::fs::remove_dir_all(dir);
}
