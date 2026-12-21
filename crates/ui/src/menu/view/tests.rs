//! An open menu: laid out as gpui-component's was, its keys, its presses, its
//! going away and the keyboard given back, and its submenus.

use super::super::{Build, Menu, MenuCx, menu_item, menu_label, menu_still, row_box};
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
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("page").track_focus(&self.focus).size_full().child(
            div()
                .debug_selector(|| "menu".into())
                .absolute()
                .top(px(10.))
                .left(px(10.))
                .children(self.menu.clone()),
        )
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    page: FocusHandle,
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
        .item(menu_still(|_, _| div().child("still")))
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

/// From nothing, Down goes to the first row whatever it is, as the
/// gpui-component's did.
#[gpui::test]
fn down_from_nothing_goes_to_the_first_row_even_a_still_one(cx: &mut TestAppContext) {
    let mut rig = rig(cx, |menu, _, _, heard| {
        menu.item(menu_label("Heading")).item(row("a", heard))
    });
    rig.key("down");
    assert_eq!(rig.selected(), Some(0));
    rig.key("down");
    assert_eq!(rig.selected(), Some(1));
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
            menu_still(|_, _| div().debug_selector(|| "still".into()).child("still"))
                .on_click(move |_, _, _| heard.borrow_mut().push("still".into())),
        )
    });
    let at = rig.bounds("still").center();
    rig.click(at);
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
fn content(name: &'static str) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::Div + 'static {
    move |window, _| row_box(window).child(div().debug_selector(move || name.into()).child(name))
}

fn ours(lines: &'static [Line], scrolls: Option<Pixels>) -> Build {
    Rc::new(move |menu, window, cx| {
        let mut menu = match scrolls {
            Some(h) => menu.scrollable(true).max_h(h),
            None => menu,
        };
        for line in lines {
            menu = match *line {
                Line::Item(n) => menu.item(super::super::MenuRow::drawing(content(n))),
                Line::Still(n) => menu.item(super::super::MenuRow::drawing(content(n)).still(true)),
                Line::Checked(n) => {
                    menu.item(super::super::MenuRow::drawing(content(n)).checked(true))
                }
                Line::Separator => menu.separator(),
                Line::Heading(n) => menu.heading(n),
                Line::Submenu(n) => menu.submenu(n, window, cx, |m, _, _| {
                    m.item(super::super::MenuRow::drawing(content("inner")))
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
    scrolls: Option<Pixels>,
    names: &[&'static str],
) -> Vec<Bounds<Pixels>> {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        window.set_rem_size(px(rem));
        let view: gpui::AnyView = super::build(&ours(lines, scrolls), window, cx).into();
        Measured(view, px(rem))
    });
    vcx.simulate_resize(size(px(1000.), px(800.)));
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

/// Each case's menu and named lines as gpui-component's menu laid them, taken
/// while ours agreed within half a pixel: x, y, width and height.
const LAID: &str = "\
    plain at 16: 0.0,0.0,128.0,90.0 12.0,6.5,24.0,21.0 12.0,34.5,24.0,21.0 12.0,62.5,39.0,21.0
    marked at 16: 0.0,0.0,128.0,62.0 28.0,6.5,24.0,21.0 28.0,34.5,24.0,21.0
    parted at 16: 0.0,0.0,128.0,94.5 12.0,31.0,24.0,21.0 12.0,67.0,24.0,21.0
    nested at 16: 0.0,0.0,128.0,90.0 12.0,6.5,24.0,21.0 12.0,62.5,24.0,21.0
    scrolling at 16: 0.0,0.0,128.0,100.0 12.0,6.5,24.0,21.0 12.0,34.5,24.0,21.0
    plain at 24: 0.0,0.0,192.0,112.5 14.0,6.0,36.0,31.5 14.0,40.5,36.0,31.5 14.0,75.0,59.0,31.5
    marked at 24: 0.0,0.0,192.0,78.0 38.0,6.0,36.0,31.5 38.0,40.5,36.0,31.5
    parted at 24: 0.0,0.0,192.0,126.0 14.0,43.0,36.0,31.5 14.0,88.5,36.0,31.5
    nested at 24: 0.0,0.0,192.0,115.0 14.0,6.0,36.0,31.5 14.0,77.5,36.0,31.5
    scrolling at 24: 0.0,0.0,192.0,100.0 14.0,6.0,36.0,31.5 14.0,40.5,36.0,31.5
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
            "{case}, part {i}: ours {a:?}, frozen {x},{y},{w},{h}"
        );
    }
}

/// Our menu lays its lines out where gpui-component's did, at the app's rem
/// and a zoomed panel's: rows, a still row, the mark slot a check opens, a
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
        let a = drawn(cx, rem, PLAIN, None, &["one", "two", "three"]);
        same(&format!("plain at {rem}"), &a);
        let a = drawn(cx, rem, MARKED, None, &["one", "two"]);
        same(&format!("marked at {rem}"), &a);
        let a = drawn(cx, rem, PARTED, None, &["one", "two"]);
        same(&format!("parted at {rem}"), &a);
        let a = drawn(cx, rem, NESTED, None, &["one", "two"]);
        same(&format!("nested at {rem}"), &a);
        let a = drawn(cx, rem, LONG, Some(px(100.)), &["one", "two"]);
        same(&format!("scrolling at {rem}"), &a);
    }
}
