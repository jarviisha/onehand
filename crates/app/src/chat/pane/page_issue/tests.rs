//! An issue on a project's page: what it leaves alone, what it suggests, and
//! how its chip stands under strain.

use super::*;
use crate::holds::tests::project;
use crate::shell::Shell;
use crate::shell::rig::strain::{NARROWEST, TO_150, WIDE, assert_inside, bounds, long, unbroken};
use crate::shell::rig::strain::{same, width};
use crate::shell::rig::{folder, nowhere, pane, shell, zoom_pane};
use gpui::{Entity, TestAppContext, VisualTestContext};
use onehand_core::chat::ConvMeta;

fn issue(number: u64, title: &str) -> LocalIssue {
    let issue = serde_json::json!({"number": number, "title": title, "open_as": "ready"});
    serde_json::from_value(issue).unwrap()
}

/// A past conversation of the project at `root`.
fn conversation(root: &Path) -> ConvMeta {
    ConvMeta {
        dir: root.join("kept"),
        session_id: "s1".into(),
        current_id: "s1".into(),
        root: root.to_path_buf(),
        agent: "nowhere".into(),
        updated: 0,
        title: "Parser work".into(),
        item_count: 3,
        continued: None,
    }
}

/// The page of project `mint` on screen, whose file holds issue 4, *Ship it*.
fn page(
    mint: u64,
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    Entity<ChatPane>,
    PathBuf,
    &mut VisualTestContext,
) {
    let dir = folder(&format!("page-issue-{mint}"));
    let (handle, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    let (_, root, _) = project(mint, &dir, None, handle, &shell, cx);
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    let idx = cx.update(|_, cx| {
        let shell = shell.read(cx);
        shell.workspace_window().workspace.local_index(&root)
    });
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.show_project_page(idx.unwrap(), window, cx)
        })
    });
    cx.run_until_parked();
    let pane = pane(&shell, cx);
    (shell, pane, root, cx)
}

fn with(
    pane: &Entity<ChatPane>,
    cx: &mut VisualTestContext,
    act: impl FnOnce(&mut ChatPane, &mut Window, &mut Context<ChatPane>),
) {
    cx.update(|window, cx| pane.update(cx, |pane, cx| act(pane, window, cx)));
    cx.run_until_parked();
}

fn branch(pane: &Entity<ChatPane>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| pane.read(cx).page_branch.value(cx).to_string())
}

fn works(pane: &Entity<ChatPane>, root: &Path, cx: &mut VisualTestContext) -> Option<u64> {
    cx.update(|_, cx| pane.read(cx).page_works(root, cx))
}

#[gpui::test]
fn an_issue_leaves_what_is_written_alone(cx: &mut TestAppContext) {
    let (_, pane, root, cx) = page(918_040, cx);
    let staged = root.join("a.txt");
    std::fs::write(&staged, "x").unwrap();
    with(&pane, cx, |pane, window, cx| {
        pane.type_in_composer("mine", window, cx);
        pane.stage_on_page(staged, cx);
        pane.type_branch("feat/mine", window, cx);
        pane.work_on_page(issue(4, "Ship it"), None, window, cx);
    });
    let kept = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let pane = pane.read(cx);
            let staged = pane.composer.read(cx).attachments.len();
            (pane.composer_text(cx), staged)
        })
    };
    assert_eq!(works(&pane, &root, cx), Some(4));
    assert_eq!(kept(cx), ("mine".to_string(), 1));
    assert_eq!(branch(&pane, cx), "feat/mine");
    with(&pane, cx, |pane, window, cx| {
        pane.drop_page_issue(&root, window, cx)
    });
    assert_eq!(works(&pane, &root, cx), None);
    assert_eq!(kept(cx), ("mine".to_string(), 1));
    assert_eq!(branch(&pane, cx), "feat/mine");
}

#[gpui::test]
fn a_page_starts_from_an_issue_or_a_conversation(cx: &mut TestAppContext) {
    let (_, pane, root, cx) = page(918_041, cx);
    let meta = conversation(&root);
    with(&pane, cx, |pane, window, cx| {
        pane.work_on_page(issue(4, "Ship it"), None, window, cx);
        pane.press_continue(&meta, window, cx);
    });
    assert_eq!(works(&pane, &root, cx), None);
    assert_eq!(branch(&pane, cx), "", "its suggestion went with it");
    with(&pane, cx, |pane, window, cx| {
        pane.work_on_page(issue(4, "Ship it"), None, window, cx);
    });
    assert_eq!(works(&pane, &root, cx), Some(4));
}

#[gpui::test]
fn the_branch_suggested_follows_the_issue(cx: &mut TestAppContext) {
    let (_, pane, root, cx) = page(918_042, cx);
    with(&pane, cx, |pane, window, cx| {
        pane.work_on_page(issue(4, "Ship it"), None, window, cx);
    });
    assert_eq!(branch(&pane, cx), "issue/ship-it");
    with(&pane, cx, |pane, window, cx| {
        pane.work_on_page(issue(9, "Other work"), None, window, cx);
    });
    assert_eq!(branch(&pane, cx), "issue/other-work");
    with(&pane, cx, |pane, window, cx| {
        pane.drop_page_issue(&root, window, cx)
    });
    assert_eq!(branch(&pane, cx), "");
}

