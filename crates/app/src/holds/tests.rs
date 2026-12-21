//! Taking an issue through its real file: the first taker holds it, other
//! work is refused with why, and a project with no issues file here holds
//! nothing and refuses nothing. The rig the starts' tests share is here too.

use crate::shell::rig::{folder, keep_projects, shell};
use gpui::{TestAppContext, VisualTestContext};
use onehand_core::issues::Holder;
use onehand_core::project::{Project, ProjectId};
use onehand_core::task::IssueRef;
use std::path::PathBuf;

/// Run the loop until `done`, letting what runs off the UI thread land.
pub(crate) fn until(
    cx: &mut VisualTestContext,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    for _ in 0..300 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("never came to pass");
}

/// Run the loop until `done`, as [`until`] does, with no window to run in.
pub(crate) fn until_file(cx: &mut TestAppContext, mut done: impl FnMut() -> bool) {
    for _ in 0..300 {
        cx.run_until_parked();
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("never came to pass");
}

/// Project `mint` at a folder of `dir`'s own, kept by `shell`'s window, its
/// issues file holding issue 4, held by `by` when some: the project, its
/// folder and its issues file.
pub(crate) fn project(
    mint: u64,
    dir: &std::path::Path,
    by: Option<Holder>,
    handle: gpui::AnyWindowHandle,
    shell: &gpui::Entity<crate::shell::Shell>,
    cx: &mut VisualTestContext,
) -> (ProjectId, PathBuf, PathBuf) {
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    // Tests run side by side and keep their projects in one store: two on
    // one number would share an issues file.
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let project = Project::new(ProjectId::mint(mint * 1_000_000 + made), None, root.clone());
    let id = project.id.clone();
    let file = onehand_core::project::file::issues_file(&id);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut issue = serde_json::json!({"number": 4, "title": "Ship it", "open_as": "ready"});
    if let Some(by) = by {
        issue["held"] = serde_json::json!({"by": by, "since": 1});
    }
    let issues = serde_json::json!({"next": 5, "issues": [issue]});
    std::fs::write(&file, issues.to_string()).unwrap();
    keep_projects(handle, shell, vec![project], cx);
    (id, root, file)
}

/// What holds issue 4 of `file`, as written.
pub(crate) fn holder(file: &std::path::Path) -> Option<Holder> {
    let kept = onehand_core::issues::load_blocking(file).ok()?;
    Some(kept.get(4)?.held()?.by.clone())
}

/// Another task's run.
pub(crate) fn other() -> Holder {
    Holder::Task {
        task: "other".into(),
        run: "r0".into(),
    }
}

/// The conversation the rig's agent names, as a holder.
pub(crate) fn by_s1() -> Option<Holder> {
    Some(Holder::Session {
        conversation: Some("s1".into()),
    })
}

/// A session on conversation `s1` on screen, in project `mint`, whose issue
/// 4 `by` holds: the shell, the session, its project's folder and its issues
/// file.
pub(crate) fn session_on(
    mint: u64,
    by: Option<Holder>,
    cx: &mut TestAppContext,
) -> (
    gpui::Entity<crate::shell::Shell>,
    u64,
    PathBuf,
    PathBuf,
    &mut VisualTestContext,
) {
    use crate::shell::rig::{nowhere, shown_session};
    let dir = folder(&format!("session-on-{mint}"));
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let (_, root, file) = project(mint, &dir, by, handle, &shell, cx);
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let (uid, events, requests) = shown_session(&shell, root.clone(), nowhere(), cx);
    // Kept up for as long as the test runs: dropped, the agent is lost.
    std::mem::forget((events, requests));
    (shell, uid, root, file, cx)
}

/// Take issue 4 of `project` for `by`, and answer what the take came to.
fn take(project: &ProjectId, by: Holder, cx: &mut VisualTestContext) -> Result<(), String> {
    let issue = IssueRef {
        project: project.clone(),
        number: 4,
    };
    let taken = cx.update(|_, cx| cx.spawn(async move |cx| super::take(&issue, by, cx).await));
    cx.run_until_parked();
    cx.foreground_executor().block_test(taken)
}

#[gpui::test]
fn the_first_taker_holds_and_other_work_is_refused(cx: &mut TestAppContext) {
    let dir = folder("holds-take");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, _, file) = project(68, &dir, None, handle, &shell, cx);
    let mine = Holder::Task {
        task: "t1".into(),
        run: "t1".into(),
    };
    assert_eq!(take(&id, mine.clone(), cx), Ok(()));
    assert_eq!(holder(&file), Some(mine.clone()));
    assert_eq!(
        take(&id, other(), cx),
        Err("#4 is being worked by another task".to_string())
    );
    assert_eq!(holder(&file), Some(mine.clone()), "still the first's");
    assert_eq!(take(&id, mine, cx), Ok(()), "taken again by the same");
    let _ = std::fs::remove_dir_all(dir);
}

