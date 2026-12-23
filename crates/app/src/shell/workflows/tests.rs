use super::{Shell, Starting};
use crate::shell::rig::{self, strain};
use crate::state::Shared;
use gpui::{Entity, TestAppContext, VisualTestContext, px};
use onehand_core::base::{Base, StartFrom};
use onehand_core::project::{Project, ProjectId, Worktree};
use std::path::{Path, PathBuf};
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

fn read(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The launcher up for *Implement on a branch*, on a project standing on
/// `feat/x` with a commit of its own.
struct Up<'a> {
    dir: PathBuf,
    main: PathBuf,
    id: ProjectId,
    shell: Entity<Shell>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Up<'a> {
    /// With an `origin` holding `main`, unless the project has none.
    fn new(case: &str, seed: u64, origin: bool, cx: &'a mut TestAppContext) -> Self {
        let dir = rig::folder(case);
        let (handle, shell, cx) = rig::shell(cx, dir.join("tasks"), vec![rig::nowhere()]);
        let (main, _) = rig::repo_with_worktree(&dir);
        if origin {
            let at = dir.join("origin.git");
            let at = at.to_str().unwrap();
            rig::git(&main, &["init", "-q", "--bare", "-b", "main", at]);
            rig::git(&main, &["remote", "add", "origin", at]);
            rig::git(&main, &["push", "-q", "origin", "main"]);
            rig::git(&main, &["remote", "set-head", "origin", "main"]);
        }
        rig::git(&main, &["checkout", "-q", "-b", "feat/x"]);
        rig::git(&main, &["commit", "-q", "--allow-empty", "-m", "mine"]);
        let mut project = Project::new(ProjectId::mint(seed), None, main.clone());
        project.check = Some("true".into());
        let id = project.id.clone();
        rig::keep_projects(handle, &shell, vec![project], cx);
        let at = main.clone();
        cx.update(|_, cx| crate::workflow::offer(onehand_core::workflow::builtin::all(), cx));
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_root(at.clone(), window, cx);
                shell.begin_workflow_on(&at, Some("builtin:branch"), window, cx);
                let launcher = shell.workflow_launcher.as_ref().unwrap();
                launcher.title.set_value("Go", window, cx);
            })
        });
        let up = Self {
            dir,
            main,
            id,
            shell,
            cx,
        };
        until(up.cx, |cx| {
            cx.update(|_, cx| {
                let launcher = up.shell.read(cx).workflow_launcher.as_ref().unwrap();
                launcher.ground.is_some()
            })
        });
        up.cx.run_until_parked();
        up
    }

    fn act(&mut self, act: impl FnOnce(&mut Shell, &mut gpui::Window, &mut gpui::Context<Shell>)) {
        let shell = self.shell.clone();
        self.cx
            .update(|window, cx| shell.update(cx, |shell, cx| act(shell, window, cx)));
    }

    /// Why the launcher last started nothing, once it has said so.
    fn refused(&mut self) -> String {
        let shell = self.shell.clone();
        let mut said = None;
        until(self.cx, |cx| {
            said = cx.update(|_, cx| {
                (shell.read(cx).workflow_launcher.as_ref()).and_then(|l| l.error.clone())
            });
            said.is_some()
        });
        said.unwrap()
    }

    fn worktrees(&mut self) -> Vec<Worktree> {
        let id = self.id.clone();
        self.cx.update(|_, cx| {
            Shared::global(cx)
                .projects
                .get(&id)
                .unwrap()
                .worktrees
                .clone()
        })
    }

    /// The worktree the run was started on.
    fn cut(&mut self) -> Worktree {
        until(self.cx, |cx| {
            cx.update(|_, cx| {
                !(Shared::global(cx).projects.get(&self.id).unwrap().worktrees).is_empty()
            })
        });
        self.worktrees().pop().unwrap()
    }
}

impl Drop for Up<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[gpui::test]
fn a_run_starts_from_the_base_and_not_from_the_branch_checked_out(cx: &mut TestAppContext) {
    let mut up = Up::new("launch-base", 915_001, true, cx);
    up.act(|shell, window, cx| shell.commit_workflow(window, cx));
    let cut = up.cut();
    let main = read(&up.main, &["rev-parse", "main"]);
    assert_eq!(cut.from.as_deref(), Some("origin/main"));
    assert_eq!(cut.start.as_deref(), Some(main.as_str()));
    assert_eq!(read(&cut.path, &["log", "--format=%s"]), "one");
}

