//! A box opened from a button: where it hangs, as the library's did; how a
//! press, a key and a press outside open and close it; the keyboard it takes
//! and gives back; and a menu opened below its button.

use super::super::{menu_below, menu_item, popup};
use gpui::{
    Anchor, AnyElement, Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement,
    Modifiers, ParentElement as _, Pixels, Point, Render, StyleRefinement, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use std::cell::RefCell;
use std::rc::Rc;

/// What a page heard: openings and closings, and rows pressed.
type Heard = Rc<RefCell<Vec<String>>>;

/// The button every box here opens from.
fn button() -> crate::Action {
    crate::action("open")
        .label("Open")
        .debug_selector(|| "open".into())
}

/// The caller's content: a box of a known size.
fn content() -> gpui::Div {
    div().debug_selector(|| "content".into()).size(px(40.))
}

/// A page with a button at `at` opening a box hung by `corner`.
struct Page {
    focus: FocusHandle,
    corner: Anchor,
    at: Point<Pixels>,
    fill: bool,
    heard: Heard,
    menu: bool,
}

impl Page {
    fn boxed(&self) -> AnyElement {
        let fill = StyleRefinement::default().w_full();
        let heard = self.heard.clone();
        if self.menu {
            return menu_below("menu", button(), move |menu, _, _| {
                let heard = heard.clone();
                menu.item(
                    menu_item("Act").on_click(move |_, _, _| heard.borrow_mut().push("act".into())),
                )
            })
            .anchor(self.corner)
            .on_open_change({
                let heard = self.heard.clone();
                move |open, _, _| heard.borrow_mut().push(format!("open {open}"))
            })
            .into_any_element();
        }
        let mut boxed = popup("box", button(), |_, _| content())
            .on_open_change(move |open, _, _| heard.borrow_mut().push(format!("open {open}")));
        boxed.0 = boxed.0.corner(self.corner);
        if self.fill {
            boxed.0 = boxed.0.button_style(fill);
        }
        boxed.into_any_element()
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("page").track_focus(&self.focus).size_full().child(
            div()
                .absolute()
                .left(self.at.x)
                .top(self.at.y)
                .w(px(200.))
                .flex()
                .child(self.boxed()),
        )
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    page: FocusHandle,
    view: gpui::Entity<Page>,
    heard: Heard,
}

fn rig(cx: &mut TestAppContext, corner: Anchor, at: Point<Pixels>) -> Rig<'_> {
    rig_with(cx, corner, at, false, false)
}

fn rig_with(
    cx: &mut TestAppContext,
    corner: Anchor,
    at: Point<Pixels>,
    fill: bool,
    menu: bool,
) -> Rig<'_> {
    cx.update(crate::init);
    let page = cx.update(|cx| cx.focus_handle());
    let heard: Heard = Rc::default();
    let (view, cx) = cx.add_window_view({
        let (focus, heard) = (page.clone(), heard.clone());
        move |_, _| Page {
            focus,
            corner,
            at,
            fill,
            heard,
            menu,
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, cx| window.focus(&page, cx));
    cx.run_until_parked();
    Rig {
        cx,
        page,
        view,
        heard,
    }
}

impl Rig<'_> {
    fn button(&mut self) -> Bounds<Pixels> {
        self.cx.debug_bounds("open").expect("the button")
    }

    fn press_button(&mut self) {
        let at = self.button().center();
        self.click(at);
    }

    fn click(&mut self, at: Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn shown(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds(selector)
    }

    fn key(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.cx.run_until_parked();
    }

    fn page_focused(&mut self) -> bool {
        let page = self.page.clone();
        self.cx.update(move |window, _| page.is_focused(window))
    }

    fn heard(&self) -> Vec<String> {
        self.heard.borrow().clone()
    }
}

/// Where the content lands, opened by a press.
fn landed(
    cx: &mut TestAppContext,
    corner: Anchor,
    at: Point<Pixels>,
    fill: bool,
) -> Bounds<Pixels> {
    let mut rig = rig_with(cx, corner, at, fill, false);
    rig.press_button();
    rig.shown("content")
        .unwrap_or_else(|| panic!("the box is not open, {corner:?} at {at:?} filling {fill}"))
}

/// A box hangs where the library's hung, from each corner, in the open, at
/// the window's right edge and foot, and with its button filling its slot.
/// Taken while the two agreed exactly: x, y, width and height, corner by
/// corner, place by place.
#[gpui::test]
fn a_box_hangs_where_the_table_says(cx: &mut TestAppContext) {
    const HUNG: [[f32; 4]; 24] = [
        [212.0, 248.0, 40.0, 40.0],
        [212.0, 248.0, 40.0, 40.0],
        [32.0, 53.0, 40.0, 40.0],
        [32.0, 53.0, 40.0, 40.0],
        [212.0, 540.0, 40.0, 40.0],
        [740.0, 248.0, 40.0, 40.0],
        [204.0, 248.0, 40.0, 40.0],
        [348.0, 248.0, 40.0, 40.0],
        [24.0, 53.0, 40.0, 40.0],
        [168.0, 53.0, 40.0, 40.0],
        [348.0, 540.0, 40.0, 40.0],
        [740.0, 248.0, 40.0, 40.0],
        [212.0, 144.0, 40.0, 40.0],
        [212.0, 144.0, 40.0, 40.0],
        [32.0, 20.0, 40.0, 40.0],
        [32.0, 20.0, 40.0, 40.0],
        [212.0, 514.0, 40.0, 40.0],
        [740.0, 144.0, 40.0, 40.0],
        [204.0, 144.0, 40.0, 40.0],
        [348.0, 144.0, 40.0, 40.0],
        [24.0, 20.0, 40.0, 40.0],
        [168.0, 20.0, 40.0, 40.0],
        [348.0, 514.0, 40.0, 40.0],
        [740.0, 144.0, 40.0, 40.0],
    ];
    let corners = [
        Anchor::TopLeft,
        Anchor::TopRight,
        Anchor::BottomLeft,
        Anchor::BottomRight,
    ];
    // Each place, and whether the button fills a 200px slot there: the
    // last two press the box against the window's right edge and its foot.
    let places = [
        (point(px(200.), px(200.)), false),
        (point(px(200.), px(200.)), true),
        (point(px(20.), px(5.)), false),
        (point(px(20.), px(5.)), true),
        (point(px(200.), px(570.)), true),
        (point(px(760.), px(200.)), false),
    ];
    let mut hung = HUNG.iter();
    for corner in corners {
        for (at, fill) in places {
            let [x, y, w, h] = *hung.next().expect("a row per case");
            let want = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
            assert_eq!(
                landed(cx, corner, at, fill),
                want,
                "{corner:?} at {at:?}, filling {fill}"
            );
        }
    }
}

#[gpui::test]
fn a_press_opens_it_and_a_second_closes_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Anchor::TopLeft, point(px(100.), px(100.)));
    assert!(rig.shown("content").is_none());
    rig.press_button();
    assert!(rig.shown("content").is_some());
    assert!(!rig.page_focused(), "the box takes the keyboard");
    rig.press_button();
    assert!(rig.shown("content").is_none());
    assert_eq!(rig.heard(), ["open true", "open false"]);
    assert!(rig.page_focused(), "and gives it back");
}

