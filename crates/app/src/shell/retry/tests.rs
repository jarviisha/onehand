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
        permissions: None,
        plan: None,
        mode: None,
        forge: None,
        into: None,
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
    //! A Retry, Resume or Extend of a task on an issue takes it for the run
    //! first: refused while other work holds it, the task untouched; free,
    //! taken; refused by the tasks after the take, held again for the run
    //! the task last made.

    use crate::holds::tests::{holder, other, project, until};
    use crate::shell::rig::{folder, shell};
    use gpui::{TestAppContext, VisualTestContext};
    use onehand_core::issues::Holder;
    use onehand_core::task::{IssueRef, Task};
    use onehand_core::workflow::{Brief, Setup, Template};
    use std::path::PathBuf;

    /// What a hold test stands on: the window, its shell, the issues file,
    /// the task's workflow and the test's folder.
    struct Kept<'a> {
        window: gpui::AnyWindowHandle,
        shell: gpui::Entity<crate::shell::Shell>,
        issue: IssueRef,
        file: PathBuf,
        template: Template,
        dir: PathBuf,
        cx: &'a mut VisualTestContext,
    }

    /// Task `t1` on issue 4 of project `mint`, open in a window, the issue
    /// held by `by` when some, kept as one that ran.
    fn kept(mint: u64, by: Option<Holder>, cx: &mut TestAppContext) -> Kept<'_> {
        kept_as(mint, by, false, cx)
    }

    /// [`kept`], `resumable` when an agent is configured and the run's own
    /// setup names a check, as a Resume's preflight asks of the workflow.
    fn kept_as(
        mint: u64,
        by: Option<Holder>,
        resumable: bool,
        cx: &mut TestAppContext,
    ) -> Kept<'_> {
        let dir = folder(&format!("retry-hold-{mint}"));
        let agents = match resumable {
            true => vec![crate::shell::rig::nowhere()],
            false => Vec::new(),
        };
        let (window, shell, cx) = shell(cx, dir.join("tasks"), agents);
        let (id, root, file) = project(mint, &dir, by, window, &shell, cx);
        let at = root.clone();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
        cx.run_until_parked();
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
            check: resumable.then(|| "true".to_string()),
            permissions: None,
            plan: None,
            mode: None,
            forge: None,
            into: None,
        };
        let task = Task::new("t1".into(), template.clone(), brief, setup);
        let issue = IssueRef {
            project: id,
            number: 4,
        };
        let task = onehand_core::issues::work::fixture::on_issue(task, issue.clone(), None);
        cx.update(|_, cx| crate::task::keep(task, cx));
        Kept {
            window,
            shell,
            issue,
            file,
            template,
            dir,
            cx,
        }
    }

    /// `t1`'s runs, then its last run's id.
    fn runs(cx: &mut VisualTestContext) -> (usize, String) {
        cx.update(|_, cx| {
            let task = crate::task::task("t1", cx).unwrap();
            (task.runs().len(), task.runs().last().unwrap().id.clone())
        })
    }

    /// What the window refused since the last ask, once something was.
    fn refused(k: &mut Kept<'_>) -> Vec<String> {
        let shell = k.shell.clone();
        until(k.cx, |cx| {
            cx.update(|_, cx| !shell.read(cx).refused.is_empty())
        });
        k.cx.update(|_, cx| shell.update(cx, |shell, _| std::mem::take(&mut shell.refused)))
    }

    #[gpui::test]
    fn a_retry_after_the_issue_went_to_other_work_is_refused(cx: &mut TestAppContext) {
        let mut k = kept(73, Some(other()), cx);
        let (window, template) = (k.window, k.template.clone());
        k.cx.update(|_, cx| crate::task::retry("t1", template, None, window, cx));
        assert_eq!(refused(&mut k), ["#4 is being worked by another task"]);
        assert_eq!(runs(k.cx).0, 1, "the task keeps its runs");
        assert_eq!(holder(&k.file), Some(other()));
        let _ = std::fs::remove_dir_all(k.dir);
    }

    #[gpui::test]
    fn a_retry_on_a_free_issue_takes_it_for_the_new_run(cx: &mut TestAppContext) {
        let k = kept(74, None, cx);
        let (window, template) = (k.window, k.template.clone());
        k.cx.update(|_, cx| crate::task::retry("t1", template, None, window, cx));
        until(k.cx, |cx| runs(cx).0 == 2);
        let by = Holder::Task {
            task: "t1".into(),
            run: runs(k.cx).1,
        };
        assert_eq!(holder(&k.file), Some(by));
        let _ = std::fs::remove_dir_all(k.dir);
    }

    /// *Retry with current text* makes a new run from the first step on
    /// what the issue reads now, the issue held for that run: its task was
    /// briefed on *Issue*, the issue reads *Ship it*.
    #[gpui::test]
    fn a_retry_with_current_text_runs_on_what_the_issue_reads(cx: &mut TestAppContext) {
        let held = Holder::Task {
            task: "t1".into(),
            run: "t1".into(),
        };
        let k = kept(918_001, Some(held), cx);
        let window = k.window;
        k.cx.update(|_, cx| crate::task::retry_with_text("t1", window, cx));
        until(k.cx, |cx| runs(cx).0 == 2);
        let task = k.cx.update(|_, cx| crate::task::task("t1", cx).unwrap());
        assert_eq!(task.brief().title, "Ship it");
        let run = task.runs().last().unwrap();
        assert_eq!((run.brief.title.as_str(), run.step), ("Ship it", 0));
        let by = Holder::Task {
            task: "t1".into(),
            run: run.id.clone(),
        };
        assert_eq!(holder(&k.file), Some(by));
        let _ = std::fs::remove_dir_all(k.dir);
    }

    /// The task set to work while the take was on its way: the tasks refuse
    /// the retry, the hold names the run the task last made, and that run's
    /// report lets the issue go.
    #[gpui::test]
    fn a_retry_refused_after_the_take_holds_the_last_run_again(cx: &mut TestAppContext) {
        use onehand_core::workflow::Outcome;
        let k = kept(76, None, cx);
        let (window, template) = (k.window, k.template.clone());
        k.cx.update(|_, cx| {
            crate::task::retry("t1", template, None, window, cx);
            crate::task::occupy("t1", window, cx);
        });
        let last = Holder::Task {
            task: "t1".into(),
            run: "t1".into(),
        };
        until(k.cx, |_| holder(&k.file) == Some(last.clone()));
        assert_eq!(runs(k.cx).0, 1, "no run made");
        let issue = k.issue.clone();
        k.cx.update(|_, cx| {
            let report = onehand_core::issues::link::owed_by_end(
                4,
                "t1",
                "t1",
                &Outcome::Done,
                false,
                None,
                None,
            );
            crate::holds::write(&issue, report, "Reporting", cx);
        });
        until(k.cx, |_| holder(&k.file).is_none());
        let _ = std::fs::remove_dir_all(k.dir);
    }

    /// The issue handed on to another task: Resume is refused with why,
    /// the task keeps its runs and the other task keeps the issue.
    #[gpui::test]
    fn a_resume_after_the_issue_went_to_other_work_is_refused(cx: &mut TestAppContext) {
        let mut k = kept_as(81, Some(other()), true, cx);
        let window = k.window;
        k.cx.update(|_, cx| crate::task::resume("t1", window, cx));
        assert_eq!(
            refused(&mut k),
            ["Not resumed: #4 is being worked by another task"]
        );
        assert_eq!(runs(k.cx).0, 1, "the task keeps its runs");
        assert_eq!(holder(&k.file), Some(other()));
        let _ = std::fs::remove_dir_all(k.dir);
    }

    /// The issue free: Resume takes it for the run it continues, the task's
    /// last.
    #[gpui::test]
    fn a_resume_on_a_free_issue_takes_it_for_the_last_run(cx: &mut TestAppContext) {
        let k = kept_as(82, None, true, cx);
        let window = k.window;
        k.cx.update(|_, cx| crate::task::resume("t1", window, cx));
        let last = Holder::Task {
            task: "t1".into(),
            run: runs(k.cx).1,
        };
        until(k.cx, |_| holder(&k.file) == Some(last.clone()));
        assert_eq!(runs(k.cx).0, 1, "a Resume makes no run");
        let _ = std::fs::remove_dir_all(k.dir);
    }

    /// *Resume all* on a board whose task was cut off resumes it once the
    /// board gives it a place: its issue is taken for the run it continues.
    #[gpui::test]
    fn resume_all_resumes_a_boards_cut_off_task(cx: &mut TestAppContext) {
        use crate::state::Shared;
        use gpui::BorrowAppContext as _;
        use onehand_core::board::{Board, Entry};
        let k = kept_as(918_002, None, true, cx);
        let id = k.issue.project.clone();
        let mut board = Board::made("builtin:branch".into(), 2, &[], 0);
        board.columns[1].entries.push(Entry {
            issue: 4,
            task: Some("t1".into()),
            run: Some("t1".into()),
            ..Entry::default()
        });
        k.cx.update(|_, cx| {
            let fx = cx.update_global::<Shared, _>(|s, _| s.boards.set_board(&id, Some(board)));
            crate::board::carry(fx, cx);
        });
        k.cx.run_until_parked();
        let cut_off = k.cx.update(|_, cx| crate::board::cut_off_tasks(&id, cx));
        assert_eq!(
            cut_off.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(),
            ["t1"]
        );
        k.cx.update(|_, cx| crate::board::resume_all(&id, cx));
        let last = Holder::Task {
            task: "t1".into(),
            run: runs(k.cx).1,
        };
        until(k.cx, |_| holder(&k.file) == Some(last.clone()));
        let queued =
            k.cx.update(|_, cx| Shared::global(cx).boards.resuming(&id).count());
        assert_eq!(queued, 0, "given its place");
        let _ = std::fs::remove_dir_all(k.dir);
    }

    #[gpui::test]
    fn an_extend_after_the_issue_went_to_other_work_is_refused(cx: &mut TestAppContext) {
        let mut k = kept(77, Some(other()), cx);
        let approval = onehand_core::task::Approval {
            task: "t1".into(),
            at: onehand_core::workflow::ApprovalAt {
                run: "t1".into(),
                visit: 0,
            },
        };
        k.cx.update(|_, cx| crate::task::extend(approval, cx));
        assert_eq!(refused(&mut k), ["#4 is being worked by another task"]);
        assert_eq!(holder(&k.file), Some(other()));
        let _ = std::fs::remove_dir_all(k.dir);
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
