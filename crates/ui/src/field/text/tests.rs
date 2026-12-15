//! A field's text: boundaries, lines, words and an input method's offsets,
//! with Vietnamese written both ways, emoji and Windows line ends.

use super::{Text, one_line};

/// "Việt" with its marks precomposed, and with a combining dot below and
/// circumflex on a plain e.
const PRECOMPOSED: &str = "Vi\u{1EC7}t";
const COMBINING: &str = "Vie\u{0323}\u{0302}t";

#[test]
fn a_step_is_one_character_not_a_cluster() {
    let text = Text::new(COMBINING);
    // Back from the end: t, then each mark alone, then the e.
    let mut at = text.len();
    let mut steps = Vec::new();
    while at > 0 {
        at = text.prev_boundary(at);
        steps.push(at);
    }
    assert_eq!(steps, [7, 5, 3, 2, 1, 0]);
    assert_eq!(text.next_boundary(2), 3);
    // A family emoji is several characters: one at a time.
    let family = Text::new("👨\u{200D}👩");
    assert_eq!(family.next_boundary(0), 4);
    assert_eq!(family.next_boundary(4), 7);
}

#[test]
fn a_caret_never_stops_inside_a_windows_line_end() {
    let text = Text::new("ab\r\ncd");
    assert_eq!(text.next_boundary(2), 4);
    assert_eq!(text.prev_boundary(4), 2);
    // A lone `\r` is an ordinary character.
    let lone = Text::new("a\rb");
    assert_eq!(lone.next_boundary(1), 2);
    assert_eq!(lone.prev_boundary(2), 1);
}

#[test]
fn an_offset_is_held_on_a_boundary_inside_the_text() {
    let text = Text::new(PRECOMPOSED);
    // Inside the three bytes of ệ.
    assert_eq!(text.clip(3), 2);
    assert_eq!(text.clip(99), text.len());
    assert_eq!(text.slice(3..99), "\u{1EC7}t");
}

#[test]
fn an_edit_keeps_boundaries() {
    let mut text = Text::new(PRECOMPOSED);
    text.replace(2..5, "e");
    assert_eq!(text.to_string(), "Viet");
    text.replace(4..4, " nam");
    assert_eq!(text.to_string(), "Viet nam");
}

#[test]
fn lines_end_at_a_line_feed() {
    let text = Text::new("one\r\ntwo\nthree");
    assert_eq!(text.line_range(1), 0..3, "before the \\r\\n");
    assert_eq!(text.line_range(6), 5..8);
    assert_eq!(text.line_range(14), 9..14);
    assert_eq!(text.line_start(5), 5);
}

#[test]
fn rows_are_counted_at_a_line_feed_alone() {
    // The rope breaks no line at a lone `\r`, a form feed or a Unicode
    // separator: built with its line features on, these fail.
    let text = Text::new("a\rb\u{c}c\u{2028}d\u{85}e\r\nf\n");
    assert_eq!(text.rows(), 3);
    assert_eq!(text.row_of(0), 0);
    assert_eq!(text.row_start(1), text.len() - 2);
    assert_eq!(text.row_of(text.len()), 2);
    assert_eq!(text.row_start(9), text.len());
}

#[test]
fn a_line_and_a_character_count_chars() {
    let text = Text::new("ab\nViệt nam\nx");
    // Line 1, four chars in: after "Việt" (ệ is three bytes).
    assert_eq!(text.offset_of(1, 4), 3 + 6);
    // Past the line's end holds at it; past the last line holds at the end.
    assert_eq!(text.offset_of(1, 99), 3 + 10);
    assert_eq!(text.offset_of(9, 0), text.len() - 1);
}

#[test]
fn a_keyboard_word_step_skips_blanks_across_lines() {
    let text = Text::new("hello wor_ld\n  tiếng");
    let end = text.len();
    assert_eq!(text.prev_word(end), 15);
    assert_eq!(text.prev_word(15), 6, "over the line end and the blanks");
    assert_eq!(text.prev_word(6), 0);
    assert_eq!(text.prev_word(0), 0);
    assert_eq!(text.next_word(0), 5);
    assert_eq!(text.next_word(5), 12);
    assert_eq!(text.next_word(12), end);
    assert_eq!(text.next_word(end), end);
}

#[test]
fn a_double_click_takes_letters_or_blanks_or_one_mark() {
    let text = Text::new("xin chào,  bạn");
    assert_eq!(text.word_at(5), Some(4..9), "chào with its accent");
    assert_eq!(text.word_at(9), Some(9..10), "a comma alone");
    assert_eq!(text.word_at(10), Some(10..12), "the blanks");
    assert_eq!(text.word_at(text.len()), None);
    let combining = Text::new(COMBINING);
    assert_eq!(combining.word_at(0), Some(0..combining.len()));
    // Characters of other scripts are taken one at a time.
    let han = Text::new("中文");
    assert_eq!(han.word_at(0), Some(0..3));
}

#[test]
fn an_input_methods_offsets_count_utf16() {
    let text = Text::new("a😀ệb");
    assert_eq!(text.offset_to_utf16(1), 1);
    assert_eq!(text.offset_to_utf16(5), 3, "the emoji is two units");
    assert_eq!(text.offset_to_utf16(8), 4);
    assert_eq!(text.utf16_to_offset(3), 5);
    assert_eq!(
        text.utf16_to_offset(2),
        1,
        "inside the pair: held before it"
    );
    assert_eq!(text.utf16_to_offset(99), text.len());
}

#[test]
fn a_field_of_one_line_takes_its_line_ends_out() {
    assert_eq!(one_line("a\r\nb\nc\rd"), "abcd");
    assert!(matches!(one_line("plain"), std::borrow::Cow::Borrowed(_)));
}

#[test]
fn a_line_end_is_never_a_word() {
    let text = Text::new("one two\r\n\nthree");
    assert_eq!(text.word_at(7), Some(4..7), "past the end, the last word");
    assert_eq!(text.word_at(8), Some(4..7));
    assert_eq!(text.word_at(9), None, "an empty line");
    assert_eq!(text.outside_crlf(8), 7);
    assert_eq!(text.outside_crlf(7), 7);
}
