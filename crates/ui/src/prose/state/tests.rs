use super::{super::doc::Doc, MERGED, Prose, READ_AT_ONCE};
use gpui::{AppContext as _, Entity, TestAppContext};

fn reads(prose: &Entity<Prose>, cx: &mut TestAppContext) -> Doc {
    prose.read_with(cx, |prose, _| (*prose.doc).clone())
}

/// A small text draws whole at once; a large one draws once its read ends.
#[gpui::test]
fn a_small_text_is_read_at_once_and_a_large_one_behind(cx: &mut TestAppContext) {
    let small = "# Head\n\nwords\n";
    let prose = cx.new(|cx| Prose::new(small, cx));
    assert_eq!(reads(&prose, cx), Doc::parse(small).unwrap());

    let large = "line of words\n\n".repeat(READ_AT_ONCE / 10);
    let prose = cx.new(|cx| Prose::new(&large, cx));
    assert_eq!(reads(&prose, cx), Doc::default(), "nothing until read");
    cx.run_until_parked();
    assert_eq!(reads(&prose, cx), Doc::parse(&large).unwrap());
}

/// Additions come in behind the text and end equal to it read whole; those
/// that wait while a read runs go into the next read together.
#[gpui::test]
fn additions_are_read_behind_and_merged_while_they_wait(cx: &mut TestAppContext) {
    let prose = cx.new(|cx| Prose::new("", cx));
    let notified = std::rc::Rc::new(std::cell::Cell::new(0));
    cx.update(|cx| {
        let notified = notified.clone();
        cx.observe(&prose, move |_, _| notified.set(notified.get() + 1))
            .detach()
    });
    let pieces: Vec<String> = (0..MERGED * 2 + 1)
        .map(|i| format!("- item {i}\n"))
        .collect();
    prose.update(cx, |prose, cx| {
        for piece in &pieces {
            prose.push_str(piece, cx);
        }
    });
    cx.run_until_parked();
    assert_eq!(reads(&prose, cx), Doc::parse(&pieces.concat()).unwrap());
    // One read for the first, then two for the rest, merged by MERGED.
    assert_eq!(notified.get(), 3);
}

/// A text that extends the one held is an addition; the same text is
/// nothing; any other replaces it.
#[gpui::test]
fn setting_the_text_adds_when_it_only_extends(cx: &mut TestAppContext) {
    let prose = cx.new(|cx| Prose::new("one", cx));
    let replaced = |cx: &mut TestAppContext| prose.read_with(cx, |prose, _| prose.replaced);
    let first = replaced(cx);
    prose.update(cx, |prose, cx| prose.set_text("one two", cx));
    cx.run_until_parked();
    assert_eq!(replaced(cx), first, "an extension is no replacement");
    assert_eq!(reads(&prose, cx), Doc::parse("one two").unwrap());
    prose.update(cx, |prose, cx| prose.set_text("one two", cx));
    assert_eq!(replaced(cx), first);
    prose.update(cx, |prose, cx| prose.set_text("three", cx));
    assert_eq!(replaced(cx), first + 1);
    assert_eq!(reads(&prose, cx), Doc::parse("three").unwrap());
}

/// A read still running when a small replacement lands is thrown away: the
/// replacement stays drawn, and what is added after it reads onto it.
#[gpui::test]
fn a_read_overtaken_by_a_replacement_is_dropped(cx: &mut TestAppContext) {
    let prose = cx.new(|cx| Prose::new("start\n", cx));
    prose.update(cx, |prose, cx| {
        prose.push_str("old words\n", cx);
        prose.set_text("new", cx);
        prose.push_str(" words", cx);
    });
    cx.run_until_parked();
    assert_eq!(reads(&prose, cx), Doc::parse("new words").unwrap());
}
