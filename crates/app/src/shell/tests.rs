use super::*;

#[test]
fn session_cycle_ends_when_the_remapped_modifier_is_released() {
    let modifiers = gpui::Keystroke::parse("alt-tab").unwrap().modifiers;
    let cycle = TabCycle {
        order: vec![1, 2, 3],
        pos: 0,
        modifiers,
    };
    assert!(cycle.held(modifiers));
    assert!(cycle.held(gpui::Keystroke::parse("alt-shift-tab").unwrap().modifiers));
    assert!(!cycle.held(gpui::Modifiers::default()));
    assert!(!cycle.held(gpui::Keystroke::parse("ctrl-tab").unwrap().modifiers));
    let direct = TabCycle {
        modifiers: gpui::Modifiers::default(),
        ..cycle
    };
    assert!(!direct.held(gpui::Modifiers::default()));
}

/// Give `drive` `git` as read, as a sweep would.
fn swept(
    drive: &mut onehand_core::workspace::WorkspaceDrive,
    git: Vec<(std::path::PathBuf, onehand_core::git::status::GitStatus)>,
) {
    use onehand_core::workspace::drive::{Effect, Input};
    let Effect::Sweep { token, .. } = drive.sweep(|_| true) else {
        unreachable!("a sweep is a sweep");
    };
    let _ = drive.handle(Input::Swept { token, found: git });
}

fn status(branch: &str) -> onehand_core::git::status::GitStatus {
    onehand_core::git::status::GitStatus {
        branch: branch.into(),
        changed: 0,
        ahead: 0,
        behind: 0,
        entries: Default::default(),
    }
}

/// A project of `path` on `host`.
fn on_host(host: &str, path: &str) -> onehand_core::project::Project {
    onehand_core::project::Project::new(
        onehand_core::project::ProjectId::mint(7),
        Some(onehand_core::workspace::HostName(host.into())),
        path.into(),
    )
}

/// A folder on a host names nothing on this machine, so neither the agent
/// started ahead of a session nor the pages ever reach for it.
#[test]
fn a_host_root_is_never_given_local_work() {
    use onehand_core::workspace::{HostName, ProjectRoot, Workspace};
    use std::path::PathBuf;
    let mut drive = onehand_core::workspace::WorkspaceDrive::new(Workspace::seeded("/tmp"));
    let _ = drive.open_host_project(&on_host("vps", "/srv/app"));
    let local = PathBuf::from("/tmp");
    // Arriving warms an agent on the local folder only.
    assert_eq!(drive.roots[0].local_path(), Some(local.as_path()));
    assert_eq!(drive.roots[1].local_path(), None);
    assert_eq!(pages::page_roots_in(&drive), vec![local]);
    // Its menus offer no worktree or check, even where a folder of
    // the same path here is a repository.
    let mut host = ProjectRoot::new("/srv/app");
    host.host = Some(HostName("vps".into()));
    host.check = Some("make test".into());
    let facts = crate::chat::pane::ProjectFacts::of(&host, true);
    assert!(!facts.is_repo && !facts.check);
    assert!(crate::chat::pane::ProjectFacts::of(&drive.roots[0], true).is_repo);
}

/// The pages list the projects on this machine: a host's project has no
/// issue files, runs or checks here, even on a path a folder here shares.
#[test]
fn the_pages_leave_a_host_project_out() {
    use onehand_core::workspace::{ProjectRoot, Workspace};
    let mut ws = Workspace::seeded("/srv/app");
    ws.roots[0].label = "here".into();
    ws.roots.push(ProjectRoot::of(&on_host("vps", "/srv/app")));
    let listed: Vec<_> = pages::page_projects_in(&ws)
        .into_iter()
        .map(|project| project.label.to_string())
        .collect();
    assert_eq!(listed, ["here"]);
}

/// A host's folder on a path of its own shows the status read over its
/// attach, as a folder here does; one on a local folder's path shows none.
#[test]
fn a_host_root_reads_its_git_status_unless_a_local_root_has_its_path() {
    use onehand_core::workspace::Workspace;
    use std::path::PathBuf;
    let mut ws = Workspace::seeded("/srv/app");
    // A window refuses the two now; a file written before that holds both.
    ws.roots
        .push(onehand_core::workspace::ProjectRoot::of(&on_host(
            "vps", "/srv/app",
        )));
    let mut drive = onehand_core::workspace::WorkspaceDrive::new(ws);
    let _ = drive.open_host_project(&on_host("vps", "/srv/other"));
    swept(
        &mut drive,
        vec![
            (PathBuf::from("/srv/app"), status("here")),
            (PathBuf::from("/srv/other"), status("there")),
        ],
    );
    let branches: Vec<_> = drive
        .roots
        .iter()
        .map(|root| drive.git_of(root).map(|s| s.branch.clone()))
        .collect();
    assert_eq!(
        branches,
        [Some("here".into()), None, Some("there".to_string())]
    );
    // Its status offers nothing a host project does not do.
    let facts = crate::chat::pane::ProjectFacts::of(&drive.roots[2], true);
    assert!(!facts.is_repo);
}