#[gpui::test]
fn a_press_outside_closes_it_once(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Anchor::TopLeft, point(px(100.), px(100.)));
    rig.press_button();
    rig.click(point(px(700.), px(500.)));
    assert!(rig.shown("content").is_none());
    assert_eq!(rig.heard(), ["open true", "open false"]);
    assert!(rig.page_focused());
}

/// A press on the button of an open box closes it, though the same press
/// is outside the box.
#[gpui::test]
fn a_press_on_the_button_of_an_open_box_closes_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Anchor::TopLeft, point(px(100.), px(100.)));
    rig.press_button();
    rig.press_button();
    assert!(rig.shown("content").is_none());
    assert_eq!(rig.heard(), ["open true", "open false"]);
}

#[gpui::test]
fn escape_inside_closes_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Anchor::TopLeft, point(px(100.), px(100.)));
    rig.press_button();
    rig.key("escape");
    assert!(rig.shown("content").is_none());
    assert!(rig.page_focused());
}

/// Enter and Space on the button open it; inside the box they are its
/// controls', so they leave it open.
#[gpui::test]
fn enter_on_the_button_opens_it_and_inside_does_nothing(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let mut rig = rig(cx, Anchor::TopLeft, point(px(100.), px(100.)));
        rig.cx.update(|window, cx| window.focus_next(cx));
        rig.key(key);
        assert!(rig.shown("content").is_some(), "{key} opens it");
        rig.key(key);
        assert!(
            rig.shown("content").is_some(),
            "{key} inside leaves it open"
        );
    }
}

