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
                            crate::menu_below("menu", chip("first", "Opus 4.8"), |menu, _, _| {
                                menu.item(crate::menu::menu_row(|_, _| {
                                    div().debug_selector(|| "row".into()).child("Sonnet")
                                }))
                            }),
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

/// The same from a mark its part takes the place of again.
#[gpui::test]
fn the_keyboard_on_a_mark_goes_back_too(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    assert!(at(&page, 150., cx).contains(&"mark"));
    let field = page.read_with(cx, |page, _| page.field.clone());
    cx.update(|window, cx| {
        field.focus(window, cx);
        window.focus_prev(cx);
    });
    cx.update(|window, _| assert!(!field.is_focused(window)));
    at(&page, 900., cx);
    cx.update(|window, _| assert!(field.is_focused(window)));
}

/// A menu open on a part left out closes with it, and does not come back
/// when the part does.
#[gpui::test]
fn a_menu_open_on_a_part_left_out_closes(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let on = cx.debug_bounds("first").expect("the first").center();
    cx.simulate_click(on, gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("row").is_some(), "the menu opens");
    assert!(at(&page, 150., cx).contains(&"mark"));
    assert!(cx.debug_bounds("row").is_none());
    assert!(at(&page, 900., cx).contains(&"first"));
    assert!(cx.debug_bounds("row").is_none(), "the menu is back");
}

/// Going into a submenu keeps the menu it hangs from.
#[gpui::test]
fn a_submenu_taking_the_keyboard_keeps_its_menu(cx: &mut TestAppContext) {
    struct One;
    impl Render for One {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = |name: &'static str| {
                crate::menu::menu_row(move |_, _| {
                    div().debug_selector(move || name.into()).child(name)
                })
            };
            div().h_flex().child(crate::menu_below(
                "menu",
                chip("button", "More"),
                move |menu, window, cx| {
                    menu.item(row("own"))
                        .submenu("Others", window, cx, move |menu, _, _| {
                            menu.item(row("inner"))
                        })
                },
            ))
        }
    }
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| One);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let on = cx.debug_bounds("button").expect("the button").center();
    cx.simulate_click(on, gpui::Modifiers::default());
    cx.simulate_keystrokes("up right");
    cx.run_until_parked();
    assert!(cx.debug_bounds("inner").is_some(), "the submenu");
    assert!(cx.debug_bounds("own").is_some(), "its menu");
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert!(cx.debug_bounds("own").is_some(), "its menu, come back to");
}
