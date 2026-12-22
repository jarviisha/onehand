//! A drag across our Markdown views selects their words: tests.

use super::View;
use crate::prose::state::Prose;
use crate::selection::{InSelectionScope as _, SelectionScope};
use gpui::{
    AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, ParentElement as _, Pixels, Point, Render,
    ScrollDelta, ScrollWheelEvent, Styled as _, TestAppContext, VisualTestContext, Window, div,
    point, px,
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

/// Views of text one under another; one of them under a scope of its own
/// if asked; a strip a press on holds off a selection.
struct Page {
    views: Vec<Entity<Prose>>,
    aside: Option<usize>,
    /// The view drawn scrolling in a box of its own.
    scrolled: Option<usize>,
    /// Wheels that reached past a view to the box round it.
    wheeled: Arc<AtomicUsize>,
    opened: Arc<AtomicUsize>,
    /// The view no longer drawn, its text kept alive.
    hidden: Rc<std::cell::Cell<Option<usize>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        let wheeled = self.wheeled.clone();
        let hidden = self.hidden.get();
        div()
            .w(px(360.))
            .child(
                div()
                    .debug_selector(|| "held".into())
                    .h(px(20.))
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        crate::selection::hold_off(window, cx)
                    }),
            )
            .children(
                self.views
                    .iter()
                    .enumerate()
                    .filter(move |(ix, _)| hidden != Some(*ix))
                    .map(|(ix, prose)| {
                        let read = prose.read(cx);
                        let opened = opened.clone();
                        let mut view = View::new(read.doc.clone(), read.error.clone());
                        if self.scrolled == Some(ix) {
                            view = view.scrollable(read.scroll.clone());
                        }
                        let view =
                            view.participant(prose, cx)
                                .on_link(Arc::new(move |_, _, _, _| {
                                    opened.fetch_add(1, Ordering::SeqCst);
                                }));
                        let mut drawn = div()
                            .debug_selector(move || format!("view-{ix}"))
                            .child(view);
                        if self.scrolled == Some(ix) {
                            let wheeled = wheeled.clone();
                            drawn = drawn.h(SCROLLED_BOX).on_scroll_wheel(move |_, _, _| {
                                wheeled.fetch_add(1, Ordering::SeqCst);
                            });
                        }
                        match self.aside == Some(ix) {
                            true => drawn.in_selection_scope(SelectionScope::new()),
                            false => drawn.into_any_element(),
                        }
                    }),
            )
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    opened: Arc<AtomicUsize>,
    wheeled: Arc<AtomicUsize>,
    views: Vec<Entity<Prose>>,
    hidden: Rc<std::cell::Cell<Option<usize>>>,
}

/// A scrolling view's box is this tall.
const SCROLLED_BOX: Pixels = px(200.);

fn rig<'a>(texts: &[&str], aside: Option<usize>, cx: &'a mut TestAppContext) -> Rig<'a> {
    rig_with(texts, aside, None, cx)
}

fn rig_with<'a>(
    texts: &[&str],
    aside: Option<usize>,
    scrolled: Option<usize>,
    cx: &'a mut TestAppContext,
) -> Rig<'a> {
    cx.update(crate::init);
    let opened = Arc::new(AtomicUsize::new(0));
    let wheeled = Arc::new(AtomicUsize::new(0));
    let hidden: Rc<std::cell::Cell<Option<usize>>> = Rc::default();
    let texts: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
    let made = Rc::new(RefCell::new(Vec::new()));
    let window = crate::add_root_window(cx, {
        let (opened, made, wheeled, hidden) = (
            opened.clone(),
            made.clone(),
            wheeled.clone(),
            hidden.clone(),
        );
        move |_, cx| {
            let views: Vec<_> = texts
                .iter()
                .map(|text| cx.new(|cx| Prose::new(text, cx)))
                .collect();
            *made.borrow_mut() = views.clone();
            cx.new(|_| Page {
                views,
                aside,
                scrolled,
                wheeled,
                opened,
                hidden,
            })
        }
    });
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    let views = made.take();
    Rig {
        cx,
        opened,
        wheeled,
        views,
        hidden,
    }
}

