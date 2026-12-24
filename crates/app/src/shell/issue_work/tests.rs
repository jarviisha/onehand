//! An issue worked from its project's page on a real shell: taken at Send,
//! sent as it then reads, and given back by every start that comes to
//! nothing.

use crate::chat::pane::StartIn;
use crate::chat::session::tests::carrier::up;
use crate::holds::tests::{holder, other, project, until};
use crate::shell::Shell;
use crate::shell::rig::{canned, folder, git, nowhere, shell};
use gpui::{Entity, TestAppContext, VisualTestContext};
use onehand_core::acp::{AcpEvent, AcpRequest};
use onehand_core::issues::drive::Change;
use onehand_core::issues::{Holder, LocalIssue};
use std::path::{Path, PathBuf};

type Requests = tokio::sync::mpsc::UnboundedReceiver<AcpRequest>;

/// The first prompt `requests` was sent.
fn prompted(requests: &mut Requests) -> Option<String> {
    while let Ok(request) = requests.try_recv() {
        if let AcpRequest::Prompt { text, .. } = request {
            return Some(text);
        }
    }
    None
}

/// Issue 4 of `file`, as it reads on disk.
fn issue(file: &Path) -> LocalIssue {
    let kept = onehand_core::issues::load_blocking(file).unwrap();
    kept.get(4).unwrap().clone()
}

/// Issue 4 of project `mint`, held by `by`, put on its page: the shell, the
/// project's folder, a repository, the issues file and the test's folder.
fn on_page(
    mint: u64,
    by: Option<Holder>,
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    PathBuf,
    PathBuf,
    PathBuf,
    &mut VisualTestContext,
) {
    let dir = folder(&format!("work-on-{mint}"));
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let (_, root, file) = project(mint, &dir, by, handle, &shell, cx);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.email", "t@example.com"]);
    git(&root, &["config", "user.name", "T"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "one"]);
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    // It has no remote to follow the default branch of.
    let main = onehand_core::base::Base {
        remote: None,
        branch: "main".into(),
    };
    cx.update(|_, cx| crate::projects::set_base(&root, Some(main), cx));
    let (at, on) = (root.clone(), issue(&file));
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.work_on_issue(&at, on, window, cx)));
    cx.run_until_parked();
    (shell, root, file, dir, cx)
}

/// Write `words` on the page, starting in `start`, and press Send.
fn send(shell: &Entity<Shell>, words: &str, start: Option<StartIn>, cx: &mut VisualTestContext) {
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            if let Some(start) = start {
                pane.set_page_start(start, None, window, cx);
            }
            if !words.is_empty() {
                pane.type_in_composer(words, window, cx);
            }
            pane.press_send(window, cx);
        })
    });
}

fn failure(shell: &Entity<Shell>, root: &Path, cx: &mut VisualTestContext) -> Option<String> {
    let pane = crate::shell::rig::pane(shell, cx);
    cx.update(|_, cx| pane.read(cx).page_failure(root))
}

fn sessions(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> usize {
    cx.update(|_, cx| {
        let roots = &shell.read(cx).window.workspace.roots;
        roots.iter().map(|root| root.sessions.len()).sum()
    })
}

/// The start holding issue 4 of `file`, if one does.
fn starting(file: &Path) -> Option<String> {
    match holder(file)? {
        Holder::Starting { start } => Some(start),
        Holder::Task { .. } | Holder::Session { .. } => None,
    }
}

/// The page with its issue: nothing is held or started before Send.
#[gpui::test]
fn an_issue_put_on_the_page_holds_nothing(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_020, None, cx);
    let pane = crate::shell::rig::pane(&shell, cx);
    let page = cx.update(|_, cx| {
        (
            pane.read(cx).page_root(),
            pane.read(cx).page_works(&root, cx),
        )
    });
    assert_eq!(page, (Some(root), Some(4)));
    assert_eq!((holder(&file), sessions(&shell, cx)), (None, 0));
    let _ = std::fs::remove_dir_all(dir);
}

