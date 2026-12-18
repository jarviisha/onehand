//! A box drawn: the pointer finds the words it is over, clicks take a
//! word or a line, a line slides to keep the caret in view, an area grows
//! with its rows, the keys move by row, and an input method's window finds
//! the caret.

use crate::field::state::{FieldState, Mode};
use gpui::{
    AppContext as _, Bounds, Context, Entity, EntityInputHandler as _, IntoElement, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, ParentElement as _, Pixels, Point, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

struct Holder {
    field: Entity<FieldState>,
    width: Pixels,
}

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(self.width).child(self.field.clone())
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    field: Entity<FieldState>,
}

fn rig<'a>(cx: &'a mut TestAppContext, mode: Mode, width: f32, text: &str) -> Rig<'a> {
    cx.update(|cx| {
        crate::init(cx);
        crate::field::state::bind_keys(cx);
    });
    let text = text.to_string();
    let (holder, cx) = cx.add_window_view(move |window, cx| {
        let field = cx.new(|cx| {
            let mut field = FieldState::new(mode, window, cx);
            field.set_default(&text);
            field
        });
        Holder {
            field,
            width: px(width),
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    let field = holder.read_with(cx, |holder, _| holder.field.clone());
    cx.update(|window, cx| {
        window.activate_window();
        let focus = field.read(cx).focus_handle_ref().clone();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    Rig { cx, field }
}

impl Rig<'_> {
    fn with<R>(&mut self, f: impl FnOnce(&mut FieldState, &mut Context<FieldState>) -> R) -> R {
        let field = self.field.clone();
        self.cx.update(|_, cx| field.update(cx, f))
    }

    fn point_for(&mut self, offset: usize) -> Point<Pixels> {
        self.with(|field, _| field.laid.as_ref().expect("drawn").point_for(offset))
    }

    fn line_height(&mut self) -> Pixels {
        self.with(|field, _| field.laid.as_ref().expect("drawn").line_height())
    }

    fn selected(&mut self) -> std::ops::Range<usize> {
        self.with(|field, _| field.selection.range.clone())
    }

    fn caret(&mut self) -> usize {
        self.with(|field, _| field.cursor())
    }

    fn press(&mut self, at: Point<Pixels>, clicks: usize, shift: bool) {
        let modifiers = Modifiers {
            shift,
            ..Modifiers::none()
        };
        self.cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: clicks,
            first_mouse: false,
        });
        self.cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: clicks,
        });
        self.cx.run_until_parked();
    }

    /// The middle of the caret's place before `offset`'s character.
    fn on(&mut self, offset: usize) -> Point<Pixels> {
        let half = self.line_height() / 2.;
        self.point_for(offset) + point(px(1.), half)
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn the_pointer_finds_the_words_it_is_over(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, 400., "hello world");
    for offset in [0, 3, 6, 11] {
        let at = rig.on(offset);
        rig.press(at, 1, false);
        assert_eq!(rig.caret(), offset);
    }
    let start = rig.on(2);
    rig.press(start, 1, false);
    let end = rig.on(8);
    rig.press(end, 1, true);
    assert_eq!(rig.selected(), 2..8, "shift extends");
}

#[gpui::test]
fn a_double_click_takes_a_word_and_a_triple_a_line(cx: &mut TestAppContext) {
    let mut rig = rig(
        cx,
        Mode::Area {
            grow: None,
            submit_on_enter: false,
        },
        400.,
        "xin chào bạn\nsecond line",
    );
    let at = rig.on(5);
    rig.press(at, 2, false);
    assert_eq!(rig.selected(), 4..9, "chào");
    let at = rig.on(17);
    rig.press(at, 3, false);
    assert_eq!(
        rig.selected(),
        16..27,
        "the second line, without its line end"
    );
}

#[gpui::test]
fn a_drag_selects_and_keeps_a_double_clicked_word(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, 400., "one two three");
    let from = rig.on(1);
    let to = rig.on(9);
    rig.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    rig.cx
        .simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    rig.cx
        .simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(rig.selected(), 1..9);

    let word = rig.on(5);
    rig.cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: word,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    let back = rig.on(1);
    rig.cx
        .simulate_mouse_move(back, MouseButton::Left, Modifiers::none());
    rig.cx
        .simulate_mouse_up(back, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(rig.selected(), 1..7, "back to the drag, two kept whole");
}

