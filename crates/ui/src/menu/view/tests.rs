//! An open menu: laid out as gpui-component's was, its keys, its presses, its
//! going away and the keyboard given back, and its submenus.

use super::super::{Build, Menu, MenuCx, MenuRow, menu_item, row_box};
use super::MenuView;
use crate::Layout as _;
use gpui::{
    Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, Modifiers,
    ParentElement as _, Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window,
    div, point, px, size,
};
use std::cell::RefCell;
use std::rc::Rc;

/// What a menu under test heard: its rows' presses and its closings.
type Heard = Rc<RefCell<Vec<String>>>;

/// A page holding the keyboard, a menu drawn open on it.
struct Page {
    focus: FocusHandle,
    menu: Option<gpui::AnyView>,
    /// Where the menu stands from the window's left.
    left: Pixels,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("page").track_focus(&self.focus).size_full().child(
            div()
                .debug_selector(|| "menu".into())
                .absolute()
                .top(px(10.))
                .left(self.left)
                .children(self.menu.clone()),
        )
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    page: FocusHandle,
    view: Entity<Page>,
    menu: Entity<MenuView>,
    heard: Heard,
}

/// `build`'s menu drawn open over a page that held the keyboard.
fn rig(
    cx: &mut TestAppContext,
    build: impl Fn(Menu, &mut Window, &mut MenuCx, &Heard) -> Menu + 'static,
) -> Rig<'_> {
    cx.update(crate::init);
    let heard: Heard = Rc::default();
    let page = cx.update(|cx| cx.focus_handle());
    let (view, cx) = cx.add_window_view({
        let page = page.clone();
        |_, _| Page {
            focus: page,
            menu: None,
            left: px(10.),
        }
    });
    cx.simulate_resize(size(px(1600.), px(900.)));
    let build: Build = Rc::new({
        let heard = heard.clone();
        move |menu, window, cx| build(menu, window, cx, &heard)
    });
    let menu = cx.update(|window, cx| {
        window.focus(&page, cx);
        let menu = super::build(&build, window, cx);
        menu.update(cx, |menu, _| menu.give_back_to(Some(page.clone())));
        let closed = heard.clone();
        window
            .subscribe(&menu, cx, move |_, _: &gpui::DismissEvent, _, _| {
                closed.borrow_mut().push("closed".into())
            })
            .detach();
        menu.read(cx).focus_handle().clone().focus(window, cx);
        view.update(cx, |page, _| page.menu = Some(menu.clone().into()));
        menu
    });
    cx.run_until_parked();
    Rig {
        cx,
        page,
        view,
        menu,
        heard,
    }
}

impl Rig<'_> {
    fn key(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.cx.run_until_parked();
    }

    fn selected(&mut self) -> Option<usize> {
        let menu = self.menu.clone();
        self.cx.update(|_, cx| menu.read(cx).selected())
    }

    fn focused(&mut self, handle: &FocusHandle) -> bool {
        let handle = handle.clone();
        self.cx.update(move |window, _| handle.is_focused(window))
    }

    fn heard(&self) -> Vec<String> {
        self.heard.borrow().clone()
    }

    fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("nothing drawn as {selector}"))
    }

    fn click(&mut self, at: gpui::Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::none());
        self.cx.run_until_parked();
    }
}

/// A row saying `name`, its words findable by it, telling `heard` when
/// pressed.
fn row(name: &'static str, heard: &Heard) -> super::super::MenuRow {
    let heard = heard.clone();
    super::super::menu_row(move |_, _| div().debug_selector(move || name.into()).child(name))
        .on_click(move |_, _, _| heard.borrow_mut().push(name.into()))
}

/// Rows: `a`, a still row, a separator, a heading, `c`.
fn mixed(menu: Menu, _: &mut Window, _: &mut MenuCx, heard: &Heard) -> Menu {
    menu.item(row("a", heard))
        .item(menu_item("still").refuses(Some("Why")))
        .separator()
        .heading("Heading")
        .item(row("c", heard))
}

#[gpui::test]
fn down_goes_through_the_rows_that_act_and_wraps(cx: &mut TestAppContext) {
    let mut rig = rig(cx, mixed);
    assert_eq!(rig.selected(), None);
    rig.key("down");
    assert_eq!(rig.selected(), Some(0));
    rig.key("down");
    assert_eq!(
        rig.selected(),
        Some(4),
        "the still row, the line and the heading are passed"
    );
    rig.key("down");
    assert_eq!(rig.selected(), Some(0), "past the last, the first");
}