/// Asked from another folder of the project, the page starts there.
#[gpui::test]
fn an_issue_from_a_worktree_starts_in_it(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_021, None, cx);
    let pane = crate::shell::rig::pane(&shell, cx);
    let at = dir.join("wt");
    git(
        &root,
        &["worktree", "add", "-q", "-b", "w", at.to_str().unwrap()],
    );
    let at = std::fs::canonicalize(at).unwrap();
    let (split, on) = (at.clone(), issue(&file));
    let made = crate::shell::rig::split(split.clone(), "w");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell
                .record_split(&root, made, window, cx)
                .expect("recorded");
            shell.work_on_issue(&split, on, window, cx);
        })
    });
    let start = cx.update(|_, cx| pane.read(cx).page_start_of(&root));
    assert_eq!(start, StartIn::Folder(at));
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn a_project_gone_is_said_and_shows_nothing(cx: &mut TestAppContext) {
    let (shell, _, file, dir, cx) = on_page(918_022, None, cx);
    let (gone, on) = (dir.join("gone"), issue(&file));
    let said = cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.work_on_issue(&gone, on, window, cx);
            std::mem::take(&mut shell.refused)
        })
    });
    assert_eq!(said, ["That project is no longer in this workspace"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// Taken, then sent as it reads once held, though it was edited since it was
/// put on the page; the hold is the conversation's once it is named.
#[gpui::test]
fn a_send_takes_the_issue_then_sends_it_as_it_reads(cx: &mut TestAppContext) {
    use onehand_core::issues::Draft;
    use onehand_core::issues::prompt::{Place, work_prompt};
    let (shell, root, file, dir, cx) = on_page(918_023, None, cx);
    let mut kept = onehand_core::issues::load_blocking(&file).unwrap();
    let title = "Ship it today".to_string();
    let edit = Change::Edit {
        number: 4,
        draft: Draft {
            title,
            ..Draft::default()
        },
    };
    edit.apply(&mut kept, 9).unwrap();
    std::fs::write(&file, serde_json::to_string(&kept).unwrap()).unwrap();
    let mut events = canned(cx);
    send(&shell, "only analyse", None, cx);
    until(cx, |cx| sessions(&shell, cx) == 1);
    assert!(starting(&file).is_some());
    let mut requests = up(&mut events);
    until(cx, |_| holder(&file) == crate::holds::tests::by_s1());
    let sent = prompted(&mut requests).expect("a prompt");
    assert!(sent.contains("Title: Ship it today"));
    assert_eq!(
        sent,
        work_prompt(&issue(&file), &Place::Folder, "only analyse")
    );
    let pane = crate::shell::rig::pane(&shell, cx);
    let left = cx.update(|_, cx| pane.read(cx).page_works(&root, cx));
    assert_eq!(left, None, "the page is done with it");
    let _ = std::fs::remove_dir_all(dir);
}

/// Held by other work since it was put on the page: said there, nothing
/// started, the words and the issue kept.
#[gpui::test]
fn an_issue_held_by_other_work_is_refused_on_the_page(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_024, Some(other()), cx);
    send(&shell, "go", None, cx);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    let said = failure(&shell, &root, cx);
    assert_eq!(said.as_deref(), Some("#4 is being worked by another task"));
    assert_eq!((holder(&file), sessions(&shell, cx)), (Some(other()), 0));
    let pane = crate::shell::rig::pane(&shell, cx);
    cx.update(|_, cx| {
        let pane = pane.read(cx);
        assert_eq!(pane.composer_text(cx), "go");
        assert_eq!(pane.page_works(&root, cx), Some(4));
        assert!(!pane.page_locked(&root));
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn an_issue_deleted_meanwhile_is_refused_on_the_page(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_025, None, cx);
    std::fs::write(&file, r#"{"next":5,"issues":[]}"#).unwrap();
    send(&shell, "", None, cx);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    let said = failure(&shell, &root, cx);
    assert_eq!(said.as_deref(), Some("That issue is no longer here"));
    assert_eq!(sessions(&shell, cx), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn an_issue_closed_meanwhile_is_refused_on_the_page(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_034, None, cx);
    std::fs::write(
        &file,
        r#"{"next":5,"issues":[{"number":4,"title":"Ship it","open":false}]}"#,
    )
    .unwrap();
    send(&shell, "", None, cx);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    let said = failure(&shell, &root, cx);
    assert_eq!(said.as_deref(), Some("#4 is closed"));
    assert_eq!((holder(&file), sessions(&shell, cx)), (None, 0));
    let _ = std::fs::remove_dir_all(dir);
}

/// Pressed twice: one take, one session.
#[gpui::test]
fn a_second_send_starts_nothing(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_026, None, cx);
    let _events = canned(cx);
    send(&shell, "", None, cx);
    send(&shell, "", None, cx);
    until(cx, |cx| sessions(&shell, cx) == 1);
    let first = starting(&file);
    send(&shell, "", None, cx);
    cx.run_until_parked();
    assert_eq!(sessions(&shell, cx), 1);
    assert_eq!(starting(&file), first, "the first still holds it");
    assert_eq!(failure(&shell, &root, cx), None);
    let _ = std::fs::remove_dir_all(dir);
}

/// The branch is taken: no worktree, no session, the issue free again.
#[gpui::test]
fn a_worktree_that_cannot_be_cut_gives_the_issue_back(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_027, None, cx);
    git(&root, &["branch", "issue/ship-it"]);
    send(&shell, "", Some(StartIn::NewWorktree), cx);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    until(cx, |_| holder(&file).is_none());
    assert_eq!(sessions(&shell, cx), 0);
    let _ = std::fs::remove_dir_all(dir);
}

/// Given back while it waits on the project's board: said with the reason
/// where a person accepted it, since only then may the board start it.
#[gpui::test]
fn an_issue_given_back_to_its_board_says_so(cx: &mut TestAppContext) {
    let said = given_back_to_its_board(918_033, true, cx);
    assert!(said.ends_with(". The board may start it next"), "{said}");
}

#[gpui::test]
fn an_unaccepted_issue_given_back_to_its_board_promises_no_start(cx: &mut TestAppContext) {
    let said = given_back_to_its_board(918_034, false, cx);
    assert!(!said.contains("The board may start it next"), "{said}");
}

/// What the page says once a start of an issue on a board, `accepted` or
/// not, came to nothing.
fn given_back_to_its_board(mint: u64, accepted: bool, cx: &mut TestAppContext) -> String {
    use gpui::BorrowAppContext as _;
    let (shell, root, file, dir, cx) = on_page(mint, None, cx);
    if !accepted {
        let kept = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, kept.replace("\"ready\"", "\"new\"")).unwrap();
    }
    let board = onehand_core::board::Board::made("builtin:board".into(), 1, &[4], 0);
    cx.update(|_, cx| {
        let id = crate::board::project_of_file(&file, cx).expect("a project");
        cx.update_global::<crate::state::Shared, _>(|shared, _| {
            shared.boards.set_board(&id, Some(board))
        });
    });
    git(&root, &["branch", "issue/ship-it"]);
    send(&shell, "", Some(StartIn::NewWorktree), cx);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    let said = failure(&shell, &root, cx).unwrap();
    let _ = std::fs::remove_dir_all(dir);
    said
}

/// The agent never comes up in the worktree cut for the issue: it is given
/// back, the page starts in that worktree next, and a second Send cuts
/// nothing and may still commit there.
#[gpui::test]
fn a_lost_agent_leaves_the_page_on_the_worktree_it_cut(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_028, None, cx);
    let events = canned(cx);
    send(&shell, "", Some(StartIn::NewWorktree), cx);
    until(cx, |cx| sessions(&shell, cx) == 1);
    assert!(starting(&file).is_some());
    drop(events);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    until(cx, |_| holder(&file).is_none());
    assert_eq!(sessions(&shell, cx), 0);
    let pane = crate::shell::rig::pane(&shell, cx);
    let StartIn::Folder(cut) = cx.update(|_, cx| pane.read(cx).page_start_of(&root)) else {
        panic!("not on the worktree");
    };
    assert!(cut.join(".git").exists());
    let mut events = canned(cx);
    let shown = cx.update(|_, cx| pane.read(cx).page_prompt(&root, cx));
    send(&shell, "", None, cx);
    until(cx, |cx| sessions(&shell, cx) == 1);
    let mut requests = up(&mut events);
    cx.run_until_parked();
    let sent = prompted(&mut requests).expect("a prompt");
    assert_eq!(shown.as_ref(), Some(&sent), "what was shown is sent");
    assert!(sent.contains("Commit your work on this branch"), "{sent}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The session closed before its agent named the conversation: the issue is
/// given back, and the page takes words again.
#[gpui::test]
fn a_session_closed_before_it_was_named_gives_the_issue_back(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_029, None, cx);
    let _events = canned(cx);
    send(&shell, "", None, cx);
    until(cx, |cx| sessions(&shell, cx) == 1);
    let uid = cx.update(|_, cx| {
        let roots = &shell.read(cx).window.workspace.roots;
        let mut all = roots.iter().flat_map(|root| &root.sessions);
        all.next().unwrap().uid
    });
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.end_session(uid, window, cx)));
    until(cx, |_| holder(&file).is_none());
    let pane = crate::shell::rig::pane(&shell, cx);
    assert!(!cx.update(|_, cx| pane.read(cx).page_locked(&root)));
    let _ = std::fs::remove_dir_all(dir);
}