/// The line under the strip and the prompt both follow where it starts, and
/// a worktree cut for the issue stays its own.
#[gpui::test]
fn the_rules_follow_where_it_starts(cx: &mut TestAppContext) {
    let (_, pane, root, cx) = page(918_043, cx);
    with(&pane, cx, |pane, window, cx| {
        pane.work_on_page(issue(4, "Ship it"), None, window, cx);
        pane.type_in_composer("carefully", window, cx);
    });
    let (cut, other) = (root.join("cut"), root.join("other"));
    let at = cut.clone();
    with(&pane, cx, |pane, _, cx| pane.page_starts_in(&root, at, cx));
    let line = |start: StartIn, cx: &mut VisualTestContext| {
        with(&pane, cx, |pane, window, cx| {
            pane.set_page_start(start.clone(), None, window, cx)
        });
        cx.update(|_, cx| {
            let pane = pane.read(cx);
            let place = pane
                .page_issue(&root, cx)
                .unwrap()
                .place(&start, |_| "feat".into());
            let prompt = pane.page_prompt(&root, cx).unwrap();
            assert!(prompt.ends_with("carefully"));
            assert_eq!(
                prompt.contains("Commit your work on this branch"),
                place == Place::Cut
            );
            place
        })
    };
    assert_eq!(line(StartIn::Project, cx), Place::Folder);
    assert_eq!(line(StartIn::NewWorktree, cx), Place::Cut);
    assert_eq!(line(StartIn::Folder(cut), cx), Place::Cut);
    let feat = Place::Worktree {
        branch: "feat".into(),
    };
    assert_eq!(line(StartIn::Folder(other), cx), feat);
}

/// A page sending takes no other issue, and keeps the one it has.
#[gpui::test]
fn a_page_sending_keeps_its_issue(cx: &mut TestAppContext) {
    let (_, pane, root, cx) = page(918_044, cx);
    with(&pane, cx, |pane, window, cx| {
        pane.work_on_page(issue(4, "Ship it"), None, window, cx);
        pane.page_busy(&root, Some("Starting…".into()), false, cx);
        pane.work_on_page(issue(9, "Other"), None, window, cx);
        pane.press_continue(&conversation(&root), window, cx);
        pane.set_page_start(StartIn::NewWorktree, None, window, cx);
    });
    assert_eq!(works(&pane, &root, cx), Some(4));
    let start = cx.update(|_, cx| pane.read(cx).page_start_of(&root));
    assert_eq!(start, StartIn::Project, "what was sent is what stands");
}

/// The field asks for an issue's instructions on its page alone.
#[gpui::test]
fn the_field_asks_for_instructions_on_the_issues_page_alone(cx: &mut TestAppContext) {
    let (_, pane, _, cx) = page(918_047, cx);
    let asks = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| pane.read(cx).composer.read(cx).state.placeholder(cx))
    };
    with(&pane, cx, |pane, window, cx| {
        pane.work_on_page(issue(4, "Ship it"), None, window, cx);
    });
    assert_eq!(asks(cx), "Add instructions, or send as it is");
    // Set aside, as leaving the page for a session does.
    with(&pane, cx, |pane, window, cx| {
        let composer = pane.composer.clone();
        composer.update(cx, |composer, cx| composer.take_draft(window, cx));
    });
    assert_eq!(asks(cx), "Ask the agent…");
}

#[gpui::test]
fn the_chips_words_show_the_issue_and_keep_the_page(cx: &mut TestAppContext) {
    let (shell, pane, root, cx) = page(918_045, cx);
    with(&pane, cx, |pane, window, cx| {
        pane.work_on_page(issue(4, "Ship it"), None, window, cx);
    });
    let at = bounds(cx, "page-issue-words").center();
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(crate::shell::rig::issues_shown(&shell, cx));
    let page = cx.update(|_, cx| pane.read(cx).page_root());
    assert_eq!(page, Some(root));
}

/// However long the title, its acts keep their place and the chip its line.
#[gpui::test]
fn the_chip_holds_its_line(cx: &mut TestAppContext) {
    let (shell, pane, _, cx) = page(918_046, cx);
    for steps in [0, TO_150] {
        zoom_pane(&shell, steps, cx);
        let mut tall = None;
        // Not one the file holds, whose title would stand in for these.
        for title in ["Short".to_string(), long(), unbroken()] {
            with(&pane, cx, |pane, window, cx| {
                pane.work_on_page(issue(77, &title), None, window, cx);
            });
            for size in [NARROWEST, WIDE] {
                width(cx, size);
                let column = bounds(cx, "project-page-column");
                let chip = bounds(cx, "page-issue");
                assert_inside(chip, column, "the chip");
                let height = *tall.get_or_insert(chip.size.height);
                assert!(same(chip.size.height, height), "it wraps: {chip:?}");
                let (words, prompt) = (
                    bounds(cx, "page-issue-words"),
                    bounds(cx, "page-issue-prompt"),
                );
                for part in [words, prompt, bounds(cx, "page-issue-drop")] {
                    assert_inside(part, chip, "a part of the chip");
                }
                assert!(words.right() <= prompt.left(), "the words run under");
                assert_inside(bounds(cx, "page-place"), column, "the line");
            }
        }
    }
}