#[gpui::test]
fn up_from_nothing_goes_to_the_last_row_that_acts(cx: &mut TestAppContext) {
    let mut rig = rig(cx, mixed);
    rig.key("up");
    assert_eq!(rig.selected(), Some(4));
    rig.key("up");
    assert_eq!(rig.selected(), Some(0));
    rig.key("up");
    assert_eq!(rig.selected(), Some(4), "past the first, the last");
}

/// The keys stop only on rows that act, from the first press on, and in a
/// menu where none does they go nowhere.
#[gpui::test]
fn the_keys_pass_a_heading_and_a_refusal(cx: &mut TestAppContext) {
    let mut acting = rig(cx, |menu, _, _, heard| {
        menu.heading("Heading")
            .item(menu_item("still").refuses(Some("Why")))
            .item(row("a", heard))
    });
    acting.key("down");
    assert_eq!(acting.selected(), Some(2));
    acting.key("down");
    assert_eq!(acting.selected(), Some(2), "round to the only one");
    let mut none = rig(cx, |menu, _, _, _| menu.heading("Heading"));
    none.key("down");
    none.key("up");
    assert_eq!(none.selected(), None);
}

#[gpui::test]
fn enter_runs_the_row_and_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut rig = rig(cx, mixed);
    let page = rig.page.clone();
    assert!(
        !rig.focused(&page),
        "the menu holds the keyboard while open"
    );
    rig.key("up");
    rig.key("enter");
    assert_eq!(rig.heard(), ["c", "closed"]);
    assert!(rig.focused(&page));
}

#[gpui::test]
fn enter_on_nothing_does_nothing(cx: &mut TestAppContext) {
    let mut rig = rig(cx, mixed);
    rig.key("enter");
    assert!(rig.heard().is_empty());
}

#[gpui::test]
fn escape_closes_it_and_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut rig = rig(cx, mixed);
    let page = rig.page.clone();
    rig.key("escape");
    assert_eq!(rig.heard(), ["closed"]);
    assert!(rig.focused(&page));
}

/// A row that hands the keyboard to something else keeps it there.
#[gpui::test]
fn a_row_that_moves_the_keyboard_keeps_it_moved(cx: &mut TestAppContext) {
    let field = cx.update(|cx| cx.focus_handle());
    let held = field.clone();
    let mut rig = rig(cx, move |menu, _, _, _| {
        let held = held.clone();
        menu.item(menu_item("Rename").on_click(move |_, window, cx| window.focus(&held, cx)))
    });
    let page = rig.page.clone();
    rig.key("down");
    rig.key("enter");
    assert!(rig.focused(&field));
    assert!(!rig.focused(&page));
}

/// A row's press runs with the keyboard back on the page, so a dialog it
/// opens gives the keyboard back there, not to the menu gone.
#[gpui::test]
fn a_row_runs_with_the_keyboard_given_back(cx: &mut TestAppContext) {
    let page: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let back = Rc::new(std::cell::Cell::new(false));
    let mut rig = rig(cx, {
        let (page, back) = (page.clone(), back.clone());
        move |menu, _, _, _| {
            let (page, back) = (page.clone(), back.clone());
            menu.item(menu_item("Remove").on_click(move |_, window, _| {
                let on_page = page.borrow().as_ref().is_some_and(|p| p.is_focused(window));
                back.set(on_page);
            }))
        }
    });
    *page.borrow_mut() = Some(rig.page.clone());
    rig.key("down");
    rig.key("enter");
    assert!(back.get(), "the press ran while the menu held the keyboard");
}

#[gpui::test]
fn a_press_runs_its_row_once_and_closes_the_menu(cx: &mut TestAppContext) {
    let mut rig = rig(cx, mixed);
    let at = rig.bounds("a").center();
    rig.click(at);
    assert_eq!(rig.heard(), ["a", "closed"]);
}

#[gpui::test]
fn a_press_on_a_still_row_does_nothing(cx: &mut TestAppContext) {
    let mut rig = rig(cx, |menu, _, _, heard| {
        let heard = heard.clone();
        menu.item(
            super::super::menu_row(|_, _| div().debug_selector(|| "still".into()).child("still"))
                .refuses(Some("Why"))
                .on_click(move |_, _, _| heard.borrow_mut().push("still".into())),
        )
    });
    let at = rig.bounds("still").center();
    rig.click(at);
    assert!(rig.heard().is_empty());
    // Nor does Enter, with the pointer resting on it.
    rig.key("enter");
    assert!(rig.heard().is_empty());
}

