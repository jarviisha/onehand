use super::*;
use onehand_core::workflow::StepKind;

#[test]
fn grid_columns_steps_down() {
    for (width, columns) in [
        (80., 4),
        (75., 4),
        (74.9, 3),
        (56., 3),
        (55.9, 2),
        (37., 2),
        (36.9, 1),
        (5., 1),
    ] {
        assert_eq!(grid_columns(gpui::rems(width)), columns, "at {width}rem");
    }
}

#[test]
fn tone_by_kind() {
    assert!(matches!(tone(&StepKind::Push), Tone::Forge));
    assert!(matches!(tone(&StepKind::PullRequest), Tone::Forge));
    assert!(matches!(
        tone(&StepKind::Approval { of: "plan".into() }),
        Tone::Approval
    ));
    assert!(matches!(
        tone(&StepKind::Command {
            command: None,
            on_fail: "plan".into(),
            timeout: None,
        }),
        Tone::Command
    ));
}

/// Two cards to a row, the first's words too long for it and the second's
/// taking one line fewer.
struct Pair;

impl gpui::Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let card = |name: &'static str, lines: usize| {
            onehand_ui::press_card(name, None)
                .debug_selector(move || name.into())
                .children((0..lines).map(|_| div().truncate().child("word ".repeat(80))))
                .into_any_element()
        };
        div()
            .w(gpui::px(600.))
            .debug_selector(|| "grid".into())
            .child(rows(vec![card("first", 3), card("second", 2)], 2))
    }
}

#[gpui::test]
fn cards_share_their_row_whatever_their_words(cx: &mut gpui::TestAppContext) {
    cx.update(onehand_ui::init);
    let (_, cx) = cx.add_window_view(|_, _| Pair);
    let mut at = |name| cx.debug_bounds(name).expect(name);
    let (grid, first, second) = (at("grid"), at("first"), at("second"));
    assert!(first.right() < second.left(), "{first:?} over {second:?}");
    assert_eq!(second.right(), grid.right());
    assert_eq!(first.size, second.size, "a row's cards are one size");
}
