use super::{SplitState, h_resizable, split_panel};
use gpui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};

struct Two(SplitState);

impl Render for Two {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            h_resizable("two")
                .with_state(&self.0)
                .child(split_panel().size(px(120.)).child(div()))
                .child(split_panel().child(div())),
        )
    }
}

/// A split keeps its first panel at the size it was given across frames, and
/// says so through its state.
#[gpui::test]
fn a_split_keeps_its_sizes_across_renders(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (view, cx) = cx.add_window_view(|_, cx| Two(SplitState::new(cx)));
    cx.run_until_parked();
    let first = cx.update(|_, cx| view.read(cx).0.sizes(cx).first().copied());
    assert_eq!(first, Some(px(120.)));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let again = cx.update(|_, cx| view.read(cx).0.sizes(cx).first().copied());
    assert_eq!(again, Some(px(120.)));
}
