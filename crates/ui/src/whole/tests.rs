//! A row that gives way in an order: what is drawn at each width, and where
//! the keyboard goes from a part left out.

use super::fit_row;
use crate::{Icon, Layout as _, action};
use gpui::{
    Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

/// A row `width` wide: a lead that narrows, then what fits beside it.
struct Page {
    width: f32,
    field: FocusHandle,
}

fn chip(id: &'static str, words: &'static str) -> crate::Action {
    action(id).label(words).debug_selector(move || id.into())
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(div().track_focus(&self.field).size_4()).child(
            div()
                .w(px(self.width))
                .h_flex()
                .gap_2()
                .child(chip("lead", "Claude Code").gives_way())
                .child(
                    fit_row("fit", self.field.clone())
                        .part_or(
                            chip("first", "Opus 4.8"),
                            action("mark")
                                .icon(Icon::Settings2)
                                .debug_selector(|| "mark".into()),
                        )
                        .part(chip("second", "Default"))
                        .part(chip("third", "Fast")),
                ),
        )
    }
}

const PARTS: [&str; 5] = ["lead", "first", "mark", "second", "third"];

fn page(cx: &mut TestAppContext) -> (gpui::Entity<Page>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (page, cx) = cx.add_window_view(|_, cx| Page {
        width: 900.,
        field: cx.focus_handle(),
    });
    cx.run_until_parked();
    (page, cx)
}

fn at(page: &gpui::Entity<Page>, width: f32, cx: &mut VisualTestContext) -> Vec<&'static str> {
    page.update(cx, |page, cx| {
        page.width = width;
        cx.notify();
    });
    cx.run_until_parked();
    (PARTS.into_iter())
        .filter(|part| cx.debug_bounds(part).is_some())
        .collect()
}

/// From wide to nothing: the last goes first, each whole while it stands,
/// the first down to its mark, and the lead is cut only beside that.
#[gpui::test]
fn the_last_part_goes_first_and_none_is_cut(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    let mut seen = vec![at(&page, 900., cx)];
    let whole = PARTS.map(|part| cx.debug_bounds(part).map(|at| at.size));
    for width in (80..900).rev().step_by(4) {
        let drawn = at(&page, width as f32, cx);
        for (part, whole) in PARTS.into_iter().zip(&whole).skip(1) {
            let Some(now) = cx.debug_bounds(part) else {
                continue;
            };
            assert!(
                whole.is_none_or(|whole| whole == now.size),
                "{part} is cut to {now:?} at {width}"
            );
            assert!(now.right() <= px(width as f32 + 0.5), "{part} at {width}");
        }
        let lead = cx.debug_bounds("lead").expect("the lead").size;
        if drawn.contains(&"first") {
            assert_eq!(Some(lead), whole[0], "the lead is cut before at {width}");
        }
        if seen.last() != Some(&drawn) {
            seen.push(drawn);
        }
    }
    assert_eq!(
        seen,
        [
            vec!["lead", "first", "second", "third"],
            vec!["lead", "first", "second"],
            vec!["lead", "first"],
            vec!["lead", "mark"],
        ]
    );
}

/// The keyboard on a part left out goes back to the field, not nowhere.
#[gpui::test]
fn the_keyboard_on_a_part_left_out_goes_back(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    cx.update(|window, cx| {
        for _ in 0..4 {
            window.focus_next(cx);
        }
    });
    let field = page.read_with(cx, |page, _| page.field.clone());
    cx.update(|window, cx| assert!(window.focused(cx).is_some_and(|on| on != field)));
    at(&page, 300., cx);
    cx.update(|window, _| assert!(field.is_focused(window)));
}
