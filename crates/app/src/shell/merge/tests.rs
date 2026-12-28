//! *Merge…* in a real window, on a forge that holds one pull request.

use crate::shell::Shell;
use crate::shell::rig::{folder, nowhere, shell};
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use onehand_core::connector::fake::Fake;
use onehand_core::connector::{Connector, PrState};
use std::path::Path;

const URL: &str = "https://forge.test/o/r/pull/7";

fn rested(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    super::super::drafts::tests::until(cx, |cx| {
        cx.update(|_, cx| {
            (shell.read(cx).merge_form()).is_none_or(|form| !form.reading() && !form.acting())
        })
    });
    cx.run_until_parked();
}

/// It shows what it is to merge and holds at the narrowest, Enter leaves it
/// be, and once the forge took it the form is gone; Esc puts one away.
#[gpui::test]
fn what_the_form_shows_is_handed_to_the_forge_by_its_button(cx: &mut TestAppContext) {
    static FORGE: Fake = Fake {
        pulls: &[(
            "fix/a-branch-named-longer-than-most-are",
            PrState::Open,
            URL,
        )],
        ..Fake::SERVING
    };
    static FORGES: [&dyn Connector; 1] = [&FORGE];
    let dir = folder("merge-form");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.merge_forges = &FORGES;
            shell.begin_merge(Path::new("/tmp"), URL, window, cx);
        })
    });
    rested(&shell, cx);
    for wide in [420., 1400.] {
        cx.simulate_resize(size(px(wide), px(700.)));
        cx.run_until_parked();
        let facts = cx.debug_bounds("merge-facts").expect("what it is");
        assert!(
            facts.left() >= px(0.) && facts.right() <= px(wide),
            "{facts:?}"
        );
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.update(|_, cx| shell.read(cx).merge_form().is_some()));
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.press_merge(window, cx)));
    rested(&shell, cx);
    // The fake takes it and still lists it open.
    assert!(cx.update(|_, cx| shell.read(cx).merge_form().is_none()));
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.begin_merge(Path::new("/tmp"), URL, window, cx)
        })
    });
    rested(&shell, cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.update(|_, cx| shell.read(cx).merge_form().is_none()));
    let _ = std::fs::remove_dir_all(dir);
}

/// A draft's button marks it ready and leaves the form up, to merge it by a
/// press of its own.
#[gpui::test]
fn a_draft_is_marked_ready_in_the_form(cx: &mut TestAppContext) {
    static FORGE: Fake = Fake {
        pulls: &[("fix/x", PrState::Open, URL)],
        drafts: std::sync::atomic::AtomicBool::new(true),
        ..Fake::SERVING
    };
    static FORGES: [&dyn Connector; 1] = [&FORGE];
    let dir = folder("merge-draft");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.merge_forges = &FORGES;
            shell.begin_merge(Path::new("/tmp"), URL, window, cx);
        })
    });
    rested(&shell, cx);
    for (warned, up) in [(true, true), (false, false)] {
        for wide in [420., 1400.] {
            cx.simulate_resize(size(px(wide), px(700.)));
            cx.run_until_parked();
            assert_eq!(cx.debug_bounds("merge-warning").is_some(), warned);
            let button = cx.debug_bounds("commit-merge").expect("its button");
            assert!(button.left() >= px(0.) && button.right() <= px(wide));
        }
        let button = cx.debug_bounds("commit-merge").unwrap().center();
        cx.simulate_click(button, gpui::Modifiers::default());
        rested(&shell, cx);
        assert_eq!(cx.update(|_, cx| shell.read(cx).merge_form().is_some()), up);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// *Close pull request…* asks first, and neither Esc nor Enter answers for the
/// person; answered, it is closed and said so.
#[gpui::test]
fn closing_one_is_asked_about_first(cx: &mut TestAppContext) {
    static FORGE: Fake = Fake {
        pulls: &[("fix/x", PrState::Closed, URL)],
        ..Fake::SERVING
    };
    static FORGES: [&dyn Connector; 1] = [&FORGE];
    let dir = folder("close-pull");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let ask = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.merge_forges = &FORGES;
                shell.ask_close_pull("/tmp".into(), URL.into(), window, cx);
            })
        });
        cx.run_until_parked();
        cx.debug_bounds("dialog-0").is_some()
    };
    let toasts = |cx: &mut VisualTestContext| cx.update(onehand_ui::toasts_shown);
    assert!(ask(cx), "it asks");
    for key in ["escape", "enter"] {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        assert!(cx.debug_bounds("dialog-0").is_none(), "{key}");
        assert_eq!(toasts(cx), 0, "{key}");
        assert!(ask(cx));
    }
    // *Close* is past *Keep*, and pressed by a key as by the pointer.
    cx.simulate_keystrokes("tab tab");
    let keystroke = gpui::Keystroke::parse("space").unwrap();
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    // Said as it begins, then as it is over.
    super::super::drafts::tests::until(cx, |cx| toasts(cx) == 2);
    assert!(!cx.update(|_, cx| crate::state::Shared::global(cx).pulls.closing(URL)));
    let _ = std::fs::remove_dir_all(dir);
}

