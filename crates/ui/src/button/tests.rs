use super::{Action, action};
use crate::{Refuses as _, Short as _, tokens};
use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, TestAppContext,
    VisualTestContext, Window, div, px,
};
use std::cell::Cell;
use std::rc::Rc;

struct One {
    refused: bool,
    pressed: Rc<Cell<usize>>,
}

impl Render for One {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        let pressed = self.pressed.clone();
        let button: Action = action("one")
            .short()
            .label("Go")
            .refuses(self.refused.then_some("Not now"))
            .on_click(move |_, _, _| pressed.set(pressed.get() + 1));
        div().child(div().debug_selector(|| "one".into()).child(button))
    }
}

fn press(refused: bool, cx: &mut TestAppContext) -> usize {
    let pressed = Rc::new(Cell::new(0));
    let view = One {
        refused,
        pressed: pressed.clone(),
    };
    cx.update(gpui_component::init);
    let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| view);
    cx.run_until_parked();
    let at = cx.debug_bounds("one").expect("drawn").center();
    cx.simulate_click(at, gpui::Modifiers::none());
    pressed.get()
}

/// A refused action keeps its press from running, as a disabled one does.
#[gpui::test]
fn a_refused_action_does_not_run_its_press(cx: &mut TestAppContext) {
    assert_eq!(press(true, cx), 0);
}

/// The same action, not refused, runs it: the check above is not passing for
/// a click that missed.
#[gpui::test]
fn an_action_runs_its_press(cx: &mut TestAppContext) {
    assert_eq!(press(false, cx), 1);
}

/// A short action stands at the control height, the row of dense chrome.
#[gpui::test]
fn a_short_action_stands_at_the_control_height(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| One {
        refused: false,
        pressed: Rc::default(),
    });
    cx.run_until_parked();
    let height = cx.debug_bounds("one").expect("drawn").size.height;
    assert_eq!(height, tokens::CONTROL_H.to_pixels(px(16.)));
}

/// A removing button's words take the danger ink, on the secondary fill.
#[gpui::test]
fn a_removing_action_words_take_the_danger_ink(cx: &mut gpui::TestAppContext) {
    use gpui::Styled as _;
    cx.update(gpui_component::init);
    cx.update(|cx| {
        let mut button = crate::action("remove").label("Remove…").removes(cx);
        assert_eq!(
            button.style().text.color,
            Some(crate::status_ink(cx).danger)
        );
    });
}
