//! A box's editing state with keys pressed in a window: what each key does,
//! what it passes on, what the box tells, undo, a composition, the clipboard
//! and the caret's blink.

use super::{FieldState, Mode};
use crate::field::BoxEvent;
use gpui::{
    AppContext as _, Context, Entity, EntityInputHandler as _, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, TestAppContext,
    VisualTestContext, Window, div,
};
use std::cell::RefCell;
use std::rc::Rc;

/// What reached the box's holder: the keys it passed on and its events.
#[derive(Default)]
struct Heard {
    passed: Vec<&'static str>,
    events: Vec<BoxEvent>,
}

struct Holder {
    field: Entity<FieldState>,
    heard: Rc<RefCell<Heard>>,
}

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let h = &self.heard;
        div()
            .on_action::<super::keys::Escape>(heard("escape", h))
            .on_action::<super::keys::Enter>(heard("enter", h))
            .on_action::<super::keys::Backspace>(heard("backspace", h))
            .on_action::<super::keys::Left>(heard("left", h))
            .on_action::<super::keys::Right>(heard("right", h))
            .on_action::<super::keys::Tab>(heard("tab", h))
            .child(self.field.clone())
    }
}

/// A listener noting that `name` passed on to the holder.
fn heard<A: gpui::Action>(
    name: &'static str,
    heard: &Rc<RefCell<Heard>>,
) -> impl Fn(&A, &mut Window, &mut gpui::App) + 'static {
    let heard = heard.clone();
    move |_, _, _| heard.borrow_mut().passed.push(name)
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    field: Entity<FieldState>,
    heard: Rc<RefCell<Heard>>,
}

fn rig(cx: &mut TestAppContext, mode: Mode) -> Rig<'_> {
    cx.update(|cx| {
        crate::init(cx);
        super::bind_keys(cx);
    });
    let heard = Rc::new(RefCell::new(Heard::default()));
    let (holder, cx) = cx.add_window_view({
        let heard = heard.clone();
        move |window, cx| {
            let field = cx.new(|cx| FieldState::new(mode, window, cx));
            let told = heard.clone();
            cx.subscribe(&field, move |_, _, event: &BoxEvent, _| {
                told.borrow_mut().events.push(*event)
            })
            .detach();
            Holder { field, heard }
        }
    });
    let field = holder.read_with(cx, |holder, _| holder.field.clone());
    cx.update(|window, cx| {
        // Focus is told only in an active window.
        window.activate_window();
        let focus = field.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    heard.borrow_mut().events.clear();
    Rig { cx, field, heard }
}

const AREA: Mode = Mode::Area {
    grow: Some((1, 8)),
    submit_on_enter: false,
};

impl Rig<'_> {
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn type_text(&mut self, words: &str) {
        let field = self.field.clone();
        self.cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                field.replace_text_in_range(None, words, window, cx)
            })
        });
        self.cx.run_until_parked();
    }

    fn mark(&mut self, words: &str) {
        let field = self.field.clone();
        self.cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                field.replace_and_mark_text_in_range(None, words, None, window, cx)
            })
        });
        self.cx.run_until_parked();
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut FieldState, &mut Context<FieldState>) -> R) -> R {
        let field = self.field.clone();
        self.cx.update(|_, cx| field.update(cx, f))
    }

    fn says(&mut self) -> String {
        self.with(|field, _| field.value().to_string())
    }

    fn caret(&mut self) -> usize {
        self.with(|field, _| field.cursor())
    }

    fn passed(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.heard.borrow_mut().passed)
    }

    fn events(&self) -> Vec<BoxEvent> {
        std::mem::take(&mut self.heard.borrow_mut().events)
    }
}

#[gpui::test]
fn typing_and_backspace_edit_and_tell(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.type_text("chào");
    assert_eq!(rig.says(), "chào");
    assert_eq!(rig.events(), [BoxEvent::Change]);
    rig.keys("backspace backspace");
    assert_eq!(rig.says(), "ch");
    assert_eq!(rig.events(), [BoxEvent::Change, BoxEvent::Change]);
    assert!(rig.passed().is_empty());
}

