//! How a box lays its children out, and the weights its words may take.
//!
//! Only the weights a role takes are here: the bold one is the title of a
//! whole surface, written once with `tokens::TITLE_WEIGHT`, and nothing is
//! heavier, so neither has a method a caller could reach for.

use gpui::{Div, FontWeight, Styled, div};

/// A box laying its children out, and the weight of its words.
pub trait Layout: Styled + Sized {
    /// Children side by side, centred across.
    fn h_flex(self) -> Self {
        self.flex().flex_row().items_center()
    }

    /// Children one under another.
    fn v_flex(self) -> Self {
        self.flex().flex_col()
    }

    /// The regular weight, where a parent set another.
    fn font_normal(self) -> Self {
        self.font_weight(FontWeight::NORMAL)
    }

    /// The medium weight: a chosen row, a label beside its value.
    fn font_medium(self) -> Self {
        self.font_weight(FontWeight::MEDIUM)
    }

    /// The semibold weight: a box's or a section's title.
    fn font_semibold(self) -> Self {
        self.font_weight(FontWeight::SEMIBOLD)
    }
}

impl<T: Styled> Layout for T {}

/// A box with its children side by side.
pub fn h_flex() -> Div {
    div().h_flex()
}

/// A box with its children one under another.
pub fn v_flex() -> Div {
    div().v_flex()
}

#[cfg(test)]
mod tests {
    use super::{Layout as _, h_flex};
    use gpui::{
        Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, Window, div, px,
    };

    struct Boxes;

    impl Render for Boxes {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cell = |name: &'static str| {
                div()
                    .debug_selector(move || name.into())
                    .w(px(20.))
                    .h(px(10.))
            };
            div()
                .child(h_flex().child(cell("a")).child(cell("b")))
                .child(div().v_flex().child(cell("c")).child(cell("d")))
        }
    }

    #[gpui::test]
    fn a_row_stands_its_children_side_by_side_and_a_column_one_under_another(
        cx: &mut TestAppContext,
    ) {
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Boxes);
        cx.run_until_parked();
        let at = |cx: &mut VisualTestContext, name| cx.debug_bounds(name).expect(name);
        let (a, b) = (at(cx, "a"), at(cx, "b"));
        assert_eq!(b.origin.x, a.origin.x + px(20.));
        assert_eq!(b.origin.y, a.origin.y);
        let (c, d) = (at(cx, "c"), at(cx, "d"));
        assert_eq!(d.origin.y, c.origin.y + px(10.));
        assert_eq!(d.origin.x, c.origin.x);
    }
}
