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

/// The tab's filter bar over its list, in a box `width` rems wide.
struct Listed {
    view: gpui::Entity<super::IssuesView>,
    root: std::path::PathBuf,
    width: f32,
}

impl gpui::Render for Listed {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{ParentElement as _, Styled as _};
        let (root, width) = (self.root.clone(), gpui::rems(self.width));
        let (bar, list) = self.view.update(cx, |view, cx| {
            view.width.set(width);
            let issues = view.issues_of(&root, cx).unwrap().clone();
            let bar = view.search_bar(&issues, window, cx);
            (bar, view.list(&issues, window, cx))
        });
        gpui::div()
            .w(width)
            .child(bar)
            .child(gpui::div().h(gpui::rems(30.)).child(list))
    }
}

/// *New issue* and *Queue several* share one line, on the row insets; the
/// filter bar's pickers never meet, and its last press stays inside the
/// narrowest dock with every filter set.
#[gpui::test]
fn the_tabs_controls_keep_to_their_edges(cx: &mut TestAppContext) {
    use super::super::list::Showing;
    use onehand_core::task::work::WorkFilter;
    const LABELLED: &str = r#"{"next": 3, "issues": [
        {"number": 1, "title": "one", "labels": ["a label with a long name"]},
        {"number": 2, "title": "two"}]}"#;
    cx.update(onehand_ui::init);
    let rig = rig_on(
        "choose-edges",
        LABELLED,
        ByNumber::new(),
        board_of(&[]),
        &[],
        cx,
    );
    // Each pick over the open issues, then one kept over the closed.
    let picks = std::iter::once(None).chain(WorkFilter::ALL.map(Some));
    let shown = picks.map(|picked| (picked, Showing::Open));
    for (picked, showing) in shown.chain([(Some(WorkFilter::WaitingToStart), Showing::Closed)]) {
        rig.view.update(cx, |view, _| {
            view.showing = showing;
            view.work_filter = picked;
            view.label = picked.map(|_| "a label with a long name".into());
        });
        let mut whole = None;
        for width in [60., 36., 30., 28., 24., 18., 16.5] {
            let (view, root) = (rig.view.clone(), rig.project.clone());
            let (_, cx) = cx.add_window_view(move |_, _| Listed { view, root, width });
            cx.run_until_parked();
            let mut at = |name| cx.debug_bounds(name).expect(name);
            let start = gpui::px(16.);
            let end = gpui::px((width - 1.) * 16.);
            let (queue, new) = (at("issues-queue-several"), at("issues-new"));
            assert_eq!(new.left(), start, "{picked:?} at {width}");
            assert_eq!(queue.right(), end, "{picked:?} at {width}");
            assert_eq!(queue.center().y, new.center().y, "{picked:?} at {width}");
            assert!(new.right() < queue.left(), "{picked:?} at {width}");
            // At rest the first row stands clear of the fade under the head.
            let (fade, rows) = (at("issues-top-fade"), at("issues-rows"));
            assert!(fade.top() >= new.bottom(), "{picked:?} at {width}");
            assert_eq!(fade.bottom(), rows.top(), "{picked:?} at {width}");
            let (half, state) = (at("issues-half"), at("issues-work"));
            let trigger = at("issues-work-trigger");
            let label = at("issues-label");
            // Whole where there is room, the label giving way first.
            if width >= 28. {
                let whole = *whole.get_or_insert(state.size.width);
                assert_eq!(state.size.width, whole, "{picked:?} at {width}");
            }
            let half_trigger = at("issues-half-trigger");
            assert!(
                half_trigger.right() <= half.right(),
                "{picked:?} at {width}"
            );
            assert!(half.right() < state.left(), "{picked:?} at {width}");
            assert!(trigger.right() <= state.right(), "{picked:?} at {width}");
            assert!(state.right() < label.left(), "{picked:?} at {width}");
            assert_eq!(half.center().y, state.center().y, "{picked:?} at {width}");
            if picked.is_some() {
                let clear = at("issues-clear");
                assert!(label.right() < clear.left(), "{picked:?} at {width}");
                assert_eq!(clear.right(), end, "{picked:?} at {width}");
            }
        }
    }
}

/// A filter picked behind an issue shown alone brings the list back; behind
/// a form it leaves the form in front, since the list has no way back to it.
#[gpui::test]
fn a_filter_brings_the_list_back_but_never_over_a_form(cx: &mut TestAppContext) {
    cx.update(onehand_ui::init);
    let rig = rig_on("choose-form", TWO_OPEN, ByNumber::new(), None, &[], cx);
    rig.view.update(cx, |view, cx| {
        view.detail = true;
        view.show_half(super::super::list::Showing::Closed, cx);
        assert!(!view.detail);
    });
    let window = cx.add_empty_window();
    window.update(|window, app| {
        rig.view.update(app, |view, cx| {
            view.open_form(None, window, cx);
        })
    });
    window.run_until_parked();
    rig.view.update(window, |view, _| {
        assert!(view.state_mut().is_some_and(|state| state.form.is_some()));
        view.detail = true;
        view.show_list();
        assert!(view.detail);
    });
}

/// *Clear filters* takes the list back to the open issues with the rest.
#[gpui::test]
fn clearing_the_filters_shows_the_open_issues_again(cx: &mut TestAppContext) {
    use super::super::list::Showing;
    cx.update(onehand_ui::init);
    let rig = rig_on("choose-clear", TWO_OPEN, ByNumber::new(), None, &[], cx);
    let window = cx.add_empty_window();
    window.update(|window, app| {
        rig.view.update(app, |view, cx| {
            view.show_half(Showing::Closed, cx);
            view.clear_tab_filters(window, cx);
            assert_eq!(view.showing, Showing::Open);
        })
    });
}

/// *Closed* alone is a filter to clear.
#[gpui::test]
fn the_closed_issues_alone_offer_clear_filters(cx: &mut TestAppContext) {
    use super::super::list::Showing;
    cx.update(onehand_ui::init);
    let rig = rig_on("choose-half", TWO_OPEN, ByNumber::new(), None, &[], cx);
    for (half, offered) in [(Showing::Open, false), (Showing::Closed, true)] {
        rig.view.update(cx, |view, cx| view.show_half(half, cx));
        let (view, root) = (rig.view.clone(), rig.project.clone());
        let (_, cx) = cx.add_window_view(move |_, _| Listed {
            view,
            root,
            width: 30.,
        });
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("issues-clear").is_some(), offered);
    }
}