impl Rig<'_> {
    fn bounds(&mut self, name: &'static str) -> Bounds<Pixels> {
        self.cx.debug_bounds(name).expect("drawn")
    }

    /// A left press at `from`, moved in steps to `to`, let go there.
    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        for step in 1..=4 {
            let at = from + (to - from) * (step as f32 / 4.);
            self.cx
                .simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
            self.cx.run_until_parked();
        }
        self.cx
            .simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        self.cx.run_until_parked();
    }

    /// A left press of `count` clicks at `at`, let go.
    fn press(&mut self, at: Point<Pixels>, count: usize) {
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: count,
            first_mouse: false,
        };
        self.cx.simulate_event(down);
        self.cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: count,
        });
        self.cx.run_until_parked();
    }

    fn picked(&mut self) -> String {
        self.cx
            .update(|window, cx| crate::selection::window::selected_text(window, cx))
    }
}

/// Inside a view's first line, `x` from its left.
fn on_first_line(bounds: Bounds<Pixels>, x: Pixels) -> Point<Pixels> {
    point(bounds.left() + x, bounds.top() + px(6.))
}

/// A drag from a word in one paragraph to a word in the next selects from
/// the first to the second: the words between whole, a line between
/// paragraphs; dragged back the other way, the same; past the view's
/// bottom, to its end. A left press anywhere clears it, even one held off.
#[gpui::test]
fn a_drag_selects_across_paragraphs(cx: &mut TestAppContext) {
    let mut rig = rig(&["alpha beta gamma\n\ndelta epsilon zeta\n"], None, cx);
    let view = rig.bounds("view-0");
    let from = on_first_line(view, px(60.));
    let to = point(view.left() + px(60.), view.bottom() - px(6.));
    rig.drag(from, to);
    let picked = rig.picked();
    assert!(picked.contains("gamma\ndelta"), "{picked:?}");
    assert!(!picked.contains("alpha"), "{picked:?}");
    assert!(!picked.contains("zeta"), "{picked:?}");
    rig.drag(to, from);
    assert_eq!(rig.picked(), picked, "dragged back");
    rig.drag(from, point(view.left() + px(5.), view.bottom() + px(40.)));
    assert!(rig.picked().contains("zeta"), "past the bottom");
    let held = rig.bounds("held").center();
    rig.cx
        .simulate_mouse_down(held, MouseButton::Left, Modifiers::none());
    rig.cx
        .simulate_mouse_up(held, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(rig.picked(), "");
}

/// Under the app's own decorations the frame keeps a move over the page
/// to itself; the selection, inside it, still hears the drag.
#[gpui::test]
fn a_drag_selects_inside_the_drawn_frame(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(crate::overlay::Drawn));
    let mut rig = rig(&["alpha beta gamma\n\ndelta epsilon zeta\n"], None, cx);
    let view = rig.bounds("view-0");
    let from = on_first_line(view, px(60.));
    rig.drag(from, point(view.left() + px(60.), view.bottom() - px(6.)));
    assert!(rig.picked().contains("gamma\ndelta"), "{:?}", rig.picked());
}

/// A view no longer drawn, its text still alive, takes no end: a drag from
/// where it stood ends in the views drawn.
#[gpui::test]
fn a_view_no_longer_drawn_takes_no_end(cx: &mut TestAppContext) {
    let mut rig = rig(&["shown words here\n", "gone words there\n"], None, cx);
    let (one, two) = (rig.bounds("view-0"), rig.bounds("view-1"));
    rig.hidden.set(Some(1));
    rig.cx.update(|window, _| window.refresh());
    rig.cx.run_until_parked();
    rig.drag(on_first_line(two, px(80.)), on_first_line(one, px(40.)));
    let gone = rig.views[1].entity_id();
    let ends = rig
        .cx
        .update(|window, cx| crate::selection::window::ends_in(window, cx));
    assert!(
        !ends.is_empty() && !ends.contains(&gone),
        "an end in the view gone"
    );
    assert!(!rig.picked().contains("gone"), "{:?}", rig.picked());
}

/// A drag draws again the views drawn now, never one no longer drawn.
#[gpui::test]
fn a_drag_draws_again_only_the_views_drawn(cx: &mut TestAppContext) {
    let mut rig = rig(&["shown words here\n", "gone words there\n"], None, cx);
    let one = rig.bounds("view-0");
    rig.hidden.set(Some(1));
    rig.cx.update(|window, _| window.refresh());
    rig.cx.run_until_parked();
    let told = Rc::new(std::cell::Cell::new((0, 0)));
    for (ix, prose) in rig.views.clone().into_iter().enumerate() {
        let told = told.clone();
        rig.cx.update(|_, cx| {
            cx.observe(&prose, move |_, _| {
                let (shown, gone) = told.get();
                told.set(if ix == 0 {
                    (shown + 1, gone)
                } else {
                    (shown, gone + 1)
                });
            })
            .detach()
        });
    }
    rig.drag(on_first_line(one, px(5.)), on_first_line(one, px(80.)));
    rig.drag(on_first_line(one, px(80.)), on_first_line(one, px(5.)));
    let (shown, gone) = told.get();
    assert!(shown > 0, "the view drawn is drawn again");
    assert_eq!(gone, 0, "the view gone is left be");
}

