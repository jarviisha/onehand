//! A new worktree asked for in the dialog and on a project's page: what its
//! branch starts from, and the ways on past a refusal.

use crate::chat::pane::{ChatPane, StartIn};
use crate::shell::Shell;
use crate::shell::rig::{self, strain};
use crate::state::Shared;
use gpui::{Context, Entity, TestAppContext, VisualTestContext, Window, px};
use onehand_core::base::{Base, StartFrom};
use onehand_core::project::{Project, ProjectId, Worktree};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Run the loop until `done`, letting what runs off the UI thread land.
pub(in crate::shell) fn until(
    cx: &mut VisualTestContext,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    for _ in 0..500 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never came to pass");
}

pub(super) fn log(dir: &Path) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["log", "--format=%s"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A project on screen that stands on `feat/x`, a commit ahead of `main`.
pub(super) struct Up<'a> {
    pub(super) dir: PathBuf,
    pub(super) main: PathBuf,
    id: ProjectId,
    pub(super) shell: Entity<Shell>,
    pane: Entity<ChatPane>,
    pub(super) cx: &'a mut VisualTestContext,
}

impl<'a> Up<'a> {
    pub(super) fn new(case: &str, seed: u64, origin: bool, cx: &'a mut TestAppContext) -> Self {
        let dir = rig::folder(case);
        let (handle, shell, cx) = rig::shell(cx, dir.join("tasks"), vec![rig::nowhere()]);
        let main = rig::repo_on_a_branch(&dir, origin);
        let project = Project::new(ProjectId::mint(seed), None, main.clone());
        let id = project.id.clone();
        rig::keep_projects(handle, &shell, vec![project], cx);
        let at = main.clone();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
        cx.run_until_parked();
        let pane = rig::pane(&shell, cx);
        Self {
            dir,
            main,
            id,
            shell,
            pane,
            cx,
        }
    }

