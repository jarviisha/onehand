use super::Scenes;
use crate::frame::{Part, View};
use crate::tests::shown;
use gpui::{Modifiers, TestAppContext};

/// A folder hides what is in it while it is shut, and shows it again open.
#[test]
fn a_shut_folder_hides_its_files() {
    let mut scenes = Scenes::default();
    assert!(scenes.shows(1), "src starts open");
    scenes.press_entry(0);
    assert!(
        !scenes.shows(1) && scenes.shows(3),
        "src shut hides main.rs only"
    );
    scenes.press_entry(4);
    assert_eq!(
        scenes.file,
        Some(1),
        "a hidden file is not picked by a press"
    );
    scenes.press_entry(5);
    assert_eq!(scenes.file, Some(5));
}

/// No issue is read until one is picked.
#[test]
fn no_issue_is_read_until_one_is_picked() {
    let mut scenes = Scenes::default();
    assert_eq!(scenes.issue, None);
    scenes.pick_issue(2);
    assert_eq!(scenes.issue, Some(2));
}

/// A press in the drawn scene reaches its scene: a run opens onto its step visits,
/// a folder onto its files, and a picked issue moves the detail.
#[gpui::test]
fn a_press_changes_its_scene(cx: &mut TestAppContext) {
    let (storybook, cx) = shown(View::Rows, Part::NamedRow, 1600., 8000., cx);
    assert!(cx.debug_bounds("scene-run-1-visits").is_none());
    click(cx, "scene-run-1");
    assert!(
        cx.debug_bounds("scene-run-1-visits").is_some(),
        "run 2 did not open"
    );
    assert!(cx.debug_bounds("scene-entry-4").is_none());
    click(cx, "scene-entry-3");
    assert!(
        cx.debug_bounds("scene-entry-4").is_some(),
        "docs did not open"
    );
    click(cx, "scene-issue-2");
    let picked = storybook.update(cx, |storybook, _| storybook.scenes_mut().issue);
    assert_eq!(picked, Some(2));
}

/// A click at the middle of what is marked `at`, and the frame after it.
fn click(cx: &mut gpui::VisualTestContext, at: &'static str) {
    let bounds = cx
        .debug_bounds(at)
        .unwrap_or_else(|| panic!("no {at} drawn"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}
