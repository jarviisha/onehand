//! The five row builders one under another, the same name, state and width
//! in each, so their heights, text axes and insets compare down one edge;
//! then each builder in the states it has.

use crate::frame::{Handles, Part};
use crate::layout::{frame, label, page, section, state, titled};
use crate::sample::{LABEL_W, SHORT, WIDE};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div,
};
use onehand_ui::tokens::PAGE_WIDE;
use onehand_ui::{
    Layout as _, Press, RowAct, cut_name, fold_row, lead_row, named_row, pick_row, tab_close,
    tree_close, tree_row,
};
use std::rc::Rc;

/// The state a row is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Case {
    Plain,
    /// Picked by a list's keys.
    Picked,
    /// With an act behind its `⋯`.
    Acts,
    /// With an act drawn as a button that refuses.
    Refusing,
    /// With an act drawn as a button whose work is running.
    AtWork,
    /// With a close at its end, shown on a hover or the keyboard.
    Closes,
}

impl Case {
    const ALL: [Case; 6] = [
        Case::Plain,
        Case::Picked,
        Case::Acts,
        Case::Refusing,
        Case::AtWork,
        Case::Closes,
    ];

    fn label(self) -> &'static str {
        match self {
            Case::Plain => "Default",
            Case::Picked => "Selected",
            Case::Acts => "With a ⋯ menu",
            Case::Refusing => "With a button that can't be pressed",
            Case::AtWork => "With a busy button",
            Case::Closes => "With a close, on a hover",
        }
    }
}

/// What a press runs here: nothing.
fn noop() -> Press {
    Rc::new(|_, _, _| {})
}

/// The acts a row carries in `case`, if the case is about acts.
fn acts(case: Case) -> Option<Rc<[RowAct]>> {
    let act = RowAct::new("Open", noop());
    match case {
        Case::Acts => Some(Rc::from([act, RowAct::new("Remove", noop()).danger()])),
        Case::Refusing => Some(Rc::from([act
            .refuses(Some("Not while it runs"))
            .answer(true)])),
        Case::AtWork => Some(Rc::from([act.loading(true).answer(true)])),
        Case::Plain | Case::Picked | Case::Closes => None,
    }
}

/// `part` drawn in `case`, keyed `key` and named `title`, or `None` where the
/// part is not a row or has no such state: nothing is faked to fill it.
pub(crate) fn row(
    part: Part,
    key: &str,
    title: &str,
    case: Case,
    handles: &Handles,
    cx: &App,
) -> Option<AnyElement> {
    let key = SharedString::from(format!("{key}-{}", part.label()));
    let focus = &handles.of(&key, cx);
    let title = SharedString::from(title.to_string());
    let picked = case == Case::Picked;
    let drawn = match part {
        Part::NamedRow => {
            let row = named_row(key, focus, title).line("2 hours ago");
            match (case, acts(case)) {
                (_, Some(acts)) => row.acts("Notes", acts).into_any_element(),
                (Case::Plain, None) => row.into_any_element(),
                _ => return None,
            }
        }
        Part::LeadRow => {
            let row = lead_row(key, focus, title);
            match (case, acts(case)) {
                (_, Some(acts)) => row.acts("Notes", acts).into_any_element(),
                (Case::Plain, None) => row.into_any_element(),
                _ => return None,
            }
        }
        Part::FoldRow => match case {
            Case::Plain => fold_row(key, focus, title)
                .detail("2 hours ago")
                .into_any_element(),
            _ => return None,
        },
        Part::PickRow => match case {
            Case::Plain | Case::Picked => pick_row(key, picked, title).into_any_element(),
            _ => return None,
        },
        Part::TreeRow => match case {
            Case::Plain | Case::Picked => tree_row(key.clone(), 0, picked, cx)
                .child(cut_name(format!("{key}-name"), title))
                .into_any_element(),
            Case::Closes => {
                let group = SharedString::from(format!("{key}-group"));
                let close = tab_close(format!("{key}-close"), "Close this shell", cx);
                tree_row(key.clone(), 0, false, cx)
                    .group(group.clone())
                    .track_focus(focus)
                    .child(cut_name(format!("{key}-name"), title))
                    .child(tree_close(group, focus, close))
                    .into_any_element()
            }
            _ => return None,
        },
        Part::PageHead | Part::TabChip => return None,
    };
    Some(drawn)
}

const ROWS: [Part; 5] = [
    Part::NamedRow,
    Part::LeadRow,
    Part::FoldRow,
    Part::PickRow,
    Part::TreeRow,
];

/// The five builders one under another: each its name in the storybook's
/// label column, then its default with the same name at the same width, so
/// the starts of their words share one axis down the column.
fn overview(handles: &Handles, cx: &App) -> AnyElement {
    let lines = ROWS.iter().filter_map(|&part| {
        let sample = row(part, "overview", SHORT, Case::Plain, handles, cx)?;
        let marked = format!("overview-{}-sample", part.label());
        let sample = div()
            .debug_selector(move || marked.clone())
            .w(WIDE)
            .child(sample);
        Some(
            // The label before its sample while the page has room, above it
            // in a narrow window, so the sample keeps its width either way.
            div()
                .h_flex()
                .flex_wrap()
                .items_center()
                .gap_x_4()
                .gap_y_1()
                .child(div().flex_none().w(LABEL_W).child(label(part.label(), cx)))
                .child(frame(sample, cx)),
        )
    });
    titled(
        "All five side by side",
        "Each row builder's default, with the same name, at the widest list pane",
        div().v_flex().gap_2().children(lines),
        cx,
    )
}

/// The overview first, then each row builder in a section of its own: its
/// default first, then each state it has, every sample `WIDE` wide, as many
/// to a line as the page holds.
pub(crate) fn rows(handles: &Handles, cx: &App) -> AnyElement {
    let sections = ROWS.iter().map(|&part| {
        let states = Case::ALL.iter().filter_map(|&case| {
            let key = format!("rows-{case:?}");
            let sample = row(part, &key, SHORT, case, handles, cx)?;
            let marked = format!("{key}-{}-sample", part.label());
            let sample = div()
                .debug_selector(move || marked.clone())
                .w(WIDE)
                .child(sample);
            Some(state(case.label(), frame(sample, cx), cx))
        });
        section(
            part.label(),
            part.role(),
            div()
                .h_flex()
                .flex_wrap()
                .items_start()
                .gap_x_6()
                .gap_y_3()
                .children(states),
            cx,
        )
    });
    page(
        "Rows",
        "The five row builders side by side, then each in the states it has",
        PAGE_WIDE,
        div()
            .v_flex()
            .gap_6()
            .child(overview(handles, cx))
            .children(sections),
        cx,
    )
}
