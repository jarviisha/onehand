//! A field of code drawn in a window: its gutter, its rows' height at the
//! code's size and zoom, only the rows in view shaped, the view following
//! the caret with rows kept clear, the pointer and the keys finding rows
//! never drawn, and the runs a row is coloured in.

use super::{DIGITS, HIGHEST, NUMBER_GAP, PAD_LEFT, PAD_TOP, PLAIN_PAST, digits, number, runs};
use crate::field::element::RIGHT_ROOM;
use crate::field::state::{FieldState, Mode};
use gpui::{
    AppContext as _, Context, Entity, FontWeight, HighlightStyle, Hsla, IntoElement, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, ParentElement as _, Pixels, Point, Render,
    Styled as _, TestAppContext, TextRun, VisualTestContext, Window, div, point, px, size,
};

const WIDE: f32 = 400.;
const TALL: f32 = 300.;
const TEXT: f32 = 12.;
const ROW: f32 = TEXT * 1.5;
const BLACK: Hsla = Hsla {
    h: 0.,
    s: 0.,
    l: 0.,
    a: 1.,
};
const RED: Hsla = Hsla {
    h: 0.,
    s: 1.,
    l: 0.5,
    a: 1.,
};

struct Holder {
    field: Entity<FieldState>,
}

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(WIDE))
            .h(px(TALL))
            .text_size(gpui::rems(TEXT / 16.))
            .child(self.field.clone())
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    field: Entity<FieldState>,
}