#[gpui::test]
fn the_branch_checked_out_is_the_start_only_when_picked(cx: &mut TestAppContext) {
    let mut up = Up::new("launch-current", 915_002, true, cx);
    up.act(|shell, window, cx| {
        shell.pick_workflow_base(StartFrom::Current, cx);
        shell.commit_workflow(window, cx)
    });
    let cut = up.cut();
    assert_eq!(cut.from.as_deref(), Some("feat/x"));
    assert_eq!(read(&cut.path, &["log", "--format=%s"]), "mine\none");
}

#[gpui::test]
fn a_fetch_that_fails_starts_only_from_the_copy_the_person_takes(cx: &mut TestAppContext) {
    let mut up = Up::new("launch-away", 915_003, true, cx);
    let origin = up.dir.join("origin.git");
    std::fs::remove_dir_all(&origin).unwrap();
    up.act(|shell, window, cx| shell.commit_workflow(window, cx));
    let said = up.refused();
    assert!(
        said.starts_with("origin/main could not be fetched"),
        "{said}"
    );
    assert!(up.worktrees().is_empty());
    // Another workflow, which may work in the checkout, is not what the copy
    // was offered for.
    up.act(|shell, window, cx| {
        let at = shell.workflow_launcher.as_ref().unwrap().template;
        shell.pick_workflow_template(at, cx);
        assert!(shell.workflow_launcher.as_ref().unwrap().kept.is_none());
        shell.commit_workflow(window, cx)
    });
    up.refused();
    up.act(|shell, window, cx| shell.commit_workflow_from_kept(window, cx));
    let cut = up.cut();
    assert_eq!(cut.from.as_deref(), Some("origin/main"));
    assert_eq!(read(&cut.path, &["log", "--format=%s"]), "one");
}

#[gpui::test]
fn cancel_calls_the_fetch_off_and_keeps_what_was_written(cx: &mut TestAppContext) {
    let mut up = Up::new("launch-cancel", 915_004, true, cx);
    up.act(|shell, window, cx| {
        shell.commit_workflow(window, cx);
        let launcher = shell.workflow_launcher.as_ref().unwrap();
        assert!(matches!(launcher.starting, Some(Starting::Fetching(_))));
        shell.cancel_workflow(cx);
        let launcher = shell.workflow_launcher.as_ref().expect("still up");
        assert!(launcher.starting.is_none());
        assert_eq!(launcher.title.value(cx), "Go");
    });
    // The answer that lands after it starts nothing and says nothing.
    for _ in 0..30 {
        up.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(up.worktrees().is_empty());
    up.act(|shell, _, cx| {
        assert_eq!(shell.workflow_launcher.as_ref().unwrap().error, None);
        shell.cancel_workflow(cx);
        assert!(shell.workflow_launcher.is_none(), "and now it closes");
    });
}

#[gpui::test]
fn one_pressed_again_after_a_cancel_runs_once_as_written_last(cx: &mut TestAppContext) {
    let mut up = Up::new("launch-again", 915_007, true, cx);
    up.act(|shell, window, cx| {
        shell.commit_workflow(window, cx);
        shell.cancel_workflow(cx);
        shell.commit_workflow(window, cx);
        let launcher = shell.workflow_launcher.as_ref().unwrap();
        launcher.title.set_value("Better", window, cx);
    });
    let cut = up.cut();
    for _ in 0..30 {
        up.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(cut.branch, "workflow/better");
    assert_eq!(up.worktrees().len(), 1);
}

#[gpui::test]
fn a_project_with_no_remote_is_refused_until_a_base_is_chosen(cx: &mut TestAppContext) {
    let mut up = Up::new("launch-none", 915_005, false, cx);
    up.act(|shell, window, cx| shell.commit_workflow(window, cx));
    let said = up.refused();
    assert!(said.contains("No base branch"), "{said}");
    let main = up.main.clone();
    up.act(|_, _, cx| {
        let base = Base {
            remote: None,
            branch: "main".into(),
        };
        crate::projects::set_base(&main, Some(base), cx)
    });
    up.act(|shell, window, cx| shell.commit_workflow(window, cx));
    assert_eq!(up.cut().from.as_deref(), Some("main"));
}

#[gpui::test]
fn a_branch_name_longer_than_the_launcher_stays_inside_it(cx: &mut TestAppContext) {
    let mut up = Up::new("launch-long", 915_006, true, cx);
    for branch in [strain::SHORT.to_string(), strain::unbroken()] {
        let picked = StartFrom::Branch(Base {
            remote: Some("origin".into()),
            branch,
        });
        up.act(|shell, _, cx| shell.pick_workflow_base(picked, cx));
        for width in [px(560.), px(1400.)] {
            strain::width(up.cx, width);
            let picker = strain::bounds(up.cx, "base-picker");
            let field = strain::bounds(up.cx, "workflow-from");
            strain::assert_inside(picker, field, "the picker in its field");
            assert!(field.right() <= width, "the field in the window");
        }
    }
}
