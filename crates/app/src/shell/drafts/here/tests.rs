//! A new branch asked for in a worktree at hand, by the form.

use super::super::tests::{Up, log, until};
use crate::chat::session::tests::carrier::turn;
use crate::shell::rig::{self, nowhere, shown_session, strain};
use gpui::{TestAppContext, px};
use onehand_core::chat::drive::{Code, Intake, Origin};
use onehand_core::git::branch::current_branch_blocking;
use onehand_core::project::{MadeBy, Worktree};
use std::path::PathBuf;

/// A project on screen holding the worktree on `w`, which `made_by` cut for
/// issue 4.
fn up<'a>(case: &str, seed: u64, made_by: MadeBy, cx: &'a mut TestAppContext) -> (Up<'a>, PathBuf) {
    let up = Up::new(case, seed, true, cx);
    let wt = std::fs::canonicalize(up.dir.join("wt")).unwrap();
    let worktree = Worktree {
        issue: Some(4),
        made_by,
        ..rig::split(wt.clone(), "w")
    };
    let main = up.main.clone();
    up.cx
        .update(|_, cx| crate::projects::record(&main, worktree, cx));
    up.cx.run_until_parked();
    (up, wt)
}

/// Put the form up on `folder` with `branch` named, and wait until what is
/// checked out there was read.
fn form(up: &mut Up, folder: &std::path::Path, branch: &str) {
    up.act(|shell, window, cx| {
        shell.begin_branch_here(folder, window, cx);
        shell.worktree_branch.set_value(branch, window, cx);
    });
    let shell = up.shell.clone();
    until(up.cx, |cx| {
        cx.update(|_, cx| {
            let draft = shell.read(cx).split.form().expect("up");
            draft.bases.is_some()
        })
    });
}

/// Wait until the form closed on what it made.
fn made(up: &mut Up) {
    let shell = up.shell.clone();
    until(up.cx, |cx| {
        cx.update(|_, cx| match shell.read(cx).split.form() {
            Some(draft) => {
                assert_eq!(draft.error, None);
                false
            }
            None => true,
        })
    });
}

fn on(folder: &std::path::Path) -> String {
    current_branch_blocking(folder).unwrap()
}

fn send(uid: u64, up: &mut Up) -> Intake {
    up.cx.update(|_, cx| {
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            (session.prompt("go", &[], Origin::Person, Code::Here, cx)).intake
        })
    })
}

/// The same folder, on a branch from the base and not from the one it stood
/// on, recorded for no issue; the idle session there goes on.
#[gpui::test]
fn a_new_branch_takes_the_place_of_the_one_there(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-made", 917_001, MadeBy::Split, cx);
    rig::git(&wt, &["commit", "-q", "--allow-empty", "-m", "done"]);
    let (uid, _events, _requests) = shown_session(&up.shell, wt.clone(), nowhere(), up.cx);
    form(&mut up, &wt, "feat/y");
    up.act(|shell, window, cx| {
        assert_eq!(shell.open_here(&wt, cx).sessions, 1);
        shell.commit_worktree(window, cx)
    });
    made(&mut up);
    assert_eq!(on(&wt), "feat/y");
    assert_eq!(log(&wt), "one");
    let now = up.worktrees().pop().unwrap();
    assert_eq!((now.branch.as_str(), now.issue), ("feat/y", None));
    assert_eq!(now.from.as_deref(), Some("origin/main"));
    assert!(now.start.is_some());
    assert_eq!(now.path, wt);
    // What it was on stays where it stood, and the chip follows.
    rig::git(&up.main, &["rev-parse", "--verify", "w"]);
    let shell = up.shell.clone();
    until(up.cx, |cx| {
        cx.update(|_, cx| {
            let workspace = &shell.read(cx).window.workspace;
            let row = workspace.active_root().unwrap();
            workspace.git_on_screen(row).map(|git| git.branch.as_str()) == Some("feat/y")
        })
    });
    assert_eq!(send(uid, &mut up), Intake::Sent);
}

/// Said with no fetch waited for, and gone once the turn is over.
#[gpui::test]
fn an_agent_at_work_there_refuses_it(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-busy", 917_002, MadeBy::Split, cx);
    let (uid, mut events, _requests) = shown_session(&up.shell, wt.clone(), nowhere(), up.cx);
    assert_eq!(send(uid, &mut up), Intake::Sent);
    let origin = up.dir.join("origin.git");
    let origin = origin.to_str().unwrap();
    rig::git(&up.main, &["remote", "set-url", "origin", "/nowhere"]);
    form(&mut up, &wt, "feat/y");
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    let said = up.refused();
    assert!(said.contains("is still working here"), "{said}");
    assert_eq!(on(&wt), "w");
    rig::git(&up.main, &["remote", "set-url", "origin", origin]);
    turn(&mut events);
    up.cx.run_until_parked();
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    made(&mut up);
    assert_eq!(on(&wt), "feat/y");
}

