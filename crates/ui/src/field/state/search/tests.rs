//! Find and replace in a field of code, by its keys in a window: what is
//! found, moving between matches, closing, replacing one and all, and a
//! field read only.

use super::super::{FieldState, Mode};
use super::{find, refind};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

struct Holder {
    field: Entity<FieldState>,
}

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(600.))
            .h(px(300.))
            .text_size(px(12.))
            .child(self.field.clone())
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    field: Entity<FieldState>,
}

fn rig<'a>(cx: &'a mut TestAppContext, text: &str, read_only: bool) -> Rig<'a> {
    cx.update(|cx| {
        crate::init(cx);
        super::super::bind_keys(cx);
    });
    let text = text.to_string();
    let (holder, cx) = cx.add_window_view(move |window, cx| {
        let field = cx.new(|cx| {
            let mut field = FieldState::new(Mode::Code, window, cx);
            field.set_default(&text);
            field.hold_code("rust", cx);
            field.read_only = read_only;
            field
        });
        Holder { field }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    let field = holder.read_with(cx, |holder, _| holder.field.clone());
    cx.update(|window, cx| {
        window.activate_window();
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    Rig { cx, field }
}

impl Rig<'_> {
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn typed(&mut self, words: &str) {
        self.cx.simulate_input(words);
        self.cx.run_until_parked();
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut FieldState, &mut Context<FieldState>) -> R) -> R {
        let field = self.field.clone();
        let out = self.cx.update(|_, cx| field.update(cx, f));
        self.cx.run_until_parked();
        out
    }

    fn read<R>(&mut self, f: impl FnOnce(&FieldState, &gpui::App) -> R) -> R {
        let field = self.field.clone();
        self.cx.update(|_, cx| f(field.read(cx), cx))
    }

    /// The matches, and which one is current.
    fn found(&mut self) -> (Vec<std::ops::Range<usize>>, usize) {
        self.read(|state, _| {
            let search = state.search.as_ref().expect("opened");
            (search.matches.clone(), search.current)
        })
    }

    fn open(&mut self) -> bool {
        self.read(|state, _| state.search.as_ref().is_some_and(|search| search.open))
    }

    fn text(&mut self) -> String {
        self.read(|state, _| state.value().to_string())
    }

    fn in_code(&mut self) -> bool {
        let field = self.field.clone();
        self.cx
            .update(|window, cx| field.read(cx).focus.is_focused(window))
    }
}

#[test]
fn a_match_is_the_words_in_either_ascii_case() {
    assert_eq!(find("Foo foo FOO", "foo", false), [0..3, 4..7, 8..11]);
    assert_eq!(find("Foo foo FOO", "foo", true), vec![4..7]);
    // None overlapping, and nothing found for no words.
    assert_eq!(find("aaaa", "aa", false), [0..2, 2..4]);
    assert!(find("abc", "", false).is_empty());
    // Only ASCII letters are folded, as the library folded them.
    assert!(find("École", "école", false).is_empty());
    assert_eq!(find("École", "cole", false), vec![2..6]);
}

/// Found again round one edit, the matches are those a look over the
/// whole finds: overlapping words, edits inside, across and far from a
/// match, a text past the first reach, in either case.
#[test]
fn matches_found_round_an_edit_are_the_wholes() {
    use crate::field::text::Text;
    let long = format!("{}aa x aa{}", "b aa ".repeat(3000), "aaa ".repeat(10));
    let far = format!("aa{}aa", "b".repeat(10_000));
    let made = format!("ab{}aa", "b".repeat(10_000));
    let edits: [(&str, std::ops::Range<usize>, &str); 11] = [
        (&far, 0..1, ""),
        (&made, 1..1, "a"),
        ("aaaa aa", 1..1, "a"),
        ("aaaa aa", 0..1, ""),
        ("xaay aa", 1..3, "AA"),
        ("foo bar foo", 4..7, "foo"),
        ("foo bar foo", 2..9, ""),
        ("aaaaaaaa", 3..3, "a"),
        (&long, 7..8, ""),
        (&long, 15_000..15_001, "a"),
        (&long, 4..4, "aa"),
    ];
    for (text, range, put) in edits {
        for (query, case) in [("aa", false), ("aa", true), ("foo", false), ("a", false)] {
            let mut edited = Text::new(text);
            let before = find(text, query, case);
            edited.replace(range.clone(), put);
            let edit = edited.edit().expect("an edit").clone();
            assert_eq!(
                refind(&before, &edit, &edited, query, case),
                find(&edited.to_string(), query, case),
                "{query:?} in {:?} at {range:?} -> {put:?}",
                &text[..text.len().min(20)]
            );
        }
    }
}

#[gpui::test]
fn find_moves_between_matches_round_and_leaves_the_caret(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "one two\none\nthree one", false);
    rig.keys("ctrl-f");
    assert!(rig.open());
    assert!(!rig.in_code(), "the keyboard is in the band");
    rig.typed("one");
    assert_eq!(rig.found(), (vec![0..3, 8..11, 18..21], 0));
    rig.keys("enter");
    assert_eq!(rig.found().1, 1);
    rig.keys("enter enter");
    assert_eq!(rig.found().1, 0, "past the last, the first");
    rig.keys("shift-enter");
    assert_eq!(rig.found().1, 2, "before the first, the last");
    assert_eq!(rig.read(|state, _| state.cursor()), 0);
    // The case toggle finds the words as typed.
    rig.with(|state, _| state.search.as_mut().unwrap().case = true);
    rig.keys("ctrl-a");
    rig.typed("One");
    assert!(rig.found().0.is_empty());
    rig.keys("escape");
    assert!(!rig.open());
    assert!(rig.in_code(), "Escape gives the code the keyboard back");
}