/// A drag from one view into the next selects the first's words from the
/// press on and the second's up to the release, a blank line between views
/// as gpui-component copied them; a drag back up selects the same words; one
/// let go below both reaches the second's end.
#[gpui::test]
fn a_drag_selects_across_views(cx: &mut TestAppContext) {
    let mut rig = rig(&["first view words\n", "second view words\n"], None, cx);
    let (one, two) = (rig.bounds("view-0"), rig.bounds("view-1"));
    let (from, to) = (on_first_line(one, px(50.)), on_first_line(two, px(50.)));
    rig.drag(from, to);
    let down = rig.picked();
    assert!(down.contains("view words\n\nsec"), "{down:?}");
    assert!(!down.contains("first"), "{down:?}");
    rig.drag(to, from);
    assert_eq!(rig.picked(), down);
    // Below both, the end falls in the view standing nearest above.
    rig.drag(from, point(two.left() + px(5.), two.bottom() + px(40.)));
    assert!(
        rig.picked().contains("second view words"),
        "{:?}",
        rig.picked()
    );
}

/// A drag that never touches words, below them all, selects nothing; a press a part holds
/// off starts no selection; a view under a scope that is not active takes
/// no part.
#[gpui::test]
fn some_drags_select_nothing(cx: &mut TestAppContext) {
    let mut rig = rig(&["words here\n", "more words\n"], Some(1), cx);
    let (one, two) = (rig.bounds("view-0"), rig.bounds("view-1"));
    rig.drag(
        point(one.left() + px(5.), two.bottom() + px(30.)),
        point(one.left() + px(80.), two.bottom() + px(50.)),
    );
    assert_eq!(rig.picked(), "", "below the words alone");
    let held = rig.bounds("held");
    rig.drag(held.center(), on_first_line(one, px(40.)));
    assert_eq!(rig.picked(), "", "held off");
    rig.drag(on_first_line(two, px(5.)), on_first_line(two, px(80.)));
    assert_eq!(rig.picked(), "", "aside");
    rig.drag(on_first_line(one, px(5.)), on_first_line(two, px(80.)));
    assert_eq!(rig.picked().trim(), "words here", "the aside view left out");
}

/// A drag across a link selects its words and opens nothing; a press and
/// release on it still opens it.
#[gpui::test]
fn a_drag_over_a_link_opens_nothing(cx: &mut TestAppContext) {
    let mut rig = rig(&["[a link of words](https://l) after\n"], None, cx);
    let view = rig.bounds("view-0");
    rig.drag(on_first_line(view, px(3.)), on_first_line(view, px(60.)));
    assert!(!rig.picked().is_empty());
    assert_eq!(rig.opened.load(Ordering::SeqCst), 0);
    let at = on_first_line(view, px(10.));
    rig.cx
        .simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    rig.cx
        .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(rig.opened.load(Ordering::SeqCst), 1);
}

/// Copied, a table's cells stand a space apart and its rows a line apart,
/// a code block's code is copied as it is, a list's items without their
/// marks.
#[gpui::test]
fn copied_text_keeps_the_blocks_apart(cx: &mut TestAppContext) {
    let mut rig = rig(
        &[
            "Top.\n\n| a | b |\n|---|---|\n| c | d |\n\n```\nlet x = 1;\n```\n\n- one\n- two\n\nEnd.\n",
        ],
        None,
        cx,
    );
    let view = rig.bounds("view-0");
    rig.drag(
        on_first_line(view, px(1.)),
        point(view.right() - px(1.), view.bottom() - px(2.)),
    );
    let picked = rig.picked();
    for part in [
        "Top.\n",
        "a b\n",
        "c d\n",
        "let x = 1;\n",
        "one\ntwo\n",
        "End.",
    ] {
        assert!(picked.contains(part), "{part:?} in {picked:?}");
    }
    assert!(
        !picked.contains('•') && !picked.contains("```"),
        "{picked:?}"
    );
}