/// A box held open by its caller is open without a press, and opening it so
/// is not announced.
#[gpui::test]
fn a_box_held_open_is_open(cx: &mut TestAppContext) {
    cx.update(crate::init);
    struct Held;
    impl Render for Held {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(popup("held", button(), |_, _| content()).open(true))
        }
    }
    let (_, cx) = cx.add_window_view(|_, _| Held);
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(cx.debug_bounds("content").is_some());
}

/// A menu below its button takes the keyboard, runs a row and closes,
/// box and all; Escape closes it too.
#[gpui::test]
fn a_menu_below_runs_a_row_and_closes(cx: &mut TestAppContext) {
    let mut rig = rig_with(cx, Anchor::TopLeft, point(px(100.), px(100.)), false, true);
    rig.press_button();
    rig.key("down");
    rig.key("enter");
    assert_eq!(rig.heard(), ["open true", "act", "open false"]);
    assert!(rig.page_focused());
    rig.press_button();
    rig.key("escape");
    assert_eq!(
        rig.heard(),
        ["open true", "act", "open false", "open true", "open false"]
    );
    assert!(rig.page_focused());
}

/// A press outside an open menu below closes it once, the menu hearing it.
#[gpui::test]
fn a_press_outside_a_menu_below_closes_it(cx: &mut TestAppContext) {
    let mut rig = rig_with(cx, Anchor::TopLeft, point(px(100.), px(100.)), false, true);
    rig.press_button();
    rig.click(point(px(700.), px(500.)));
    assert_eq!(rig.heard(), ["open true", "open false"]);
    rig.press_button();
    assert_eq!(rig.heard(), ["open true", "open false", "open true"]);
}

/// A box follows its button when the button moves while it is open.
#[gpui::test]
fn a_box_follows_its_button(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Anchor::TopLeft, point(px(100.), px(100.)));
    rig.press_button();
    let before = rig.shown("content").expect("open");
    let view = rig.view.clone();
    rig.cx.update(|_, cx| {
        view.update(cx, |page, cx| {
            page.at = point(px(300.), px(150.));
            cx.notify();
        })
    });
    rig.cx.run_until_parked();
    let after = rig.shown("content").expect("still open");
    assert_eq!(after.origin - before.origin, point(px(200.), px(50.)));
}

/// What the box covers keeps the pointer from what is under it.
#[gpui::test]
fn the_box_keeps_the_pointer_from_what_it_covers(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Anchor::TopLeft, point(px(100.), px(100.)));
    rig.press_button();
    let at = rig.shown("content").expect("open").center();
    rig.click(at);
    assert!(
        rig.shown("content").is_some(),
        "a press inside is not a press outside"
    );
    assert_eq!(rig.heard(), ["open true"]);
}
