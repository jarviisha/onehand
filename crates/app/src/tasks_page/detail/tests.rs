//! A task's detail reads its pull request off the UI thread, and after a
//! read that failed, its way out offers to read it again, which asks the
//! forge again.

use super::seen;
use crate::tasks_page::TasksPage;
use gpui::TestAppContext;
use onehand_core::connector::Connector;
use onehand_core::connector::fake::Fake;
use onehand_core::issues::work::fixture;
use onehand_core::task::work::{Act, Work, way_out};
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
    cx.update(gpui_component::init);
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
                    .is_some_and(|d| matches!(d.pr, Some(Err(_))))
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
        way_out(&Work::of(&task, None, None), seen(&detail.pr), 0).map(|way| way.acts)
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
