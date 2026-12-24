//! Renaming a branch beside the sessions and tasks of real windows.

use super::*;
use crate::chat::session::tests::carrier::turn;
use crate::shell::Shell;
use crate::shell::rig::{self, nowhere, shown_session};
use gpui::{TestAppContext, VisualTestContext};
use onehand_core::acp::AcpRequest;
use onehand_core::chat::drive::{Code, Intake, Origin};
use std::time::Duration;

/// Run the loop until `done`, letting what runs off the UI thread land.
fn until(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    for _ in 0..500 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never came to pass");
}

fn branch(dir: &Path) -> String {
    onehand_core::git::branch::current_branch_blocking(dir).unwrap()
}

/// Put the rename form up on the project on screen, `name` typed in it, and
/// press it; answers why it was refused, or none once it has closed.
fn rename(shell: &Entity<Shell>, name: &str, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.begin_branch_rename(window, cx);
            shell.branch_input().set_value(name, window, cx);
            shell.commit_branch_rename(cx);
        })
    });
    let mut said = None;
    until(cx, |cx| {
        cx.update(|_, cx| match shell.read(cx).branch_draft() {
            Some(draft) => {
                said = draft.error.clone();
                !draft.busy && said.is_some()
            }
            None => true,
        })
    });
    said
}

fn send(uid: u64, cx: &mut VisualTestContext) -> Intake {
    cx.update(|_, cx| {
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            (session.prompt("go", &[], Origin::Person, Code::Here, cx)).intake
        })
    })
}

/// A repository on screen, its git read, in a shell of its own.
fn up<'a>(
    case: &str,
    cx: &'a mut TestAppContext,
) -> (PathBuf, PathBuf, Entity<Shell>, &'a mut VisualTestContext) {
    let dir = rig::folder(case);
    let (_, shell, cx) = rig::shell(cx, dir.join("tasks"), vec![nowhere()]);
    let (main, wt) = rig::repo_with_worktree(&dir);
    let at = main.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    // The form opens once the project's git was read.
    until(cx, |cx| {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.begin_branch_rename(window, cx);
                shell.branch_draft().is_some() && shell.cancel_branch_rename(cx)
            })
        })
    });
    (main, wt, shell, cx)
}

/// **Refused while an agent works there**, git never asked, and done once its
/// turn is over.
#[gpui::test]
fn a_branch_is_not_renamed_under_a_working_agent(cx: &mut TestAppContext) {
    let (main, _, shell, cx) = up("rename-busy", cx);
    let (uid, mut events, _requests) = shown_session(&shell, main.clone(), nowhere(), cx);
    assert_eq!(send(uid, cx), Intake::Sent);
    let said = rename(&shell, "trunk", cx).expect("a refusal");
    assert!(said.contains("is still working here"), "{said}");
    assert_eq!(branch(&main), "main");
    turn(&mut events);
    cx.run_until_parked();
    assert_eq!(rename(&shell, "trunk", cx), None);
    assert_eq!(branch(&main), "trunk");
    // And it is let go: the agent is given work again.
    assert_eq!(send(uid, cx), Intake::Sent);
}

/// **Nor under a first prompt still waiting for its agent**, which would
/// then go to work on what the change made of the checkout.
#[gpui::test]
fn a_first_prompt_on_its_way_keeps_the_checkout(cx: &mut TestAppContext) {
    let (main, _, shell, cx) = up("rename-starting", cx);
    let mut events = rig::canned(cx);
    let uid = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            let opened = shell.open_off_screen(main.clone(), nowhere(), Vec::new(), cx);
            opened.expect("a session").0
        })
    });
    let held = cx.update(|_, cx| {
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            session.prompt_when_up("first", &[], Origin::Person, cx)
        })
    });
    assert_eq!(held, Intake::Held);
    let said = rename(&shell, "trunk", cx).expect("a refusal");
    assert!(said.contains("is still working here"), "{said}");
    assert_eq!(branch(&main), "main");
    // It went, and its turn ended: nobody is there any more.
    let _requests = crate::chat::session::tests::carrier::up(&mut events);
    cx.run_until_parked();
    turn(&mut events);
    cx.run_until_parked();
    assert_eq!(rename(&shell, "trunk", cx), None);
}