/// The window closed before the session was named: given back.
#[gpui::test]
fn a_window_closed_meanwhile_gives_the_issue_back(cx: &mut TestAppContext) {
    let (shell, _, file, dir, cx) = on_page(918_030, None, cx);
    let _events = canned(cx);
    send(&shell, "", None, cx);
    until(cx, |cx| sessions(&shell, cx) == 1);
    assert!(starting(&file).is_some());
    cx.update(|window, _| window.remove_window());
    drop(shell);
    // An update of the app's own, so what was let go is released.
    cx.cx.update(|_| {});
    until(cx, |_| holder(&file).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn a_window_closed_while_the_issue_is_taken_gives_it_back(cx: &mut TestAppContext) {
    let (shell, _, file, dir, cx) = on_page(918_031, None, cx);
    send(&shell, "", None, cx);
    cx.update(|window, _| window.remove_window());
    drop(shell);
    cx.cx.update(|_| {});
    let taken = |file: &Path| issue(file).notes().len();
    let before = taken(&file);
    until(cx, |_| taken(&file) > before && holder(&file).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// The agent lost before anything: `AcpEvent` streams end as a real one's do.
#[gpui::test]
fn an_agent_failing_at_once_gives_the_issue_back(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_032, None, cx);
    let mut events = canned(cx);
    send(&shell, "go", None, cx);
    until(cx, |cx| sessions(&shell, cx) == 1);
    events
        .try_send(AcpEvent::Error {
            text: "no such agent".into(),
            detail: None,
        })
        .unwrap();
    drop(events);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    until(cx, |_| holder(&file).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// Run what waits, a task at a time, until `root`'s page says `words`, its
/// base being settled or, `settled`, no more.
fn until_said(
    shell: &Entity<Shell>,
    root: &Path,
    words: &str,
    settled: bool,
    cx: &mut VisualTestContext,
) {
    for _ in 0..100_000 {
        let said = cx.update(|_, cx| {
            let shell = shell.read(cx);
            (shell.page_fetches.contains_key(root) != settled)
                .then(|| shell.chat.read(cx).page_says(root))?
        });
        if said.is_some_and(|said| said.starts_with(words)) {
            return;
        }
        if !cx.executor().tick() {
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
    }
    panic!("the page never said {words}");
}

#[gpui::test]
fn a_window_closed_while_the_worktree_is_cut_gives_it_back(cx: &mut TestAppContext) {
    for (mint, settled) in [(918_035, true), (918_038, false)] {
        let (shell, root, file, dir, cx) = on_page(mint, None, cx);
        send(&shell, "", Some(StartIn::NewWorktree), cx);
        until_said(&shell, &root, "Making worktree", settled, cx);
        assert!(starting(&file).is_some());
        cx.update(|window, _| window.remove_window());
        drop(shell);
        cx.cx.update(|_| {});
        until(cx, |_| holder(&file).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Its fetch called off, the send is over: the issue is free, and the page
/// says nothing went wrong.
#[gpui::test]
fn a_fetch_called_off_gives_the_issue_back(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_040, None, cx);
    send(&shell, "", Some(StartIn::NewWorktree), cx);
    until_said(&shell, &root, "Making worktree", false, cx);
    assert!(starting(&file).is_some());
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.stop_page_fetch(&root, window, cx)));
    until(cx, |_| holder(&file).is_none());
    cx.run_until_parked();
    assert_eq!(
        (failure(&shell, &root, cx), sessions(&shell, cx)),
        (None, 0)
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Opened as it stands, a branch was cut for something else: its record names
/// no issue, so no pull request of it is taken for the issue's.
#[gpui::test]
fn a_branch_opened_as_it_stands_was_not_cut_for_the_issue(cx: &mut TestAppContext) {
    let (shell, root, _, dir, cx) = on_page(918_041, None, cx);
    git(&root, &["branch", "issue/ship-it"]);
    send(&shell, "", Some(StartIn::NewWorktree), cx);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    let _events = canned(cx);
    let pane = crate::shell::rig::pane(&shell, cx);
    cx.update(|_, cx| pane.update(cx, |pane, cx| pane.take_page_way(cx)));
    until(cx, |cx| sessions(&shell, cx) == 1);
    let kept = cx.update(|_, cx| crate::projects::of(&root, cx).unwrap().worktrees);
    let cut: Vec<_> = kept.iter().map(|w| (w.branch.as_str(), w.issue)).collect();
    assert_eq!(cut, [("issue/ship-it", None)]);
    let _ = std::fs::remove_dir_all(dir);
}

/// The project removed while its send is under way: no session, nothing held,
/// and the project stays out.
#[gpui::test]
fn a_project_removed_while_it_sends_gives_the_issue_back(cx: &mut TestAppContext) {
    for (mint, words, settled) in [
        (918_036, "Taking", true),
        (918_037, "Making worktree", true),
        (918_039, "Making worktree", false),
    ] {
        let (shell, root, file, dir, cx) = on_page(mint, None, cx);
        let before = issue(&file).notes().len();
        send(&shell, "", Some(StartIn::NewWorktree), cx);
        until_said(&shell, &root, words, settled, cx);
        let folder = root.clone();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                let at = shell.root_index(&folder).unwrap();
                shell.remove_root(at, window, cx)
            })
        });
        until(cx, |_| {
            issue(&file).notes().len() > before && holder(&file).is_none()
        });
        cx.run_until_parked();
        assert_eq!(sessions(&shell, cx), 0, "{words}");
        assert!(!cx.update(|_, cx| shell.read(cx).holds_root(&root)));
        // The worktree that stands is known for the issue it was cut for.
        if words == "Making worktree" {
            let made: &[_] = match settled {
                true => &[("issue/ship-it", Some(4))],
                false => &[],
            };
            let kept = cx.update(|_, cx| crate::projects::of(&root, cx).unwrap().worktrees);
            let cut: Vec<_> = kept.iter().map(|w| (w.branch.as_str(), w.issue)).collect();
            assert_eq!(cut, made);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The person went to look at the starting session: it stays on screen once
/// its agent is lost, holding nothing.
#[gpui::test]
fn a_lost_agent_being_watched_gives_the_issue_back(cx: &mut TestAppContext) {
    let (shell, root, file, dir, cx) = on_page(918_038, None, cx);
    let events = canned(cx);
    send(&shell, "", None, cx);
    until(cx, |cx| sessions(&shell, cx) == 1);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let roots = &shell.window.workspace.roots;
            let uid = roots.iter().flat_map(|root| &root.sessions).next();
            let uid = uid.unwrap().uid;
            shell.show_session(uid, window, cx)
        })
    });
    drop(events);
    until(cx, |cx| failure(&shell, &root, cx).is_some());
    until(cx, |_| holder(&file).is_none());
    assert_eq!(sessions(&shell, cx), 1, "it is still looked at");
    let _ = std::fs::remove_dir_all(dir);
}
