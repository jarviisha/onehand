//! A real shell for the app's tests: one window on a workspace of `/tmp`,
//! the process's state with the agents a test names, and the tasks written
//! into a folder of the test's own.

use crate::state::Shared;
use crate::task::Tasks;
use gpui::{Entity, TestAppContext, VisualTestContext};
use onehand_core::config::AgentSpec;
use onehand_core::config::drive::SettingsDrive;
use onehand_core::workspace::Workspace;
use std::path::PathBuf;

pub(crate) mod strain;

/// How long a test waits for a write, or a program, that runs off the UI
/// loop. Waiting ends as soon as it is done, so only a test that fails waits
/// this out: it is set for a machine busy with other builds, not for how
/// long the thing takes.
pub(crate) const LANDS: std::time::Duration = std::time::Duration::from_secs(60);

/// A folder of the test's own, empty.
pub(crate) fn folder(name: &str) -> PathBuf {
    scratch(&format!("shell-{name}"))
}

/// An empty folder under the system's temporary one, standing alone in a
/// folder of its own, so a test may write beside it too (a shell keeps its
/// workspace at `<folder>.workspace`). Both are removed when the test ends.
///
/// Held by the test's thread rather than handed back, so a helper may make
/// one and return only paths in it: libtest runs every test on a thread of
/// its own, and a thread's locals are dropped when it ends, failed or not.
pub(crate) fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "onehand-{name}-{}-{}",
        std::process::id(),
        onehand_core::task::new_id()
    ));
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    HELD.with(|held| held.0.borrow_mut().push(root));
    dir
}

/// The folders [`scratch`] made on this thread, removed with it.
struct Held(std::cell::RefCell<Vec<PathBuf>>);

impl Drop for Held {
    fn drop(&mut self) {
        for root in self.0.get_mut().drain(..) {
            let _ = std::fs::remove_dir_all(root);
        }
    }
}

thread_local! {
    static HELD: Held = const { Held(std::cell::RefCell::new(Vec::new())) };
}

/// An agent that cannot start: its session opens and its stream ends, and
/// nothing is spawned.
pub(crate) fn nowhere() -> AgentSpec {
    AgentSpec {
        name: "nowhere".into(),
        command: "/nonexistent/onehand-test-agent".into(),
        ..Default::default()
    }
}

/// A shell on a workspace of `/tmp`, the tasks writing into `store`, and
/// `agents` configured.
pub(crate) fn shell(
    cx: &mut TestAppContext,
    store: PathBuf,
    agents: Vec<AgentSpec>,
) -> (
    gpui::AnyWindowHandle,
    Entity<crate::shell::Shell>,
    &mut VisualTestContext,
) {
    shell_on(cx, store, agents, Workspace::seeded("/tmp"))
}

/// A shell on `ws`, the tasks writing into `store`, and `agents`
/// configured. The workspace is kept in a folder of this test's own beside
/// `store`, whatever `ws` named.
pub(crate) fn shell_on(
    cx: &mut TestAppContext,
    store: PathBuf,
    agents: Vec<AgentSpec>,
    ws: Workspace,
) -> (
    gpui::AnyWindowHandle,
    Entity<crate::shell::Shell>,
    &mut VisualTestContext,
) {
    cx.executor().allow_parking();
    cx.update(onehand_ui::init);
    // A folder of this test's own: every rig's workspace is of `/tmp`, and
    // tests running side by side must not share one.
    let storage = store.with_extension("workspace");
    // Made, as a workspace's folder is by its first write, so its issues
    // have a workspace to be kept in.
    std::fs::create_dir_all(&storage).unwrap();
    cx.update(|cx| {
        let mut shared = Shared::for_test();
        shared.settings = SettingsDrive::new(agents, Default::default(), Vec::new());
        cx.set_global(shared);
        cx.set_global(Tasks::in_dir(store));
    });
    let mut made = None;
    let mut ws = ws;
    let window = onehand_ui::add_root_window(cx, |window, cx| {
        ws.storage_dir = storage.clone();
        let shell = gpui::AppContext::new(cx, |cx| crate::shell::Shell::new(ws, window, cx));
        made = Some(shell.clone());
        shell
    });
    let handle: gpui::AnyWindowHandle = window;
    let shell = made.expect("the shell");
    let weak = shell.downgrade();
    cx.update(|cx| crate::windows::register(storage, handle, weak, cx));
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    (handle, shell, cx)
}

