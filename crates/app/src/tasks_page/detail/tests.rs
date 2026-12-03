//! A task's detail reads its pull request off the UI thread, and after a
//! read that failed, its way out offers to read it again, which asks the
//! forge again.

use super::seen;
use crate::tasks_page::TasksPage;
use gpui::TestAppContext;
use onehand_core::connector::Connector;
use onehand_core::connector::fake::Fake;
use onehand_core::issues::work::fixture;
use onehand_core::task::work::{Act, PrSeen, Work, way_out};
use std::time::Duration;

/// A forge that cannot be reached, counting how often it was asked for a
/// pull request. This test's own.
static FORGE: Fake = Fake {
    name: "Unreachable",
    read_fails: Some("no network"),
    ..Fake::SERVING
};

fn connectors() -> &'static [&'static dyn Connector] {
    static CONNECTORS: [&dyn Connector; 1] = [&FORGE];
    &CONNECTORS
}

#[gpui::test]
fn a_failed_read_offers_refresh_which_asks_the_forge_again(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(onehand_ui::init);
    let dir = std::env::temp_dir().join(format!("onehand-detail-refresh-{}", std::process::id()));
    let task = fixture::done_task("t-refresh", "b", "Unreachable");
    cx.update(|cx| {
        cx.set_global(crate::state::Shared::for_test());
        cx.set_global(crate::task::Tasks::in_dir(dir.clone()));
        crate::task::keep(task.clone(), cx);
    });
    let (page, cx) = cx.add_window_view(|_, cx| TasksPage::new(cx));
    page.update(cx, |page, cx| {
        page.connectors = connectors();
        page.open_task(Some("t-refresh".into()), cx);
    });
    let asked = |n: usize, cx: &mut gpui::VisualTestContext| {
        for _ in 0..200 {
            cx.run_until_parked();
            let failed = page.read_with(cx, |page, _| {
                page.open
                    .as_ref()
                    .and_then(|d| d.pr.as_ref())
                    .is_some_and(|read| matches!(read.read, Some(Err(_))))
            });
            if failed && FORGE.pull_request_reads() == n {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the forge was never asked {n} times");
    };
    asked(1, cx);
    let acts = page.read_with(cx, |page, _| {
        let detail = page.open.as_ref().unwrap();
        way_out(&Work::of(&task, None, None), seen(detail, &task), 0).map(|way| way.acts)
    });
    assert_eq!(acts, Some(vec![Act::Refresh]));
    assert!(
        page.read_with(cx, |_, cx| crate::tasks_page::shows_way_out(
            "t-refresh",
            cx
        )),
        "a done task that opened a pull request shows its way out"
    );
    page.update(cx, |page, cx| page.refresh_pr(cx));
    asked(2, cx);
    let _ = std::fs::remove_dir_all(dir);
}

/// A forge with the pull request of branch `b` open, counting its reads.
/// This test's own.
static KEYED: Fake = Fake {
    name: "Keyed",
    pulls: &[(
        "b",
        onehand_core::connector::PrState::Open,
        "https://forge/pr/1",
    )],
    ..Fake::SERVING
};

fn keyed() -> &'static [&'static dyn Connector] {
    static CONNECTORS: [&dyn Connector; 1] = [&KEYED];
    &CONNECTORS
}

#[gpui::test]
fn a_new_run_reads_again_and_never_shows_the_old_runs_pull_request(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(onehand_ui::init);
    let dir = std::env::temp_dir().join(format!("onehand-detail-keyed-{}", std::process::id()));
    let task = fixture::done_task("t-keyed", "b", "Keyed");
    cx.update(|cx| {
        cx.set_global(crate::state::Shared::for_test());
        cx.set_global(crate::task::Tasks::in_dir(dir.clone()));
        crate::task::keep(task.clone(), cx);
    });
    let (page, cx) = cx.add_window_view(|_, cx| TasksPage::new(cx));
    page.update(cx, |page, cx| {
        page.connectors = keyed();
        page.open_task(Some("t-keyed".into()), cx);
    });
    // What the detail would draw of the task as it stands now.
    let shows_pr = |cx: &mut gpui::VisualTestContext| {
        page.read_with(cx, |page, cx| {
            let task = crate::task::task("t-keyed", cx).unwrap();
            matches!(
                seen(page.open.as_ref().unwrap(), &task),
                PrSeen::Read(Some(_))
            )
        })
    };
    let wait = |what: &str,
                done: &dyn Fn(&mut gpui::VisualTestContext) -> bool,
                cx: &mut gpui::VisualTestContext| {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        loop {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            if done(cx) {
                return;
            }
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait("the first read never landed", &|cx| shows_pr(cx), cx);
    assert_eq!(KEYED.pull_request_reads(), 1);
    let window = cx.update(|window, _| window.window_handle());
    cx.update(|_, cx| crate::task::retry_quietly("t-keyed", "r2", window, cx));
    assert!(
        !shows_pr(cx),
        "the old run's pull request is shown for the new run"
    );
    wait(
        "the new run was never read",
        &|_| KEYED.pull_request_reads() == 2,
        cx,
    );
    wait("the new run's read never landed", &|cx| shows_pr(cx), cx);
    let _ = std::fs::remove_dir_all(dir);
}

/// Escape out of a task's detail, wherever in it the keyboard was, leaves
/// the keyboard on the Tasks page, not wherever the window sends a focus it
/// lost when the row holding it leaves the frame.
#[gpui::test]
fn closing_the_detail_keeps_the_keyboard_on_the_page(cx: &mut TestAppContext) {
    cx.update(onehand_ui::init);
    let (page, cx) = cx.add_window_view(|_, cx| TasksPage::new(cx));
    page.update(cx, |page, cx| page.open_task(Some("t-anything".into()), cx));
    // The keyboard on a row of the detail.
    let row = page.update(cx, |page, cx| {
        page.open.as_ref().unwrap().fold_focus("task-earlier-r", cx)
    });
    cx.update(|window, cx| row.focus(window, cx));
    page.update_in(cx, |page, window, cx| page.close_detail(window, cx));
    cx.run_until_parked();
    let on_page = page.read_with(cx, |page, _| page.focus.clone());
    assert!(cx.update(|window, _| on_page.is_focused(window)));
    assert!(page.read_with(cx, |page, _| page.open.is_none()));
}

/// A detail's fold rows (its runs, visits and files) keep their focus with
/// the detail and let it go with it, so the page's map of task rows does not
/// grow with every visit and file ever opened.
#[gpui::test]
fn a_details_row_focus_goes_with_the_detail(cx: &mut TestAppContext) {
    cx.update(onehand_ui::init);
    let (page, cx) = cx.add_window_view(|_, cx| TasksPage::new(cx));
    page.update(cx, |page, cx| {
        page.open_task(Some("t-anything".into()), cx);
        let detail = page.open.as_ref().unwrap();
        let first = detail.fold_focus("task-visit-r-1", cx);
        assert_eq!(
            first,
            detail.fold_focus("task-visit-r-1", cx),
            "one handle per row"
        );
        page.open_task(Some("t-other".into()), cx);
        assert!(page.open.as_ref().unwrap().folds.borrow().is_empty());
        assert!(
            page.rows.borrow().is_empty(),
            "no detail row in the task rows' map"
        );
    });
}
