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

/// Which box a page draws.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Ours,
    Library,
}

/// A page with a button at `at` opening a box hung by `corner`.
struct Page {
    focus: FocusHandle,
    kind: Kind,
    corner: Anchor,
    at: Point<Pixels>,
    fill: bool,
    heard: Heard,
    menu: bool,
}

/// The library's popover takes a trigger it can mark open.
struct Marked(crate::Action);

impl gpui_component::Selectable for Marked {
    fn selected(self, _: bool) -> Self {
        self
    }

    fn is_selected(&self) -> bool {
        false
    }

    fn open(self, open: bool) -> Self {
        Self(self.0.opened(open))
    }

    fn is_open(&self) -> bool {
        false
    }
}

impl IntoElement for Marked {
    type Element = <crate::Action as IntoElement>::Element;

    fn into_element(self) -> Self::Element {
        self.0.into_element()
    }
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
        match self.kind {
            Kind::Ours => {
                let mut boxed =
                    popup("box", button(), |_, _| content()).on_open_change(move |open, _, _| {
                        heard.borrow_mut().push(format!("open {open}"))
                    });
                boxed.0 = boxed.0.corner(self.corner);
                if self.fill {
                    boxed.0 = boxed.0.button_style(fill);
                }
                boxed.into_any_element()
            }
            Kind::Library => {
                let boxed = gpui_component::popover::Popover::new("box")
                    .anchor(self.corner)
                    .trigger(Marked(button()))
                    .content(|_, _, _| content());
                match self.fill {
                    true => boxed.trigger_style(fill).into_any_element(),
                    false => boxed.into_any_element(),
                }
            }
        }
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

fn rig(cx: &mut TestAppContext, kind: Kind, corner: Anchor, at: Point<Pixels>) -> Rig<'_> {
    rig_with(cx, kind, corner, at, false, false)
}

fn rig_with(
    cx: &mut TestAppContext,
    kind: Kind,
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
            kind,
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

/// Where the content lands, opened by a press, ours then the library's.
fn landed(
    cx: &mut TestAppContext,
    corner: Anchor,
    at: Point<Pixels>,
    fill: bool,
) -> [Bounds<Pixels>; 2] {
    [Kind::Ours, Kind::Library].map(|kind| {
        let mut rig = rig_with(cx, kind, corner, at, fill, false);
        rig.press_button();
        rig.shown("content").unwrap_or_else(|| {
            panic!(
                "{} box is not open, {corner:?} at {at:?} filling {fill}",
                if kind == Kind::Ours {
                    "our"
                } else {
                    "the library's"
                }
            )
        })
    })
}

/// A box hangs where the library's hung, from each corner, in the open, at
/// the window's right edge and foot, and with its button filling its slot.
#[gpui::test]
fn a_box_hangs_where_the_librarys_did(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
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
    for corner in corners {
        for (at, fill) in places {
            let [ours, library] = landed(cx, corner, at, fill);
            assert_eq!(ours, library, "{corner:?} at {at:?}, filling {fill}");
        }
    }
}

#[gpui::test]
fn a_press_opens_it_and_a_second_closes_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Kind::Ours, Anchor::TopLeft, point(px(100.), px(100.)));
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
    let mut rig = rig(cx, Kind::Ours, Anchor::TopLeft, point(px(100.), px(100.)));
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
    let mut rig = rig(cx, Kind::Ours, Anchor::TopLeft, point(px(100.), px(100.)));
    rig.press_button();
    rig.press_button();
    assert!(rig.shown("content").is_none());
    assert_eq!(rig.heard(), ["open true", "open false"]);
}

#[gpui::test]
fn escape_inside_closes_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Kind::Ours, Anchor::TopLeft, point(px(100.), px(100.)));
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
        let mut rig = rig(cx, Kind::Ours, Anchor::TopLeft, point(px(100.), px(100.)));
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
    let mut rig = rig_with(
        cx,
        Kind::Ours,
        Anchor::TopLeft,
        point(px(100.), px(100.)),
        false,
        true,
    );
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
    let mut rig = rig_with(
        cx,
        Kind::Ours,
        Anchor::TopLeft,
        point(px(100.), px(100.)),
        false,
        true,
    );
    rig.press_button();
    rig.click(point(px(700.), px(500.)));
    assert_eq!(rig.heard(), ["open true", "open false"]);
    rig.press_button();
    assert_eq!(rig.heard(), ["open true", "open false", "open true"]);
}

/// A box follows its button when the button moves while it is open.
#[gpui::test]
fn a_box_follows_its_button(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Kind::Ours, Anchor::TopLeft, point(px(100.), px(100.)));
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
    let mut rig = rig(cx, Kind::Ours, Anchor::TopLeft, point(px(100.), px(100.)));
    rig.press_button();
    let at = rig.shown("content").expect("open").center();
    rig.click(at);
    assert!(
        rig.shown("content").is_some(),
        "a press inside is not a press outside"
    );
    assert_eq!(rig.heard(), ["open true"]);
}