/// Which host session a session watches is the workspace's, as the pane
/// says its host named it, on a real shell: what a restart of it watches
/// again, gone once the session goes.
#[gpui::test]
fn a_watched_host_session_is_the_workspaces_as_its_host_says_it(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use onehand_core::host::wire::HostSession;
    use onehand_core::workspace::HostName;
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("watched-host");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec.clone()]);
    let (host, id) = (HostName("box".into()), HostSession("h-1".into()));
    // Added but never shown, so nothing attaches to the host.
    let uid = cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            let _ = shell
                .window
                .workspace
                .open_host_project(&on_host(&host.0, "/srv/app"));
            let (added, _) = shell.window.workspace.add_session(Some(spec), 41, None);
            added.expect("added")
        })
    });
    cx.update(|_, cx| {
        let chat = shell.read(cx).chat.clone();
        chat.update(cx, |_, cx| {
            cx.emit(ChatPaneEvent::Watching {
                uid,
                id: id.clone(),
            })
        });
    });
    cx.run_until_parked();
    let watched = cx.update(|_, cx| shell.read(cx).window.workspace.watched_on(uid));
    assert_eq!(watched, Some((host, id)));
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            let _ = shell.window.workspace.end(uid, None);
        })
    });
    let watched = cx.update(|_, cx| shell.read(cx).window.workspace.watched_on(uid));
    assert_eq!(watched, None, "gone with its session");
    let _ = std::fs::remove_dir_all(dir);
}

/// A project's sessions in two of its folders: showing each puts the
/// Workbench and the terminal on that session's folder, and showing the
/// first again moves them back.
#[gpui::test]
fn switching_to_a_session_in_another_folder_moves_the_panels(cx: &mut gpui::TestAppContext) {
    use std::path::{Path, PathBuf};
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("follow-folder");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec.clone()]);
    let (home, other) = (PathBuf::from("/tmp"), dir.join("a-x"));
    std::fs::create_dir_all(&other).unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            for (uid, folder) in [(51, home.clone()), (52, other.clone())] {
                let (added, fx) =
                    shell
                        .window
                        .workspace
                        .add_session_at(Some(spec.clone()), uid, folder);
                added.expect("added");
                shell.carry_workspace(fx, window, cx);
            }
        })
    });
    let mut show = |session: usize| {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.select_root_session(0, session, window, cx)
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let shell = shell.read(cx);
            let workbench = shell.workbench.read(cx).root().map(Path::to_path_buf);
            let terminal = shell.terminal.read(cx).root().map(Path::to_path_buf);
            (workbench, terminal)
        })
    };
    assert_eq!(show(1), (Some(other.clone()), Some(other.clone())));
    assert_eq!(show(0), (Some(home.clone()), Some(home.clone())));
    assert_eq!(show(1), (Some(other.clone()), Some(other)));
    let _ = std::fs::remove_dir_all(dir);
}

/// A worktree split off a project is recorded in it, and the project's own
/// row shows its page, ready to start a session there.
#[gpui::test]
fn a_split_lands_on_the_page_in_the_new_worktree(cx: &mut gpui::TestAppContext) {
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("split-starts");
    let (handle, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec]);
    let (home, worktree) = (dir.join("p"), dir.join("p-feat"));
    for folder in [&home, &worktree] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let (home, worktree) = (
        std::fs::canonicalize(home).unwrap(),
        std::fs::canonicalize(worktree).unwrap(),
    );
    let project = onehand_core::project::Project::new(
        onehand_core::project::ProjectId::mint(912_001),
        None,
        home.clone(),
    );
    crate::shell::rig::keep_projects(handle, &shell, vec![project], cx);
    let at = home.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let wt = worktree.clone();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_split(&home, crate::shell::rig::split(wt, "feat"), window, cx)
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let workspace = &shell.read(cx).window.workspace;
        let rows: Vec<_> = workspace.roots.iter().map(|r| r.path.clone()).collect();
        assert_eq!(rows.iter().filter(|r| **r == home).count(), 1, "{rows:?}");
        assert!(!rows.contains(&worktree), "no row of its own: {rows:?}");
        assert_eq!(workspace.active_uid(), None, "the page, no session");
        assert_eq!(
            shell.read(cx).chat.read(cx).page_start_of(&home),
            crate::chat::pane::StartIn::Folder(worktree.clone())
        );
        assert_eq!(
            workspace.active_root().map(|r| r.path.clone()),
            Some(home.clone())
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

/// The rail's toggle shows the rail whenever it is off screen, hidden or
/// under a panel filling the window, and hides it only while it shows.
#[test]
fn the_rail_toggle_shows_a_rail_a_maximized_panel_hides() {
    use docks::{RailToggle, rail_toggle};
    assert_eq!(rail_toggle(false, false), RailToggle::Hide);
    assert_eq!(rail_toggle(true, false), RailToggle::Show);
    assert_eq!(rail_toggle(false, true), RailToggle::Show);
    assert_eq!(rail_toggle(true, true), RailToggle::Show);
}

/// A project's row shows its page over sessions that stay open; the pane
/// then views no session, and its page is up.
#[gpui::test]
fn a_project_row_shows_its_page_over_open_sessions(cx: &mut gpui::TestAppContext) {
    use std::path::PathBuf;
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("page-over-sessions");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec.clone()]);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let (added, fx) = shell.window.workspace.add_session_at(
                Some(spec.clone()),
                61,
                PathBuf::from("/tmp"),
            );
            added.expect("added");
            shell.carry_workspace(fx, window, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).active_session_uid()),
        Some(61)
    );
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_project_page(0, window, cx)));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.active_session_uid(), None);
        assert_eq!(
            shell.window.workspace.roots[0].sessions.len(),
            1,
            "still open"
        );
        let pane = shell.chat.read(cx);
        assert_eq!(pane.viewing(), None);
        assert!(pane.project_page_shown());
    });
    let _ = std::fs::remove_dir_all(dir);
}

