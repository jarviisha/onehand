//! The five row builders in one column, the same name in each, then in the
//! states each one has.

use crate::frame::{Handles, Part};
use crate::sample::{SHORT, WIDE};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};
use onehand_ui::{
    Layout as _, Press, RowAct, cut_name, fold_row, lead_row, meta_line, named_row, pick_row,
    tree_row,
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
}

impl Case {
    const ALL: [Case; 5] = [
        Case::Plain,
        Case::Picked,
        Case::Acts,
        Case::Refusing,
        Case::AtWork,
    ];

    fn label(self) -> &'static str {
        match self {
            Case::Plain => "Default",
            Case::Picked => "Selected",
            Case::Acts => "With a ⋯ menu",
            Case::Refusing => "With a button that can't be pressed",
            Case::AtWork => "With a busy button",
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
        Case::Plain | Case::Picked => None,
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

/// Every row builder in every case, one group per case, in a column `WIDE`
/// wide.
pub(crate) fn rows(handles: &Handles, cx: &App) -> AnyElement {
    let groups = Case::ALL.iter().map(|&case| {
        let drawn = ROWS.iter().map(|&part| {
            let key = format!("rows-{case:?}");
            match row(part, &key, SHORT, case, handles, cx) {
                Some(row) => row,
                None => meta_line(format!("{}: has no such state", part.label()), cx),
            }
        });
        div()
            .v_flex()
            .gap_1()
            .child(meta_line(case.label(), cx))
            .children(drawn)
    });
    div()
        .id("rows")
        .size_full()
        .overflow_y_scroll()
        .child(div().v_flex().w(WIDE).gap_6().p_4().children(groups))
        .into_any_element()
}
