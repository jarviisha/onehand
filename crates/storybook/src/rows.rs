//! The row builders one under another, the same name, state and width
//! in each, so their heights, text axes and insets compare down one edge;
//! then each builder in the states it has, where the app uses it, and it at
//! work in a scene of one such place.

use crate::frame::{Handles, Part, Storybook};
use crate::layout::{frame, page, section, state, titled};
use crate::sample::{DOCK_WIDE, LABEL_W, ROW_LABEL_W, SHORT, WIDE};
use crate::scenes::{Scenes, scene, used_in};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, div,
};
use onehand_ui::tokens::PAGE_WIDE;
use onehand_ui::{
    Icon, Layout as _, Paint as _, PartInk, Press, Refuses as _, RowAct, RowKeys, cut_name,
    fold_row, lead_row, meta_line, named_row, nav_row, pick_row, reading_line, tab_close,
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
    /// Refusing its own press.
    Refused,
}

impl Case {
    const ALL: [Case; 7] = [
        Case::Plain,
        Case::Picked,
        Case::Acts,
        Case::Refusing,
        Case::AtWork,
        Case::Closes,
        Case::Refused,
    ];

    fn label(self) -> &'static str {
        match self {
            Case::Plain => "Default",
            Case::Picked => "Selected",
            Case::Acts => "With a ⋯ menu",
            Case::Refusing => "With a button that can't be pressed",
            Case::AtWork => "With a busy button",
            Case::Closes => "With a close, on a hover",
            Case::Refused => "Can't be pressed",
        }
    }
}

/// When the sample thing last changed: one fact every row with a place for
/// it says, each in its own way, so the ways compare.
const AGO: &str = "2h ago";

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
        Case::Plain | Case::Picked | Case::Closes | Case::Refused => None,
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
            let row = named_row(key, focus, title).line(AGO);
            match (case, acts(case)) {
                (_, Some(acts)) => row.acts("Notes", acts).into_any_element(),
                (Case::Plain, None) => row.into_any_element(),
                _ => return None,
            }
        }
        Part::LeadRow => {
            let row = lead_row(key, focus, title).facts(SharedString::from(AGO));
            match (case, acts(case)) {
                (_, Some(acts)) => row.acts("Notes", acts).into_any_element(),
                (Case::Plain, None) => row.into_any_element(),
                _ => return None,
            }
        }
        Part::FoldRow => match case {
            Case::Plain => fold_row(key, focus, title).detail(AGO).into_any_element(),
            _ => return None,
        },
        Part::PickRow => match case {
            Case::Plain | Case::Picked => pick_row(key, picked, title)
                .part(AGO, PartInk::Facts)
                .into_any_element(),
            _ => return None,
        },
        Part::TreeRow => match case {
            Case::Plain | Case::Picked => tree_row(key.clone(), 0, picked)
                .child({
                    let marked = format!("{key}-name");
                    cut_name(marked.clone(), title)
                        .debug_selector(move || marked)
                        .flex_1()
                })
                .into_any_element(),
            Case::Closes => {
                let group = SharedString::from(format!("{key}-group"));
                let close = tab_close(format!("{key}-close"), "Close this shell", cx);
                tree_row(key.clone(), 0, false)
                    .group(group.clone())
                    .holds(focus)
                    .child(cut_name(format!("{key}-name"), title).flex_1())
                    .child({
                        let marked = format!("{key}-close-slot");
                        div()
                            .debug_selector(move || marked)
                            .child(tree_close(group, focus, close))
                    })
                    .into_any_element()
            }
            _ => return None,
        },
        Part::NavRow => {
            // Its words are the app's own, a word or a few, whatever the case.
            let row =
                nav_row(key, Icon::Folder, "Projects", RowKeys::Own(focus)).on_click(|_, _, _| {});
            match case {
                Case::Plain | Case::Picked => row.chosen(picked).count("3", true),
                Case::Refused => row.refuses(Some("Not while it runs")),
                Case::Acts | Case::Refusing | Case::AtWork | Case::Closes => return None,
            }
            .into_any_element()
        }
        Part::ReadingLine => match case {
            Case::Plain => {
                let marked = format!("{key}-name");
                reading_line(key)
                    .folds(false)
                    .holds(focus)
                    .on_click(|_, _, _| {})
                    .child(cut_name(marked.clone(), title).debug_selector(move || marked))
                    .into_any_element()
            }
            _ => return None,
        },
        Part::PageHead | Part::TabChip => return None,
    };
    Some(drawn)
}