/// Ctrl+Tab from a project's page lands on its most recent session, even
/// when it is the only one: the page is not one of the sessions cycled.
#[gpui::test]
fn cycling_from_the_page_lands_on_the_latest_session(cx: &mut gpui::TestAppContext) {
    use std::path::PathBuf;
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("cycle-from-page");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec.clone()]);
    let add = |uid: u64, cx: &mut gpui::VisualTestContext| {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                let (added, fx) = shell.window.workspace.add_session_at(
                    Some(spec.clone()),
                    uid,
                    PathBuf::from("/tmp"),
                );
                added.expect("added");
                shell.carry_workspace(fx, window, cx);
            })
        });
        cx.run_until_parked();
    };
    let page_then_cycle = |forward: bool, cx: &mut gpui::VisualTestContext| {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.show_project_page(0, window, cx);
                shell.cycle_session(forward, window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| shell.read(cx).active_session_uid())
    };
    add(71, cx);
    assert_eq!(page_then_cycle(true, cx), Some(71), "the only session");
    add(72, cx);
    assert_eq!(page_then_cycle(true, cx), Some(72), "forward: the latest");
    assert_eq!(page_then_cycle(false, cx), Some(71), "backward: the oldest");
    let _ = std::fs::remove_dir_all(dir);
}

/// Stepping through the rail from a project's page starts at that project:
/// forward to its first session, not the rail's.
#[gpui::test]
fn stepping_from_a_page_starts_at_its_project(cx: &mut gpui::TestAppContext) {
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("step-from-page");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec.clone()]);
    let other = dir.join("b");
    std::fs::create_dir_all(&other).unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let (added, fx) =
                shell
                    .window
                    .workspace
                    .add_session_at(Some(spec.clone()), 91, "/tmp".into());
            added.expect("added");
            shell.carry_workspace(fx, window, cx);
            let fx = shell.window.workspace.open_project(other.clone(), None);
            shell.carry_workspace(fx, window, cx);
            let (added, fx) =
                shell
                    .window
                    .workspace
                    .add_session_at(Some(spec.clone()), 92, other.clone());
            added.expect("added");
            shell.carry_workspace(fx, window, cx);
        })
    });
    cx.run_until_parked();
    let b = cx.update(|_, cx| shell.read(cx).window.workspace.active_root);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.show_project_page(b, window, cx);
            shell.rail_step(true, window, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).active_session_uid()),
        Some(92)
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The build host form opened for a project is that project's, whichever
/// one is on screen.
#[gpui::test]
fn the_build_host_form_is_for_the_project_it_was_opened_on(cx: &mut gpui::TestAppContext) {
    let dir = crate::shell::rig::folder("build-form-root");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), Vec::new());
    let (first, second) = (dir.join("first"), dir.join("second"));
    for folder in [&first, &second] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let (first, second) = (
        std::fs::canonicalize(first).unwrap(),
        std::fs::canonicalize(second).unwrap(),
    );
    for at in [first.clone(), second.clone()] {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    }
    cx.run_until_parked();
    let root = cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_build_host_form(first.clone(), None, window, cx);
            shell.build_host_draft().map(|draft| draft.root.clone())
        })
    });
    assert_eq!(root, Some(first));
    let _ = std::fs::remove_dir_all(dir);
}

/// *Project settings…* opens Settings on its Projects page, on the project it
/// was asked from, whichever is on screen.
#[gpui::test]
fn project_settings_opens_settings_on_that_project(cx: &mut gpui::TestAppContext) {
    let dir = crate::shell::rig::folder("project-settings");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), Vec::new());
    let (first, second) = (dir.join("first"), dir.join("second"));
    for folder in [&first, &second] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let (first, second) = (
        std::fs::canonicalize(first).unwrap(),
        std::fs::canonicalize(second).unwrap(),
    );
    for at in [second.clone(), first.clone()] {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    }
    cx.run_until_parked();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.show_project_settings(second.clone(), window, cx)
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        assert!(shell.settings_shown(cx));
        assert_eq!(
            shell.settings_page(),
            crate::settings::SettingsPage::Projects
        );
        assert_eq!(shell.settings_project(cx), Some(second.clone()));
        assert!(shell.check_input(&second).is_some(), "its field is made");
    });
    let _ = std::fs::remove_dir_all(dir);
}

