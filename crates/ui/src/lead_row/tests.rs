//! A pressable row under strain: a long title beside its facts in a narrow
//! box, Enter opening it, and no `⋯` without acts.

use super::lead_row;
use crate::RowAct;
use gpui::{
    Context, FocusHandle, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px, rems,
};
use std::cell::Cell;
use std::rc::Rc;

struct One {
    focus: FocusHandle,
    acts: bool,
    opened: Rc<Cell<usize>>,
}

impl Render for One {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let opened = self.opened.clone();
        let row = lead_row("one", &self.focus, "word ".repeat(40))
            .facts("started 2h ago · working")
            .opens(Rc::new(move |_, _, _| opened.set(opened.get() + 1)));
        let row = match self.acts {
            true => row.acts(
                "One's actions",
                Rc::new([RowAct::new("Stop", Rc::new(|_, _, _| {}))]),
            ),
            false => row,
        };
        div().w(rems(20.)).child(row)
    }
}

fn mounted(acts: bool, cx: &mut TestAppContext) -> (gpui::Entity<One>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    cx.add_window_view(|_, cx| One {
        focus: cx.focus_handle().tab_stop(true),
        acts,
        opened: Rc::default(),
    })
}

/// The facts keep their whole width at the row's end and the title is cut
/// before them, so a long name never pushes them out.
#[gpui::test]
fn a_long_title_is_cut_before_its_facts(cx: &mut TestAppContext) {
    let (_, cx) = mounted(true, cx);
    cx.run_until_parked();
    let row = cx.debug_bounds("one").expect("row");
    let title = cx.debug_bounds("one-title").expect("title");
    let facts = cx.debug_bounds("one-facts").expect("facts");
    assert!(facts.right() <= row.right(), "{facts:?} inside {row:?}");
    assert!(title.right() <= facts.left(), "{title:?} before {facts:?}");
}

/// Enter on the row opens it, as a press does.
#[gpui::test]
fn enter_opens_the_row(cx: &mut TestAppContext) {
    let (view, cx) = mounted(false, cx);
    cx.run_until_parked();
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    cx.run_until_parked();
    // The test window sends a key's press alone; a focused element is
    // clicked on the release, as the platform sends it.
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| view.read(cx).opened.get()), 1);
}

/// A row with no acts draws no `⋯`.
#[gpui::test]
fn no_acts_no_more(cx: &mut TestAppContext) {
    let (_, cx) = mounted(false, cx);
    cx.run_until_parked();
    assert!(cx.debug_bounds("one-slot").is_none());
}

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Enter on a row inside a dialog opens the row, and the dialog's own
/// confirm, which would press its primary, does not run as well.
#[gpui::test]
fn enter_on_a_lead_row_in_a_dialog_opens_the_row(cx: &mut TestAppContext) {
    use crate::Overlays as _;
    use gpui::AppContext as _;
    cx.update(crate::init);
    let window = crate::add_root_window(cx, |_, cx| cx.new(|_| Blank));
    let cx = &mut VisualTestContext::from_window(window, cx);
    let focus = cx.update(|_, cx| cx.focus_handle().tab_stop(true));
    let opened: Rc<Cell<usize>> = Rc::default();
    let confirmed: Rc<Cell<usize>> = Rc::default();
    {
        let (focus, opened, confirmed) = (focus.clone(), opened.clone(), confirmed.clone());
        cx.update(move |window, cx| {
            window.open_dialog(cx, move |dialog, _, _| {
                let (focus, opened) = (focus.clone(), opened.clone());
                let confirmed = confirmed.clone();
                dialog
                    .on_ok(move |_, _, _| {
                        confirmed.set(confirmed.get() + 1);
                        false
                    })
                    .content(move |body, _, _| {
                        let opened = opened.clone();
                        body.child(
                            lead_row("in-dialog", &focus, "a folder")
                                .opens(Rc::new(move |_, _, _| opened.set(opened.get() + 1))),
                        )
                    })
            })
        });
    }
    cx.run_until_parked();
    cx.update(|window, cx| focus.focus(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    cx.run_until_parked();
    assert_eq!(opened.get(), 1, "the row opens once");
    assert_eq!(confirmed.get(), 0, "the dialog's confirm stays its own");
}

struct Badged {
    focus: FocusHandle,
    other: FocusHandle,
}

impl Render for Badged {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let badges = |n: usize| {
            (0..n)
                .map(|i| crate::label_badge(format!("label-{i}"), cx))
                .collect::<Vec<_>>()
        };
        div()
            .w(rems(20.))
            .child(
                lead_row("badged", &self.focus, "x".repeat(80))
                    .lead_words("2m")
                    .badges(badges(3))
                    .facts("2h ago"),
            )
            .child(lead_row("timed", &self.other, "short").lead_words("3d 4h"))
    }
}

/// At a narrow width the facts keep their whole width, the badges give
/// way, and the name keeps its least.
#[gpui::test]
fn lead_row_badges_give_way_before_the_name(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|_, cx| Badged {
        focus: cx.focus_handle(),
        other: cx.focus_handle(),
    });
    cx.run_until_parked();
    let row = cx.debug_bounds("badged").expect("row");
    let title = cx.debug_bounds("badged-title").expect("title");
    let badges = cx.debug_bounds("badged-badges").expect("badges");
    let facts = cx.debug_bounds("badged-facts").expect("facts");
    assert!(facts.right() <= row.right(), "{facts:?} inside {row:?}");
    assert!(
        badges.right() <= facts.left(),
        "{badges:?} before {facts:?}"
    );
    assert!(
        title.right() <= badges.left(),
        "{title:?} before {badges:?}"
    );
    assert!(
        title.size.width >= px(80.),
        "the name keeps its least: {title:?}"
    );
}

/// A time lead holds a column of its own, so names start on one edge
/// whatever the time says.
#[gpui::test]
fn a_lead_words_holds_its_column(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|_, cx| Badged {
        focus: cx.focus_handle(),
        other: cx.focus_handle(),
    });
    cx.run_until_parked();
    let one = cx.debug_bounds("badged-title").expect("title");
    let two = cx.debug_bounds("timed-title").expect("title");
    assert_eq!(one.left(), two.left());
}

struct Narrow {
    focus: FocusHandle,
}

impl Render for Narrow {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        div().w(rems(11.)).child(
            lead_row("narrow", &self.focus, "x".repeat(80))
                .lead_words("2m")
                .facts("started 2h ago · working"),
        )
    }
}

/// Where the row cannot hold the name's least and its facts, the facts go
/// whole, rather than being cut or pushing past the row's end.
#[gpui::test]
fn facts_that_do_not_fit_go_whole(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|_, cx| Narrow {
        focus: cx.focus_handle(),
    });
    cx.run_until_parked();
    let row = cx.debug_bounds("narrow").expect("row");
    let title = cx.debug_bounds("narrow-title").expect("title");
    assert!(title.right() <= row.right(), "{title:?} inside {row:?}");
    assert!(
        cx.debug_bounds("narrow-facts").is_none(),
        "the facts went whole"
    );
}

/// A row says its name whole on a hover where the caller gives no words of
/// its own, since its name is cut where its room ends.
#[test]
fn a_lead_row_without_a_tip_says_its_name_whole() {
    let name = gpui::SharedString::from("a name cut where its room ends");
    assert_eq!(super::hover_words(None, &name), name);
    assert_eq!(
        super::hover_words(Some("Attach to this session".into()), &name),
        "Attach to this session"
    );
}
