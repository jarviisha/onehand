//! Retrying a task on a real shell: a check runs again at once, asking
//! nobody, and its new run asks for its place like any start.

use crate::shell::rig::{folder, shell};
use gpui::TestAppContext;
use onehand_core::task::Task;
use onehand_core::workflow::Setup;
use std::time::Duration;

/// Let the work off the UI thread land, and its answers come back, until
/// `done`.
fn settle(cx: &mut gpui::VisualTestContext, done: impl Fn(&mut gpui::VisualTestContext) -> bool) {
    for _ in 0..200 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never settled");
}

/// Whether each of task `id`'s runs has ended, oldest first.
fn ended(id: &str, cx: &mut gpui::VisualTestContext) -> Vec<bool> {
    cx.update(|_, cx| crate::task::task(id, cx))
        .map(|task| {
            task.runs()
                .iter()
                .map(|run| run.outcome.is_some())
                .collect()
        })
        .unwrap_or_default()
}

/// A check that ran is retried at once, with no question, and runs again.
#[gpui::test]
fn a_checks_retry_runs_it_again_at_once(cx: &mut TestAppContext) {
    let dir = folder("retry-check");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let setup = Setup {
        repo: root.clone(),
        dir: root,
        branch: None,
        agent: None,
        check: Some("true".into()),
        mode: None,
        forge: None,
    };
    let task = Task::check("c1".into(), "true".into(), setup);
    cx.update(|_, cx| crate::task::submit(task, window, cx));
    settle(cx, |cx| ended("c1", cx) == [true]);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.begin_retry("c1".into(), window, cx))
    });
    settle(cx, |cx| ended("c1", cx) == [true, true]);
    let _ = std::fs::remove_dir_all(dir);
}

mod issue {
    //! The way back from a task to its issue: shown in the Workbench's Issues
    //! mode, or said why not.

    use crate::shell::rig::{folder, keep_projects, shell};
    use gpui::TestAppContext;
    use onehand_core::project::{Project, ProjectId};
    use onehand_core::task::IssueRef;

    /// Ask the window for `issue`, let the read of its file land, and
    /// answer what the window refused, then the Workbench's mode and folder.
    fn open(
        issue: IssueRef,
        named: &str,
        shell: &gpui::Entity<crate::shell::Shell>,
        cx: &mut gpui::VisualTestContext,
    ) -> (Vec<String>, bool, Option<std::path::PathBuf>) {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_issue_ref(&issue, named, window, cx)
            })
        });
        // As long as the issues view's own tests wait for a read on a thread
        // of its own: a busy machine can take far longer than a frame or two.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < deadline {
            cx.run_until_parked();
            let landed = cx.update(|_, cx| {
                let shell = shell.read(cx);
                let panel = shell.workbench.read(cx);
                !shell.refused.is_empty()
                    || (panel.shown() && panel.mode() == crate::workbench::ISSUES_MODE)
            });
            if landed {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                let panel = shell.workbench.read(cx);
                let issues = panel.shown() && panel.mode() == crate::workbench::ISSUES_MODE;
                let root = panel.root().map(std::path::Path::to_path_buf);
                (std::mem::take(&mut shell.refused), issues, root)
            })
        })
    }

    /// A project at `/tmp`, the rig's one folder, keeping issue 1.
    fn kept(
        seed: u64,
        cx: &mut TestAppContext,
    ) -> (
        gpui::Entity<crate::shell::Shell>,
        ProjectId,
        &mut gpui::VisualTestContext,
    ) {
        let dir = folder(&format!("issue-ref-{seed}"));
        let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
        let project = Project::new(ProjectId::mint(seed), None, "/tmp".into());
        let file = onehand_core::project::file::issues_file(&project.id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let issues = serde_json::json!({"next": 2, "issues": [{"number": 1, "title": "One"}]});
        std::fs::write(&file, issues.to_string()).unwrap();
        keep_projects(handle, &shell, vec![project.clone()], cx);
        (shell, project.id, cx)
    }

    #[gpui::test]
    fn a_project_not_in_the_window_is_said(cx: &mut TestAppContext) {
        let (shell, _, cx) = kept(915_001, cx);
        let elsewhere = IssueRef {
            project: ProjectId::mint(915_099),
            number: 1,
        };
        let (said, issues, _) = open(elsewhere, "#1", &shell, cx);
        assert_eq!(said, ["Its project is not in this window"]);
        assert!(!issues);
    }

    /// Said as the task's link names the issue: here by the forge's
    /// reference its brief closes, not the project's own number.
    #[gpui::test]
    fn a_number_its_file_no_longer_keeps_is_said_as_the_link_names_it(cx: &mut TestAppContext) {
        use onehand_core::issues::work::fixture;
        let (shell, project, cx) = kept(915_002, cx);
        let task = fixture::on_issue(
            fixture::done_task("t", "b", "Forge"),
            IssueRef { project, number: 9 },
            Some("#409"),
        );
        let named = task.issue_named().unwrap();
        let (said, issues, _) = open(task.issue().unwrap(), &named, &shell, cx);
        assert_eq!(said, ["Issue #409 is not kept here any more"]);
        assert!(!issues);
    }

    #[gpui::test]
    fn a_kept_issue_is_shown_in_the_workbench(cx: &mut TestAppContext) {
        let (shell, project, cx) = kept(915_003, cx);
        let (said, issues, root) = open(IssueRef { project, number: 1 }, "#1", &shell, cx);
        assert!(said.is_empty(), "{said:?}");
        assert!(issues);
        assert_eq!(root.as_deref(), Some(std::path::Path::new("/tmp")));
    }
}