#[gpui::test]
fn keys_at_the_edges_pass_on(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.keys("backspace left");
    assert_eq!(rig.passed(), ["backspace", "left"]);
    rig.type_text("ab");
    rig.keys("right");
    assert_eq!(rig.passed(), ["right"]);
    rig.keys("left left");
    assert_eq!(rig.caret(), 0);
    assert!(rig.passed().is_empty());
}

#[gpui::test]
fn the_box_keys_win_over_the_librarys(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.type_text("one two");
    rig.keys("ctrl-a backspace");
    assert_eq!(rig.says(), "");
    rig.keys("ctrl-z");
    assert_eq!(rig.says(), "one two");
    rig.keys("ctrl-y");
    assert_eq!(rig.says(), "");
}

#[gpui::test]
fn enter_in_a_line_tells_and_passes_on(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.type_text("go");
    rig.events();
    rig.keys("enter");
    assert_eq!(rig.passed(), ["enter"]);
    assert_eq!(
        rig.events(),
        [BoxEvent::Enter {
            secondary: false,
            shift: false
        }]
    );
    assert_eq!(rig.says(), "go");
}

#[gpui::test]
fn enter_in_an_area_starts_a_line_and_still_tells(cx: &mut TestAppContext) {
    let mut rig = rig(cx, AREA);
    rig.type_text("a");
    rig.events();
    rig.keys("enter");
    assert_eq!(rig.says(), "a\n");
    assert!(rig.passed().is_empty());
    assert_eq!(
        rig.events(),
        [
            BoxEvent::Change,
            BoxEvent::Enter {
                secondary: false,
                shift: false
            }
        ]
    );
}

#[gpui::test]
fn submit_on_enter_sends_and_shift_enter_starts_a_line(cx: &mut TestAppContext) {
    let mut rig = rig(
        cx,
        Mode::Area {
            grow: Some((1, 8)),
            submit_on_enter: true,
        },
    );
    rig.type_text("hi");
    rig.keys("enter");
    assert_eq!(rig.says(), "hi", "the text stays for the send to read");
    assert_eq!(rig.passed(), ["enter"]);
    rig.keys("shift-enter");
    assert_eq!(rig.says(), "hi\n");
    assert!(rig.passed().is_empty());
}

/// Escape passes on and leaves a composition to the input method: its next
/// preedit replaces the word, not lands beside it.
#[gpui::test]
fn escape_leaves_a_composition_and_always_passes_on(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.mark("việ");
    assert!(rig.events().is_empty(), "a mark tells no change");
    rig.keys("escape");
    assert_eq!(rig.passed(), ["escape"]);
    rig.mark("việt");
    assert_eq!(
        rig.says(),
        "việt",
        "the next preedit takes the word's place"
    );
    rig.keys("escape");
    assert_eq!(rig.passed(), ["escape"]);
}

#[gpui::test]
fn a_composed_word_is_read_and_undone_as_one(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.type_text("ab ");
    rig.events();
    rig.mark("v");
    rig.mark("vi");
    rig.mark("việ");
    assert_eq!(rig.says(), "ab việ");
    assert_eq!(rig.caret(), "ab việ".len(), "the caret at the mark's end");
    rig.type_text("việt");
    assert_eq!(rig.says(), "ab việt");
    assert_eq!(rig.events(), [BoxEvent::Change], "told once, at the commit");
    rig.keys("ctrl-z");
    assert_eq!(rig.says(), "ab ");
    rig.keys("ctrl-z");
    assert_eq!(rig.says(), "");
}

#[gpui::test]
fn text_set_from_outside_tells_nothing_and_forgets_undo(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.type_text("typed");
    rig.events();
    rig.with(|field, cx| field.set_value("a\nb", cx));
    assert_eq!(rig.says(), "ab", "a line keeps no line ends");
    assert_eq!(rig.caret(), 2, "a line's caret at the end");
    assert!(rig.events().is_empty());
    rig.keys("ctrl-z");
    assert_eq!(rig.says(), "ab");
    rig.with(|field, _| field.mode = AREA);
    rig.with(|field, cx| field.set_value("x\ny", cx));
    assert_eq!(rig.caret(), 0, "an area's caret at the start");
}