#[gpui::test]
fn find_starts_from_the_selection_and_follows_edits(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "ab ab ab", false);
    rig.with(|state, cx| state.select(3..5, cx));
    rig.keys("ctrl-f");
    assert_eq!(rig.found(), (vec![0..2, 3..5, 6..8], 0));
    rig.keys("enter enter");
    assert_eq!(rig.found().1, 2);
    // An edit finds them again, from the first.
    rig.with(|state, cx| {
        state.select(0..0, cx);
        state.insert("ab ", cx)
    });
    assert_eq!(rig.found(), (vec![0..2, 3..5, 6..8, 9..11], 0));
    // Again in the band: the words are selected, and the same.
    rig.keys("ctrl-f");
    rig.typed("b");
    assert_eq!(rig.found().0, [1..2, 4..5, 7..8, 10..11]);
}

#[gpui::test]
fn replace_puts_one_in_place_then_all_as_one_step(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "a1 a2 a3 a4", false);
    rig.keys("ctrl-h");
    rig.typed("a");
    rig.keys("tab");
    rig.typed("bb");
    rig.keys("enter");
    assert_eq!(rig.found().1, 1);
    rig.with(|state, cx| state.replace_match(cx));
    assert_eq!(rig.text(), "a1 bb2 a3 a4");
    // The next match is the current one now.
    assert_eq!(rig.found(), (vec![0..1, 7..8, 10..11], 1));
    rig.with(|state, cx| state.replace_all(cx));
    assert_eq!(rig.text(), "bb1 bb2 bb3 bb4");
    assert!(rig.found().0.is_empty());
    // One step back undoes them all; the band keeps the keyboard.
    rig.with(|state, cx| state.undo(cx));
    assert_eq!(rig.text(), "a1 bb2 a3 a4");
    // Tab goes back to the words to find.
    rig.keys("shift-tab");
    rig.keys("ctrl-a");
    rig.typed("a3");
    assert_eq!(rig.found().0, vec![7..9]);
}

#[gpui::test]
fn read_only_code_finds_but_never_replaces(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "x y x", true);
    rig.keys("ctrl-h");
    assert!(rig.open());
    assert!(!rig.read(|state, _| state.search.as_ref().unwrap().replacing));
    rig.typed("x");
    assert_eq!(rig.found().0, [0..1, 4..5]);
    let field = rig.field.clone();
    rig.cx
        .update(|window, cx| field.update(cx, |state, cx| state.toggle_replacing(window, cx)));
    assert!(!rig.read(|state, _| state.search.as_ref().unwrap().replacing));
    assert_eq!(rig.text(), "x y x");
}

#[gpui::test]
fn the_next_match_is_scrolled_into_view(cx: &mut TestAppContext) {
    let text = format!("{}needle", "line\n".repeat(400));
    let mut rig = rig(cx, &text, false);
    rig.keys("ctrl-f");
    rig.typed("needle");
    rig.keys("enter");
    let (offset, caret) = rig.read(|state, _| (state.scroll.offset().y, state.cursor()));
    assert!(offset < px(-1000.), "scrolled to the match: {offset:?}");
    assert_eq!(caret, 0, "the caret stays");
}

#[gpui::test]
fn no_key_the_band_lets_pass_reaches_the_code(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "abc\ndef", false);
    rig.with(|state, cx| state.select(5..5, cx));
    rig.keys("ctrl-f");
    // An empty box passes Backspace, Left and Right on, and Up and Down.
    rig.keys("backspace left right up down pageup pagedown");
    assert_eq!(rig.text(), "abc\ndef");
    assert_eq!(rig.read(|state, _| state.cursor()), 5);
    // ctrl-f again in the band keeps its words, not the code's selection.
    rig.typed("de");
    rig.with(|state, cx| state.select(0..3, cx));
    rig.keys("ctrl-f");
    let words = rig.read(|state, cx| state.search.as_ref().unwrap().query.read(cx).value());
    assert_eq!(words, "de");
}

#[gpui::test]
fn replacing_the_last_match_goes_round_to_the_first(cx: &mut TestAppContext) {
    let mut rig = rig(cx, "a b a b a", false);
    rig.keys("ctrl-h");
    rig.typed("a");
    rig.keys("tab");
    rig.typed("c");
    rig.keys("shift-enter");
    assert_eq!(rig.found().1, 2);
    rig.with(|state, cx| state.replace_match(cx));
    assert_eq!(rig.text(), "a b a b c");
    assert_eq!(rig.found(), (vec![0..1, 4..5], 0));
}
