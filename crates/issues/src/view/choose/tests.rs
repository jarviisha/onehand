//! Choosing several issues to queue: only what may be queued is chosen, each
//! row says why it may not be, and *Queue* tells the shell every issue
//! chosen among those shown, in their order, as it reads, then stops
//! choosing.

use super::super::work::tests::{FIRST_CLOSED, TWO_OPEN, board_of, rig_on};
use crate::IssuesEvent;
use gpui::TestAppContext;
use onehand_core::issues::work::ByNumber;

#[gpui::test]
fn only_an_issue_that_can_be_queued_is_chosen(cx: &mut TestAppContext) {
    let rig = rig_on(
        "choose-only",
        FIRST_CLOSED,
        ByNumber::new(),
        board_of(&[]),
        &[],
        cx,
    );
    let root = rig.project.clone();
    rig.view.update(cx, |view, cx| {
        view.start_choosing(cx);
        view.choose(root.clone(), 1, cx);
        view.choose(root.clone(), 2, cx);
        let chosen: Vec<u64> = view.chosen.iter().flatten().map(|(_, n)| *n).collect();
        assert_eq!(chosen, [2], "the closed one is not");
        let one = view.issues_of(&root, cx).unwrap().get(1).unwrap().clone();
        assert_eq!(
            view.choice_of(&root, &one, cx),
            Some((false, Err("It is closed".into())))
        );
        // Chosen again, it is let go.
        view.choose(root.clone(), 2, cx);
        assert_eq!(view.chosen.as_ref().map(|c| c.len()), Some(0));
    });
}

#[gpui::test]
fn without_a_board_nothing_is_chosen(cx: &mut TestAppContext) {
    let rig = rig_on("choose-no-board", TWO_OPEN, ByNumber::new(), None, &[], cx);
    let root = rig.project.clone();
    rig.view.update(cx, |view, cx| {
        view.start_choosing(cx);
        view.choose_all(&[(root.clone(), 1), (root.clone(), 2)], cx);
        assert_eq!(view.chosen.as_ref().map(|c| c.len()), Some(0));
        let one = view.issues_of(&root, cx).unwrap().get(1).unwrap().clone();
        assert_eq!(
            view.choosable(&root, &one, cx),
            Err("Its project has no board".into())
        );
    });
}

#[gpui::test]
fn queue_tells_each_shown_issue_chosen_in_its_order_and_stops(cx: &mut TestAppContext) {
    let rig = rig_on(
        "choose-queue",
        TWO_OPEN,
        ByNumber::new(),
        board_of(&[]),
        &[],
        cx,
    );
    let root = rig.project.clone();
    let shown = [(root.clone(), 1), (root.clone(), 2)];
    rig.view.update(cx, |view, cx| {
        view.start_choosing(cx);
        view.choose_all(&shown, cx);
        // One chosen, then filtered out of the list, is not queued.
        assert_eq!(view.chosen_of(&shown[1..]), [(root.clone(), 2)]);
    });
    // Shown the other way round, as a sort puts them.
    let shown = [(root.clone(), 2), (root.clone(), 1)];
    let window = cx.add_empty_window();
    window.update(|window, app| {
        rig.view
            .update(app, |view, cx| view.queue_chosen(&shown, window, cx))
    });
    window.run_until_parked();
    let told = rig.told.borrow();
    let Some(IssuesEvent::QueueAll(items)) = told.last() else {
        panic!("no queue told");
    };
    let said: Vec<(u64, &str)> = (items.iter())
        .map(|(at, n, (title, _))| {
            assert_eq!(*at, root);
            (*n, title.as_str())
        })
        .collect();
    assert_eq!(said, [(2, "two"), (1, "one")]);
    assert!(!rig.view.read_with(window, |view, _| view.choosing()));
}