const ROWS: [Part; 7] = [
    Part::NamedRow,
    Part::LeadRow,
    Part::FoldRow,
    Part::PickRow,
    Part::TreeRow,
    Part::NavRow,
    Part::ReadingLine,
];

/// Why a builder's words start off its peers' edge, where they do by design.
fn off_axis(part: Part) -> Option<&'static str> {
    match part {
        Part::FoldRow => Some(
            "Starts past its chevron's column, kept even with nothing to open, so names down a list of fold rows share an edge",
        ),
        Part::NavRow => Some("Starts past its icon's column, the rail's marks' own"),
        Part::ReadingLine => {
            Some("Has no fill to stand in, so it starts at its column's edge, past its arrow")
        }
        Part::TreeRow => Some("Starts at the tree's inset, the edge a Workbench bar's words take"),
        _ => None,
    }
}

/// The builders one under another: each its name in a quiet label
/// column, then its default with the same name and the same age at the same
/// width, inside a faint edge marking that width, and a note where a
/// builder's words start off its peers' edge on purpose.
fn overview(handles: &Handles, cx: &App) -> AnyElement {
    let palette = cx.palette();
    let lines = ROWS.iter().filter_map(|&part| {
        let sample = row(part, "overview", SHORT, Case::Plain, handles, cx)?;
        let marked = format!("overview-{}-sample", part.label());
        let sample = div()
            .debug_selector(move || marked.clone())
            .w(WIDE)
            .child(sample);
        let edged = div().border_1().border_color(palette.border).child(sample);
        let name = div()
            .flex_none()
            .w(ROW_LABEL_W)
            .font_family(palette.mono_font_family.clone())
            .text_xs()
            .text_color(palette.muted_foreground)
            .child(SharedString::from(part.label()));
        Some(
            // The label before its sample while the page has room, above it
            // in a narrow window, so the sample keeps its width either way;
            // a note beside it while there is room for one, under it else.
            div()
                .h_flex()
                .flex_wrap()
                .items_center()
                .gap_x_4()
                .gap_y_1()
                .child(name)
                .child(frame(edged, cx))
                .children(
                    off_axis(part)
                        .map(|note| div().flex_1().min_w(LABEL_W).child(meta_line(note, cx))),
                ),
        )
    });
    titled(
        "All side by side",
        "Each row builder's default, with the same name and age, at the widest list pane, inside a faint edge marking that width",
        div().v_flex().gap_2().children(lines),
        cx,
    )
}

/// The overview first, then each row builder in a section of its own: its
/// default first, then each state it has, every sample `WIDE` wide, as many
/// to a line as the page holds; then where the app uses it, and its scene.
pub(crate) fn rows(
    this: &Entity<Storybook>,
    scenes: &Scenes,
    handles: &Handles,
    cx: &App,
) -> AnyElement {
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
        let states = div()
            .h_flex()
            .flex_wrap()
            .items_start()
            .gap_x_6()
            .gap_y_3()
            .children(states);
        // Then where the app uses it, and it at work in one such place.
        let at_work = div()
            .v_flex()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(cx.palette().border)
            .children(used_in(part).map(|words| meta_line(words, cx)))
            .children(
                scene(part, this, scenes, handles, cx)
                    .map(|scene| div().max_w(DOCK_WIDE).child(scene)),
            );
        section(
            part.label(),
            part.role(),
            div().v_flex().gap_4().child(states).child(at_work),
            cx,
        )
    });
    page(
        "Rows",
        "The row builders side by side, then each in the states it has",
        PAGE_WIDE,
        div()
            .v_flex()
            .gap_6()
            .child(overview(handles, cx))
            .children(sections),
        cx,
    )
}
