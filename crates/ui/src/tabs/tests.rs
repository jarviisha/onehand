//! A tab by the pointer and by the keys, its size, and its count; and where
//! a dock's bar starts its words.

use super::{tab, tab_list};
use crate::tokens::{CONTROL_H, ROW_INSET};
use crate::{mode_strip, workbench_strip};
use gpui::{
    AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement, Modifiers,
    ParentElement as _, Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window,
    div, px, rems, size,
};

const LONG: &str = "A name that runs on long past the most a tab may grow to";

struct Tabs(usize);

impl Render for Tabs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let one = |i: usize, name: &'static str| {
            tab(("tab", i), name, self.0 == i)
                .debug_selector(move || format!("tab-{i}"))
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.0 = i;
                    cx.notify();
                }))
        };
        let words = |at: &'static str| div().debug_selector(move || at.into()).child("Files");
        div()
            .size_full()
            .child(
                workbench_strip().tabs().child(
                    tab_list("tabs")
                        .child(one(0, "Description"))
                        .child(one(1, "Work").count(3))
                        .child(one(2, LONG)),
                ),
            )
            .child(workbench_strip().child(words("words")))
            .child(mode_strip().child(words("mode-words")))
    }
}

fn shown(cx: &mut TestAppContext) -> (gpui::Entity<Tabs>, &mut VisualTestContext) {
    cx.update(crate::init);
    let mut tabs = None;
    let window = crate::overlay::add_root_window(cx, |_, cx| {
        let view = cx.new(|_| Tabs(0));
        tabs = Some(view.clone());
        view
    });
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.simulate_resize(size(px(1000.), px(600.)));
    cx.run_until_parked();
    (tabs.expect("built"), cx)
}

fn bounds(cx: &mut VisualTestContext, part: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(part).expect(part)
}

#[gpui::test]
fn a_tab_is_chosen_by_the_pointer_and_by_the_keys(cx: &mut TestAppContext) {
    let (tabs, cx) = shown(cx);
    let at = bounds(cx, "tab-1").center();
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(cx.update(|_, cx| tabs.read(cx).0), 1);
    for (stop, press, want) in [(1, "enter", 0), (3, "space", 2)] {
        cx.update(|window, cx| {
            window.blur(cx);
            (0..stop).for_each(|_| window.focus_next(cx));
        });
        let keystroke = gpui::Keystroke::parse(press).expect("a key");
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        assert_eq!(cx.update(|_, cx| tabs.read(cx).0), want, "{press}");
    }
}

/// One height, chosen or not, and a long name cut; a bar's words start where
/// the rows under it do, a tab's as well as plain ones.
#[gpui::test]
fn a_tab_keeps_its_size_and_a_bar_its_edge(cx: &mut TestAppContext) {
    let (_, cx) = shown(cx);
    let rem = px(16.);
    for part in ["tab-0", "tab-1", "tab-2"] {
        assert_eq!(bounds(cx, part).size.height, CONTROL_H.to_pixels(rem));
    }
    assert_eq!(bounds(cx, "tab-2").size.width, rems(10.).to_pixels(rem));
    let edge = ROW_INSET.to_pixels(rem);
    assert_eq!(bounds(cx, "tab-0").left() + px(8.), edge);
    assert_eq!(bounds(cx, "words").left(), edge);
    assert_eq!(bounds(cx, "mode-words").left(), edge);
}
