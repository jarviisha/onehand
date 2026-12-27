//! *Pull* in a real window, against an `origin` another checkout added to.

use super::super::drafts::tests::until;
use super::{UnderWay, stops};
use crate::shell::rig::{folder, git, nowhere, repo_on_a_branch, shell, shown_session};
use gpui::{TestAppContext, VisualTestContext};
use onehand_core::chat::drive::{Code, Origin};
use onehand_core::git::branch::head_blocking;

/// Refused while an agent works there; pressed again once it is done, what
/// `origin` has is here.
#[gpui::test]
fn what_origin_added_is_brought_once_nobody_works_there(cx: &mut TestAppContext) {
    let dir = folder("pull-window");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let repo = repo_on_a_branch(&dir, true);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "theirs"]);
    git(&repo, &["push", "-q", "origin", "feat/x"]);
    let theirs = head_blocking(&repo).unwrap();
    git(&repo, &["reset", "-q", "--hard", "HEAD~1"]);
    let was = head_blocking(&repo).unwrap();
    let at = repo.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let (uid, mut events, _requests) = shown_session(&shell, repo.clone(), nowhere(), cx);
    cx.update(|_, cx| {
        let session = crate::windows::session(uid, cx).expect("live");
        session.update(cx, |session, cx| {
            let _ = session.prompt("go", &[], Origin::Person, Code::Here, cx);
        });
    });
    let press = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.pull(window, cx)));
        assert!(cx.update(|_, cx| stops(&repo, cx)));
        until(cx, |cx| {
            cx.update(|_, cx| !cx.global::<UnderWay>().0.under_way(&repo))
        });
        cx.run_until_parked();
    };
    press(cx);
    assert_eq!(head_blocking(&repo).unwrap(), was);
    crate::chat::session::tests::carrier::turn(&mut events);
    cx.run_until_parked();
    press(cx);
    until(cx, |_| head_blocking(&repo).unwrap() == theirs);
    let _ = std::fs::remove_dir_all(dir);
}