/// Two presses take the word or run of spaces under them, apart from the
/// marks beside it; three take the line.
#[test]
fn presses_take_a_word_or_a_line() {
    use crate::prose::inline::pressed;
    let text = "one, two_2  three\nnext";
    let at = |part: &str| text.find(part).expect("in the text");
    let took = |ix, count| pressed(text, ix, count).map(|range| &text[range]);
    assert_eq!(took(at("two") + 1, 2), Some("two_2"));
    assert_eq!(took(at(","), 2), Some(","));
    assert_eq!(took(at("  ") + 1, 2), Some("  "));
    assert_eq!(took(at("three"), 3), Some("one, two_2  three"));
    assert_eq!(took(text.len(), 2), Some("next"), "past the end");
    assert_eq!(took(at("two"), 1), None);
}

/// A double press selects the word under it, in plain words and in words
/// with inline code; a triple press the whole line.
#[gpui::test]
fn presses_select_a_word_and_a_line(cx: &mut TestAppContext) {
    let mut rig = rig(&["plain words here\n", "first `code` last\n"], None, cx);
    let (one, two) = (rig.bounds("view-0"), rig.bounds("view-1"));
    rig.press(on_first_line(one, px(5.)), 2);
    assert_eq!(rig.picked().trim(), "plain");
    rig.press(on_first_line(one, px(5.)), 3);
    assert_eq!(rig.picked().trim(), "plain words here");
    rig.press(on_first_line(two, px(5.)), 2);
    assert_eq!(rig.picked().trim(), "first");
    rig.press(on_first_line(two, px(5.)), 3);
    assert_eq!(rig.picked().trim(), "first code last");
}

/// Select All in a view a press focused selects its text whole; the copy
/// key puts the selection on the clipboard; replaced text clears it, and
/// so does a view grown by added text.
#[gpui::test]
fn keys_select_all_and_copy(cx: &mut TestAppContext) {
    let mut rig = rig(&["# Head\n\nbody words\n", "other\n"], None, cx);
    let one = rig.bounds("view-0");
    rig.press(on_first_line(one, px(5.)), 1);
    rig.cx.simulate_keystrokes("secondary-a");
    let whole = rig.views[0].read_with(rig.cx, |prose, _| prose.doc.text());
    assert_eq!(rig.picked(), whole);
    rig.cx.simulate_keystrokes("secondary-c");
    let copied = rig.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(whole.trim()));
    let prose = rig.views[0].clone();
    prose.update(rig.cx, |prose, cx| {
        prose.set_text("# Head\n\nbody wards\n", cx)
    });
    rig.cx.run_until_parked();
    assert_eq!(rig.picked(), "", "replaced");
    rig.press(on_first_line(one, px(5.)), 1);
    rig.cx.simulate_keystrokes("secondary-a");
    assert!(!rig.picked().is_empty());
    prose.update(rig.cx, |prose, cx| prose.push_str("\nmore lines\n", cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.picked(), "", "grown");
}

/// Paragraphs `p0 words` to `p{count - 1} words`.
fn paragraphs(count: usize) -> String {
    (0..count).map(|ix| format!("p{ix} words\n\n")).collect()
}

/// How far the scrolling view `ix` has scrolled.
fn scrolled_by(rig: &mut Rig, ix: usize) -> Pixels {
    let prose = rig.views[ix].clone();
    -prose.read_with(rig.cx, |prose, _| {
        prose.scroll.list.scroll_px_offset_for_scrollbar().y
    })
}