#[gpui::test]
fn a_press_outside_closes_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx, mixed);
    let page = rig.page.clone();
    rig.click(point(px(1500.), px(800.)));
    assert_eq!(rig.heard(), ["closed"]);
    assert!(rig.focused(&page));
}

/// A key ends the hover under a still pointer, and the next key moves on
/// from the row the pointer was on.
#[gpui::test]
fn the_keys_go_on_from_the_row_the_pointer_is_on(cx: &mut TestAppContext) {
    let mut rig = rig(cx, mixed);
    let at = rig.bounds("c").center();
    rig.cx.simulate_mouse_move(at, None, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(rig.selected(), Some(4));
    rig.key("down");
    assert_eq!(rig.selected(), Some(0));
}

/// Rows: `a`, then `More` opening `x` and `y`.
fn nested(menu: Menu, window: &mut Window, cx: &mut MenuCx, heard: &Heard) -> Menu {
    let inner = heard.clone();
    menu.item(row("a", heard))
        .submenu("More", window, cx, move |menu, _, _| {
            menu.item(row("x", &inner)).item(row("y", &inner))
        })
}

#[gpui::test]
fn right_enters_a_submenu_and_left_comes_back(cx: &mut TestAppContext) {
    let mut rig = rig(cx, nested);
    rig.key("down");
    rig.key("down");
    assert_eq!(rig.selected(), Some(1), "the submenu's row");
    let parent = rig
        .cx
        .update(|_, cx| rig.menu.read(cx).focus_handle().clone());
    rig.key("right");
    assert!(!rig.focused(&parent), "the submenu holds the keyboard");
    rig.key("down");
    rig.key("left");
    assert!(rig.focused(&parent));
}

/// A row of a submenu runs, and the submenu and the menu it hangs from
/// close, the keyboard back with what held it before.
#[gpui::test]
fn a_submenus_row_closes_every_menu(cx: &mut TestAppContext) {
    let mut rig = rig(cx, nested);
    let page = rig.page.clone();
    rig.key("down");
    rig.key("down");
    rig.key("right");
    rig.key("down");
    rig.key("enter");
    assert_eq!(rig.heard(), ["y", "closed"]);
    assert!(rig.focused(&page));
}

#[gpui::test]
fn the_pointer_on_a_submenus_row_opens_it_beside(cx: &mut TestAppContext) {
    let mut rig = rig(cx, nested);
    let at = rig.bounds("a").center();
    let more = point(at.x, at.y + px(30.));
    rig.cx.simulate_mouse_move(more, None, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(rig.selected(), Some(1));
    let (menu, x) = (rig.bounds("menu"), rig.bounds("x"));
    assert!(
        x.left() > menu.left() + px(50.),
        "beside the menu, not over it: {x:?} {menu:?}"
    );
    let at = x.center();
    rig.click(at);
    assert_eq!(rig.heard(), ["x", "closed"]);
}

/// A menu longer than its window is tall stands inside it, and the keys
/// reach its last row; a submenu down there opens beside its row, whole.
#[gpui::test]
fn a_long_menu_scrolls_inside_its_window(cx: &mut TestAppContext) {
    let mut rig = rig(cx, |menu, window, cx, heard| {
        let inner = heard.clone();
        (0..50usize)
            .fold(menu, |menu, i| menu.item(menu_item(format!("row {i}"))))
            .submenu("More", window, cx, move |menu, _, _| {
                menu.item(row("x", &inner)).item(row("y", &inner))
            })
    });
    let window = size(px(720.), px(480.));
    rig.cx.simulate_resize(window);
    rig.cx.run_until_parked();
    let menu = rig.bounds("menu");
    assert!(menu.size.height < window.height, "{menu:?}");
    rig.key("up");
    assert_eq!(rig.selected(), Some(50));
    rig.key("right");
    let (menu, x, y) = (rig.bounds("menu"), rig.bounds("x"), rig.bounds("y"));
    assert!(
        x.left() > menu.left() + px(50.),
        "beside it: {x:?} {menu:?}"
    );
    assert!(y.bottom() <= window.height, "inside the window: {y:?}");
    rig.key("enter");
    assert_eq!(rig.heard(), ["x", "closed"]);
}

/// The last row brings the line under it into view, which says a list is cut.
#[gpui::test]
fn the_last_row_shows_the_line_under_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx, |menu, _, _, heard| {
        (0..50usize)
            .fold(menu, |menu, i| menu.item(menu_item(format!("row {i}"))))
            .item(row("last", heard))
            .heading("9 more")
    });
    rig.cx.simulate_resize(size(px(720.), px(480.)));
    rig.cx.run_until_parked();
    rig.key("up");
    assert_eq!(rig.selected(), Some(50));
    let (menu, last) = (rig.bounds("menu"), rig.bounds("last"));
    assert!(last.top() > menu.top(), "in view: {last:?} {menu:?}");
    assert!(
        last.bottom() + px(20.) <= menu.bottom(),
        "the line under it is not: {last:?} {menu:?}"
    );
}