/// git's refusal lets the checkout go as well, its words on the form.
#[gpui::test]
fn a_rename_git_refuses_lets_the_checkout_go(cx: &mut TestAppContext) {
    let (main, _, shell, cx) = up("rename-taken", cx);
    let (uid, _events, _requests) = shown_session(&shell, main.clone(), nowhere(), cx);
    let said = rename(&shell, "w", cx).expect("a refusal");
    assert!(said.contains("already exists"), "{said}");
    assert_eq!(send(uid, cx), Intake::Sent);
}

/// Take the checkout at `at`, as [`change`] does before its work.
fn marked(at: &Path, cx: &mut VisualTestContext) -> PathBuf {
    let (tx, rx) = std::sync::mpsc::channel();
    let at = at.to_path_buf();
    cx.update(|_, cx| {
        cx.spawn(async move |cx| {
            let _ = tx.send(begin(&at, "the branch is being renamed", |_| None, cx).await);
        })
        .detach()
    });
    let mut place = None;
    until(cx, |_| {
        place = rx.try_recv().ok();
        place.is_some()
    });
    place.unwrap().expect("nobody works there")
}

/// Why session `uid` sends nothing now.
fn held_up(uid: u64, cx: &mut VisualTestContext) -> String {
    match send(uid, cx) {
        Intake::Refused(why) => why.hint(),
        intake @ (Intake::Sent
        | Intake::Queued
        | Intake::Held
        | Intake::Waiting
        | Intake::CodeFirst
        | Intake::HandoffFirst) => panic!("{intake:?}"),
    }
}

/// **The other order**: while the checkout is being changed its sessions, one
/// opened meanwhile too, send nothing; one in another worktree goes on.
#[gpui::test]
fn sessions_wait_while_their_checkout_is_changed(cx: &mut TestAppContext) {
    let (main, wt, shell, cx) = up("change-first", cx);
    let sub = main.join("sub");
    let (here, _a, _ra) = shown_session(&shell, sub, nowhere(), cx);
    let (far, _b, _rb) = shown_session(&shell, wt, nowhere(), cx);
    let place = marked(&main, cx);
    assert!(held_up(here, cx).contains("the branch is being renamed"));
    assert_eq!(send(far, cx), Intake::Sent);
    let (new, _c, mut asked) = shown_session(&shell, main.clone(), nowhere(), cx);
    assert!(held_up(new, cx).contains("the branch is being renamed"));
    let held = cx.update(|_, cx| {
        let session = crate::windows::session(new, cx).expect("live");
        session.update(cx, |session, cx| {
            session.prompt_when_up("first", &[], Origin::Person, cx)
        })
    });
    assert_eq!(held, Intake::Held);

    cx.update(|_, cx| end(&place, cx));
    cx.run_until_parked();
    let first = std::iter::from_fn(|| asked.try_recv().ok()).find_map(|asked| match asked {
        AcpRequest::Prompt { text, .. } => Some(text),
        AcpRequest::Cancel
        | AcpRequest::PermissionResponse { .. }
        | AcpRequest::ElicitationResponse { .. }
        | AcpRequest::SetMode(_)
        | AcpRequest::SetConfigOption { .. }
        | AcpRequest::StopBackground { .. } => None,
    });
    assert_eq!(first.as_deref(), Some("first"), "what was held goes");
    assert_eq!(send(here, cx), Intake::Sent);
}

