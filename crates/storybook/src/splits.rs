//! The splits a person drags: side to side, top to bottom, and a list beside
//! its detail, which stands one at a time where the room is too narrow. Each
//! pane holds what such a pane holds in the app (a list, an issue read in
//! full, a command's output), so a drag shows how the content takes the room.

use crate::layout::{AROUND, framed, page_at_least, section, state};
use crate::layouts::{issue_detail, issue_list};
use crate::sample::DOCK_NARROWEST;
use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Rems, Styled as _, Window, div};
use onehand_ui::tokens::PAGE_WIDE;
use onehand_ui::{
    Layout as _, ListWidths, SplitState, back_link, h_resizable, list_detail, split_panel,
    v_resizable, well,
};

/// The list's widths in the list-and-detail samples: narrow enough that it
/// stands beside its detail inside the storybook's column.
const LIST: ListWidths = ListWidths::new(10., 8., 14.);

/// A container that holds the list and its detail side by side: the list's
/// start and the detail's least, with nothing to spare.
const BESIDE: Rems = gpui::rems(34.);

/// Where each split's dividers stand, kept from frame to frame.
pub(crate) struct Splits {
    across: SplitState,
    down: SplitState,
    beside: SplitState,
    alone: SplitState,
}

impl Splits {
    pub(crate) fn new(cx: &mut App) -> Self {
        Self {
            across: SplitState::new(cx),
            down: SplitState::new(cx),
            beside: SplitState::new(cx),
            alone: SplitState::new(cx),
        }
    }
}

/// A command's output, as a dock under the conversation shows it.
fn output(cx: &App) -> AnyElement {
    div()
        .size_full()
        .overflow_hidden()
        .p_2()
        .child(
            well(cx)
                .p_2()
                .child("cargo test -p onehand-core")
                .child("test result: ok. 412 passed; 0 failed"),
        )
        .into_any_element()
}

/// A list beside its detail in a container `width` wide, or the detail alone
/// under the way back when the two do not fit.
fn list_and_detail(
    id: &'static str,
    state: &SplitState,
    width: Rems,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let layout = list_detail(&state.sizes(cx), &LIST, width, window.rem_size());
    let drawn = match layout.side_by_side {
        true => h_resizable(id)
            .with_state(state)
            .child(
                // Not grown, as the app's lists are not: a list that grows
                // takes what the detail leaves.
                split_panel()
                    .size(layout.start)
                    .size_range(layout.range)
                    .flex_none()
                    .child(issue_list(id)),
            )
            .child(
                split_panel()
                    .size_range(layout.detail)
                    .child(issue_detail(id, cx)),
            )
            .into_any_element(),
        false => div()
            .v_flex()
            .gap_2()
            .p_2()
            .child(
                div()
                    .h_flex()
                    .child(back_link("splits-back", "Documents", cx)),
            )
            .child(issue_detail(id, cx))
            .into_any_element(),
    };
    div().w(width).h_72().child(drawn).into_any_element()
}

/// Each split in a section of its own; drag a seam to see it held.
pub(crate) fn splits(splits: &Splits, window: &Window, cx: &App) -> AnyElement {
    let across = h_resizable("splits-across")
        .with_state(&splits.across)
        .child(split_panel().child(issue_list("splits-across")))
        .child(split_panel().child(issue_detail("splits-across", cx)));
    let down = v_resizable("splits-down")
        .with_state(&splits.down)
        .child(split_panel().child(issue_detail("splits-down", cx)))
        .child(split_panel().child(output(cx)));
    let sections = [
        section(
            "h_resizable",
            "A split laid out side to side; its seam draws only while it is held",
            framed(div().h_72().child(across), cx),
            cx,
        ),
        section(
            "v_resizable",
            "A split laid out top to bottom, its seam drawn the same way",
            framed(div().h_72().child(down), cx),
            cx,
        ),
        section(
            "list_detail",
            "A list beside its detail while the container holds both, else one at a time",
            div()
                .v_flex()
                .gap_4()
                .child(state(
                    "Room for both",
                    framed(
                        list_and_detail("splits-beside", &splits.beside, BESIDE, window, cx),
                        cx,
                    ),
                    cx,
                ))
                .child(state(
                    "The narrowest Workbench",
                    framed(
                        list_and_detail("splits-alone", &splits.alone, DOCK_NARROWEST, window, cx),
                        cx,
                    ),
                    cx,
                ))
                .into_any_element(),
            cx,
        ),
    ];
    page_at_least(
        "Splits",
        "Each split a person drags, and a list beside its detail at two widths",
        PAGE_WIDE,
        Some(gpui::rems(BESIDE.0 + AROUND.0)),
        div().v_flex().gap_6().children(sections),
        cx,
    )
}