/// git's own refusal is said on the form, and the checkout let go.
#[gpui::test]
fn one_refused_changes_nothing_and_lets_the_checkout_go(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-dirty", 917_003, MadeBy::Split, cx);
    let (uid, _events, _requests) = shown_session(&up.shell, wt.clone(), nowhere(), up.cx);
    std::fs::write(wt.join("new.txt"), "new").unwrap();
    form(&mut up, &wt, "feat/y");
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    let said = up.refused();
    assert!(said.contains("not committed"), "{said}");
    assert_eq!(on(&wt), "w");
    assert_eq!(up.worktrees().pop().unwrap().issue, Some(4));
    assert_eq!(send(uid, &mut up), Intake::Sent);
}

/// Run what waits one piece at a time until `done`, and nothing after it: git
/// is run in one piece, so what follows it has not begun.
fn step_until(up: &mut Up, done: impl Fn() -> bool) {
    for _ in 0..5_000 {
        if done() {
            return;
        }
        if !up.cx.executor().tick() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    panic!("never came to pass");
}

/// Press the form, and stop once its base was fetched, before the window
/// hears of it.
fn fetched(up: &mut Up) {
    use std::os::unix::fs::PermissionsExt as _;
    let (script, there) = (up.dir.join("upload"), up.dir.join("fetched"));
    let run = format!(
        "#!/bin/sh\ntouch '{}'\nexec git-upload-pack \"$@\"\n",
        there.display()
    );
    std::fs::write(&script, run).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let script = script.to_str().unwrap();
    rig::git(&up.main, &["config", "remote.origin.uploadpack", script]);
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    step_until(up, || there.exists());
}

/// Open a file of `wt` in the window's editor, the keyboard on it.
fn open(up: &mut Up, wt: &std::path::Path) {
    let file = wt.join("sub").join("a.txt");
    up.act(|shell, window, cx| shell.open_file(&file, window, cx));
    up.settle();
}

/// Type in the file opened, letting nothing else run.
fn edit(up: &mut Up, wt: &std::path::Path) {
    let shell = up.shell.clone();
    up.cx.update(|window, cx| {
        let workbench = shell.read(cx).workbench.clone();
        workbench.update(cx, |w, cx| w.focus_active(window, cx));
    });
    up.cx.update(|window, cx| {
        window.dispatch_keystroke(gpui::Keystroke::parse("x").unwrap(), cx);
    });
    up.act(|shell, _, cx| {
        assert_eq!(shell.workbench.read(cx).unsaved_in(wt, false, cx), 1);
    });
}

const UNSAVED: &str = "1 file from here is edited and not saved: save or close it first";

/// Before anything is fetched, and again once it was: what was typed
/// meanwhile is as much a person's work.
#[gpui::test]
fn a_file_edited_there_and_not_saved_refuses_it(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-unsaved", 917_004, MadeBy::Split, cx);
    let (_uid, _events, _requests) = shown_session(&up.shell, wt.clone(), nowhere(), up.cx);
    open(&mut up, &wt);
    form(&mut up, &wt, "feat/y");
    fetched(&mut up);
    edit(&mut up, &wt);
    assert_eq!(up.refused(), UNSAVED);
    assert_eq!(on(&wt), "w");
    rig::git(&up.main, &["remote", "set-url", "origin", "/nowhere"]);
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    assert_eq!(up.refused(), UNSAVED);
}

/// Agents go on while the base is fetched, and one that began then wins.
#[gpui::test]
fn an_agent_that_began_during_the_fetch_wins(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-raced", 917_010, MadeBy::Split, cx);
    let (uid, _events, _requests) = shown_session(&up.shell, wt.clone(), nowhere(), up.cx);
    form(&mut up, &wt, "feat/y");
    fetched(&mut up);
    assert_eq!(send(uid, &mut up), Intake::Sent);
    let said = up.refused();
    assert!(said.contains("is still working here"), "{said}");
    assert_eq!(on(&wt), "w");
}

#[gpui::test]
fn cancel_calls_its_fetch_off_and_switches_nothing(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-cancel", 917_005, MadeBy::Split, cx);
    form(&mut up, &wt, "feat/y");
    fetched(&mut up);
    up.act(|shell, _, cx| {
        shell.cancel_worktree(cx);
        assert!(!shell.split.form().expect("still up").press.under_way());
    });
    up.settle();
    assert_eq!(on(&wt), "w");
    up.act(|shell, _, _| assert_eq!(shell.split.form().unwrap().error, None));
}

/// The window closed while git switches: it is recorded all the same. Until
/// then the form has nothing left to call off.
#[gpui::test]
fn one_whose_window_closes_meanwhile_is_recorded(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-closed", 917_011, MadeBy::Split, cx);
    form(&mut up, &wt, "feat/y");
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    step_until(&mut up, || on(&wt) == "feat/y");
    assert_eq!(up.worktrees()[0].branch, "w", "not kept yet");
    up.act(|shell, window, cx| {
        shell.cancel_worktree(cx);
        assert!(shell.split.form().expect("still up").press.under_way());
        window.remove_window();
    });
    let main = up.main.clone();
    let cx = &mut up.cx.cx;
    cx.run_until_parked();
    let now = cx.update(|cx| crate::projects::of(&main, cx).unwrap().worktrees[0].clone());
    assert_eq!((now.branch.as_str(), now.issue), ("feat/y", None));
}

/// The way on past a base out of reach is taken in the same folder.
#[gpui::test]
fn a_base_out_of_reach_starts_from_the_copy_the_person_takes(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-away", 917_006, MadeBy::Split, cx);
    up.away();
    form(&mut up, &wt, "feat/y");
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    let said = up.refused();
    assert!(said.starts_with("origin/main could not"), "{said}");
    up.press("way-on");
    made(&mut up);
    assert_eq!(on(&wt), "feat/y");
}

/// Neither the project's own folder nor a task's worktree takes one.
#[gpui::test]
fn the_form_opens_only_on_a_persons_worktree(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-run", 917_007, MadeBy::Run, cx);
    let main = up.main.clone();
    for folder in [&main, &wt] {
        up.act(|shell, window, cx| {
            shell.begin_branch_here(folder, window, cx);
            assert!(shell.split.form().is_none());
        });
    }
}

/// A task finds its work by its branch's name, so it is not renamed either.
#[gpui::test]
fn a_tasks_branch_is_not_renamed(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-task", 917_012, MadeBy::Run, cx);
    let (_uid, _events, _requests) = shown_session(&up.shell, wt, nowhere(), up.cx);
    let shell = up.shell.clone();
    // Its git is read, so nothing else holds the form back.
    until(up.cx, |cx| {
        cx.update(|_, cx| {
            let workspace = &shell.read(cx).window.workspace;
            let row = workspace.active_root().unwrap();
            workspace
                .git_on_screen(row)
                .is_some_and(|git| git.branch == "w")
        })
    });
    up.act(|shell, window, cx| {
        shell.begin_branch_rename(window, cx);
        assert!(shell.branch_draft().is_none());
    });
}

/// *Rename branch…* beside it is of the branch the chip names: the one in the
/// session's worktree, not the project folder's.
#[gpui::test]
fn a_rename_is_of_the_branch_on_screen(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-rename", 917_008, MadeBy::Split, cx);
    let (_uid, _events, _requests) = shown_session(&up.shell, wt.clone(), nowhere(), up.cx);
    let shell = up.shell.clone();
    until(up.cx, |cx| {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.begin_branch_rename(window, cx);
                shell.branch_draft().is_some()
            })
        })
    });
    up.act(|shell, window, cx| {
        assert_eq!(shell.branch_draft().unwrap().from, "w");
        shell.branch_input().set_value("w2", window, cx);
        shell.commit_branch_rename(cx);
    });
    until(up.cx, |cx| {
        cx.update(|_, cx| shell.read(cx).branch_draft().is_none())
    });
    assert_eq!((on(&wt).as_str(), on(&up.main).as_str()), ("w2", "feat/x"));
    let now = up.worktrees().pop().unwrap();
    assert_eq!((now.branch.as_str(), now.issue), ("w2", Some(4)));
}

#[gpui::test]
fn a_long_branch_stays_inside_the_form(cx: &mut TestAppContext) {
    let (mut up, wt) = up("here-long", 917_009, MadeBy::Split, cx);
    let (_uid, _events, _requests) = shown_session(&up.shell, wt.clone(), nowhere(), up.cx);
    form(&mut up, &wt, "feat/y");
    let main = up.main.clone();
    for branch in [
        strain::SHORT.to_string(),
        strain::long(),
        strain::unbroken(),
    ] {
        up.act(|shell, _, cx| {
            let form = shell.split.form().unwrap();
            let (top, mut on) = (form.top.clone(), form.bases.clone().unwrap());
            on.current = Some(branch);
            shell.split.read(&main, Some(&wt), top, on);
            cx.notify();
        });
        for width in [strain::NARROWEST, px(1400.)] {
            strain::width(up.cx, width);
            let stays = strain::bounds(up.cx, "branch-stays");
            let field = strain::bounds(up.cx, "base-field");
            assert!(stays.left() >= field.left(), "{stays:?} in {field:?}");
            assert!(
                stays.right() <= field.right() + strain::SLACK,
                "{stays:?} in {field:?}"
            );
            assert!(stays.bottom() <= field.top(), "over what follows it");
        }
    }
}