#[gpui::test]
fn the_text_to_begin_with_puts_the_caret_first(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.with(|field, _| field.set_default("a\nb"));
    assert_eq!(rig.says(), "ab");
    assert_eq!(rig.caret(), 0);
    assert!(rig.events().is_empty());
    rig.keys("ctrl-z");
    assert_eq!(rig.says(), "ab", "nothing to undo");
}

#[gpui::test]
fn an_insert_leaves_the_selected_words(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.type_text("abcd");
    rig.with(|field, cx| field.select(1..3, cx));
    rig.with(|field, cx| field.insert("X", cx));
    assert_eq!(rig.says(), "abcXd");
    assert_eq!(rig.caret(), 4);
}

#[gpui::test]
fn a_selection_is_held_on_boundaries_and_may_run_back(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.type_text("aệb");
    rig.with(|field, cx| field.select(2..3, cx));
    assert_eq!(rig.with(|field, _| field.selection.range.clone()), 1..4);
    // A range given end first.
    let back = std::ops::Range { start: 5, end: 0 };
    rig.with(|field, cx| field.select(back, cx));
    let (range, reversed) =
        rig.with(|field, _| (field.selection.range.clone(), field.selection.reversed));
    assert_eq!((range, reversed), (0..5, true));
    assert_eq!(rig.caret(), 0, "the head is first");
    rig.with(|field, cx| field.select(99..99, cx));
    assert_eq!(rig.caret(), 5);
}

#[gpui::test]
fn a_cursor_set_by_line_counts_characters_and_takes_the_keyboard(cx: &mut TestAppContext) {
    let mut rig = rig(cx, AREA);
    rig.type_text("ab\nViệt nam");
    let focus = rig.with(|field, cx| field.focus_handle(cx));
    rig.cx.update(|window, cx| window.blur(cx));
    let field = rig.field.clone();
    rig.cx
        .update(|window, cx| field.update(cx, |field, cx| field.set_cursor(1, 4, window, cx)));
    assert_eq!(rig.caret(), 3 + "Việt".len());
    assert!(rig.cx.update(|window, _| focus.is_focused(window)));
}

#[gpui::test]
fn copy_cut_and_paste_go_through_the_clipboard(cx: &mut TestAppContext) {
    let mut rig = rig(cx, AREA);
    rig.type_text("one two");
    rig.with(|field, cx| field.select(0..3, cx));
    rig.keys("ctrl-c right ctrl-v");
    assert_eq!(rig.says(), "oneone two");
    rig.with(|field, cx| field.select(3..6, cx));
    rig.keys("ctrl-x");
    assert_eq!(rig.says(), "one two");
    rig.cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("a\r\nb".into()));
    rig.keys("ctrl-v");
    assert_eq!(rig.says(), "onea\r\nb two", "an area keeps what is pasted");
}

#[gpui::test]
fn a_line_pastes_without_line_ends(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("a\r\nb\nc".into()));
    rig.keys("ctrl-v");
    assert_eq!(rig.says(), "abc");
}

#[gpui::test]
fn a_hidden_box_keeps_its_words_off_the_clipboard(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.with(|field, _| field.masked = true);
    rig.type_text("se cret");
    rig.cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("before".into()));
    rig.keys("ctrl-a ctrl-c ctrl-x");
    assert_eq!(rig.says(), "se cret", "cut refused");
    let held = rig.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(held.as_deref(), Some("before"));
    rig.keys("end ctrl-left");
    assert_eq!(rig.caret(), 0, "a word step takes all of it");
    rig.with(|field, cx| field.insert("😀", cx));
    let field = rig.field.clone();
    let told = rig.cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.text_for_range(0..20, &mut None, window, cx)
        })
    });
    assert_eq!(
        told.as_deref(),
        Some("•••••••••"),
        "the input method is told dots"
    );
}

#[gpui::test]
fn tab_passes_on_from_a_line_and_a_growing_area(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.keys("tab");
    assert_eq!(rig.passed(), ["tab"]);
    rig.with(|field, cx| {
        field.mode = AREA;
        cx.notify()
    });
    rig.keys("tab");
    assert_eq!(rig.passed(), ["tab"]);
    assert_eq!(rig.says(), "");
}

