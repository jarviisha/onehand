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