/// A second window beside the rig's, on a workspace of `root`, registered as
/// the rig's is.
pub(crate) fn another(
    cx: &mut VisualTestContext,
    root: &std::path::Path,
) -> (gpui::AnyWindowHandle, Entity<crate::shell::Shell>) {
    let mut made = None;
    let mut storage = PathBuf::new();
    let window = onehand_ui::add_root_window(&mut cx.cx, |window, cx| {
        let ws = Workspace::seeded(root);
        storage = ws.storage_dir.clone();
        let shell = gpui::AppContext::new(cx, |cx| crate::shell::Shell::new(ws, window, cx));
        made = Some(shell.clone());
        shell
    });
    let handle: gpui::AnyWindowHandle = window;
    let shell = made.expect("the shell");
    let weak = shell.downgrade();
    cx.cx
        .update(|cx| crate::windows::register(storage, handle, weak, cx));
    (handle, shell)
}

/// Keep `projects` as every project of the process, each one's folder made
/// in the store, then place `shell`'s rows of them as a window opening does.
pub(crate) fn keep_projects(
    handle: gpui::AnyWindowHandle,
    shell: &Entity<crate::shell::Shell>,
    projects: Vec<onehand_core::project::Project>,
    cx: &mut VisualTestContext,
) {
    use gpui::BorrowAppContext as _;
    let store = onehand_core::project::file::store_dir();
    for project in &projects {
        std::fs::create_dir_all(store.join(project.id.as_str())).unwrap();
    }
    cx.update(|_, cx| {
        cx.update_global::<Shared, _>(|shared, _| {
            shared.projects =
                onehand_core::project::ProjectsDrive::new(projects.into_iter().collect(), store);
        });
        crate::projects::place_rows(handle, shell.clone(), cx);
    });
    cx.run_until_parked();
}

/// Run git in `dir`, failing the test when it fails.
pub(crate) fn git(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git must be installed to run this test");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository at `<dir>/main` holding `sub/a.txt`, one commit on `main`,
/// and a linked worktree of it at `<dir>/wt` on branch `w`, both canonical.
pub(crate) fn repo_with_worktree(dir: &std::path::Path) -> (PathBuf, PathBuf) {
    let main = dir.join("main");
    std::fs::create_dir_all(main.join("sub")).unwrap();
    git(&main, &["init", "-q", "-b", "main"]);
    git(&main, &["config", "user.email", "t@example.com"]);
    git(&main, &["config", "user.name", "T"]);
    std::fs::write(main.join("sub").join("a.txt"), "x").unwrap();
    git(&main, &["add", "."]);
    git(&main, &["commit", "-qm", "one"]);
    let wt = dir.join("wt");
    git(
        &main,
        &["worktree", "add", "-q", "-b", "w", wt.to_str().unwrap()],
    );
    (
        std::fs::canonicalize(main).unwrap(),
        std::fs::canonicalize(wt).unwrap(),
    )
}

/// [`repo_with_worktree`]'s main checkout on a branch of its own, `feat/x`, a
/// commit `mine` ahead of `main`, which an `origin` beside it holds as its
/// default when it has one.
pub(crate) fn repo_on_a_branch(dir: &std::path::Path, origin: bool) -> PathBuf {
    let (main, _) = repo_with_worktree(dir);
    if origin {
        let at = dir.join("origin.git");
        let at = at.to_str().unwrap();
        git(&main, &["init", "-q", "--bare", "-b", "main", at]);
        git(&main, &["remote", "add", "origin", at]);
        git(&main, &["push", "-q", "origin", "main"]);
        git(&main, &["remote", "set-head", "origin", "main"]);
    }
    git(&main, &["checkout", "-q", "-b", "feat/x"]);
    git(&main, &["commit", "-q", "--allow-empty", "-m", "mine"]);
    main
}

/// A worktree at `path` on `branch`, split off by a person.
pub(crate) fn split(path: PathBuf, branch: &str) -> onehand_core::project::Worktree {
    onehand_core::project::Worktree {
        path,
        branch: branch.to_string(),
        issue: None,
        from: None,
        start: None,
        made_by: onehand_core::project::MadeBy::Split,
        offload: None,
        build_pin: None,
    }
}

/// The next session started here takes its events from the returned
/// channel.
pub(crate) fn canned(
    cx: &mut VisualTestContext,
) -> futures::channel::mpsc::Sender<onehand_core::acp::AcpEvent> {
    use gpui::BorrowAppContext as _;
    let (tx, rx) = futures::channel::mpsc::channel(64);
    cx.update(|_, cx| {
        cx.update_global::<Shared, _>(|shared, _| {
            shared
                .canned
                .push_back(onehand_io::acp::Events::from_channel(rx))
        })
    });
    tx
}

/// Open a session of `agent` on `dir` and put it on screen, its agent the
/// canned one handed back, already up.
pub(crate) fn shown_session(
    shell: &Entity<crate::shell::Shell>,
    dir: PathBuf,
    agent: AgentSpec,
    cx: &mut VisualTestContext,
) -> (
    u64,
    futures::channel::mpsc::Sender<onehand_core::acp::AcpEvent>,
    tokio::sync::mpsc::UnboundedReceiver<onehand_core::acp::AcpRequest>,
) {
    let mut events = canned(cx);
    let uid = cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let (uid, _) = shell
                .open_off_screen(dir, agent, Vec::new(), cx)
                .expect("a session");
            shell.show_session(uid, window, cx);
            uid
        })
    });
    let requests = crate::chat::session::tests::carrier::up(&mut events);
    cx.run_until_parked();
    (uid, events, requests)
}

