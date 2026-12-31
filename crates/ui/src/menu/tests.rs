//! A menu under strain: long words, no spaces, a caller's own row, the
//! icon and check slots, at the app's rem and a zoomed panel's.

use super::*;
use gpui::{Bounds, Pixels, Render, TestAppContext, VisualTestContext};

/// A removal in a menu is said in the danger ink.
#[gpui::test]
fn a_menu_removal_is_drawn_in_the_danger_ink(cx: &mut gpui::TestAppContext) {
    use gpui::Styled as _;
    cx.update(crate::init);
    cx.update(|cx| {
        let ink = |acts, cx: &App| {
            let mut words = super::removal_words(&"Delete…".into(), acts, cx);
            words.style().text.color
        };
        assert_eq!(ink(true, cx), Some(crate::status_ink(cx).danger));
        assert_eq!(ink(false, cx), None, "one that refuses removes nothing");
    });
}

/// How far two edges may differ and still be the same.
const SLACK: f32 = 0.5;

/// The rem sizes a menu is drawn at: the app's, and a zoomed panel's.
const REMS: [f32; 2] = [16., 24.];

const LONG: &str = "Open this session's transcript in a new window beside the current one";

fn unbroken() -> String {
    "x".repeat(120)
}

/// A menu drawn open, in place, at a rem size, so its rows can be measured.
struct Host {
    menu: Entity<MenuView>,
    rem: Pixels,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.rem);
        div().size_full().child(
            div().h_flex().items_start().child(
                div()
                    .debug_selector(|| "menu".into())
                    .child(self.menu.clone()),
            ),
        )
    }
}

/// `build`'s menu, drawn open at `rem`.
fn drawn(
    cx: &mut TestAppContext,
    rem: f32,
    build: impl Fn(Menu) -> Menu + 'static,
) -> &mut VisualTestContext {
    drawn_zoomed(cx, rem, rem, build)
}

/// `build`'s menu, built at `built_at`'s rem and drawn at `rem`, as a
/// right-click menu in a zoomed panel is: built where no zoom reaches, its
/// rows drawn at the panel's.
fn drawn_zoomed(
    cx: &mut TestAppContext,
    built_at: f32,
    rem: f32,
    build: impl Fn(Menu) -> Menu + 'static,
) -> &mut VisualTestContext {
    cx.update(crate::init);
    let build: Build = Rc::new(move |menu, _, _| build(menu));
    let (_, cx) = cx.add_window_view(move |window, cx| {
        window.set_rem_size(px(built_at));
        Host {
            menu: view::build(&build, window, cx),
            rem: px(rem),
        }
    });
    cx.run_until_parked();
    cx
}

#[track_caller]
fn part(cx: &mut VisualTestContext, sel: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(sel)
        .unwrap_or_else(|| panic!("nothing drawn as {sel}"))
}

#[track_caller]
fn inside(what: &str, part: Bounds<Pixels>, menu: Bounds<Pixels>, rem: f32) {
    assert!(
        f32::from(part.right()) <= f32::from(menu.right()) + SLACK,
        "{what} ends {:?} past the menu's edge at a {rem}px rem",
        part.right() - menu.right(),
    );
}

/// A one-row menu's row and words end inside the menu, at either rem.
#[track_caller]
fn stays_inside(
    cx: &mut TestAppContext,
    case: &str,
    build: impl Fn(Menu) -> Menu + Clone + 'static,
) {
    for rem in REMS {
        let cx = drawn(cx, rem, build.clone());
        let menu = part(cx, "menu");
        inside(&format!("{case}: the row"), part(cx, "menu-row"), menu, rem);
        inside(
            &format!("{case}: the words"),
            part(cx, "menu-words"),
            menu,
            rem,
        );
    }
}

#[gpui::test]
fn a_long_item_is_cut_inside_its_menu(cx: &mut TestAppContext) {
    stays_inside(cx, "item", |menu| menu.item(menu_item(LONG)));
    stays_inside(cx, "item, no spaces", |menu| {
        menu.item(menu_item(unbroken()))
    });
}

#[gpui::test]
fn every_worded_row_is_cut_inside_its_menu(cx: &mut TestAppContext) {
    stays_inside(cx, "label", |menu| menu.heading(LONG));
    stays_inside(cx, "removal", |menu| menu.removal(LONG, |_, _, _| {}));
    stays_inside(cx, "command", |menu| {
        menu.item(menu_command(LONG, Box::new(gpui::NoAction), "Menu"))
    });
}