#[gpui::test]
fn tab_indents_in_an_area_that_does_not_grow(cx: &mut TestAppContext) {
    let mut rig = rig(
        cx,
        Mode::Area {
            grow: None,
            submit_on_enter: false,
        },
    );
    rig.type_text("a\nb");
    rig.keys("tab");
    assert_eq!(rig.says(), "a\nb  ", "two spaces at the caret");
    rig.keys("ctrl-z");
    rig.with(|field, cx| field.select(0..3, cx));
    rig.keys("tab");
    assert_eq!(rig.says(), "  a\n  b", "each touched line");
    rig.keys("shift-tab");
    assert_eq!(rig.says(), "a\nb");
    assert!(rig.passed().is_empty());
    // A selection ending in the blanks taken off goes to its line's start.
    rig.with(|field, cx| field.set_value("  a\n  b", cx));
    rig.with(|field, cx| field.select(0..5, cx));
    rig.keys("shift-tab");
    assert_eq!(rig.says(), "a\nb");
    assert_eq!(rig.with(|field, _| field.selection.range.clone()), 0..2);
}

/// A block indented, undone and done again, comes back selected whole.
#[gpui::test]
fn a_block_indented_comes_back_selected_on_redo(cx: &mut TestAppContext) {
    let mut rig = rig(
        cx,
        Mode::Area {
            grow: None,
            submit_on_enter: false,
        },
    );
    rig.type_text("a\nb");
    rig.with(|field, cx| field.select(0..3, cx));
    rig.keys("tab");
    let indented = rig.with(|field, _| field.selection.range.clone());
    assert_eq!(rig.says(), "  a\n  b");
    rig.keys("ctrl-z");
    rig.keys("ctrl-y");
    assert_eq!(rig.says(), "  a\n  b");
    assert_eq!(rig.with(|field, _| field.selection.range.clone()), indented);
}

#[gpui::test]
fn an_edit_mid_composition_is_a_step_of_its_own(cx: &mut TestAppContext) {
    let mut rig = rig(cx, AREA);
    rig.mark("a");
    rig.with(|field, cx| field.insert("x", cx));
    rig.mark("b");
    assert_eq!(rig.says(), "axb");
    rig.keys("ctrl-z");
    assert_eq!(rig.says(), "ax", "the word composed after the edit, alone");
}

#[gpui::test]
fn a_locked_box_takes_no_edit(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    rig.type_text("kept");
    rig.with(|field, cx| {
        field.disabled = true;
        cx.notify()
    });
    rig.type_text("more");
    rig.keys("backspace");
    assert_eq!(rig.says(), "kept");
    assert_eq!(rig.passed(), ["backspace"]);
}

#[gpui::test]
fn the_box_tells_when_it_takes_and_gives_up_the_keyboard(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    let focus = rig.with(|field, cx| field.focus_handle(cx));
    // Focus is told as the window is drawn.
    rig.cx.update(|window, cx| {
        window.blur(cx);
        window.refresh();
    });
    rig.cx.run_until_parked();
    rig.cx.update(|window, cx| {
        window.focus(&focus, cx);
        window.refresh();
    });
    rig.cx.run_until_parked();
    assert_eq!(rig.events(), [BoxEvent::Blur, BoxEvent::Focus]);
}

#[gpui::test]
fn the_caret_shows_holds_after_a_key_then_blinks(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line);
    let wait = |rig: &mut Rig, time| {
        rig.cx.executor().advance_clock(time);
        rig.cx.run_until_parked();
        let field = rig.field.clone();
        rig.cx
            .update(|window, cx| field.read(cx).caret_shown(window))
    };
    assert!(wait(&mut rig, std::time::Duration::ZERO), "shown on focus");
    assert!(!wait(&mut rig, super::BLINK), "then it blinks");
    assert!(wait(&mut rig, super::BLINK));
    rig.type_text("a");
    assert!(
        wait(&mut rig, super::HOLD / 2),
        "a key shows it, held still"
    );
    assert!(
        !wait(&mut rig, super::HOLD / 2),
        "the blink goes on after the hold"
    );
    assert!(wait(&mut rig, super::BLINK));
    rig.cx.update(|window, cx| window.blur(cx));
    assert!(
        !wait(&mut rig, std::time::Duration::ZERO),
        "gone with the keyboard"
    );
}