/// A project with no issues file here, gone or on a host, refuses nothing.
#[gpui::test]
fn a_project_with_no_issues_here_refuses_nothing(cx: &mut TestAppContext) {
    let dir = folder("holds-nowhere");
    let (_, _, cx) = shell(cx, dir.join("tasks"), Vec::new());
    assert_eq!(take(&ProjectId::mint(69), other(), cx), Ok(()));
    let _ = std::fs::remove_dir_all(dir);
}

/// A restart between a task kept as done and its report: the boot makes
/// the report, once; a hold naming a task no longer kept is let go; nothing
/// is taken; a hold a start took since the boot began, its task not kept
/// yet, is left alone; and a second boot finds nothing owed and writes
/// nothing.
#[gpui::test]
fn the_boot_settles_what_a_cut_off_write_left_owed_once(cx: &mut TestAppContext) {
    use onehand_core::issues::{OpenAs, State};
    let dir = folder("holds-boot");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (id, _, file) = project(104, &dir, None, handle, &shell, cx);
    let booted = 100;
    let held_since = |task: &str, since: u64| serde_json::json!({"by": {"kind": "task", "task": task, "run": task}, "since": since});
    let held = |task: &str| held_since(task, 1);
    let issues = serde_json::json!({"next": 8, "issues": [
        {"number": 4, "title": "Done", "open_as": "in_progress", "held": held("t1")},
        {"number": 5, "title": "Gone", "open_as": "in_progress", "held": held("gone")},
        {"number": 6, "title": "Free", "open_as": "ready"},
        {"number": 7, "title": "Starting", "open_as": "in_progress", "held": held_since("new", booted)},
    ]});
    std::fs::write(&file, issues.to_string()).unwrap();
    let on = |number| IssueRef {
        project: id.clone(),
        number,
    };
    let done = onehand_core::issues::work::fixture::done_task("t1", "b", "Forge");
    let done = onehand_core::issues::work::fixture::on_issue(done, on(4), None);
    let other = onehand_core::issues::work::fixture::done_task("t2", "b", "Forge");
    let other = onehand_core::issues::work::fixture::on_issue(other, on(6), None);
    cx.update(|_, cx| {
        crate::task::keep(done, cx);
        crate::task::keep(other, cx);
        super::settle(booted, cx);
    });
    let read = || onehand_core::issues::load_blocking(&file).unwrap();
    until(cx, |_| {
        let kept = read();
        (kept.get(4).unwrap().held().is_none()) && kept.get(5).unwrap().held().is_none()
    });
    let kept = read();
    let four = kept.get(4).unwrap();
    assert_eq!(four.state(), State::Open(OpenAs::InReview));
    let reports = four
        .notes()
        .iter()
        .filter(|n| n.text.contains("ended done"));
    assert_eq!(reports.count(), 1);
    let six = kept.get(6).unwrap();
    assert!(six.held().is_none(), "nothing taken");
    assert_eq!(six.state(), State::Open(OpenAs::Ready));
    assert!(
        kept.get(7).unwrap().held().is_some(),
        "taken since the boot"
    );
    let written = std::fs::read_to_string(&file).unwrap();
    cx.update(|_, cx| super::settle(booted, cx));
    for _ in 0..30 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        written,
        "nothing owed"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A session's start cut off by the last exit no longer holds its issue
/// once booted; one made since the boot began still does.
#[gpui::test]
fn the_boot_frees_a_start_cut_off(cx: &mut TestAppContext) {
    let dir = folder("holds-boot-start");
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, _, file) = project(918_004, &dir, None, handle, &shell, cx);
    let booted = 100;
    let held = |start: &str, since: u64| serde_json::json!({"by": {"kind": "starting", "start": start}, "since": since});
    let issues = serde_json::json!({"next": 6, "issues": [
        {"number": 4, "title": "Cut off", "open_as": "in_progress", "held": held("a", 1)},
        {"number": 5, "title": "Starting", "open_as": "in_progress", "held": held("b", booted)},
    ]});
    std::fs::write(&file, issues.to_string()).unwrap();
    cx.update(|_, cx| super::settle(booted, cx));
    let read = || onehand_core::issues::load_blocking(&file).unwrap();
    until(cx, |_| read().get(4).unwrap().held().is_none());
    assert!(read().get(5).unwrap().held().is_some(), "taken since");
    let _ = std::fs::remove_dir_all(dir);
}