/// A project that comes while Settings is open has its check command field
/// on the Projects page, as one there before it does.
#[gpui::test]
fn a_project_added_under_settings_has_its_check_field(cx: &mut gpui::TestAppContext) {
    let dir = crate::shell::rig::folder("settings-then-project");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), Vec::new());
    let later = dir.join("later");
    std::fs::create_dir_all(&later).unwrap();
    let later = std::fs::canonicalize(later).unwrap();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_settings(window, cx)));
    let at = later.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    assert!(cx.update(|_, cx| shell.read(cx).check_input(&later).is_some()));
    let _ = std::fs::remove_dir_all(dir);
}

/// Two projects' pages, written on in turn.
fn two_pages<'a>(
    cx: &'a mut gpui::TestAppContext,
    name: &str,
) -> (
    gpui::Entity<crate::shell::Shell>,
    &'a mut gpui::VisualTestContext,
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder(name);
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec]);
    let (a, b) = (dir.join("a"), dir.join("b"));
    for folder in [&a, &b] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let (a, b) = (
        std::fs::canonicalize(a).unwrap(),
        std::fs::canonicalize(b).unwrap(),
    );
    for at in [a.clone(), b.clone()] {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    }
    cx.run_until_parked();
    (shell, cx, dir, a, b)
}

fn show_page_of(
    shell: &gpui::Entity<crate::shell::Shell>,
    root: &std::path::Path,
    cx: &mut gpui::VisualTestContext,
) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let idx = shell.window.workspace.local_index(root).expect("a row");
            shell.show_project_page(idx, window, cx);
        })
    });
    cx.run_until_parked();
}

/// What is written on a project's page stays with that project.
#[gpui::test]
fn a_page_draft_stays_with_its_project(cx: &mut gpui::TestAppContext) {
    let (shell, cx, dir, a, b) = two_pages(cx, "page-drafts");
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    cx.update(|window, cx| pane.update(cx, |pane, cx| pane.type_in_composer("for a", window, cx)));
    show_page_of(&shell, &b, cx);
    assert_eq!(cx.update(|_, cx| pane.read(cx).composer_text(cx)), "");
    show_page_of(&shell, &a, cx);
    assert_eq!(cx.update(|_, cx| pane.read(cx).composer_text(cx)), "for a");
    let _ = std::fs::remove_dir_all(dir);
}

/// Send on a page asks for a session with what was written and picked.
#[gpui::test]
fn send_on_the_page_asks_for_a_session_with_what_was_picked(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::{ChatPaneEvent, StartIn};
    use std::cell::RefCell;
    use std::rc::Rc;
    let (shell, cx, dir, a, _) = two_pages(cx, "page-send");
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    let heard: Rc<RefCell<Vec<(std::path::PathBuf, String, StartIn)>>> = Rc::default();
    let into = heard.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(send) = event {
                into.borrow_mut()
                    .push((send.root.clone(), send.text.clone(), send.start.clone()));
            }
        })
    });
    let elsewhere = dir.join("a-feat");
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.set_page_start(StartIn::Folder(elsewhere.clone()), None, window, cx);
            pane.type_in_composer("go", window, cx);
            pane.press_send(window, cx);
        })
    });
    assert_eq!(
        heard.borrow().as_slice(),
        [(a.clone(), "go".to_string(), StartIn::Folder(elsewhere))]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Sending from a page starts its session off screen; an agent that never
/// comes up leaves no session behind, and the page says why, its words kept.
#[gpui::test]
fn an_agent_that_never_comes_up_leaves_the_page_saying_why(cx: &mut gpui::TestAppContext) {
    let (shell, cx, dir, a, _) = two_pages(cx, "page-start");
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.type_in_composer("go", window, cx);
            pane.press_send(window, cx);
        })
    });
    // The agent's start runs on the runtime's own threads, which a parked
    // executor does not wait for: the page's failure is what ends the wait.
    for _ in 0..500 {
        cx.run_until_parked();
        if cx.update(|_, cx| pane.read(cx).page_failure(&a).is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        let idx = shell.window.workspace.local_index(&a).unwrap();
        assert!(
            shell.window.workspace.roots[idx].sessions.is_empty(),
            "none left"
        );
        assert_eq!(shell.active_session_uid(), None, "the page stays");
        let pane = pane.read(cx);
        assert_eq!(pane.composer_text(cx), "go");
        assert!(pane.page_failure(&a).is_some(), "the page says why");
        assert!(!pane.page_locked(&a), "and takes words again");
    });
    let _ = std::fs::remove_dir_all(dir);
}

