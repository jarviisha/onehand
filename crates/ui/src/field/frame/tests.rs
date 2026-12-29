//! A box in its frame: the clear mark empties it as one step, a locked box
//! takes nothing, a paste can be kept out, and a right press puts the caret
//! under the pointer for the menu.

use super::{AreaField, Field};
use crate::Locked as _;
use crate::field::BoxEvent;
use crate::field::state::{FieldState, Mode};
use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, ParentElement as _, Pixels, Point, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use std::cell::RefCell;
use std::rc::Rc;

/// How wide the holder draws the box.
const WIDE: f32 = 300.;

type Draw = fn(Entity<FieldState>) -> AnyElement;

struct Holder {
    field: Entity<FieldState>,
    draw: Draw,
}

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(WIDE)).child((self.draw)(self.field.clone()))
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    field: Entity<FieldState>,
    told: Rc<RefCell<Vec<BoxEvent>>>,
}

fn rig<'a>(cx: &'a mut TestAppContext, mode: Mode, text: &str, draw: Draw) -> Rig<'a> {
    cx.update(|cx| {
        crate::init(cx);
        crate::field::state::bind_keys(cx);
    });
    let text = text.to_string();
    let told = Rc::new(RefCell::new(Vec::new()));
    let (holder, cx) = cx.add_window_view({
        let told = told.clone();
        move |window, cx| {
            let field = cx.new(|cx| {
                let mut field = FieldState::new(mode, window, cx);
                field.set_default(&text);
                field
            });
            cx.subscribe(&field, move |_, _, event: &BoxEvent, _| {
                if *event == BoxEvent::Change {
                    told.borrow_mut().push(*event)
                }
            })
            .detach();
            Holder { field, draw }
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    let field = holder.read_with(cx, |holder, _| holder.field.clone());
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    Rig { cx, field, told }
}

impl Rig<'_> {
    fn says(&mut self) -> String {
        let field = self.field.clone();
        self.cx.update(|_, cx| field.read(cx).value().to_string())
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut FieldState, &mut Context<FieldState>) -> R) -> R {
        let field = self.field.clone();
        self.cx.update(|_, cx| field.update(cx, f))
    }

    fn focused(&mut self) -> bool {
        let field = self.field.clone();
        self.cx
            .update(|window, cx| field.read(cx).focus_handle_ref().is_focused(window))
    }

    fn click(&mut self, button: MouseButton, at: Point<Pixels>) {
        let modifiers = Modifiers::none();
        self.cx.simulate_event(MouseDownEvent {
            button,
            position: at,
            modifiers,
            click_count: 1,
            first_mouse: false,
        });
        self.cx.simulate_event(MouseUpEvent {
            button,
            position: at,
            modifiers,
            click_count: 1,
        });
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn on(&mut self, offset: usize) -> Point<Pixels> {
        self.with(|field, _| {
            let laid = field.laid.as_ref().expect("drawn");
            laid.point_for(offset) + point(px(1.), laid.line_height() / 2.)
        })
    }
}

/// The middle of a box's clear mark: inside its edge and padding, half the
/// mark in from the end, halfway down a box at its own size.
fn the_mark() -> Point<Pixels> {
    point(px(WIDE - 1. - 10. - 6.), px(16.))
}

fn clearable(field: Entity<FieldState>) -> AnyElement {
    Field::new(field).with_clear().into_any_element()
}

fn locked(field: Entity<FieldState>) -> AnyElement {
    Field::new(field)
        .with_clear()
        .locked(true)
        .into_any_element()
}

#[gpui::test]
fn the_clear_mark_empties_the_box_as_one_step(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, "some words", clearable);
    assert!(!rig.focused());
    rig.click(MouseButton::Left, the_mark());
    assert_eq!(rig.says(), "");
    assert_eq!(*rig.told.borrow(), [BoxEvent::Change]);
    assert!(rig.focused(), "the keyboard is in the box it emptied");
    assert_eq!(rig.with(|field, _| field.cursor()), 0);
    rig.keys("ctrl-z");
    assert_eq!(rig.says(), "some words", "one undo brings it all back");
}