/// A drag held below a scrolling view scrolls it, faster the further
/// below, and copies every paragraph it passed, those scrolled far out of
/// the view too, in order; back inside, the scroll stops.
#[gpui::test]
fn a_drag_past_the_edge_scrolls_and_copies_what_it_passed(cx: &mut TestAppContext) {
    let text = paragraphs(150);
    let mut rig = rig_with(&[&text], None, Some(0), cx);
    let view = rig.bounds("view-0");
    let from = on_first_line(view, px(1.));
    rig.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    let below = point(view.left() + px(40.), view.bottom() + px(100.));
    rig.cx
        .simulate_mouse_move(below, MouseButton::Left, Modifiers::none());
    for _ in 0..60 {
        rig.cx.executor().advance_clock(Duration::from_millis(16));
        rig.cx.run_until_parked();
    }
    let far = scrolled_by(&mut rig, 0);
    assert!(far > px(2000.), "scrolled {far:?}");
    let inside = view.center();
    rig.cx
        .simulate_mouse_move(inside, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    let held = scrolled_by(&mut rig, 0);
    for _ in 0..10 {
        rig.cx.executor().advance_clock(Duration::from_millis(16));
        rig.cx.run_until_parked();
    }
    assert_eq!(scrolled_by(&mut rig, 0), held, "back inside");
    rig.cx
        .simulate_mouse_up(inside, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    let picked = rig.picked();
    let last = (0..150)
        .rev()
        .find(|ix| picked.contains(&format!("p{ix} ")))
        .expect("some paragraph");
    assert!(last > 60, "reached p{last}");
    let passed: String = (0..last).map(|ix| format!("p{ix} words\n")).collect();
    assert!(picked.starts_with(&passed), "{picked:?}");
}

/// A wheel while dragging moves the drag's far end with the words.
#[gpui::test]
fn a_wheel_while_dragging_moves_the_far_end(cx: &mut TestAppContext) {
    let text = paragraphs(60);
    let mut rig = rig_with(&[&text], None, Some(0), cx);
    let view = rig.bounds("view-0");
    let at = view.center();
    rig.cx.simulate_mouse_down(
        on_first_line(view, px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    rig.cx
        .simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    let before = rig.picked();
    rig.cx.simulate_event(ScrollWheelEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-300.))),
        ..Default::default()
    });
    rig.cx.run_until_parked();
    rig.cx
        .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    rig.cx.run_until_parked();
    let after = rig.picked();
    assert!(scrolled_by(&mut rig, 0) > px(0.));
    assert!(
        after.len() > before.len() + 40 && after.starts_with(before.trim_end()),
        "{before:?} then {after:?}"
    );
}

/// Words under the pointer a selection can begin on are selectable; the
/// margin below them is not.
#[gpui::test]
fn only_words_are_selectable(cx: &mut TestAppContext) {
    let mut rig = rig(&["some words\n"], None, cx);
    let view = rig.bounds("view-0");
    // Asked where the pointer is, as a long press asks.
    let selectable = |rig: &mut Rig, at| {
        rig.cx.simulate_mouse_move(at, None, Modifiers::none());
        rig.cx
            .update(|window, cx| crate::selection::is_selectable_at(at, window, cx))
    };
    assert!(selectable(&mut rig, on_first_line(view, px(5.))));
    assert!(!selectable(
        &mut rig,
        point(view.left() + px(5.), view.bottom() + px(30.))
    ));
}

/// A wheel past a scrolling view's top or bottom goes no further than the
/// view, as gpui-component's did; one that scrolls it goes on.
#[gpui::test]
fn a_wheel_past_the_edge_goes_no_further(cx: &mut TestAppContext) {
    let text = paragraphs(40);
    let mut rig = rig_with(&[&text], None, Some(0), cx);
    let at = rig.bounds("view-0").center();
    let wheel = |rig: &mut Rig, by: f32| {
        rig.cx.simulate_event(ScrollWheelEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(by))),
            ..Default::default()
        });
        rig.cx.run_until_parked();
        rig.wheeled.load(Ordering::SeqCst)
    };
    assert_eq!(wheel(&mut rig, 100.), 0, "up at the top");
    assert_eq!(wheel(&mut rig, -100.), 1, "down, scrolling");
    wheel(&mut rig, -100_000.);
    let reached = rig.wheeled.load(Ordering::SeqCst);
    assert_eq!(wheel(&mut rig, -100.), reached, "down at the bottom");
}

/// Views of text, one a row, in a list that draws only the rows it shows,
/// as the transcript draws its answers.
struct Listed {
    views: Vec<Entity<Prose>>,
    list: gpui::ListState,
}

impl Render for Listed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let views = self.views.clone();
        div().w(px(360.)).h(LIST_BOX).child(
            gpui::list(self.list.clone(), move |ix, _, cx| {
                let prose = &views[ix];
                let read = prose.read(cx);
                div()
                    .debug_selector(move || format!("row-{ix}"))
                    .child(View::new(read.doc.clone(), read.error.clone()).participant(prose, cx))
                    .into_any_element()
            })
            .size_full(),
        )
    }
}

/// The list's box is this tall.
const LIST_BOX: Pixels = px(200.);

