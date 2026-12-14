//! A right-click menu: where it opens, who holds the keyboard, rows drawn
//! from one place, and the wheel under it.

use super::super::menu_row;
use super::ContextMenu as _;
use gpui::{
    Context, FocusHandle, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Pixels, Point, Render, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, px, size,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A page of three rows drawn from one place, each opening its own menu.
struct Page {
    focus: FocusHandle,
    heard: Rc<RefCell<Vec<String>>>,
    wheels: Rc<Cell<usize>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let wheels = self.wheels.clone();
        div()
            .id("page")
            .track_focus(&self.focus)
            .size_full()
            .on_scroll_wheel(move |_, _, _| wheels.set(wheels.get() + 1))
            .children((0..3).map(|i| {
                let heard = self.heard.clone();
                div().h(px(30.)).w_full().context_menu(move |menu, _, _| {
                    let heard = heard.clone();
                    menu.item(
                        menu_row(|_, _| div().debug_selector(|| "act".into()).child("Act"))
                            .on_click(move |_, _, _| heard.borrow_mut().push(format!("act-{i}"))),
                    )
                })
            }))
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    page: FocusHandle,
    heard: Rc<RefCell<Vec<String>>>,
    wheels: Rc<Cell<usize>>,
}

fn rig(cx: &mut TestAppContext) -> Rig<'_> {
    cx.update(crate::init);
    let page = cx.update(|cx| cx.focus_handle());
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let wheels: Rc<Cell<usize>> = Rc::default();
    let (_, cx) = cx.add_window_view({
        let (focus, heard, wheels) = (page.clone(), heard.clone(), wheels.clone());
        |_, _| Page {
            focus,
            heard,
            wheels,
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, cx| window.focus(&page, cx));
    cx.run_until_parked();
    Rig {
        cx,
        page,
        heard,
        wheels,
    }
}

impl Rig<'_> {
    fn right_click(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        self.cx
            .simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn act(&mut self) -> Option<gpui::Bounds<Pixels>> {
        self.cx.debug_bounds("act")
    }

    fn page_focused(&mut self) -> bool {
        let page = self.page.clone();
        self.cx.update(move |window, _| page.is_focused(window))
    }

    fn wheel(&mut self, at: Point<Pixels>) {
        self.cx.simulate_event(gpui::ScrollWheelEvent {
            position: at,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-10.))),
            modifiers: Modifiers::none(),
            touch_phase: gpui::TouchPhase::Moved,
        });
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn a_right_click_opens_the_menu_at_the_pointer_holding_the_keyboard(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    assert!(rig.act().is_none());
    let at = point(px(100.), px(45.));
    rig.right_click(at);
    let act = rig.act().expect("the menu is open");
    assert!(
        act.left() >= at.x && act.left() < at.x + px(30.),
        "its rows start at the pointer: {act:?}"
    );
    assert!(act.top() >= at.y && act.top() < at.y + px(30.), "{act:?}");
    assert!(!rig.page_focused(), "the menu holds the keyboard");
    rig.cx.simulate_keystrokes("escape");
    rig.cx.run_until_parked();
    assert!(rig.act().is_none());
    assert!(rig.page_focused(), "the keyboard goes back");
}

/// Rows drawn from one place share the open state; the menu of the row
/// pressed is drawn once, and its row runs once.
#[gpui::test]
fn a_menu_of_rows_drawn_from_one_place_runs_once(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.right_click(point(px(100.), px(75.)));
    let at = rig.act().expect("the menu is open").center();
    rig.cx.simulate_click(at, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(*rig.heard.borrow(), ["act-2"]);
    assert!(rig.act().is_none());
}

#[gpui::test]
fn another_right_click_replaces_the_menu(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.right_click(point(px(100.), px(15.)));
    rig.right_click(point(px(300.), px(75.)));
    let act = rig.act().expect("the menu is open");
    assert!(act.left() >= px(300.), "{act:?}");
    rig.cx.simulate_click(act.center(), Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(*rig.heard.borrow(), ["act-2"]);
    assert!(
        rig.page_focused(),
        "the keyboard goes back to the page, not the first menu"
    );
}

#[gpui::test]
fn a_menu_opened_at_the_corner_stays_inside_the_window(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.cx.simulate_resize(size(px(800.), px(80.)));
    rig.cx.run_until_parked();
    rig.right_click(point(px(795.), px(75.)));
    let act = rig.act().expect("the menu is open");
    assert!(
        act.right() <= px(800.) && act.bottom() <= px(80.),
        "{act:?}"
    );
    assert!(act.left() < px(795.), "moved back in: {act:?}");
}

#[gpui::test]
fn a_wheel_while_it_is_open_scrolls_nothing_under_it(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    rig.wheel(point(px(600.), px(50.)));
    assert_eq!(rig.wheels.get(), 1);
    rig.right_click(point(px(100.), px(15.)));
    rig.wheel(point(px(600.), px(50.)));
    assert_eq!(rig.wheels.get(), 1);
}