/// At the narrowest window and the largest zoom, a long row is cut at the
/// window's room rather than running off it.
#[gpui::test]
fn a_long_item_is_cut_inside_a_narrow_window(cx: &mut TestAppContext) {
    let cx = drawn(cx, 16. * crate::zoom::MAX, |menu| {
        menu.item(menu_item(unbroken()))
    });
    let narrow = px(720.);
    cx.simulate_resize(gpui::size(narrow, px(480.)));
    cx.run_until_parked();
    for sel in ["menu", "menu-row", "menu-words"] {
        let at = part(cx, sel);
        assert!(at.right() <= narrow, "{sel} runs off the window: {at:?}");
    }
}

/// A refusal's words are its row: they end inside the menu.
#[gpui::test]
fn a_long_refusal_is_cut_inside_its_menu(cx: &mut TestAppContext) {
    for rem in REMS {
        let cx = drawn(cx, rem, |menu| {
            menu.item(menu_item(LONG).refuses(Some("Why")))
        });
        let menu = part(cx, "menu");
        inside("a refusal", part(cx, "menu-words"), menu, rem);
    }
}

/// A row a caller draws that does not give way is clipped at the row's end,
/// which ends inside the menu.
#[gpui::test]
fn a_callers_row_ends_inside_its_menu(cx: &mut TestAppContext) {
    for rem in REMS {
        let cx = drawn(cx, rem, |menu| {
            menu.item(menu_row(|_, _| div().flex_none().child(unbroken())))
        });
        let menu = part(cx, "menu");
        inside("a caller's row", part(cx, "menu-row"), menu, rem);
    }
}

/// An entry's name gives way to its aside and its act, which keep their
/// widths and end inside the menu, even beside rows that take the icon and
/// check slots.
#[gpui::test]
fn an_entrys_name_gives_way_to_its_act(cx: &mut TestAppContext) {
    for rem in REMS {
        let (_, bare) = cx.add_window_view(move |_, _| Bare {
            words: "Stop".into(),
            rem: px(rem),
        });
        bare.run_until_parked();
        let whole = f32::from(part(bare, "bare").size.width);
        let cx = drawn(cx, rem, |menu| {
            menu.item(menu_row(|_, _| div().child("Pinned")).icon(crate::Icon::Star))
                .item(menu_row(|_, _| div().child("Shown")).checked(true))
                .item(
                    menu_entry("entry", unbroken())
                        .lead(|_, _| div().child("#1024"))
                        .aside("3 minutes ago")
                        .act("Stop")
                        .row(),
                )
        });
        let menu = part(cx, "menu");
        let (name, act) = (part(cx, "menu-words"), part(cx, "menu-entry-act"));
        inside("the act", act, menu, rem);
        assert!(
            f32::from(name.right()) <= f32::from(act.left()) + SLACK,
            "the name runs over its act at a {rem}px rem"
        );
        let kept = f32::from(act.size.width);
        assert!(
            kept + SLACK >= whole,
            "the act is squeezed to {kept}px of its {whole}px at a {rem}px rem"
        );
    }
}

/// A short menu is as wide as its rows, and a long one as wide as its rows
/// may grow, at any rem, and no wider.
#[gpui::test]
fn a_menu_is_as_wide_as_its_rows_up_to_its_bound(cx: &mut TestAppContext) {
    for rem in REMS {
        let bound = f32::from(MENU_ROW_MAX.to_pixels(px(rem)) + MENU_CHROME.to_pixels(px(rem)));
        let short = drawn(cx, rem, |menu| {
            menu.item(menu_item("Rename")).item(menu_item("Remove"))
        });
        let short = f32::from(part(short, "menu").size.width);
        assert!(
            short < bound / 2.,
            "a short menu is {short}px wide at a {rem}px rem"
        );

        let long = drawn(cx, rem, |menu| menu.item(menu_item(unbroken())));
        let long = f32::from(part(long, "menu").size.width);
        assert!(
            long <= bound + SLACK,
            "a long menu is {long}px wide, past {bound}px"
        );
        // Its bound follows the rem, as its rows do, rather than stopping at
        // a width in pixels short of them.
        let rows = f32::from(MENU_ROW_MAX.to_pixels(px(rem)));
        assert!(
            long + SLACK >= rows,
            "a long menu stops at {long}px, short of its rows' {rows}px"
        );
    }
}