/// Rows `row0 words` to `row{count - 1} words`, each a view of its own.
fn listed(count: usize, cx: &mut TestAppContext) -> (&mut VisualTestContext, gpui::ListState) {
    cx.update(crate::init);
    let list = gpui::ListState::new(count, gpui::ListAlignment::Top, px(0.)).measure_all();
    let window = crate::add_root_window(cx, {
        let list = list.clone();
        move |_, cx| {
            let views = (0..count)
                .map(|ix| cx.new(|cx| Prose::new(&format!("row{ix} words\n"), cx)))
                .collect();
            cx.new(|_| Listed { views, list })
        }
    });
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    (cx, list)
}

fn picked_in(cx: &mut VisualTestContext) -> String {
    cx.update(|window, cx| crate::selection::window::selected_text(window, cx))
}

/// A drag held below a list of views scrolls it and copies every row it
/// passed, in order, those scrolled out of the list too.
#[gpui::test]
fn a_drag_past_a_list_copies_its_rows_in_order(cx: &mut TestAppContext) {
    let (cx, list) = listed(80, cx);
    let row = cx.debug_bounds("row-0").expect("drawn");
    cx.simulate_mouse_down(
        on_first_line(row, px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    let below = point(row.left() + px(40.), row.top() + LIST_BOX + px(100.));
    cx.simulate_mouse_move(below, MouseButton::Left, Modifiers::none());
    for _ in 0..40 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
    }
    assert!(
        list.logical_scroll_top().item_ix > 20,
        "scrolled {:?}",
        list.logical_scroll_top()
    );
    cx.simulate_mouse_up(below, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let picked = picked_in(cx);
    let rows: Vec<usize> = picked
        .lines()
        .filter_map(|line| {
            line.strip_prefix("row")?
                .strip_suffix(" words")?
                .parse()
                .ok()
        })
        .collect();
    assert!(rows.len() > 20, "{picked:?}");
    assert_eq!(rows, (0..rows.len()).collect::<Vec<_>>(), "{picked:?}");
}

/// A row scrolled out of the list copies nothing of a selection made
/// before the one copied now.
#[gpui::test]
fn a_row_scrolled_away_copies_nothing_of_an_old_selection(cx: &mut TestAppContext) {
    let (cx, _) = listed(40, cx);
    let row = cx.debug_bounds("row-0").expect("drawn");
    cx.simulate_mouse_down(
        on_first_line(row, px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(
        on_first_line(row, px(200.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_up(
        on_first_line(row, px(200.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.run_until_parked();
    assert!(picked_in(cx).contains("row0"), "{:?}", picked_in(cx));
    cx.simulate_event(ScrollWheelEvent {
        position: row.center(),
        delta: ScrollDelta::Pixels(point(px(0.), -LIST_BOX * 2.)),
        ..Default::default()
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("row-0").is_none(), "scrolled away");
    let shown = (1..40)
        .find_map(|ix| {
            let name: &'static str = format!("row-{ix}").leak();
            cx.debug_bounds(name)
                .filter(|row| row.top() >= px(0.) && row.bottom() <= LIST_BOX)
        })
        .expect("a row shows whole");
    cx.simulate_mouse_down(
        on_first_line(shown, px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(
        on_first_line(shown, px(200.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_up(
        on_first_line(shown, px(200.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.run_until_parked();
    let picked = picked_in(cx);
    assert!(!picked.contains("row0 "), "{picked:?}");
    assert_eq!(picked.lines().count(), 1, "{picked:?}");
}

/// A closed window keeps no selection.
#[gpui::test]
fn a_closed_window_keeps_no_selection(cx: &mut TestAppContext) {
    let mut rig = rig(&["some words\n"], None, cx);
    let view = rig.bounds("view-0");
    rig.drag(on_first_line(view, px(1.)), on_first_line(view, px(60.)));
    let held = |cx: &TestAppContext| cx.update(|cx| crate::selection::window::windows_held(cx));
    assert_eq!(held(&rig.cx.cx), 1);
    rig.cx.update(|window, _| window.remove_window());
    rig.cx.run_until_parked();
    assert_eq!(held(&rig.cx.cx), 0);
}

/// A view of text drawn on its own, kept from frame to frame as a dock
/// panel is.
struct Held(Entity<Prose>);

impl Render for Held {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let read = self.0.read(cx);
        div()
            .debug_selector(|| "held-view".into())
            .child(View::new(read.doc.clone(), read.error.clone()).participant(&self.0, cx))
    }
}

/// A page round a view it draws cached.
struct Holding(Entity<Held>);

impl Render for Holding {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(360.))
            .h(px(200.))
            .child(gpui::AnyView::from(self.0.clone()).cached(gpui::StyleRefinement::default()))
    }
}

/// A view kept from an earlier frame, not painted again, still takes a drag.
#[gpui::test]
fn a_view_kept_from_an_earlier_frame_takes_a_drag(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let window = crate::add_root_window(cx, |_, cx| {
        let prose = cx.new(|cx| Prose::new("kept words here\n", cx));
        // As `use_keyed_state` does: the text's change draws its holder again.
        let held = cx.new(|cx| {
            cx.observe(&prose, |_, _, cx| cx.notify()).detach();
            Held(prose)
        });
        cx.new(|_| Holding(held))
    });
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    let view = cx.debug_bounds("held-view").expect("drawn");
    // A move, then a frame with the view kept: it paints nothing anew.
    cx.simulate_mouse_move(view.center(), None, Modifiers::none());
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (from, to) = (on_first_line(view, px(5.)), on_first_line(view, px(60.)));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(
        picked_in(cx).contains("kept"),
        "{:?} in {view:?}",
        picked_in(cx)
    );
}

/// A panel holding kept Markdown and watching nothing, as a Workbench panel
/// does.
struct Unwatched(Entity<Prose>);

impl Render for Unwatched {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let read = self.0.read(cx);
        div()
            .debug_selector(|| "unwatched".into())
            .child(View::new(read.doc.clone(), read.error.clone()).participant(&self.0, cx))
    }
}

struct HoldingUnwatched(Entity<Unwatched>);

impl Render for HoldingUnwatched {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(360.))
            .h(px(200.))
            .child(gpui::AnyView::from(self.0.clone()).cached(gpui::StyleRefinement::default()))
    }
}

/// A drag in a cached panel draws the panel again at each move, not only
/// once the button is let go.
#[gpui::test]
fn a_drag_draws_a_cached_panel_as_it_moves(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let window = crate::add_root_window(cx, |_, cx| {
        let prose = cx.new(|cx| Prose::new("kept words here\n", cx));
        let held = cx.new(|_| Unwatched(prose));
        cx.new(|_| HoldingUnwatched(held))
    });
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    let view = cx.debug_bounds("unwatched").expect("drawn");
    cx.simulate_mouse_down(
        on_first_line(view, px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.run_until_parked();
    let mut lengths = Vec::new();
    for x in [30., 60., 90.] {
        cx.simulate_mouse_move(
            on_first_line(view, px(x)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.run_until_parked();
        lengths.push(picked_in(cx).trim().len());
    }
    assert!(
        lengths[0] > 0 && lengths.windows(2).all(|pair| pair[0] < pair[1]),
        "{lengths:?}"
    );
}

/// A drag that ran past a list's edge, scrolling it, then came back copies
/// only the rows between its ends: none of those it passed and left.
#[gpui::test]
fn a_drag_come_back_copies_only_what_it_covers(cx: &mut TestAppContext) {
    let (cx, list) = listed(80, cx);
    let row = cx.debug_bounds("row-0").expect("drawn");
    cx.simulate_mouse_down(
        on_first_line(row, px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    let below = point(row.left() + px(40.), row.top() + LIST_BOX + px(100.));
    cx.simulate_mouse_move(below, MouseButton::Left, Modifiers::none());
    for _ in 0..40 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
    }
    assert!(list.logical_scroll_top().item_ix > 20, "scrolled away");
    let inside = point(row.left() + px(200.), row.top() + LIST_BOX / 2.);
    cx.simulate_mouse_move(inside, MouseButton::Left, Modifiers::none());
    cx.simulate_event(ScrollWheelEvent {
        position: inside,
        delta: ScrollDelta::Pixels(point(px(0.), px(100_000.))),
        ..Default::default()
    });
    cx.run_until_parked();
    cx.simulate_mouse_up(inside, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let picked = picked_in(cx);
    let rows = picked.lines().filter(|line| !line.is_empty()).count();
    let shown = (LIST_BOX / row.size.height).ceil() as usize;
    assert!(picked.starts_with("row0 words"), "{picked:?}");
    assert!((2..=shown).contains(&rows), "{rows} rows: {picked:?}");
}
