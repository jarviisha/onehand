use super::*;
use onehand_core::git::worktree::Listed;
use onehand_core::project::worktrees::WorktreeRow;
use onehand_core::project::{MadeBy, Project, ProjectId, Worktree};
use std::collections::HashMap;
use std::path::PathBuf;

/// `/r`, recording `/r-x` on `x` and `/r-gone` on `g`.
fn project() -> Project {
    let mut p = Project::new(ProjectId::mint(1), None, "/r".into());
    for (path, branch) in [("/r-x", "x"), ("/r-gone", "g")] {
        p.worktrees.push(Worktree {
            path: path.into(),
            branch: branch.into(),
            issue: None,
            from: None,
            start: None,
            made_by: MadeBy::Split,
            offload: None,
            build_pin: None,
        });
    }
    p
}

fn kinds(lines: &[Line]) -> Vec<(&str, Kind)> {
    lines.iter().map(|l| (l.branch.as_str(), l.kind)).collect()
}

#[test]
fn a_git_list_that_fails_keeps_the_recorded_rows() {
    let p = project();
    let failed = Err("not a git repository".to_string());
    let (lines, note) = lines(&p, Some(&failed), &HashMap::new());
    assert_eq!(
        kinds(&lines),
        [
            ("x", Kind::Recorded { sessions: 0 }),
            ("g", Kind::Recorded { sessions: 0 })
        ]
    );
    assert_eq!(
        note.as_deref(),
        Some("git's worktrees could not be read: not a git repository")
    );
    let (reading, note) = super::lines(&p, None, &HashMap::new());
    assert_eq!(reading.len(), 2, "drawn while git is read");
    assert_eq!(note.as_deref(), Some("Reading git's worktrees…"));
}

#[test]
fn a_row_the_record_no_longer_holds_is_not_drawn() {
    let mut p = project();
    let read = Ok(vec![
        WorktreeRow::Recorded {
            path: "/r-gone".into(),
            on_disk: false,
        },
        WorktreeRow::Recorded {
            path: "/r-x".into(),
            on_disk: true,
        },
    ]);
    // `/r-gone` forgotten since git was read.
    p.worktrees.remove(1);
    let (lines, _) = lines(&p, Some(&read), &HashMap::new());
    assert_eq!(kinds(&lines), [("x", Kind::Recorded { sessions: 0 })]);
}

#[test]
fn a_folder_outside_git_with_no_worktrees_draws_no_group() {
    let mut p = project();
    let failed: Read = Err("not a git repository".to_string());
    assert!(shows_group(&p, Some(&failed)));
    p.worktrees.clear();
    assert!(
        !shows_group(&p, Some(&failed)),
        "nothing to say but a failure"
    );
    assert!(shows_group(&p, Some(&Ok(Vec::new()))));
    assert!(shows_group(&p, None));
}

#[test]
fn the_worktrees_group_lists_recorded_missing_and_offered() {
    let p = project();
    let read = Ok(vec![
        WorktreeRow::Recorded {
            path: "/r-x".into(),
            on_disk: true,
        },
        WorktreeRow::Recorded {
            path: "/r-gone".into(),
            on_disk: false,
        },
        WorktreeRow::Offered(Listed {
            path: "/r-y".into(),
            branch: Some("y".into()),
        }),
    ]);
    let sessions = HashMap::from([(PathBuf::from("/r-x"), 2)]);
    let (lines, note) = lines(&p, Some(&read), &sessions);
    assert_eq!(note, None);
    assert_eq!(
        kinds(&lines),
        [
            ("x", Kind::Recorded { sessions: 2 }),
            ("g", Kind::Missing),
            ("y", Kind::Offered)
        ]
    );
    assert_eq!(lines[2].folder, PathBuf::from("/r-y"));
}

/// Settings reads git's worktrees of the project it shows: a checkout git
/// lists that the project does not record is offered.
#[gpui::test]
fn settings_reads_git_for_the_projects_worktrees(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig;
    let dir = rig::folder("page-worktrees");
    let (handle, shell, cx) = rig::shell(cx, dir.join("tasks"), Vec::new());
    let (main, wt) = rig::repo_with_worktree(&dir);
    let project = Project::new(ProjectId::mint(913_001), None, main.clone());
    rig::keep_projects(handle, &shell, vec![project], cx);
    let at = main.clone();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_root(at, window, cx);
            shell.show_project_settings(main.clone(), window, cx);
        })
    });
    let mut read = None;
    for _ in 0..300 {
        cx.run_until_parked();
        read = cx.update(|_, cx| shell.read(cx).worktrees_read(&main).cloned());
        if read.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        read,
        Some(Ok(vec![WorktreeRow::Offered(Listed {
            path: wt.clone(),
            branch: Some("w".into())
        })]))
    );
    // Taken in, it is read again, as the project's own.
    let listed = Listed {
        path: wt.clone(),
        branch: Some("w".into()),
    };
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let add = crate::shell::WorktreeAct::Add(listed);
            shell.worktree_act(&main, add, window, cx)
        })
    });
    let own = Some(Ok(vec![WorktreeRow::Recorded {
        path: wt.clone(),
        on_disk: true,
    }]));
    for _ in 0..300 {
        cx.run_until_parked();
        read = cx.update(|_, cx| shell.read(cx).worktrees_read(&main).cloned());
        if read == own {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(read, own);
    let _ = std::fs::remove_dir_all(dir);
}

/// A worktree removed outside onehand reads as missing once git is read
/// again, as a refresh of the projects' git does.
#[gpui::test]
fn a_worktree_removed_outside_reads_missing_after_a_git_read(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig;
    let dir = rig::folder("page-worktree-gone");
    let (handle, shell, cx) = rig::shell(cx, dir.join("tasks"), Vec::new());
    let (main, wt) = rig::repo_with_worktree(&dir);
    let mut project = Project::new(ProjectId::mint(913_002), None, main.clone());
    project.worktrees.push(Worktree {
        path: wt.clone(),
        branch: "w".into(),
        issue: None,
        from: None,
        start: None,
        made_by: MadeBy::Split,
        offload: None,
        build_pin: None,
    });
    rig::keep_projects(handle, &shell, vec![project], cx);
    let at = main.clone();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_root(at, window, cx);
            shell.show_project_settings(main.clone(), window, cx);
        })
    });
    let read = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| shell.read(cx).worktrees_read(&main).cloned())
    };
    let on_disk = |on_disk| {
        Some(Ok(vec![WorktreeRow::Recorded {
            path: wt.clone(),
            on_disk,
        }]))
    };
    let until = |cx: &mut gpui::VisualTestContext, want| {
        for _ in 0..300 {
            cx.run_until_parked();
            if read(cx) == want {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("read {:?}", read(cx));
    };
    until(cx, on_disk(true));
    rig::git(&main, &["worktree", "remove", wt.to_str().unwrap()]);
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.refresh_git(cx)));
    until(cx, on_disk(false));
    let _ = std::fs::remove_dir_all(dir);
}
