//! *Push…* in a real window, against a repository with an `origin` beside it.

use crate::shell::Shell;
use crate::shell::rig::{folder, git, nowhere, repo_on_a_branch, shell, shown_session};
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use std::path::Path;

fn head(dir: &Path, name: &str) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--verify", "-q", name])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Run until the form is up and still.
fn rested(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    for _ in 0..200 {
        cx.run_until_parked();
        let going = cx.update(|_, cx| {
            (shell.read(cx).push_form()).is_some_and(|form| form.reading() || form.sending())
        });
        if !going {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("it never came to rest");
}

/// Opened, it says what would go and sends nothing; pressed, that is on
/// `origin` and the form is gone.
#[gpui::test]
fn what_the_form_shows_is_sent_by_its_button(cx: &mut TestAppContext) {
    let dir = folder("push-form");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let repo = repo_on_a_branch(&dir, true);
    let long = "a subject far too long for any line ".repeat(8);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", &long]);
    let origin = dir.join("origin.git");
    let at = repo.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let (_, _events, _requests) = shown_session(&shell, repo.clone(), nowhere(), cx);
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.begin_push(window, cx)));
    rested(&shell, cx);
    cx.update(|_, cx| {
        let plan = shell.read(cx).push_form().unwrap().plan().unwrap();
        assert_eq!((plan.count, plan.new, plan.base), (2, true, false));
    });
    assert_eq!(head(&origin, "feat/x"), "");
    // Each commit is a line of its own inside the dialog, narrow or wide.
    for wide in [420., 1400.] {
        cx.simulate_resize(size(px(wide), px(700.)));
        cx.run_until_parked();
        let mut row = |name| cx.debug_bounds(name).expect(name);
        let (first, second) = (row("push-commit-0"), row("push-commit-1"));
        assert_eq!(first.size.height, second.size.height, "at {wide}");
        assert!(first.right() <= px(wide), "{first:?} at {wide}");
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.update(|_, cx| shell.read(cx).push_form().is_some()));
    assert_eq!(head(&origin, "feat/x"), "");
    let press = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.press_push(window, cx)))
    };
    press(cx);
    rested(&shell, cx);
    assert_eq!(head(&origin, "feat/x"), head(&repo, "HEAD"));
    assert!(cx.update(|_, cx| shell.read(cx).push_form().is_none()));

    // The branch work goes into says so, and Esc puts the form away.
    git(&repo, &["checkout", "-q", "main"]);
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.begin_push(window, cx)));
    rested(&shell, cx);
    cx.run_until_parked();
    assert!(cx.debug_bounds("push-base").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.update(|_, cx| shell.read(cx).push_form().is_none()));
    let _ = std::fs::remove_dir_all(dir);
}
