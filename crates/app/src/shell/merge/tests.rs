//! *Merge…* in a real window, on a forge that holds one pull request.

use crate::shell::Shell;
use crate::shell::rig::{folder, nowhere, shell};
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use onehand_core::connector::fake::Fake;
use onehand_core::connector::{Connector, PrState};
use std::path::Path;

const URL: &str = "https://forge.test/o/r/pull/7";

fn rested(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    super::super::drafts::tests::until(cx, |cx| {
        cx.update(|_, cx| {
            (shell.read(cx).merge_form()).is_none_or(|form| !form.reading() && !form.merging())
        })
    });
    cx.run_until_parked();
}

/// It shows what it is to merge and holds at the narrowest, Enter leaves it
/// be, and its button merges, says so and puts it away.
#[gpui::test]
fn what_the_form_shows_is_merged_by_its_button(cx: &mut TestAppContext) {
    static FORGE: Fake = Fake {
        pulls: &[(
            "fix/a-branch-named-longer-than-most-are",
            PrState::Open,
            URL,
        )],
        ..Fake::SERVING
    };
    static FORGES: [&dyn Connector; 1] = [&FORGE];
    let dir = folder("merge-form");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), vec![nowhere()]);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.merge_forges = &FORGES;
            shell.begin_merge(Path::new("/tmp"), URL, window, cx);
        })
    });
    rested(&shell, cx);
    for wide in [420., 1400.] {
        cx.simulate_resize(size(px(wide), px(700.)));
        cx.run_until_parked();
        let facts = cx.debug_bounds("merge-facts").expect("what it is");
        assert!(
            facts.left() >= px(0.) && facts.right() <= px(wide),
            "{facts:?}"
        );
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.update(|_, cx| shell.read(cx).merge_form().is_some()));
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.press_merge(window, cx)));
    rested(&shell, cx);
    // The fake takes it and still lists it open, which is queued.
    assert!(cx.update(|_, cx| shell.read(cx).merge_form().is_none()));
    let _ = std::fs::remove_dir_all(dir);
}
