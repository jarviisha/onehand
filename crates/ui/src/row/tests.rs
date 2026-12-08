//! A tree row's close stands inside the row's fill.

use super::{tree_close, tree_row};
use crate::tokens;
use gpui::{
    Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, div, px, rems,
};

struct Tree {
    focus: FocusHandle,
}

impl Render for Tree {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let close = crate::tab_close("close", "Close", cx);
        div().w(rems(20.)).child(
            tree_row("tree", 0, false, cx)
                .group("tree-group")
                .child(div().flex_1().child("name"))
                .child(
                    div()
                        .debug_selector(|| "close-slot".into())
                        .child(tree_close("tree-group", &self.focus, close)),
                ),
        )
    }
}

/// The close stands clear of the row's fill by a few pixels over and under,
/// so its own hover fill reads as inside the row's.
#[gpui::test]
fn the_close_stands_inside_the_fill(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|_, cx| Tree {
        focus: cx.focus_handle(),
    });
    cx.run_until_parked();
    let slot = cx.debug_bounds("close-slot").expect("close slot");
    let fill = gpui::Pixels::from(tokens::TREE_ROW_FILL.0 * 16.);
    let clear = (fill - slot.size.height) / 2.;
    assert!(clear >= gpui::px(3.), "{slot:?} in a fill of {fill:?}");
}