/// Every row's content ends clear of the lane a scrolling menu's thumb runs
/// down, in a menu that scrolls and in one that does not.
#[gpui::test]
fn a_rows_content_ends_clear_of_the_scrollbar(cx: &mut TestAppContext) {
    let lane = f32::from(crate::tokens::SCROLLBAR_W);
    for rem in REMS {
        for scrolls in [false, true] {
            let cx = drawn(cx, rem, move |menu| {
                (0..if scrolls { 60usize } else { 5 }).fold(menu, |menu, i| {
                    menu.item(menu_entry(("entry", i), unbroken()).act("Stop").row())
                })
            });
            let menu = part(cx, "menu");
            let act = part(cx, "menu-entry-act");
            assert!(
                f32::from(act.right()) <= f32::from(menu.right()) - lane + SLACK,
                "a row's end lies {:?} into the scrollbar's lane at a {rem}px rem, scrolling {scrolls}",
                act.right() - (menu.right() - crate::tokens::SCROLLBAR_W),
            );
            // The row itself reaches the menu's inset at both ends, so the
            // pointer is the same shape as what a press reaches.
            let (row, inset) = (
                part(cx, "menu-row"),
                f32::from(rems(0.25).to_pixels(px(rem))),
            );
            for (end, at, edge) in [
                ("start", row.left(), menu.left() + px(inset)),
                ("end", row.right(), menu.right() - px(inset)),
            ] {
                assert!(
                    (f32::from(at) - f32::from(edge)).abs() <= SLACK,
                    "the row's {end} stands at {at:?}, not at the menu's inset {edge:?}, at a {rem}px rem"
                );
            }
        }
        // A refusal keeps the lane too.
        let cx = drawn(cx, rem, |menu| {
            (0..60usize).fold(menu, |menu, _| {
                menu.item(menu_item(unbroken()).refuses(Some("Why")))
            })
        });
        let menu = part(cx, "menu");
        let words = part(cx, "menu-words");
        assert!(
            f32::from(words.right()) <= f32::from(menu.right()) - lane + SLACK,
            "a refusal's words lie in the scrollbar's lane at a {rem}px rem"
        );
    }
}

/// A row never wraps, clips what runs past its end, and its words end on an
/// ellipsis rather than at a letter cut in half.
#[gpui::test]
fn a_row_is_one_line_cut_on_an_ellipsis(cx: &mut TestAppContext) {
    use gpui::{Overflow, Styled as _, TextOverflow, WhiteSpace};
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    let mut row = cx.update(|window, _| row_box(window));
    let style = row.style();
    assert_eq!(style.overflow.x, Some(Overflow::Hidden), "a row clips");
    assert_eq!(
        style.text.white_space,
        Some(WhiteSpace::Nowrap),
        "a row stays on one line"
    );
    let mut words = worded(&SharedString::from(LONG));
    assert!(
        matches!(
            words.style().text.text_overflow,
            Some(TextOverflow::Truncate(_))
        ),
        "a row's words end on an ellipsis"
    );
}

/// A right-click menu in a zoomed panel is built at the window's rem and
/// drawn at the panel's: its rows still end inside it.
#[gpui::test]
fn a_zoomed_panels_menu_holds_its_rows(cx: &mut TestAppContext) {
    let (window, zoomed) = (REMS[0], REMS[0] * crate::zoom::MAX);
    let cx = drawn_zoomed(cx, window, zoomed, |menu| menu.item(menu_item(unbroken())));
    let menu = part(cx, "menu");
    inside("a zoomed row", part(cx, "menu-row"), menu, zoomed);
    inside("its words", part(cx, "menu-words"), menu, zoomed);
}

/// Words drawn bare at a menu row's size, to measure a name uncut.
struct Bare {
    words: SharedString,
    rem: Pixels,
}

impl Render for Bare {
    fn render(&mut self, window: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.rem);
        div().h_flex().items_start().child(
            div()
                .debug_selector(|| "bare".into())
                .text_size(crate::tokens::CHROME_TEXT)
                .child(self.words.clone()),
        )
    }
}

/// A menu of entries is as wide as its names need, so a short one is never
/// cut while the menu could have held it.
#[gpui::test]
fn an_entrys_name_is_whole_while_it_fits(cx: &mut TestAppContext) {
    const NAME: &str = "cargo test --workspace --locked";
    for rem in REMS {
        let (_, bare) = cx.add_window_view(move |_, _| Bare {
            words: NAME.into(),
            rem: px(rem),
        });
        bare.run_until_parked();
        let whole = f32::from(part(bare, "bare").size.width);
        let cx = drawn(cx, rem, |menu| {
            menu.item(menu_entry("entry", NAME).aside("1 hour").act("Stop").row())
        });
        let name = f32::from(part(cx, "menu-words").size.width);
        assert!(
            name + SLACK >= whole,
            "the name is cut to {name}px of its {whole}px at a {rem}px rem"
        );
    }
}