/// **What its agent was given counts as where it works**, but for the `.git`
/// one in a linked worktree commits through.
#[gpui::test]
fn a_folder_given_to_an_agent_is_one_it_works_in(cx: &mut TestAppContext) {
    let (main, wt, shell, cx) = up("rename-given", cx);
    let given = |dir: PathBuf, cx: &mut VisualTestContext| {
        let mut events = rig::canned(cx);
        let (uid, _) = cx
            .update(|_, cx| {
                shell.update(cx, |shell, cx| {
                    shell.open_off_screen(wt.clone(), nowhere(), vec![dir], cx)
                })
            })
            .expect("a session");
        let requests = crate::chat::session::tests::carrier::up(&mut events);
        cx.run_until_parked();
        assert_eq!(send(uid, cx), Intake::Sent);
        (events, requests)
    };
    let _linked = given(main.join(".git"), cx);
    assert_eq!(rename(&shell, "trunk", cx), None);
    let _beside = given(main.join("sub"), cx);
    let said = rename(&shell, "again", cx).expect("a refusal");
    assert!(said.contains("is still working here"), "{said}");
}

/// A session of another window counts as one of this one's does, and hears.
#[gpui::test]
fn another_windows_session_is_seen_and_told(cx: &mut TestAppContext) {
    let (main, _, shell, cx) = up("rename-other-window", cx);
    let (second, two) = rig::another(cx, &main);
    let mut events = rig::canned(cx);
    cx.update(|_, cx| {
        crate::windows::with_shell(second, cx, |shell, window, cx| {
            shell.start_session(None, None, window, cx)
        })
    });
    let _requests = crate::chat::session::tests::carrier::up(&mut events);
    cx.run_until_parked();
    let uid = cx.update(|_, cx| two.read(cx).active_session_uid().expect("a session"));
    let place = marked(&main, cx);
    assert!(held_up(uid, cx).contains("the branch is being renamed"));
    cx.update(|_, cx| end(&place, cx));
    assert_eq!(send(uid, cx), Intake::Sent);
    let said = rename(&shell, "trunk", cx).expect("a refusal");
    assert!(said.contains("is still working here"), "{said}");
}

/// **The window it was asked in may close**: the change runs to its end and
/// lets the checkout go.
#[gpui::test]
fn a_change_outlives_its_window(cx: &mut TestAppContext) {
    let (main, _, shell, cx) = up("rename-closed", cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.begin_branch_rename(window, cx);
            shell.branch_input().set_value("trunk", window, cx);
            shell.commit_branch_rename(cx);
        });
        window.remove_window();
    });
    drop(shell);
    let cx = &mut cx.cx;
    for _ in 0..500 {
        cx.run_until_parked();
        let over = cx.update(|cx| crate::task::changing(&main, cx).is_none());
        if over && branch(&main) == "trunk" {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the checkout was not let go");
}

/// **Quitting in the middle keeps what git made**, as the task that would
/// have kept it runs no more.
#[gpui::test]
fn a_change_landed_at_quit_is_kept(cx: &mut TestAppContext) {
    let (main, _, _shell, cx) = up("quit", cx);
    let cx = &mut cx.cx;
    cx.update(boot);
    let kept = std::rc::Rc::new(std::cell::Cell::new(None));
    let (at, tell) = (main.clone(), kept.clone());
    let landed = Arc::new(AtomicBool::new(false));
    let done = landed.clone();
    cx.update(|cx| {
        cx.spawn(async move |cx| {
            let work = move || {
                done.store(true, Ordering::SeqCst);
                Ok(7)
            };
            let keep = move |made: &i32, _: &mut App| tell.set(Some(*made));
            change(&at, "trying", |_| None, work, keep, cx).await
        })
        .detach();
    });
    // Up to the work and not past it.
    while !landed.load(Ordering::SeqCst) {
        assert!(cx.executor().tick(), "it never ran");
    }
    assert_eq!(kept.get(), None);
    cx.quit();
    assert_eq!(kept.get(), Some(7));
}