/// A worktree git cannot cut leaves the page as it was, saying why.
#[gpui::test]
fn a_worktree_that_cannot_be_made_keeps_the_page(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::StartIn;
    let (shell, cx, dir, a, _) = two_pages(cx, "page-cut-fails");
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.set_page_start(StartIn::NewWorktree, None, window, cx);
            pane.type_branch("feat", window, cx);
            pane.type_in_composer("go", window, cx);
            pane.press_send(window, cx);
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        let idx = shell.window.workspace.local_index(&a).unwrap();
        assert!(shell.window.workspace.roots[idx].sessions.is_empty());
        let pane = pane.read(cx);
        assert_eq!(pane.composer_text(cx), "go");
        assert!(pane.page_failure(&a).is_some(), "the page says why");
    });
    let _ = std::fs::remove_dir_all(dir);
}

/// *New session* lands on the project's page, its place picked: the folder
/// of the session that was on screen.
#[gpui::test]
fn new_session_lands_on_the_page_with_its_place_picked(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::StartIn;
    let spec = crate::shell::rig::nowhere();
    let (shell, cx, dir, a, _) = two_pages(cx, "new-session-page");
    let other = dir.join("a-x");
    std::fs::create_dir_all(&other).unwrap();
    show_page_of(&shell, &a, cx);
    let idx = cx.update(|_, cx| shell.read(cx).window.workspace.local_index(&a).unwrap());
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let (added, fx) =
                shell
                    .window
                    .workspace
                    .add_session_at(Some(spec.clone()), 81, other.clone());
            added.expect("added");
            shell.carry_workspace(fx, window, cx);
            shell.new_session_beside(idx, window, cx);
        })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(
            shell.window.workspace.roots[idx].sessions.len(),
            1,
            "none made"
        );
        assert_eq!(shell.active_session_uid(), None, "the page is shown");
        assert_eq!(
            shell.chat.read(cx).page_start_of(&a),
            StartIn::Folder(other.clone())
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

/// While a worktree is cut for a page, what is written there is locked: the
/// words sent are the words the session gets.
#[gpui::test]
fn the_page_locks_while_a_worktree_is_cut(cx: &mut gpui::TestAppContext) {
    let (shell, cx, dir, a, _) = two_pages(cx, "page-locks");
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    assert!(!cx.update(|_, cx| pane.read(cx).page_locked(&a)));
    cx.update(|_, cx| {
        pane.update(cx, |pane, cx| {
            pane.page_busy(&a, Some("Making worktree x…".into()), false, cx)
        })
    });
    assert!(cx.update(|_, cx| pane.read(cx).page_locked(&a)));
    let _ = std::fs::remove_dir_all(dir);
}

/// What is picked on a page of its agent's offer goes with the send.
#[gpui::test]
fn a_page_pick_goes_with_the_send(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use std::cell::RefCell;
    use std::rc::Rc;
    let (shell, cx, dir, a, _) = two_pages(cx, "page-picks");
    let choice = |value: &str| onehand_core::acp::ConfigChoice {
        value: value.into(),
        name: value.into(),
        description: None,
    };
    let facts = onehand_core::config::AgentFacts {
        modes: ["default", "plan"]
            .map(|id| onehand_core::acp::Mode {
                id: id.into(),
                name: id.into(),
            })
            .to_vec(),
        current_mode: Some("default".into()),
        options: vec![onehand_core::acp::ConfigOption {
            id: "model".into(),
            name: "Model".into(),
            category: Some("model".into()),
            current: Some("opus".into()),
            choices: vec![choice("opus"), choice("sonnet")],
        }],
        commands: Vec::new(),
    };
    cx.update(|_, cx| {
        gpui::BorrowAppContext::update_global::<crate::state::Shared, _>(cx, |shared, _| {
            let _ = shared.settings.saw_facts("nowhere".into(), facts);
        })
    });
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    type Picks = Vec<(String, String)>;
    let heard: Rc<RefCell<Vec<Picks>>> = Rc::default();
    let into = heard.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(send) = event {
                into.borrow_mut().push(send.picks.clone());
            }
        })
    });
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.pick_on_page(&a, "model", "opus".into(), cx);
            pane.pick_on_page(&a, "model", "sonnet".into(), cx);
            pane.pick_on_page(&a, "mode", "plan".into(), cx);
            pane.type_in_composer("go", window, cx);
            pane.press_send(window, cx);
        })
    });
    // The agent's own mode is no page's to send: the level and Plan are.
    assert_eq!(
        heard.borrow().as_slice(),
        [vec![("model".to_string(), "sonnet".to_string())]]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// What a chip shows is what the session gets: a value the agent last had in
/// force goes with the send though nobody picked it.
#[gpui::test]
fn what_a_chip_shows_goes_with_the_send(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use crate::state::Shared;
    use gpui::BorrowAppContext as _;
    use std::cell::RefCell;
    use std::rc::Rc;
    let (shell, cx, dir, a, _) = two_pages(cx, "page-shown-picks");
    let facts = onehand_core::config::AgentFacts {
        modes: vec![onehand_core::acp::Mode {
            id: "plan".into(),
            name: "Plan".into(),
        }],
        current_mode: Some("plan".into()),
        options: vec![onehand_core::acp::ConfigOption {
            id: "model".into(),
            name: "Model".into(),
            category: Some("model".into()),
            current: Some("opus[1m]".into()),
            choices: vec![onehand_core::acp::ConfigChoice {
                value: "opus".into(),
                name: "Opus".into(),
                description: None,
            }],
        }],
        commands: Vec::new(),
    };
    cx.update(|_, cx| {
        cx.update_global::<Shared, _>(|shared, _| {
            let _ = shared.settings.saw_facts("nowhere".into(), facts);
        })
    });
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    type Picks = Vec<(String, String)>;
    let heard: Rc<RefCell<Vec<Picks>>> = Rc::default();
    let into = heard.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(send) = event {
                into.borrow_mut().push(send.picks.clone());
            }
        })
    });
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.type_in_composer("go", window, cx);
            pane.press_send(window, cx);
        })
    });
    // The alias the agent had in force is no choice of its own, and its own
    // mode no page's to send: nothing is.
    assert_eq!(heard.borrow().as_slice(), [Picks::new()]);
    let _ = std::fs::remove_dir_all(dir);
}