    pub(super) fn act<R>(
        &mut self,
        act: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) -> R,
    ) -> R {
        let shell = self.shell.clone();
        self.cx
            .update(|window, cx| shell.update(cx, |shell, cx| act(shell, window, cx)))
    }

    fn page<R>(
        &mut self,
        act: impl FnOnce(&mut ChatPane, &mut Window, &mut Context<ChatPane>) -> R,
    ) -> R {
        let pane = self.pane.clone();
        self.cx
            .update(|window, cx| pane.update(cx, |pane, cx| act(pane, window, cx)))
    }

    /// Put the dialog up with `branch` named in it.
    fn dialog(&mut self, branch: &str) {
        let main = self.main.clone();
        self.act(|shell, window, cx| {
            let idx = shell.window.workspace.local_index(&main).unwrap();
            shell.begin_worktree(idx, window, cx);
            shell.worktree_branch.set_value(branch, window, cx);
        });
        self.cx.run_until_parked();
    }

    /// Why the dialog last made nothing, once it has said so.
    pub(super) fn refused(&mut self) -> String {
        let shell = self.shell.clone();
        let mut said = None;
        until(self.cx, |cx| {
            said = cx.update(|_, cx| shell.read(cx).split.form()?.error.clone());
            said.is_some()
        });
        self.cx.run_until_parked();
        said.unwrap()
    }

    /// Name `branch` for a new worktree on the page.
    fn on_page(&mut self, branch: &str) {
        self.page(|pane, window, cx| {
            pane.set_page_start(StartIn::NewWorktree, None, window, cx);
            pane.type_branch(branch, window, cx);
            pane.type_in_composer("go", window, cx);
        });
        self.cx.run_until_parked();
    }

    /// Why the page last started nothing, once it has said so.
    fn page_refused(&mut self) -> String {
        let (pane, root) = (self.pane.clone(), self.main.clone());
        let mut said = None;
        until(self.cx, |cx| {
            said = cx.update(|_, cx| pane.read(cx).page_failure(&root));
            said.is_some()
        });
        self.cx.run_until_parked();
        said.unwrap()
    }

    pub(super) fn worktrees(&mut self) -> Vec<Worktree> {
        let id = self.id.clone();
        self.cx.update(|_, cx| {
            let projects = &Shared::global(cx).projects;
            projects.get(&id).unwrap().worktrees.clone()
        })
    }

    /// The worktree that was made.
    fn cut(&mut self) -> Worktree {
        for _ in 0..500 {
            self.cx.run_until_parked();
            if let Some(cut) = self.worktrees().pop() {
                return cut;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("none was made");
    }

    /// Let what was called off land.
    pub(super) fn settle(&mut self) {
        for _ in 0..30 {
            self.cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub(super) fn away(&self) {
        std::fs::remove_dir_all(self.dir.join("origin.git")).unwrap();
    }

    /// Wait for `part`, which stands beside what a wait says, letting nothing that runs off the UI thread land.
    fn drawn_once_due(&mut self, part: &'static str) {
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(20));
            self.cx.update(|window, _| window.refresh());
            if self.cx.debug_bounds(part).is_some() {
                return;
            }
        }
        panic!("{part} never showed");
    }

    /// Press the button drawn as `part`, letting nothing that runs off the UI
    /// thread land first.
    fn press_at_once(&mut self, part: &'static str) {
        let position = strain::bounds(self.cx, part).center();
        self.cx.update(|window, cx| {
            let press = gpui::MouseDownEvent {
                button: gpui::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            };
            window.dispatch_event(gpui::PlatformInput::MouseDown(press), cx);
            let release = gpui::MouseUpEvent {
                button: gpui::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
            };
            window.dispatch_event(gpui::PlatformInput::MouseUp(release), cx);
        });
    }

    pub(super) fn press(&mut self, part: &'static str) {
        let at = strain::bounds(self.cx, part).center();
        self.cx.simulate_click(at, gpui::Modifiers::default());
        self.cx.run_until_parked();
    }
}

impl Drop for Up<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[gpui::test]
fn the_dialog_cuts_from_the_base_and_not_from_the_branch_checked_out(cx: &mut TestAppContext) {
    let mut up = Up::new("split-base", 916_001, true, cx);
    up.dialog("feat/y");
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    let cut = up.cut();
    assert_eq!(cut.from.as_deref(), Some("origin/main"));
    assert!(cut.start.is_some());
    assert_eq!(log(&cut.path), "one");
}

#[gpui::test]
fn the_page_cuts_from_the_base_or_from_what_is_picked(cx: &mut TestAppContext) {
    let mut up = Up::new("split-page", 916_002, true, cx);
    up.on_page("feat/y");
    up.page(|pane, window, cx| pane.press_send(window, cx));
    let cut = up.cut();
    assert_eq!(cut.from.as_deref(), Some("origin/main"));
    assert_eq!(log(&cut.path), "one");
}

#[gpui::test]
fn the_page_cuts_from_the_branch_checked_out_only_when_picked(cx: &mut TestAppContext) {
    let mut up = Up::new("split-current", 916_003, true, cx);
    up.on_page("feat/y");
    up.page(|pane, window, cx| {
        pane.set_page_base(StartFrom::Current, window, cx);
        pane.press_send(window, cx)
    });
    let cut = up.cut();
    assert_eq!(cut.from.as_deref(), Some("feat/x"));
    assert_eq!(log(&cut.path), "mine\none");
}

/// Its button is drawn, and pressed as a person would.
#[gpui::test]
fn the_dialog_opens_a_branch_there_already_only_as_it_stands(cx: &mut TestAppContext) {
    let mut up = Up::new("split-exists", 916_004, true, cx);
    rig::git(&up.main, &["branch", "old"]);
    up.dialog("old");
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    assert_eq!(up.refused(), "old exists already");
    assert!(up.worktrees().is_empty());
    // Another name is another question.
    up.act(|shell, window, cx| shell.worktree_branch.set_value("new", window, cx));
    up.cx.run_until_parked();
    up.act(|shell, _, _| assert!(shell.split.form().unwrap().way.is_none()));
    up.act(|shell, window, cx| shell.worktree_branch.set_value("old", window, cx));
    up.cx.run_until_parked();
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    up.refused();
    up.press("way-on");
    let cut = up.cut();
    assert_eq!((cut.branch.as_str(), cut.from), ("old", None));
    assert_eq!(log(&cut.path), "mine\none");
}

#[gpui::test]
fn the_page_opens_a_branch_there_already_only_as_it_stands(cx: &mut TestAppContext) {
    let mut up = Up::new("split-page-exists", 916_005, true, cx);
    rig::git(&up.main, &["branch", "old"]);
    up.on_page("old");
    up.page(|pane, window, cx| pane.press_send(window, cx));
    assert_eq!(up.page_refused(), "old exists already");
    let root = up.main.clone();
    up.page(|pane, window, cx| pane.type_branch("new", window, cx));
    up.cx.run_until_parked();
    assert_eq!(up.page(|pane, _, _| pane.page_failure(&root)), None);
    up.page(|pane, window, cx| pane.type_branch("old", window, cx));
    up.cx.run_until_parked();
    up.page(|pane, window, cx| pane.press_send(window, cx));
    up.page_refused();
    up.press("page-way-on");
    let cut = up.cut();
    assert_eq!((cut.branch.as_str(), cut.from), ("old", None));
    assert_eq!(log(&cut.path), "mine\none");
}

#[gpui::test]
fn a_base_out_of_reach_starts_only_from_the_copy_the_person_takes(cx: &mut TestAppContext) {
    let mut up = Up::new("split-away", 916_006, true, cx);
    up.away();
    up.dialog("feat/y");
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    let said = up.refused();
    assert!(
        said.starts_with("origin/main could not be fetched"),
        "{said}"
    );
    assert!(up.worktrees().is_empty());
    up.press("way-on");
    let cut = up.cut();
    assert_eq!(cut.from.as_deref(), Some("origin/main"));
    assert_eq!(log(&cut.path), "one");
}

#[gpui::test]
fn the_page_offers_the_last_copy_and_keeps_what_was_written(cx: &mut TestAppContext) {
    let mut up = Up::new("split-page-away", 916_007, true, cx);
    up.away();
    up.on_page("feat/y");
    up.page(|pane, window, cx| pane.press_send(window, cx));
    let said = up.page_refused();
    assert!(
        said.starts_with("origin/main could not be fetched"),
        "{said}"
    );
    assert_eq!(up.page(|pane, _, cx| pane.composer_text(cx)), "go");
    assert!(up.worktrees().is_empty());
    let shell = up.shell.clone();
    rig::zoom_pane(&shell, strain::TO_150, up.cx);
    for width in [strain::WIDE, strain::NARROWEST] {
        strain::width(up.cx, width);
        let column = strain::bounds(up.cx, "project-page-column");
        for part in ["page-way-on", "base-picker"] {
            strain::assert_inside(strain::bounds(up.cx, part), column, part);
        }
    }
    up.page(|pane, _, cx| pane.take_page_way(cx));
    assert_eq!(log(&up.cut().path), "one");
}

#[gpui::test]
fn cancel_calls_the_dialogs_fetch_off_and_then_closes_it(cx: &mut TestAppContext) {
    let mut up = Up::new("split-cancel", 916_008, true, cx);
    up.dialog("feat/y");
    up.act(|shell, window, cx| {
        shell.commit_worktree(window, cx);
        shell.cancel_worktree(cx);
        let draft = shell.split.form().expect("still up");
        assert!(!draft.press.under_way());
        assert_eq!(shell.worktree_branch.value(cx), "feat/y");
    });
    up.settle();
    assert!(up.worktrees().is_empty());
    up.act(|shell, _, cx| {
        assert_eq!(shell.split.form().unwrap().error, None);
        shell.cancel_worktree(cx);
        assert!(shell.split.form().is_none());
    });
}

#[gpui::test]
fn one_pressed_again_after_a_cancel_is_made_once(cx: &mut TestAppContext) {
    let mut up = Up::new("split-again", 916_009, true, cx);
    up.dialog("feat/y");
    up.act(|shell, window, cx| {
        shell.commit_worktree(window, cx);
        shell.cancel_worktree(cx);
        shell.commit_worktree(window, cx);
    });
    up.cut();
    up.settle();
    assert_eq!(up.worktrees().len(), 1);
    up.act(|shell, _, _| assert!(shell.split.form().is_none(), "and it closes"));
}

/// *Cancel* is drawn beside what the page says while it fetches; pressed,
/// nothing is made and the page takes words again.
#[gpui::test]
fn cancel_calls_the_pages_fetch_off(cx: &mut TestAppContext) {
    let mut up = Up::new("split-page-cancel", 916_010, true, cx);
    let root = up.main.clone();
    up.on_page("feat/y");
    let pane = up.pane.clone();
    // Known by name once the repository was read.
    until(up.cx, |cx| {
        cx.update(|_, cx| pane.read(cx).page_bases_read(&root))
    });
    up.page(|pane, window, cx| pane.press_send(window, cx));
    assert_eq!(
        up.page(|pane, _, _| pane.page_says(&root)).as_deref(),
        Some("Fetching origin/main…")
    );
    let at_once = up.cx.debug_bounds("page-stop-fetch");
    assert!(at_once.is_none(), "a quick fetch says nothing");
    up.drawn_once_due("page-stop-fetch");
    up.press_at_once("page-stop-fetch");
    assert!(!up.page(|pane, _, _| pane.page_locked(&root)), "at once");
    up.cx.update(|window, _| window.refresh());
    assert!(
        up.cx.debug_bounds("page-busy").is_some(),
        "long enough read"
    );
    up.settle();
    assert!(up.worktrees().is_empty());
    assert_eq!(up.page(|pane, _, _| pane.page_failure(&root)), None);
    assert_eq!(up.page(|pane, _, cx| pane.composer_text(cx)), "go");
    // Sent again before the first was over, it is made once.
    up.page(|pane, window, cx| pane.press_send(window, cx));
    up.drawn_once_due("page-stop-fetch");
    up.press_at_once("page-stop-fetch");
    up.page(|pane, window, cx| pane.press_send(window, cx));
    up.cut();
    up.settle();
    assert_eq!(up.worktrees().len(), 1);
}

/// The way on is past what was refused: with the page set to start elsewhere
/// it is gone, or it would start its session there.
#[gpui::test]
fn a_way_on_goes_once_the_page_starts_elsewhere(cx: &mut TestAppContext) {
    let mut up = Up::new("split-elsewhere", 916_013, true, cx);
    rig::git(&up.main, &["branch", "old"]);
    up.on_page("old");
    up.page(|pane, window, cx| pane.press_send(window, cx));
    up.page_refused();
    up.page(|pane, window, cx| pane.set_page_start(StartIn::Project, None, window, cx));
    up.cx.run_until_parked();
    let root = up.main.clone();
    assert_eq!(up.page(|pane, _, _| pane.page_failure(&root)), None);
    assert!(up.cx.debug_bounds("page-way-on").is_none());
}

/// The project removed while its worktree is made: it stands and is
/// recorded, and the project stays out.
#[gpui::test]
fn a_project_removed_while_the_dialog_makes_one_stays_out(cx: &mut TestAppContext) {
    let mut up = Up::new("split-removed", 916_014, true, cx);
    rig::git(&up.main, &["branch", "old"]);
    up.dialog("old");
    let root = up.main.clone();
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    up.refused();
    up.act(|shell, window, cx| {
        // Nothing to fetch, so it is made at once.
        shell.take_worktree_way(window, cx);
        let at = shell.root_index(&root).unwrap();
        shell.remove_root(at, window, cx)
    });
    let cut = up.cut();
    assert_eq!(cut.branch, "old");
    up.settle();
    let main = up.main.clone();
    up.act(|shell, _, _| {
        assert!(!shell.holds_root(&main));
        assert_eq!(shell.window.workspace.local_index(&cut.path), None);
    });
}

#[gpui::test]
fn with_no_base_both_ask_for_one_and_take_a_pick(cx: &mut TestAppContext) {
    let mut up = Up::new("split-none", 916_011, false, cx);
    up.dialog("feat/y");
    up.act(|shell, window, cx| shell.commit_worktree(window, cx));
    let said = up.refused();
    assert!(said.starts_with("No base branch"), "{said}");
    up.act(|shell, _, cx| shell.cancel_worktree(cx));
    up.on_page("feat/y");
    up.page(|pane, window, cx| pane.press_send(window, cx));
    let said = up.page_refused();
    assert!(said.starts_with("No base branch"), "{said}");
    let main = StartFrom::Branch(Base {
        remote: None,
        branch: "main".into(),
    });
    up.page(|pane, window, cx| {
        pane.set_page_base(main, window, cx);
        pane.press_send(window, cx)
    });
    assert_eq!(up.cut().from.as_deref(), Some("main"));
}

#[gpui::test]
fn a_long_base_stays_inside_the_dialog(cx: &mut TestAppContext) {
    let mut up = Up::new("split-long", 916_012, true, cx);
    up.dialog("feat/y");
    for branch in [strain::SHORT.to_string(), strain::unbroken()] {
        let picked = StartFrom::Branch(Base {
            remote: Some("origin".into()),
            branch,
        });
        up.act(|shell, _, cx| shell.pick_worktree_base(picked, cx));
        for width in [px(720.), px(1400.)] {
            strain::width(up.cx, width);
            let picker = strain::bounds(up.cx, "base-picker");
            let field = strain::bounds(up.cx, "base-field");
            strain::assert_inside(picker, field, "the picker in its field");
            assert!(field.right() <= width, "the field in the window");
        }
    }
}