#[gpui::test]
fn a_locked_box_takes_no_press_and_no_key(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, "kept", locked);
    assert!(rig.with(|field, _| field.disabled));
    rig.click(MouseButton::Left, the_mark());
    let at = rig.on(1);
    rig.click(MouseButton::Left, at);
    rig.keys("x backspace");
    assert_eq!(rig.says(), "kept");
    assert!(rig.told.borrow().is_empty());
}

#[gpui::test]
fn a_box_unlocked_takes_keys_again(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, "", clearable);
    rig.with(|field, _| field.disabled = true);
    rig.cx.update(|window, _| window.refresh());
    rig.cx.run_until_parked();
    assert!(
        !rig.with(|field, _| field.disabled),
        "the frame says it is open"
    );
}

#[gpui::test]
fn a_paste_its_listener_takes_stays_out(cx: &mut TestAppContext) {
    fn taking(field: Entity<FieldState>) -> AnyElement {
        AreaField::new(field)
            .on_paste(|item, _, _| item.text().as_deref() == Some("image"))
            .into_any_element()
    }
    let area = Mode::Area {
        grow: Some((1, 4)),
        submit_on_enter: false,
    };
    let mut rig = rig(cx, area, "", taking);
    let at = rig.on(0);
    rig.click(MouseButton::Left, at);
    rig.cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("image".into()));
    rig.keys("ctrl-v");
    assert_eq!(rig.says(), "", "the listener took it");
    rig.cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("words".into()));
    rig.keys("ctrl-v");
    assert_eq!(rig.says(), "words");
}

#[gpui::test]
fn a_right_press_moves_the_caret_unless_on_the_selection(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, "one two three", clearable);
    rig.with(|field, cx| field.select(4..7, cx));
    let inside = rig.on(5);
    rig.click(MouseButton::Right, inside);
    assert_eq!(rig.with(|field, _| field.selection.range.clone()), 4..7);
    // The menu that opened closes first.
    rig.keys("escape");
    let outside = rig.on(10);
    rig.click(MouseButton::Right, outside);
    assert_eq!(rig.with(|field, _| field.selection.range.clone()), 10..10);
}

#[gpui::test]
fn an_unframed_box_keeps_its_mark_inside_its_padding(cx: &mut TestAppContext) {
    fn bare(field: Entity<FieldState>) -> AnyElement {
        let bare = Field::new(field)
            .unframed()
            .lead(div().w(px(12.)))
            .with_clear();
        div().h(px(24.)).child(bare).into_any_element()
    }
    let mut rig = rig(cx, Mode::Line, "words", bare);
    rig.click(MouseButton::Left, point(px(WIDE - 8. - 6.), px(12.)));
    assert_eq!(rig.says(), "");
}

#[gpui::test]
fn a_box_without_clear_ends_in_its_key(cx: &mut TestAppContext) {
    fn keyed(field: Entity<FieldState>) -> AnyElement {
        Field::new(field)
            .with_clear()
            .without_clear()
            .key_at_end(gpui::Keystroke::parse("ctrl-k").expect("a key"))
            .into_any_element()
    }
    let mut rig = rig(cx, Mode::Line, "words", keyed);
    rig.click(MouseButton::Left, the_mark());
    assert_eq!(rig.says(), "words");
}

#[gpui::test]
fn a_press_in_the_padding_reaches_the_words(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, "some words", clearable);
    rig.click(MouseButton::Left, point(px(3.), px(16.)));
    assert!(rig.focused());
    assert_eq!(rig.with(|field, _| field.cursor()), 0);
    // A mark an earlier press left, no frame having taken it off, is not
    // this press's.
    rig.with(|field, cx| {
        field.took_press = true;
        field.move_to(4, cx);
    });
    rig.click(MouseButton::Left, point(px(3.), px(16.)));
    assert_eq!(rig.with(|field, _| field.cursor()), 0);
}

#[gpui::test]
fn a_press_below_an_areas_rows_puts_the_caret_at_its_end(cx: &mut TestAppContext) {
    fn tall(field: Entity<FieldState>) -> AnyElement {
        AreaField::new(field).lines(10).into_any_element()
    }
    let area = Mode::Area {
        grow: None,
        submit_on_enter: false,
    };
    let mut rig = rig(cx, area, "one\ntwo", tall);
    rig.click(MouseButton::Left, point(px(100.), px(150.)));
    assert!(rig.focused());
    assert_eq!(rig.with(|field, _| field.cursor()), 7);
}