/// A file staged on a page stays with that page, and goes with the send,
/// words or none.
#[gpui::test]
fn a_file_staged_on_a_page_goes_with_the_send(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use std::cell::RefCell;
    use std::rc::Rc;
    let (shell, cx, dir, a, b) = two_pages(cx, "page-staged");
    let file = dir.join("notes.txt");
    std::fs::write(&file, "notes").unwrap();
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    cx.update(|_, cx| pane.update(cx, |pane, cx| pane.stage_on_page(file.clone(), cx)));
    show_page_of(&shell, &b, cx);
    show_page_of(&shell, &a, cx);
    let heard: Rc<RefCell<Vec<usize>>> = Rc::default();
    let into = heard.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(send) = event {
                into.borrow_mut().push(send.staged.len());
            }
        })
    });
    cx.update(|window, cx| pane.update(cx, |pane, cx| pane.press_send(window, cx)));
    assert_eq!(heard.borrow().as_slice(), [1]);
    let _ = std::fs::remove_dir_all(dir);
}

/// A page whose tray holds a file that cannot be read does not send, as a
/// session's Send does not.
#[gpui::test]
fn a_page_with_an_unreadable_file_does_not_send(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use std::cell::Cell;
    use std::rc::Rc;
    let (shell, cx, dir, a, _) = two_pages(cx, "page-unreadable");
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    let sent = Rc::new(Cell::new(false));
    let into = sent.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(_) = event {
                into.set(true);
            }
        })
    });
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.stage_on_page(dir.join("never-there"), cx);
            pane.type_in_composer("go", window, cx);
            pane.press_send(window, cx);
        })
    });
    assert!(!sent.get());
    assert_eq!(cx.update(|_, cx| pane.read(cx).composer_text(cx)), "go");
    let _ = std::fs::remove_dir_all(dir);
}