/// So does a menu whose build closed it on a separator, which is not drawn.
#[gpui::test]
fn the_last_row_is_reached_before_a_closing_separator(cx: &mut TestAppContext) {
    let mut rig = rig(cx, |menu, _, _, heard| {
        (0..50usize)
            .fold(menu, |menu, i| menu.item(menu_item(format!("row {i}"))))
            .item(row("last", heard))
            .separator()
    });
    rig.cx.simulate_resize(size(px(720.), px(480.)));
    rig.cx.run_until_parked();
    rig.key("up");
    let (menu, last) = (rig.bounds("menu"), rig.bounds("last"));
    assert!(last.bottom() <= menu.bottom(), "{last:?} {menu:?}");
}

/// Against the window's right a submenu opens on the left, and the keys that
/// enter and leave it turn round with it.
#[gpui::test]
fn a_submenu_with_no_room_on_the_right_opens_on_the_left(cx: &mut TestAppContext) {
    let mut rig = rig(cx, nested);
    let page = rig.view.clone();
    page.update(rig.cx, |page, cx| {
        page.left = px(1400.);
        cx.notify();
    });
    rig.cx.run_until_parked();
    rig.key("up");
    rig.key("left");
    let (menu, x) = (rig.bounds("menu"), rig.bounds("x"));
    assert!(x.right() < menu.left() + px(10.), "{x:?} {menu:?}");
    rig.key("enter");
    assert_eq!(rig.heard(), ["x", "closed"]);
}