/// A drag let go outside the window, its release never heard, ends at the
/// next move with no button held: a later left drag elsewhere leaves the
/// field's selection be.
#[gpui::test]
fn a_drag_let_go_outside_ends_at_the_next_move(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, 400., "one two three");
    let (from, to) = (rig.on(1), rig.on(5));
    rig.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    rig.cx
        .simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    rig.cx.simulate_mouse_move(to, None, Modifiers::none());
    let far = rig.on(12);
    rig.cx
        .simulate_mouse_move(far, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(rig.selected(), 1..5);
}

#[gpui::test]
fn a_line_slides_to_keep_the_caret_in_view(cx: &mut TestAppContext) {
    let text = "a long line of words that runs far past the right edge of the box";
    let mut rig = rig(cx, Mode::Line, 120., text);
    rig.keys("end");
    let caret = rig.point_for(text.len());
    let right = rig.with(|field, _| field.scroll_x);
    assert!(right > px(0.), "slid");
    assert!(
        caret.x <= px(120.) - px(10.) + px(0.5),
        "the caret kept clear of the edge: {caret:?}"
    );
    rig.keys("home");
    assert_eq!(rig.with(|field, _| field.scroll_x), px(0.));
    // The pointer still finds the words once slid.
    rig.keys("end");
    let at = rig.on(text.len() - 3);
    rig.press(at, 1, false);
    assert_eq!(rig.caret(), text.len() - 3);
}

#[gpui::test]
fn an_area_grows_with_its_rows_then_scrolls(cx: &mut TestAppContext) {
    let mut rig = rig(
        cx,
        Mode::Area {
            grow: Some((2, 4)),
            submit_on_enter: false,
        },
        300.,
        "",
    );
    let line = rig.line_height();
    let height = |rig: &mut Rig| {
        let field = rig.field.clone();
        rig.cx
            .update(|_, cx| field.read(cx).scroll.bounds().size.height)
    };
    assert_eq!(height(&mut rig), line * 2., "the fewest rows");
    rig.keys("a enter b enter c");
    assert_eq!(height(&mut rig), line * 3.);
    rig.keys("enter d enter e enter f");
    assert_eq!(height(&mut rig), line * 4., "held at the most");
    let scrolled = rig.with(|field, _| field.scroll.offset().y);
    assert!(scrolled < px(0.), "scrolled to the caret");
    let head = rig.caret();
    let caret = rig.point_for(head);
    let shown = rig.with(|field, _| field.scroll.bounds());
    assert!(caret.y + line <= shown.bottom() + px(0.5), "caret in view");
}

#[gpui::test]
fn the_keys_move_by_row_keeping_the_column(cx: &mut TestAppContext) {
    let mut rig = rig(
        cx,
        Mode::Area {
            grow: Some((1, 8)),
            submit_on_enter: false,
        },
        400.,
        "abcdef\nab\nabcdef",
    );
    rig.with(|field, cx| field.select(5..5, cx));
    rig.cx.run_until_parked();
    rig.keys("down");
    assert_eq!(rig.caret(), 9, "the short line's end");
    rig.keys("down");
    assert_eq!(rig.caret(), 15, "the column kept");
    rig.keys("down");
    assert_eq!(rig.caret(), 15, "the last row: still");
    rig.keys("shift-down");
    assert_eq!(rig.selected(), 15..16, "a selection runs to the end");
    rig.keys("ctrl-home up");
    assert_eq!(rig.caret(), 0);
}

#[gpui::test]
fn an_input_method_finds_the_caret(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, 400., "abc");
    rig.keys("end");
    let field = rig.field.clone();
    let (bounds, index) = rig.cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            let any = Bounds::default();
            let bounds = field.bounds_for_range(1..3, any, window, cx);
            let at = field.laid.as_ref().expect("drawn").point_for(2);
            let index = field.character_index_for_point(at + point(px(1.), px(2.)), window, cx);
            (bounds, index)
        })
    });
    let bounds = bounds.expect("laid out");
    assert_eq!(bounds.origin, rig.point_for(1));
    assert_eq!(bounds.size.height, rig.line_height());
    assert_eq!(index, Some(2), "on the last character's left half");
}

#[gpui::test]
fn a_hidden_box_is_pointed_at_through_its_dots(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, 400., "pässword");
    rig.with(|field, cx| {
        field.masked = true;
        cx.notify()
    });
    rig.cx.run_until_parked();
    let at = rig.on(3);
    rig.press(at, 1, false);
    assert_eq!(rig.caret(), 3, "after the third character, ä two bytes");
    let at = rig.on(0);
    rig.press(at, 2, false);
    assert_eq!(rig.selected(), 0..9, "a double-click takes it all");
}

