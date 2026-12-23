//! A start off screen, as a schedule or a tool makes one, on a real shell:
//! what blocks the launcher refuses it, and one that goes is kept as a task
//! with where it came from, its project kept without being put on screen,
//! and where it landed said to the caller.

use super::*;
use crate::shell::rig::{folder, shell};
use gpui::TestAppContext;
use onehand_core::config::AgentSpec;
use onehand_core::task::{Grant, Origin};
use onehand_core::workflow::{Place, StepKind, builtin};

/// A workflow of one agent step, on the checkout.
fn checkout() -> Template {
    let mut t = builtin::all()
        .into_iter()
        .find(|t| t.place == Place::Checkout)
        .expect("a workflow on the checkout");
    t.steps
        .retain(|step| matches!(step.kind, StepKind::Agent { .. }));
    t.steps.truncate(1);
    assert!(!t.needs_check());
    t
}

fn brief() -> Brief {
    Brief {
        title: "Tidy up".into(),
        body: String::new(),
        instructions: None,
        closes: None,
    }
}

fn starting(project: PathBuf, origin: Origin) -> Starting {
    Starting {
        project,
        template: checkout(),
        brief: brief(),
        origin: Some(origin),
        issue: None,
        grant: Grant::default(),
        agent: None,
        permissions: None,
        plan: None,
        mode: None,
        column: None,
        finishes: false,
    }
}

/// With no agent configured, the preflight blocks it: refused with what
/// blocks, and no task kept.
#[gpui::test]
fn a_start_off_screen_is_refused_by_what_blocks_the_launcher(cx: &mut TestAppContext) {
    let dir = folder("refused");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let start = cx.update(|_, cx| {
        cx.spawn(async move |cx| start_task(window, shell, starting(root, Origin::Tool), cx).await)
    });
    cx.run_until_parked();
    let refused = match cx.foreground_executor().block_test(start) {
        Ok((_, Placed::Refused(why))) | Err(why) => why,
        Ok((_, placed)) => panic!("{placed:?}"),
    };
    assert!(!refused.is_empty());
    let kept = cx.update(|_, cx| crate::task::each(cx, |_, _| Some(())).len());
    assert_eq!(kept, 0, "nothing kept");
    let _ = std::fs::remove_dir_all(dir);
}

/// One that goes is kept as a task with its origin and the agent a new
/// session takes, its project is kept but not put on screen, and the caller
/// is told where it landed.
#[gpui::test]
fn a_start_off_screen_is_kept_quietly_and_says_where_it_landed(cx: &mut TestAppContext) {
    let dir = folder("kept");
    let agent = AgentSpec {
        name: "a".into(),
        command: "true".into(),
        ..Default::default()
    };
    let (window, shell, cx) = shell(cx, dir.join("tasks"), vec![agent]);
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let before = cx.update(|_, cx| shell.read(cx).workspace_window().workspace.active_root);
    let at = root.clone();
    let given = starting(
        at,
        Origin::Schedule {
            id: "s1".into(),
            name: "Nightly".into(),
        },
    );
    let start = cx.update(|_, cx| {
        let shell = shell.clone();
        cx.spawn(async move |cx| start_task(window, shell, given, cx).await)
    });
    cx.run_until_parked();
    let (id, placed) = cx.foreground_executor().block_test(start).expect("started");
    assert!(matches!(placed, Placed::Started), "{placed:?}");
    let task = cx
        .update(|_, cx| crate::task::task(&id, cx))
        .expect("kept as a task");
    assert!(matches!(task.origin(), Some(Origin::Schedule { .. })));
    assert_eq!(task.setup().agent.as_deref(), Some("a"));
    assert_eq!(task.setup().dir, root);
    let (listed, after) = cx.update(|_, cx| {
        let ws = &shell.read(cx).workspace_window().workspace;
        (ws.roots.iter().any(|r| r.path == root), ws.active_root)
    });
    assert!(listed, "its project is kept");
    assert_eq!(after, before, "and not put on screen");
    let _ = std::fs::remove_dir_all(dir);
}

/// A tool's start on an issue keeps that issue on its task, apart from what
/// started it.
#[gpui::test]
fn a_tools_start_on_an_issue_keeps_the_issue_on_its_task(cx: &mut TestAppContext) {
    let dir = folder("issue-kept");
    let agent = AgentSpec {
        name: "a".into(),
        command: "true".into(),
        ..Default::default()
    };
    let (window, shell, cx) = shell(cx, dir.join("tasks"), vec![agent]);
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let issue = onehand_core::task::IssueRef {
        project: onehand_core::project::ProjectId::mint(4),
        number: 4,
    };
    let kept = issue.clone();
    let start = cx.update(|_, cx| {
        cx.spawn(async move |cx| {
            let tool = Some(Origin::Tool);
            start(
                window,
                shell,
                root,
                checkout(),
                brief(),
                Some(kept),
                tool,
                false,
                cx,
            )
            .await
        })
    });
    cx.run_until_parked();
    let said = cx.foreground_executor().block_test(start).expect("started");
    let id = said
        .split_whitespace()
        .nth(1)
        .expect("a task id")
        .to_string();
    let task = cx
        .update(|_, cx| crate::task::task(&id, cx))
        .expect("kept as a task");
    assert_eq!(task.issue(), Some(issue));
    assert!(matches!(task.origin(), Some(Origin::Tool)));
    let _ = std::fs::remove_dir_all(dir);
}