/// What a menu's rows are, for the layout table.
#[derive(Clone, Copy)]
enum Line {
    Item(&'static str),
    Still(&'static str),
    Checked(&'static str),
    Separator,
    Heading(&'static str),
    Submenu(&'static str),
}

/// A row's content.
fn content(
    name: &'static str,
) -> impl Fn(bool, &mut Window, &mut gpui::App) -> gpui::Div + 'static {
    move |_, window, _| row_box(window).child(div().debug_selector(move || name.into()).child(name))
}

fn ours(lines: &'static [Line]) -> Build {
    Rc::new(move |menu, window, cx| {
        let mut menu = menu;
        for line in lines {
            menu = match *line {
                Line::Item(n) => menu.item(MenuRow::drawing(content(n))),
                Line::Still(n) => menu.item(MenuRow::drawing(content(n)).refuses(Some("Why"))),
                Line::Checked(n) => menu.item(MenuRow::drawing(content(n)).checked(true)),
                Line::Separator => menu.separator(),
                Line::Heading(n) => menu.heading(n),
                Line::Submenu(n) => menu.submenu(n, window, cx, |m, _, _| {
                    m.item(MenuRow::drawing(content("inner")))
                }),
            };
        }
        menu
    })
}

/// A menu drawn in place at a rem, measured.
struct Measured(gpui::AnyView, Pixels);

impl Render for Measured {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.1);
        div().size_full().child(
            div()
                .h_flex()
                .items_start()
                .child(div().debug_selector(|| "menu".into()).child(self.0.clone())),
        )
    }
}

/// The bounds of the menu and of every named line.
fn drawn(
    cx: &mut TestAppContext,
    rem: f32,
    lines: &'static [Line],
    tall: f32,
    names: &[&'static str],
) -> Vec<Bounds<Pixels>> {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        window.set_rem_size(px(rem));
        let view: gpui::AnyView = super::build(&ours(lines), window, cx).into();
        Measured(view, px(rem))
    });
    vcx.simulate_resize(size(px(1000.), px(tall)));
    vcx.run_until_parked();
    let mut drawn = vec![vcx.debug_bounds("menu").expect("the menu")];
    for name in names {
        drawn.push(
            vcx.debug_bounds(name)
                .unwrap_or_else(|| panic!("nothing drawn as {name}")),
        );
    }
    drawn
}

/// Each case's menu and named lines as they are laid: x, y, width and height.
const LAID: &str = "\
    plain at 16: 0.0,0.0,128.0,92.0 12.0,7.5,24.0,21.0 12.0,35.5,24.0,21.0 12.0,63.5,39.0,21.0
    marked at 16: 0.0,0.0,128.0,64.0 28.0,7.5,24.0,21.0 28.0,35.5,24.0,21.0
    parted at 16: 0.0,0.0,128.0,102.0 12.0,35.5,24.0,21.0 12.0,73.5,24.0,21.0
    nested at 16: 0.0,0.0,128.0,92.0 12.0,7.5,24.0,21.0 12.0,63.5,24.0,21.0
    scrolling at 16: 0.0,0.0,128.0,100.0 12.0,7.5,24.0,21.0 12.0,35.5,24.0,21.0
    plain at 24: 0.0,0.0,192.0,138.0 14.0,11.0,36.0,31.5 14.0,53.0,36.0,31.5 14.0,95.0,59.0,31.5
    marked at 24: 0.0,0.0,192.0,96.0 38.0,11.0,36.0,31.5 38.0,53.0,36.0,31.5
    parted at 24: 0.0,0.0,192.0,152.0 14.0,53.0,36.0,31.5 14.0,109.0,36.0,31.5
    nested at 24: 0.0,0.0,192.0,138.0 14.0,11.0,36.0,31.5 14.0,95.0,36.0,31.5
    scrolling at 24: 0.0,0.0,192.0,100.0 14.0,11.0,36.0,31.5 14.0,53.0,36.0,31.5
";

/// `ours` is the frozen case's boxes, each side within half a pixel.
#[track_caller]
fn same(case: &str, ours: &[Bounds<Pixels>]) {
    let head = format!("{case}:");
    let frozen = LAID
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix(&head))
        .unwrap_or_else(|| panic!("no frozen line for {case}"));
    let frozen: Vec<[f32; 4]> = frozen
        .split_whitespace()
        .map(|part| {
            let n: Vec<f32> = part.split(',').map(|n| n.parse().unwrap()).collect();
            [n[0], n[1], n[2], n[3]]
        })
        .collect();
    assert_eq!(ours.len(), frozen.len(), "{case}");
    for (i, (a, [x, y, w, h])) in ours.iter().zip(&frozen).enumerate() {
        let near = |a: Pixels, b: f32| (a / px(1.) - b).abs() <= 0.5;
        assert!(
            near(a.origin.x, *x)
                && near(a.origin.y, *y)
                && near(a.size.width, *w)
                && near(a.size.height, *h),
            "{case}, part {i}: ours {a:?}, frozen {x},{y},{w},{h}, all {ours:?}"
        );
    }
}

/// A menu lays its lines out a row's height apart, at the app's rem and
/// a zoomed panel's: rows, a still row, the mark slot a check opens, a
/// separator, a heading, a submenu's row, and a menu that scrolls.
#[gpui::test]
fn a_menu_is_laid_out_as_the_table_says(cx: &mut TestAppContext) {
    const PLAIN: &[Line] = &[Line::Item("one"), Line::Still("two"), Line::Item("three")];
    const MARKED: &[Line] = &[Line::Checked("one"), Line::Item("two")];
    const PARTED: &[Line] = &[
        Line::Heading("Group"),
        Line::Item("one"),
        Line::Separator,
        Line::Item("two"),
        Line::Separator,
    ];
    const NESTED: &[Line] = &[Line::Item("one"), Line::Submenu("More"), Line::Item("two")];
    const LONG: &[Line] = &[
        Line::Item("one"),
        Line::Item("two"),
        Line::Item("three"),
        Line::Item("four"),
        Line::Item("five"),
        Line::Item("six"),
        Line::Item("seven"),
    ];
    for rem in [16., 24.] {
        let a = drawn(cx, rem, PLAIN, 800., &["one", "two", "three"]);
        same(&format!("plain at {rem}"), &a);
        let a = drawn(cx, rem, MARKED, 800., &["one", "two"]);
        same(&format!("marked at {rem}"), &a);
        let a = drawn(cx, rem, PARTED, 800., &["one", "two"]);
        same(&format!("parted at {rem}"), &a);
        let a = drawn(cx, rem, NESTED, 800., &["one", "two"]);
        same(&format!("nested at {rem}"), &a);
        let a = drawn(cx, rem, LONG, 116., &["one", "two"]);
        same(&format!("scrolling at {rem}"), &a);
    }
}