/// `/` on a page offers the commands its agent last said.
#[gpui::test]
fn a_slash_on_the_page_offers_its_agents_commands(cx: &mut gpui::TestAppContext) {
    let (shell, cx, dir, a, _) = two_pages(cx, "page-slash");
    let facts = onehand_core::config::AgentFacts {
        commands: vec![onehand_core::acp::SlashCommand {
            name: "review".into(),
            description: "Review the diff".into(),
        }],
        ..Default::default()
    };
    cx.update(|_, cx| {
        gpui::BorrowAppContext::update_global::<crate::state::Shared, _>(cx, |shared, _| {
            let _ = shared.settings.saw_facts("nowhere".into(), facts);
        })
    });
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    cx.update(|window, cx| pane.update(cx, |pane, cx| pane.type_in_composer("/re", window, cx)));
    cx.run_until_parked();
    let offered = cx.update(|_, cx| pane.read(cx).page_matches(cx));
    assert!(
        offered.iter().any(|label| label.contains("review")),
        "{offered:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// `@` on a page offers its project's files, once they are read.
#[gpui::test]
fn an_at_on_the_page_offers_its_files(cx: &mut gpui::TestAppContext) {
    let (shell, cx, dir, a, _) = two_pages(cx, "page-at");
    std::fs::write(a.join("notes.md"), "n").unwrap();
    show_page_of(&shell, &a, cx);
    cx.run_until_parked();
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    cx.update(|window, cx| pane.update(cx, |pane, cx| pane.type_in_composer("@no", window, cx)));
    cx.run_until_parked();
    let offered = cx.update(|_, cx| pane.read(cx).page_matches(cx));
    assert!(
        offered.iter().any(|label| label.contains("notes.md")),
        "{offered:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Enter on a page with its list open takes the highlighted row, and sends
/// nothing.
#[gpui::test]
fn enter_on_the_page_takes_the_highlighted_row(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use std::cell::Cell;
    use std::rc::Rc;
    let (shell, cx, dir, a, _) = two_pages(cx, "page-enter-takes");
    let facts = onehand_core::config::AgentFacts {
        commands: vec![onehand_core::acp::SlashCommand {
            name: "review".into(),
            description: "Review the diff".into(),
        }],
        ..Default::default()
    };
    cx.update(|_, cx| {
        gpui::BorrowAppContext::update_global::<crate::state::Shared, _>(cx, |shared, _| {
            let _ = shared.settings.saw_facts("nowhere".into(), facts);
        })
    });
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    let sent = Rc::new(Cell::new(false));
    let into = sent.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(_) = event {
                into.set(true);
            }
        })
    });
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.type_in_composer("/rev", window, cx);
            pane.press_enter(window, cx);
        })
    });
    assert!(!sent.get(), "the row was taken, nothing sent");
    let text = cx.update(|_, cx| pane.read(cx).composer_text(cx));
    assert!(text.starts_with("/review"), "{text:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A page sends the level its project's Permissions default is at; changed on the
/// page, the project keeps it.
#[gpui::test]
fn the_page_sends_its_projects_permissions(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use onehand_core::chat::Permissions;
    use std::cell::Cell;
    use std::rc::Rc;
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("page-permissions");
    let (handle, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec]);
    let home = dir.join("p");
    std::fs::create_dir_all(&home).unwrap();
    let home = std::fs::canonicalize(home).unwrap();
    let project = onehand_core::project::Project::new(
        onehand_core::project::ProjectId::mint(912_777),
        None,
        home.clone(),
    );
    crate::shell::rig::keep_projects(handle, &shell, vec![project], cx);
    let at = home.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    cx.update(|_, cx| crate::projects::set_permissions(&home, Permissions::AllowEdits, cx));
    show_page_of(&shell, &home, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    let heard = Rc::new(Cell::new(None));
    let into = heard.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(send) = event {
                into.set(Some(send.permissions));
            }
        })
    });
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.type_in_composer("go", window, cx);
            pane.press_send(window, cx);
        })
    });
    assert_eq!(heard.get(), Some(Permissions::AllowEdits));
    let _ = std::fs::remove_dir_all(dir);
}

/// `/clear` keeps what the session was set to, over the level its project
/// keeps.
#[gpui::test]
fn clear_keeps_what_the_session_was_set_to(cx: &mut gpui::TestAppContext) {
    use onehand_core::chat::Permissions;
    use onehand_core::workspace::drive::StartsOn;
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("clear-permissions");
    let (handle, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec.clone()]);
    let home = dir.join("p");
    std::fs::create_dir_all(&home).unwrap();
    let home = std::fs::canonicalize(home).unwrap();
    let project = onehand_core::project::Project::new(
        onehand_core::project::ProjectId::mint(912_779),
        None,
        home.clone(),
    );
    crate::shell::rig::keep_projects(handle, &shell, vec![project], cx);
    cx.update(|_, cx| crate::projects::set_permissions(&home, Permissions::AllowEdits, cx));
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    let uid = 912_779;
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.show(uid, home.clone(), None, &spec, StartsOn::Fresh, window, cx)
        })
    });
    cx.run_until_parked();
    let session = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| crate::windows::session(uid, cx).expect("a session"))
    };
    let old = session(cx);
    cx.update(|_, cx| {
        old.update(cx, |session, cx| {
            session.drive(cx, |chat, _| {
                let kept = onehand_core::chat::KeptSettings {
                    picks: vec![("effort".into(), "high".into())],
                    permissions: Permissions::Bypass,
                    plan: true,
                };
                ((), chat.start_on(kept))
            })
        })
    });
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.type_in_composer("/clear", window, cx);
            pane.press_send(window, cx);
        })
    });
    cx.run_until_parked();
    let new = session(cx);
    assert_ne!(old.entity_id(), new.entity_id(), "a fresh conversation");
    let kept = cx.update(|_, cx| new.read(cx).chat().settings_kept());
    assert_eq!((kept.permissions, kept.plan), (Permissions::Bypass, true));
    assert_eq!(kept.picks, [("effort".to_string(), "high".to_string())]);
    let _ = std::fs::remove_dir_all(dir);
}

