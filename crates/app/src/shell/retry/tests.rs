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

mod hold {
    //! A Retry or Resume of a task on an issue takes it for the run first:
    //! refused while other work holds it, the task untouched; free, taken.

    use crate::holds::tests::{holder, other, project, until};
    use crate::shell::rig::{folder, shell};
    use gpui::TestAppContext;
    use onehand_core::issues::Holder;
    use onehand_core::task::{IssueRef, Task};
    use onehand_core::workflow::{Brief, Setup};

    /// Task `t1` on issue 4 of project `mint`, held by `by` when some, kept
    /// as one that ran: retried, then how many runs it has, the last one's
    /// id, and what holds the issue once that has landed.
    fn retried(
        mint: u64,
        by: Option<Holder>,
        cx: &mut TestAppContext,
    ) -> (usize, String, Option<Holder>) {
        let dir = folder(&format!("retry-hold-{mint}"));
        let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
        let held = by.is_some();
        let (id, root, file) = project(mint, &dir, by, window, &shell, cx);
        let template = onehand_core::workflow::builtin::all()
            .into_iter()
            .find(|t| t.id == "builtin:branch")
            .unwrap();
        let brief = Brief {
            title: "Issue".into(),
            body: String::new(),
            instructions: None,
            closes: None,
        };
        let setup = Setup {
            repo: root.clone(),
            dir: root,
            branch: None,
            agent: None,
            check: None,
            mode: None,
            forge: None,
        };
        let task = Task::new("t1".into(), template.clone(), brief, setup);
        let issue = IssueRef {
            project: id,
            number: 4,
        };
        let task = onehand_core::issues::work::fixture::on_issue(task, issue, None);
        cx.update(|_, cx| crate::task::keep(task, cx));
        cx.update(|_, cx| crate::task::retry("t1", template, None, window, cx));
        let runs = |cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| crate::task::task("t1", cx).unwrap().runs().len())
        };
        match held {
            true => until(cx, |cx| {
                use gpui_component::WindowExt as _;
                cx.update(|window, cx| !window.notifications(cx).is_empty())
            }),
            false => until(cx, |cx| runs(cx) == 2),
        }
        let last = cx.update(|_, cx| {
            let task = crate::task::task("t1", cx).unwrap();
            (task.runs().len(), task.runs().last().unwrap().id.clone())
        });
        let landed = holder(&file);
        let _ = std::fs::remove_dir_all(dir);
        (last.0, last.1, landed)
    }

    #[gpui::test]
    fn a_retry_after_the_issue_went_to_other_work_is_refused(cx: &mut TestAppContext) {
        let (runs, _, held) = retried(73, Some(other()), cx);
        assert_eq!(runs, 1, "the task keeps its runs");
        assert_eq!(held, Some(other()));
    }

    #[gpui::test]
    fn a_retry_on_a_free_issue_takes_it_for_the_new_run(cx: &mut TestAppContext) {
        let (runs, run, held) = retried(74, None, cx);
        assert_eq!(runs, 2);
        let by = Holder::Task {
            task: "t1".into(),
            run,
        };
        assert_eq!(held, Some(by));
    }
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