/// An area's lines as drawn, each with its first byte, against its text cut
/// at its line ends.
fn drawn_lines(rig: &mut Rig) -> [Vec<(usize, String)>; 2] {
    rig.with(|field, _| {
        let text = field.text.to_string();
        let mut start = 0;
        let want = text
            .split('\n')
            .map(|line| {
                let at = start;
                start += line.len() + 1;
                (at, line.replace('\r', " "))
            })
            .collect();
        let laid = field.laid.as_ref().expect("drawn");
        let drawn = laid
            .lines
            .iter()
            .map(|(start, _, line)| (*start, line.text.to_string()))
            .collect();
        [drawn, want]
    })
}

#[gpui::test]
fn an_edit_reshapes_its_lines_and_moves_the_rest(cx: &mut TestAppContext) {
    let area = Mode::Area {
        grow: Some((1, 4)),
        submit_on_enter: false,
    };
    let mut rig = rig(cx, area, 300., "one\ntwo\r\nthree\nfour");
    let check = |rig: &mut Rig, step: &str| {
        let [drawn, want] = drawn_lines(rig);
        assert_eq!(drawn, want, "after {step}");
    };
    check(&mut rig, "the start");
    rig.with(|field, cx| field.select(7..7, cx));
    rig.keys("x");
    check(&mut rig, "a key mid-text");
    rig.keys("enter");
    check(&mut rig, "a new line");
    rig.keys("backspace backspace");
    check(&mut rig, "two lines joined");
    rig.with(|field, cx| field.select(2..12, cx));
    rig.keys("y");
    check(&mut rig, "a selection across lines replaced");
    let field = rig.field.clone();
    rig.cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            use gpui::EntityInputHandler as _;
            field.replace_and_mark_text_in_range(None, "e\nê", None, window, cx);
        })
    });
    rig.cx.run_until_parked();
    check(&mut rig, "a composed word");
    rig.cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            use gpui::EntityInputHandler as _;
            field.unmark_text(window, cx);
        })
    });
    rig.cx.run_until_parked();
    check(&mut rig, "the word committed");
    // The lines last drawn are the front ones kept.
    let underlined = rig.with(|field, _| field.shaped.borrow()[0].marked.is_some());
    assert!(!underlined, "the lines shaped again without the underline");
    rig.with(|field, cx| field.set_value("a\nb", cx));
    rig.cx.run_until_parked();
    check(&mut rig, "a value set from outside");
}

#[gpui::test]
fn a_click_past_a_crlf_line_lands_before_its_end(cx: &mut TestAppContext) {
    let area = Mode::Area {
        grow: Some((1, 4)),
        submit_on_enter: false,
    };
    let mut rig = rig(cx, area, 300., "one\ntwo\r\nthree");
    let row = rig.on(4).y;
    rig.press(point(px(250.), row), 1, false);
    assert_eq!(rig.caret(), 7, "before the \\r, not inside the pair");
    rig.press(point(px(250.), row), 2, false);
    assert_eq!(rig.selected(), 4..7, "the word the line ends on");
}

#[gpui::test]
fn a_hidden_box_answers_an_input_method_before_it_is_drawn_again(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, 300., "");
    rig.with(|field, cx| {
        field.masked = true;
        cx.notify();
    });
    let field = rig.field.clone();
    let mark = |rig: &mut Rig, words: &'static str| {
        let field = field.clone();
        rig.cx.update(move |window, cx| {
            field.update(cx, |field, cx| {
                use gpui::EntityInputHandler as _;
                field.replace_and_mark_text_in_range(None, words, None, window, cx);
                let bounds = Bounds::new(point(px(0.), px(0.)), size(px(300.), px(20.)));
                field.bounds_for_range(2..2, bounds, window, cx)
            })
        })
    };
    mark(&mut rig, "a");
    rig.cx.run_until_parked();
    assert!(mark(&mut rig, "ab").is_some(), "no panic, a place");
}

/// A press read off a drawing older than the text lands on a character's
/// edge inside the text, never within a character.
#[gpui::test]
fn a_press_on_an_old_drawing_lands_on_a_characters_edge(cx: &mut TestAppContext) {
    let mut rig = rig(cx, Mode::Line, 400., "aaaa");
    let at = rig.point_for(2);
    let field = rig.field.clone();
    let caret = rig.cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.set_value("ế", cx);
            let down = MouseDownEvent {
                button: MouseButton::Left,
                position: at,
                modifiers: Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            };
            field.press(&down, window, cx);
            field.cursor()
        })
    });
    assert!("ế".is_char_boundary(caret), "caret at {caret}");
}