/// Plan switched on on the page goes with its send, beside its level.
#[gpui::test]
fn a_page_send_carries_its_level_and_plan(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use onehand_core::chat::Permissions;
    use std::cell::Cell;
    use std::rc::Rc;
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("page-plan");
    let (handle, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec]);
    let home = dir.join("p");
    std::fs::create_dir_all(&home).unwrap();
    let home = std::fs::canonicalize(home).unwrap();
    let project = onehand_core::project::Project::new(
        onehand_core::project::ProjectId::mint(912_778),
        None,
        home.clone(),
    );
    crate::shell::rig::keep_projects(handle, &shell, vec![project], cx);
    let at = home.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    cx.update(|_, cx| crate::projects::set_permissions(&home, Permissions::Bypass, cx));
    show_page_of(&shell, &home, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    let heard = Rc::new(Cell::new(None));
    let into = heard.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(send) = event {
                into.set(Some((send.permissions, send.plan)));
            }
        })
    });
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.set_page_plan(true, cx);
            pane.type_in_composer("go", window, cx);
            pane.press_send(window, cx);
        })
    });
    assert_eq!(heard.get(), Some((Permissions::Bypass, true)));
    let _ = std::fs::remove_dir_all(dir);
}

/// A past conversation carried onto the page goes with its send, on its own
/// agent unless another is picked.
#[gpui::test]
fn the_page_sends_what_it_continues(cx: &mut gpui::TestAppContext) {
    use crate::chat::pane::ChatPaneEvent;
    use std::cell::RefCell;
    use std::rc::Rc;
    let (shell, cx, dir, a, _) = two_pages(cx, "page-continues");
    show_page_of(&shell, &a, cx);
    let pane = cx.update(|_, cx| shell.read(cx).chat.clone());
    let meta = onehand_core::chat::ConvMeta {
        dir: dir.join("kept"),
        session_id: "s1".into(),
        current_id: "s1".into(),
        root: a.clone(),
        agent: "nowhere".into(),
        updated: 0,
        title: "Parser work".into(),
        item_count: 3,
        continued: None,
    };
    type Heard = Vec<(Option<String>, Option<String>)>;
    let heard: Rc<RefCell<Heard>> = Rc::default();
    let into = heard.clone();
    let _keep = cx.update(|_, cx| {
        cx.subscribe(&pane, move |_, event: &ChatPaneEvent, _| {
            if let ChatPaneEvent::StartFromPage(send) = event {
                into.borrow_mut().push((
                    match &send.carried {
                        Some(crate::chat::pane::Carried::Conversation(c)) => Some(c.title.clone()),
                        Some(crate::chat::pane::Carried::Issue(_)) | None => None,
                    },
                    send.agent.as_ref().map(ToString::to_string),
                ));
            }
        })
    });
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.press_continue(&meta, window, cx);
            pane.type_in_composer("go on", window, cx);
            pane.press_send(window, cx);
        })
    });
    assert_eq!(
        heard.borrow().as_slice(),
        [(Some("Parser work".to_string()), Some("nowhere".to_string()))]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A step's session opens off screen on the agent it names, found by exact
/// name; one naming an agent not in the list opens nothing and says why.
#[gpui::test]
fn a_step_session_opens_on_its_named_agent_or_says_why_not(cx: &mut gpui::TestAppContext) {
    let spec = crate::shell::rig::nowhere();
    let dir = crate::shell::rig::folder("step-session");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec]);
    let work = std::fs::canonicalize("/tmp").unwrap();
    let missing = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            crate::shell::open_step_session(shell, work.clone(), "Codex", &Default::default(), cx)
                .map(|(uid, _)| uid)
        })
    });
    assert_eq!(missing, Err("Codex is not in the agent list".to_string()));
    let opened = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            crate::shell::open_step_session(shell, work, "nowhere", &Default::default(), cx)
                .map(|(uid, _)| uid)
        })
    });
    let uid = opened.expect("opened");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_ne!(shell.chat.read(cx).viewing(), Some(uid), "not shown");
        assert!(shell.window.workspace.folder_of(uid).is_some());
    });
    let _ = std::fs::remove_dir_all(dir);
}

/// The keyboard is never left on what is not drawn: a row that held it and
/// is gone in the next frame (a session ended, a list narrowed) hands it
/// back to the conversation.
#[gpui::test]
fn a_kept_handle_past_the_list_is_not_drawn(cx: &mut gpui::TestAppContext) {
    let dir = crate::shell::rig::folder("focus-not-drawn");
    let (_, shell, cx) =
        crate::shell::rig::shell(cx, dir.join("tasks"), vec![crate::shell::rig::nowhere()]);
    cx.run_until_parked();
    // The keyboard on something drawn, as it is while a person works.
    cx.update(|window, cx| {
        let chat = shell.read(cx).chat.clone();
        chat.update(cx, |pane, cx| pane.reclaim_focus(window, cx));
    });
    cx.run_until_parked();
    // A row's handle, kept, whose row is no longer drawn.
    let gone = cx.update(|_, cx| cx.focus_handle().tab_stop(true));
    cx.update(|window, cx| gone.focus(window, cx));
    cx.run_until_parked();
    let held = cx.update(|window, cx| window.focused(cx));
    assert!(held.is_some(), "the keyboard went nowhere");
    assert!(
        held.as_ref() != Some(&gone),
        "the keyboard stays on a row that is not drawn"
    );
    let _ = std::fs::remove_dir_all(dir);
}
