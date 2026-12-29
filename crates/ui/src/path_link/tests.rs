//! A path's link in a column: as wide as its words, cut at the column's
//! width at any zoom, and pressed.

use super::path_link;
use crate::Layout as _;
use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px, rems,
};
use std::cell::Cell;
use std::rc::Rc;

/// A short path and one past the column's width, each in a row of a column.
struct Links {
    opened: Rc<Cell<usize>>,
}

impl Render for Links {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        div()
            .debug_selector(|| "column".into())
            .v_flex()
            .w(rems(15.))
            .child(
                div().h_flex().child(
                    path_link(("file", 0usize), "a.rs", cx)
                        .on_click(move |_, _, _| opened.set(opened.get() + 1)),
                ),
            )
            .child(
                div()
                    .h_flex()
                    .child(path_link(("file", 1usize), "crates/long/".repeat(20), cx)),
            )
    }
}

#[gpui::test]
fn a_path_link_is_as_wide_as_its_words_and_cut_at_the_column(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let opened = Rc::<Cell<usize>>::default();
    let (_, cx) = cx.add_window_view(|_, _| Links {
        opened: opened.clone(),
    });
    for rem in [16., 24.] {
        cx.update(|window, _| {
            window.set_rem_size(px(rem));
            window.refresh();
        });
        cx.run_until_parked();
        let column = cx.debug_bounds("column").expect("column");
        let short = cx.debug_bounds("file-0").expect("short");
        let long = cx.debug_bounds("file-1").expect("long");
        assert_eq!(short.left(), column.left());
        assert!(short.size.width < column.size.width / 2., "{short:?}");
        assert_eq!(long.left(), column.left());
        assert!(long.right() <= column.right(), "{long:?} in {column:?}");
        let words = cx.debug_bounds("file-1-words").expect("words");
        assert!(words.right() <= long.right(), "{words:?} in {long:?}");
        assert_eq!(long.size.height, short.size.height);
    }
    let short = cx.debug_bounds("file-0").expect("short");
    cx.simulate_click(short.center(), gpui::Modifiers::default());
    assert_eq!(opened.get(), 1);
}
