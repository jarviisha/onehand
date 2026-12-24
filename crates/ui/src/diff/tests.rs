use super::{DiffRow, WRAPPED_MOST, diff_rows, line_counts, side, wrapped};
use gpui::TestAppContext;

/// Files drawn one after another spend one budget, a line each, a skipped
/// run too; nothing is drawn past it.
#[gpui::test]
fn files_share_one_budget_of_lines(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| {
        let file = [
            DiffRow::Skipped(40),
            DiffRow::Removed("old".into()),
            DiffRow::Added("new".into()),
        ];
        let mut budget = 5;
        assert_eq!(diff_rows(&file, &mut budget, false, cx).len(), 3);
        assert_eq!(budget, 2);
        assert_eq!(diff_rows(&file, &mut budget, false, cx).len(), 2);
        assert_eq!(budget, 0);
        assert!(diff_rows(&file, &mut budget, false, cx).is_empty());
    });
}

/// A file written on one line is cut where it wraps, at a character and not
/// inside one.
#[test]
fn a_line_that_wraps_is_cut_at_its_most() {
    assert_eq!(wrapped("short"), "short");
    let most = "ệ".repeat(WRAPPED_MOST);
    assert_eq!(wrapped(&most), most);
    assert_eq!(wrapped(&format!("{most}x")), format!("{most}…"));
}

/// A change of no lines draws no counts, and a side of none is not said.
#[gpui::test]
fn no_counts_where_no_line_changed(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| {
        assert!(line_counts(0, 0, cx).is_none());
        assert!(line_counts(0, 3, cx).is_some());
    });
    assert_eq!(side("−", 0), None);
    assert_eq!(side("−", 3).as_deref(), Some("−3"));
}