/// At the narrowest and wide, a pull request with much to say gives way to
/// *Merge…* beside it, which stays whole inside the card.
#[gpui::test]
fn the_pull_requests_line_gives_way_to_its_merge(cx: &mut TestAppContext) {
    use gpui::BorrowAppContext as _;
    use onehand_core::connector::{Check, CheckState, fake};
    use onehand_core::issues::pulls::drive::Input;
    let dir = folder("detail-merge");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    // Of the project the rig's window holds, so the page lists it.
    let task = onehand_core::issues::work::fixture::done_task("t1", "b", "Forge");
    let mut said = serde_json::to_value(task).unwrap();
    said["setup"]["repo"] = "/tmp".into();
    said["runs"][0]["setup"]["repo"] = "/tmp".into();
    let task: onehand_core::task::Task = serde_json::from_value(said).unwrap();
    let url = task.delivered_pull().unwrap().url;
    let mut pr = fake::pull(PrState::Open, &url);
    pr.conflicting = true;
    pr.checks = vec![Check {
        name: "c".into(),
        state: CheckState::Failed,
        link: None,
    }];
    cx.update(|window, cx| {
        crate::task::add(task, cx);
        shell.update(cx, |shell, cx| shell.show_task("t1", window, cx));
        let read = Input::Answered {
            url,
            read: Ok(Some(pr)),
            now: onehand_core::Now::read(),
        };
        cx.update_global::<crate::state::Shared, _>(|shared, _| drop(shared.pulls.handle(read)));
    });
    // From the least the window gets, the rail beside it.
    for wide in [720., 1400.] {
        cx.simulate_resize(size(px(wide), px(900.)));
        cx.run_until_parked();
        let line = cx.debug_bounds("task-pull-request").expect("its line");
        let merge = cx.debug_bounds("task-merge").expect("its merge");
        assert!(line.right() <= merge.left(), "{line:?} {merge:?} at {wide}");
        assert!(
            merge.right() <= px(wide) && merge.size.width >= px(40.),
            "{merge:?}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// *Merge…* in *Push…* takes that form's place, and what held the keys before
/// both has them again once it is put away.
#[gpui::test]
fn merging_from_a_push_gives_the_keys_back(cx: &mut TestAppContext) {
    use crate::shell::rig::{git, repo_on_a_branch, shown_session};
    static FORGE: Fake = Fake {
        pulls: &[("feat/x", PrState::Open, URL)],
        ..Fake::SERVING
    };
    static FORGES: [&dyn Connector; 1] = [&FORGE];
    let dir = folder("merge-pushed");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let repo = repo_on_a_branch(&dir, true);
    git(&repo, &["push", "-q", "origin", "feat/x"]);
    let at = repo.clone();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            (shell.merge_forges, shell.push_forges) = (&FORGES, &FORGES);
            shell.open_root(at, window, cx)
        })
    });
    let (_, _events, _requests) = shown_session(&shell, repo, nowhere(), cx);
    let held = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx));
    let before = held(cx);
    assert!(before.is_some());
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.begin_push(window, cx)));
    super::super::drafts::tests::until(cx, |cx| {
        cx.update(|_, cx| (shell.read(cx).push_form()).unwrap().standing().is_some())
    });
    for wide in [420., 1400.] {
        cx.simulate_resize(size(px(wide), px(700.)));
        cx.run_until_parked();
        let line = cx.debug_bounds("push-updates").expect("what it updates");
        let merge = cx.debug_bounds("push-merge").expect("its merge");
        assert!(line.right() <= merge.left() && merge.right() <= px(wide));
    }
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.merge_pushed(URL, window, cx)));
    rested(&shell, cx);
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        assert!(shell.push_form().is_none() && shell.merge_form().is_some());
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(held(cx), before);
    let _ = std::fs::remove_dir_all(dir);
}
