//! A drag across our Markdown views selects their words: tests.

use super::View;
use crate::prose::state::Prose;
use crate::selection::{InSelectionScope as _, SelectionScope};
use gpui::{
    AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement, Modifiers,
    MouseButton, ParentElement as _, Pixels, Point, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Views of text one under another; one of them under a scope of its own
/// if asked; a strip a press on holds off a selection.
struct Page {
    views: Vec<Entity<Prose>>,
    aside: Option<usize>,
    opened: Arc<AtomicUsize>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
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
            .children(self.views.iter().enumerate().map(|(ix, prose)| {
                let read = prose.read(cx);
                let opened = opened.clone();
                let view = View::new(read.doc.clone(), read.error.clone())
                    .participant(prose.entity_id(), prose.downgrade().into())
                    .on_link(Arc::new(move |_, _, _, _| {
                        opened.fetch_add(1, Ordering::SeqCst);
                    }));
                let drawn = div()
                    .debug_selector(move || format!("view-{ix}"))
                    .child(view);
                match self.aside == Some(ix) {
                    true => drawn.in_selection_scope(SelectionScope::new()),
                    false => drawn.into_any_element(),
                }
            }))
    }
}

struct Rig<'a> {
    cx: &'a mut VisualTestContext,
    opened: Arc<AtomicUsize>,
}

fn rig<'a>(texts: &[&str], aside: Option<usize>, cx: &'a mut TestAppContext) -> Rig<'a> {
    cx.update(crate::init);
    let opened = Arc::new(AtomicUsize::new(0));
    let texts: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
    let window = crate::add_root_window(cx, {
        let opened = opened.clone();
        move |_, cx| {
            let views = texts
                .iter()
                .map(|text| cx.new(|cx| Prose::new(text, cx)))
                .collect();
            cx.new(|_| Page {
                views,
                aside,
                opened,
            })
        }
    });
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    Rig { cx, opened }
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

/// A drag from one view into the next selects the first's words from the
/// press on and the second's up to the release, a blank line between views
/// as the library copies them; a drag back up selects the same words; one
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