fn rig<'a>(cx: &'a mut TestAppContext, text: &str) -> Rig<'a> {
    cx.update(|cx| {
        crate::init(cx);
        crate::field::state::bind_keys(cx);
    });
    let text = text.to_string();
    let (holder, cx) = cx.add_window_view(move |window, cx| {
        let field = cx.new(|cx| {
            let mut field = FieldState::new(Mode::Code, window, cx);
            field.set_default(&text);
            field.hold_code("rust", cx);
            field
        });
        Holder { field }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    let field = holder.read_with(cx, |holder, _| holder.field.clone());
    cx.update(|window, cx| {
        window.activate_window();
        let focus = field.read(cx).focus_handle_ref().clone();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    let mut rig = Rig { cx, field };
    // The second frame reads the view the first one drew.
    rig.redraw();
    rig
}

impl Rig<'_> {
    fn redraw(&mut self) {
        let field = self.field.clone();
        self.cx
            .update(|_, cx| field.update(cx, |_, cx| cx.notify()));
        self.cx.run_until_parked();
    }

    fn read<R>(&mut self, f: impl FnOnce(&FieldState) -> R) -> R {
        let field = self.field.clone();
        self.cx.update(|_, cx| f(field.read(cx)))
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn offset(&mut self) -> Point<Pixels> {
        self.read(|state| state.scroll.offset())
    }

    fn caret(&mut self) -> usize {
        self.read(|state| state.cursor())
    }

    fn click(&mut self, at: Point<Pixels>) {
        let event = MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        };
        self.cx.simulate_event(event);
        self.cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count: 1,
        });
        self.cx.run_until_parked();
    }

    /// The width `digits` digits are shaped at, in the code's letters.
    fn digits_wide(&mut self, digits: usize) -> Pixels {
        self.cx.update(|window, _| {
            let run = TextRun {
                len: digits,
                font: window.text_style().font(),
                color: BLACK,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line("+".repeat(digits).into(), px(TEXT), &[run], None)
                .width
        })
    }
}

fn lines(count: usize) -> String {
    (0..count)
        .map(|n| format!("let x{n} = {n};"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_gutter_holds_three_to_seven_digits() {
    assert_eq!(digits(0), DIGITS.0);
    assert_eq!(digits(999), 3);
    assert_eq!(digits(1000), 4);
    assert_eq!(digits(9_999_999), 7);
    assert_eq!(digits(10_000_000), DIGITS.1);
    assert_eq!(number(0), 1);
    assert_eq!(number(HIGHEST), HIGHEST);
}

#[gpui::test]
fn the_code_starts_after_the_gutter_in_rows_a_size_and_a_half_tall(cx: &mut TestAppContext) {
    let mut rig = rig(cx, &lines(1000));
    let wide = rig.digits_wide(4);
    let (view, first, second, row) = rig.read(|state| {
        let laid = state.laid.as_ref().unwrap();
        let second = state.text.row_start(1);
        (
            state.scroll.bounds(),
            laid.point_for(0),
            laid.point_for(second),
            laid.line_height(),
        )
    });
    assert_eq!(row, px(ROW));
    assert_eq!(second.y - first.y, px(ROW));
    assert_eq!(first.x - view.left(), PAD_LEFT + wide + NUMBER_GAP);
    assert_eq!(first.y - view.top(), PAD_TOP);
}

#[gpui::test]
fn it_scrolls_to_half_a_view_past_the_last_row(cx: &mut TestAppContext) {
    let mut rig = rig(cx, &lines(1000));
    let (most, shown) = rig.read(|state| (state.scroll.max_offset(), state.scroll.bounds().size));
    let content = PAD_TOP + px(ROW) * 1000. + px(TALL / 2.);
    assert_eq!(shown.height, px(TALL));
    assert_eq!(most.y, content - px(TALL));
    // No row is wider than the view: nothing to scroll sideways.
    assert_eq!(most.x, px(0.));
}

#[gpui::test]
fn only_the_rows_in_view_are_shaped(cx: &mut TestAppContext) {
    let mut rig = rig(cx, &lines(20_000));
    let in_view = (TALL / ROW).ceil() as usize + 1;
    let shaped = rig.read(|state| state.laid.as_ref().unwrap().code_rows().unwrap().shaped());
    assert!(shaped <= in_view, "{shaped} rows shaped, {in_view} in view");
    rig.keys("ctrl-end");
    let shaped = rig.read(|state| state.laid.as_ref().unwrap().code_rows().unwrap().shaped());
    assert!(shaped <= in_view + 1, "{shaped} rows shaped at the end");
}

#[gpui::test]
fn the_view_follows_the_caret_with_a_row_clear(cx: &mut TestAppContext) {
    let mut rig = rig(cx, &lines(1000));
    rig.keys("ctrl-end");
    // Fewer than 24 rows in view: one row is kept clear under the caret.
    let bottom = PAD_TOP + px(ROW) * 1000.;
    assert_eq!(rig.offset().y, -(bottom - (px(TALL) - px(ROW))));
    // The caret's row is drawn where the view now is.
    let (caret, view) = rig.read(|state| {
        let laid = state.laid.as_ref().unwrap();
        (laid.point_for(state.cursor()), state.scroll.bounds())
    });
    assert_eq!(caret.y + px(ROW), view.bottom() - px(ROW));
    rig.keys("ctrl-home");
    assert_eq!(rig.offset(), point(px(0.), px(0.)));
}

#[gpui::test]
fn a_long_row_slides_to_keep_the_caret_clear_of_the_right(cx: &mut TestAppContext) {
    let mut rig = rig(cx, &"x".repeat(300));
    rig.keys("end");
    let (caret, view, most) = rig.read(|state| {
        let laid = state.laid.as_ref().unwrap();
        (
            laid.point_for(state.cursor()),
            state.scroll.bounds(),
            state.scroll.max_offset(),
        )
    });
    assert!(rig.offset().x < px(0.));
    // Layout rounds the code's width to the pixel.
    let clear = view.right() - RIGHT_ROOM - caret.x;
    assert!(clear.abs() < px(0.5), "{clear:?} clear of the room");
    // Scrolled to its end, the room after the last character and no more.
    assert_eq!(-rig.offset().x, most.x);
    rig.keys("home");
    assert_eq!(rig.offset().x, px(0.));
}

#[gpui::test]
fn the_keys_and_the_pointer_reach_rows_never_drawn(cx: &mut TestAppContext) {
    let mut rig = rig(cx, &lines(1000));
    let page = (TALL / ROW).floor() as usize;
    rig.keys("pagedown");
    let row = rig.read(|state| state.text.row_of(state.cursor()));
    assert_eq!(row, page);
    rig.keys("pagedown down");
    let row = rig.read(|state| state.text.row_of(state.cursor()));
    assert_eq!(row, page * 2 + 1);
    // A click on the row under the pointer, scrolled as the view now is.
    let (view, target) = rig.read(|state| {
        let laid = state.laid.as_ref().unwrap();
        let start = state.text.row_start(page * 2 - 3);
        (state.scroll.bounds(), laid.point_for(start))
    });
    assert!(view.contains(&target));
    rig.click(target + point(px(1.), px(ROW / 2.)));
    let row = rig.read(|state| state.text.row_of(state.cursor()));
    assert_eq!(row, page * 2 - 3);
    // In the gutter, the row's start.
    rig.keys("end");
    rig.click(point(view.left() + px(2.), target.y + px(ROW / 2.)));
    let (caret, start) = rig.read(|state| (state.cursor(), state.text.row_start(page * 2 - 3)));
    assert_eq!(caret, start);
}

#[gpui::test]
fn rows_follow_the_zoom(cx: &mut TestAppContext) {
    let mut rig = rig(cx, &lines(10));
    rig.cx.update(|window, _| window.set_rem_size(px(24.)));
    rig.redraw();
    let row = rig.read(|state| state.laid.as_ref().unwrap().line_height());
    assert_eq!(row, px(ROW * 1.5));
    let _ = rig.caret();
}

#[test]
fn a_row_is_coloured_where_its_styles_say() {
    let base = TextRun {
        len: 0,
        font: gpui::font("Mono"),
        color: BLACK,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let red = RED;
    let bold = HighlightStyle {
        color: Some(red),
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    // A row at bytes 10..20; a style before it, one across its start, one
    // inside, one past its end; a word composed in its middle.
    let styles = [(0..4, bold), (8..12, bold), (14..16, bold), (19..30, bold)];
    let laid = runs(&base, 10..20, &styles, Some(&(15..17)));
    let shape: Vec<_> = laid
        .iter()
        .map(|run| (run.len, run.color == red, run.underline.is_some()))
        .collect();
    assert_eq!(
        shape,
        [
            (2, true, false),
            (2, false, false),
            (1, true, false),
            (1, true, true),
            (1, false, true),
            (2, false, false),
            (1, true, false),
        ]
    );
    assert_eq!(laid[0].font.weight, FontWeight::BOLD);
    assert_eq!(laid.iter().map(|run| run.len).sum::<usize>(), 10);
    // Past the plain length, one run and no colour.
    let long = runs(&base, 0..PLAIN_PAST + 1, &styles, None);
    assert_eq!(long.len(), 1);
    assert_eq!(long[0].color, BLACK);
}

#[gpui::test]
fn the_view_widens_as_a_row_is_typed_and_narrows_when_it_goes(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "ab\ncd");
    rig.keys("end");
    rig.cx.simulate_input(&"x".repeat(80));
    rig.redraw();
    let wide = rig.read(|state| state.scroll.max_offset().x);
    assert!(wide > px(0.), "typing past the view widens it");
    rig.keys("ctrl-z");
    rig.redraw();
    assert_eq!(rig.read(|state| state.scroll.max_offset().x), px(0.));
}

/// Words taken off a row other than the widest leave the widest as it was
/// measured; taken off the widest, or a line break taken, every row is
/// looked at again.
#[gpui::test]
fn a_row_narrowed_keeps_the_widest_unless_it_was_the_widest(cx: &mut TestAppContext) {
    let wide = format!("ab\ncd\n{}\nef", "x".repeat(80));
    let mut rig = rig(cx, &wide);
    // A width no row has: kept, it shows; looked at again, it goes.
    let mark = |rig: &mut Rig| {
        rig.read(|state| {
            let code = state.code.as_ref().expect("code");
            let kept = code.widest.get().expect("measured");
            code.widest.set(Some(super::Widest {
                width: px(5000.),
                ..kept
            }));
        })
    };
    let far = |rig: &mut Rig| rig.read(|state| state.scroll.max_offset().x) > px(4000.);
    mark(&mut rig);
    rig.keys("ctrl-end backspace");
    rig.redraw();
    assert!(far(&mut rig), "a row not the widest narrowed");
    rig.keys("up backspace");
    rig.redraw();
    assert!(!far(&mut rig), "the widest narrowed");
    // Two short rows above the widest joined: it stands a row higher.
    mark(&mut rig);
    rig.keys("up home backspace");
    rig.redraw();
    assert!(!far(&mut rig), "a line break taken");
}