/// The conversation's pane saying `line` of its project's git.
pub(crate) fn say_git(
    shell: &Entity<crate::shell::Shell>,
    line: String,
    cx: &mut VisualTestContext,
) {
    cx.update(|_, cx| {
        let pane = shell.read(cx).chat.clone();
        pane.update(cx, |pane, cx| pane.set_git(Some(line.into()), cx))
    });
}

/// Step the conversation pane's zoom in `steps` times, as its key does.
pub(crate) fn zoom_pane(
    shell: &Entity<crate::shell::Shell>,
    steps: usize,
    cx: &mut VisualTestContext,
) {
    cx.update(|_, cx| {
        let pane = shell.read(cx).chat.clone();
        pane.update(cx, |pane, cx| {
            for _ in 0..steps {
                pane.zoom_mut().zoom_in();
            }
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// A conversation as a build kept it: `sid`, ran in `folder`, of `project`,
/// titled `title` or untitled.
pub(crate) fn kept_conversation(
    sid: &str,
    folder: &std::path::Path,
    project: &onehand_core::project::ProjectId,
    title: Option<&str>,
) {
    let dir = onehand_core::chat::conversations_dir().join(sid);
    std::fs::create_dir_all(&dir).unwrap();
    let meta = serde_json::json!({
        "format": 2,
        "session_id": sid,
        "root": folder.display().to_string(),
        "project": project.as_str(),
        "agent": "Claude",
        "created": 1,
        "updated": 2,
        "items": 1,
        "title": title,
        "preview": "hello",
        "prefs": {},
    });
    std::fs::write(dir.join("meta.json"), meta.to_string()).unwrap();
}

/// `shell`'s conversation pane.
pub(crate) fn pane(
    shell: &Entity<crate::shell::Shell>,
    cx: &mut VisualTestContext,
) -> Entity<crate::chat::pane::ChatPane> {
    cx.update(|_, cx| shell.read(cx).chat.clone())
}

/// Whether `shell`'s Workbench is on screen, on its Issues mode.
pub(crate) fn issues_shown(
    shell: &Entity<crate::shell::Shell>,
    cx: &mut VisualTestContext,
) -> bool {
    cx.update(|_, cx| {
        let panel = shell.read(cx).workbench.read(cx);
        panel.shown() && panel.mode() == crate::workbench::ISSUES_MODE
    })
}

/// `shell`'s board page.
pub(crate) fn board_page(
    shell: &Entity<crate::shell::Shell>,
    cx: &mut VisualTestContext,
) -> Entity<crate::board_page::BoardPage> {
    cx.update(|_, cx| shell.read(cx).board_page.clone())
}

/// A test's folder, and what it wrote beside it, are gone once its thread is.
#[test]
fn a_scratch_folder_goes_with_its_test() {
    let dir = std::thread::spawn(|| {
        let dir = scratch("gone");
        std::fs::write(dir.join("kept"), "").unwrap();
        std::fs::create_dir_all(dir.with_extension("workspace")).unwrap();
        dir
    })
    .join()
    .unwrap();
    assert!(!dir.parent().unwrap().exists());
}