/// `starting`, on issue 4 of `project`.
fn on_issue(root: PathBuf, project: &onehand_core::project::ProjectId) -> Starting {
    Starting {
        issue: Some(onehand_core::task::IssueRef {
            project: project.clone(),
            number: 4,
        }),
        ..starting(root, Origin::Tool)
    }
}

/// Two starts on one issue at once: the first takes it and is kept; the
/// second is refused with who works it, and keeps no task.
#[gpui::test]
fn a_second_start_on_a_held_issue_is_refused_and_keeps_nothing(cx: &mut TestAppContext) {
    use crate::holds::tests::{holder, project};
    let dir = folder("start-held");
    let agent = AgentSpec {
        name: "a".into(),
        command: "true".into(),
        ..Default::default()
    };
    let (window, shell, cx) = shell(cx, dir.join("tasks"), vec![agent]);
    let (id, root, file) = project(70, &dir, None, window, &shell, cx);
    let starts: Vec<_> = ["first", "second"]
        .into_iter()
        .map(|task| {
            let (shell, given) = (shell.clone(), on_issue(root.clone(), &id));
            cx.update(|_, cx| {
                cx.spawn(async move |cx| start_task_as(task.into(), window, shell, given, cx).await)
            })
        })
        .collect();
    cx.run_until_parked();
    let placed: Vec<_> = (starts.into_iter())
        .map(|start| {
            cx.foreground_executor()
                .block_test(start)
                .expect("answered")
        })
        .collect();
    assert!(matches!(placed[0], (_, Placed::Started)), "{placed:?}");
    match &placed[1] {
        (_, Placed::Refused(why)) => assert_eq!(why, "#4 is being worked by another task"),
        other => panic!("{other:?}"),
    }
    let kept = cx.update(|_, cx| crate::task::task("second", cx));
    assert!(kept.is_none(), "the refused start keeps no task");
    let first = onehand_core::issues::Holder::Task {
        task: "first".into(),
        run: "first".into(),
    };
    assert_eq!(holder(&file), Some(first));
    let _ = std::fs::remove_dir_all(dir);
}

/// A start the launcher refuses after it took the issue gives it back.
#[gpui::test]
fn a_start_refused_after_the_take_gives_the_issue_back(cx: &mut TestAppContext) {
    use crate::holds::tests::{holder, project, until};
    let dir = folder("start-gives-back");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, root, file) = project(71, &dir, None, window, &shell, cx);
    let given = on_issue(root, &id);
    let start = cx.update(|_, cx| {
        cx.spawn(async move |cx| start_task_as("t".into(), window, shell, given, cx).await)
    });
    cx.run_until_parked();
    let placed = cx
        .foreground_executor()
        .block_test(start)
        .expect("answered");
    assert!(matches!(placed, (_, Placed::Refused(_))), "{placed:?}");
    let taken = || {
        let kept = onehand_core::issues::load_blocking(&file).unwrap();
        let notes = kept.get(4).unwrap().notes();
        notes
            .iter()
            .any(|note| note.text == "Taken by task t (run t)")
    };
    until(cx, |_| taken() && holder(&file).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// Off screen a run on a worktree starts from the project's base, never the
/// branch its folder stands on, and with none it is refused.
#[gpui::test]
fn a_start_off_screen_is_cut_from_the_projects_base(cx: &mut TestAppContext) {
    use crate::shell::rig;
    use onehand_core::project::{Project, ProjectId};
    let dir = folder("off-base");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), vec![rig::nowhere()]);
    let (main, _) = rig::repo_with_worktree(&dir);
    rig::git(&main, &["checkout", "-q", "-b", "feat/x"]);
    rig::git(&main, &["commit", "-q", "--allow-empty", "-m", "mine"]);
    let project = Project::new(ProjectId::mint(915_020), None, main.clone());
    rig::keep_projects(handle, &shell, vec![project.clone()], cx);
    let start = |cx: &mut gpui::VisualTestContext| {
        let mut given = starting(main.clone(), Origin::Tool);
        given.template = crate::dialogs::tests::on_a_worktree();
        let shell = shell.clone();
        let window = handle;
        let task =
            cx.update(|_, cx| cx.spawn(async move |cx| start_task(window, shell, given, cx).await));
        for _ in 0..500 {
            cx.run_until_parked();
            if task.is_ready() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        cx.foreground_executor().block_test(task)
    };
    let (_, placed) = start(cx).unwrap();
    assert!(
        matches!(&placed, Placed::Refused(why) if why.contains("No base branch")),
        "{placed:?}"
    );
    cx.update(|_, cx| {
        let base = onehand_core::base::Base {
            remote: None,
            branch: "main".into(),
        };
        crate::projects::set_base(&main, Some(base), cx)
    });
    let _ = start(cx).unwrap();
    let cut = cx.update(|_, cx| crate::projects::of(&main, cx).unwrap().worktrees.pop());
    let cut = cut.expect("its worktree recorded");
    assert_eq!(cut.from.as_deref(), Some("main"));
    let head = onehand_core::git::branch::head_blocking(&cut.path).unwrap();
    assert_eq!(cut.start.as_deref(), Some(head.as_str()));
    assert_ne!(
        head,
        onehand_core::git::branch::head_blocking(&main).unwrap()
    );
    let _ = std::fs::remove_dir_all(dir);
}
