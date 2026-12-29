//! A picker's row: the row its keys are on, the value in force and the
//! keyboard's own ring are three marks, any of them together.

use super::picker_row;
use crate::Layout as _;
use gpui::{
    Context, InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px, rems,
};

#[derive(Clone, Copy)]
struct Row {
    highlighted: bool,
    selected: bool,
    wraps: bool,
}

const REST: Row = Row {
    highlighted: false,
    selected: false,
    wraps: false,
};

impl Render for Row {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = picker_row("row", self.highlighted, cx)
            .selected(self.selected)
            .debug_selector(|| "row".into())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .debug_selector(|| "words".into())
                    .child("a candidate whose name runs past the list it stands in"),
            );
        div().w(rems(12.)).v_flex().child(match self.wraps {
            true => row.choice(true).wraps(),
            false => row,
        })
    }
}

fn drawn(row: Row, rem: f32, cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(move |window, _| {
        window.set_rem_size(px(rem));
        row
    });
    cx.run_until_parked();
    cx
}

/// The value in force is checked whether or not the keys are on it, and the
/// keys alone check nothing.
#[gpui::test]
fn the_value_in_force_is_checked_under_the_keys_or_not(cx: &mut TestAppContext) {
    for highlighted in [false, true] {
        for selected in [false, true] {
            let row = Row {
                highlighted,
                selected,
                ..REST
            };
            let checked = drawn(row, 16., cx).debug_bounds("picker-check").is_some();
            assert_eq!(checked, selected, "highlighted {highlighted}");
        }
    }
}

/// The keys' row is held as one, and stays so while it refuses.
#[gpui::test]
fn the_keys_row_keeps_its_fill_while_it_refuses(cx: &mut TestAppContext) {
    use crate::button::{Held, Variant};
    cx.update(|cx| {
        crate::init(cx);
        assert!(picker_row("on", true, cx).row.is_highlighted());
        assert!(!picker_row("off", false, cx).row.is_highlighted());
        let p = crate::Paint::palette(cx);
        let keys = Variant::Ghost.held(Held::Highlighted, &p).bg;
        let refusing = |held| Variant::Ghost.refusing(held, &p).bg;
        assert_eq!(refusing(Some(Held::Highlighted)), keys);
        assert_eq!(refusing(None), p.transparent);
    });
}

/// Its check keeps its whole room inside the row, the words giving way to it.
#[gpui::test]
fn a_long_name_leaves_the_check_its_room(cx: &mut TestAppContext) {
    for rem in [16., 24.] {
        let row = Row {
            selected: true,
            ..REST
        };
        let cx = drawn(row, rem, cx);
        let bounds = |cx: &mut VisualTestContext, name| cx.debug_bounds(name).expect("drawn");
        let (row, words, check) = (
            bounds(cx, "row"),
            bounds(cx, "words"),
            bounds(cx, "picker-check"),
        );
        assert_eq!(row.size.width, px(12. * rem));
        assert_eq!(row.size.height, crate::tokens::ROW_H.to_pixels(px(rem)));
        assert!(words.right() + px(0.5 * rem) <= check.left());
        assert!(check.right() <= row.right());
    }
}

/// An answer's row grows with its words, and marks its choice in place of
/// the check.
#[gpui::test]
fn an_answers_row_grows_with_its_words(cx: &mut TestAppContext) {
    let row = Row {
        selected: true,
        wraps: true,
        ..REST
    };
    let cx = drawn(row, 16., cx);
    let row = cx.debug_bounds("row").expect("row");
    let words = cx.debug_bounds("words").expect("words");
    assert!(row.size.height > crate::tokens::ROW_H.to_pixels(px(16.)));
    assert!(words.top() >= row.top() && words.bottom() <= row.bottom());
    assert!(cx.debug_bounds("picker-check").is_none());
}

/// Reached by Tab, a row shows its ring whatever fill it stands on: the
/// keyboard's own place is told from the row the list's keys are on.
#[gpui::test]
fn a_picker_row_holding_the_keyboard_shows_its_ring(cx: &mut TestAppContext) {
    for highlighted in [false, true] {
        let row = Row {
            highlighted,
            ..REST
        };
        let cx = drawn(row, 16., cx);
        assert!(cx.debug_bounds("focus-ring").is_none());
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse("tab").expect("a key"),
            is_held: false,
            prefer_character_input: false,
        });
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("focus-ring"), cx.debug_bounds("row"));
    }
}
