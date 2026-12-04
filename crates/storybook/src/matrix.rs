//! One part drawn in every hard case at once: a column per case, a band per
//! width and zoom.
//!
//! A cell's width is set outside its zoom, as a panel's dock keeps its width
//! when the panel is zoomed: at 150% a part gets the same pixels and fewer
//! rems, so zoom only ever strains it harder. A cell never shrinks or grows to
//! fit and clips what runs past it, so an overflow shows as clipping rather
//! than being absorbed. The grid outgrows the window, so it scrolls both ways
//! in a plain box.

use crate::frame::{Handles, Part};
use crate::layout::{frame, heading, section, unframed};
use crate::rows::{Case, row};
use crate::sample::{
    DOCK_NARROWEST, DOCK_WIDE, NARROW, PAGE_NARROWEST, SHORT, WIDE, unbroken, words,
};
use crate::strips::{head, issue_tabs};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Rems,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, div,
};
use onehand_ui::tokens::{PAGE_WIDE, SCROLLBAR_W};
use onehand_ui::{Layout as _, meta_line, page_top, scrollbar, zoom::Zoom};

/// The hard cases, one column each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Column {
    Short,
    Words,
    Unbroken,
    Refusing,
    AtWork,
}

impl Column {
    const ALL: [Column; 5] = [
        Column::Short,
        Column::Words,
        Column::Unbroken,
        Column::Refusing,
        Column::AtWork,
    ];

    fn label(self) -> &'static str {
        match self {
            Column::Short => "Short name",
            Column::Words => "Long name, with spaces",
            Column::Unbroken => "Long name, no spaces",
            Column::Refusing => "Button can't be pressed",
            Column::AtWork => "Button busy",
        }
    }
}

/// Whether `part` has the case `column` draws: every part takes a name, and
/// only the parts that carry acts can refuse or be at work.
pub(crate) fn applies(part: Part, column: Column) -> bool {
    match column {
        Column::Short | Column::Words | Column::Unbroken => true,
        Column::Refusing | Column::AtWork => {
            matches!(part, Part::NamedRow | Part::LeadRow | Part::PageHead)
        }
    }
}

/// What `part` draws in `column`, or `None` where it has no such case.
fn content(
    part: Part,
    column: Column,
    key: &str,
    handles: &Handles,
    cx: &App,
) -> Option<AnyElement> {
    if !applies(part, column) {
        return None;
    }
    let (title, case) = match column {
        Column::Short => (SHORT.to_string(), Case::Plain),
        Column::Words => (words(), Case::Plain),
        Column::Unbroken => (unbroken(), Case::Plain),
        Column::Refusing => (SHORT.to_string(), Case::Refusing),
        Column::AtWork => (SHORT.to_string(), Case::AtWork),
    };
    match part {
        Part::PageHead => {
            head(key, &title, case, cx).map(|head| page_top(None, [head]).into_any_element())
        }
        Part::TabChip => Some(issue_tabs(key, &title, cx)),
        _ => row(part, key, &title, case, handles, cx),
    }
}

/// The wide and the narrow width `part` is strained at: the most and the
/// least of the place the app draws it in.
pub(crate) fn widths(part: Part) -> (Rems, Rems) {
    match part {
        Part::PageHead => (PAGE_WIDE, PAGE_NARROWEST),
        Part::TabChip => (DOCK_WIDE, DOCK_NARROWEST),
        Part::NamedRow | Part::LeadRow | Part::FoldRow | Part::PickRow | Part::TreeRow => {
            (WIDE, NARROW)
        }
    }
}

/// Where the app draws `part`, which its widths are taken from.
fn place(part: Part) -> &'static str {
    match part {
        Part::PageHead => "agent pane",
        Part::TabChip => "Workbench",
        _ => "list pane",
    }
}

/// One cell: `part` in `column`, `width` wide whatever its zoom, or `None`
/// where the part has no such case.
fn cell(
    part: Part,
    column: Column,
    (band, width): (&'static str, Rems),
    percent: u32,
    handles: &Handles,
    cx: &App,
) -> Option<AnyElement> {
    let key = format!("cell-{}-{column:?}-{band}-{percent}", part.label());
    let drawn = Zoom::at(percent as f32 / 100.).scale(content(part, column, &key, handles, cx)?);
    let sample = format!("{key}-sample");
    let drawn = div().debug_selector(move || sample.clone()).child(drawn);
    div()
        .debug_selector(move || key.clone())
        .flex_none()
        .w(width)
        .overflow_hidden()
        .child(drawn)
        .into_any_element()
        .into()
}

/// `part` in every column, at a wide and a narrow width, each at 100% and
/// 150%: one section per band, its width and zoom in its name, the columns'
/// names in a row of their own over framed cells.
pub(crate) fn matrix(part: Part, handles: &Handles, scroll: &ScrollHandle, cx: &App) -> AnyElement {
    let (wide, narrow) = widths(part);
    let bands = [("wide", wide), ("narrow", narrow)]
        .into_iter()
        .flat_map(|band| [100, 150].into_iter().map(move |percent| (band, percent)));
    let bands = bands.map(|(band, percent)| {
        let cells = Column::ALL.iter().map(|&column| {
            match cell(part, column, band, percent, handles, cx) {
                Some(cell) => frame(cell, cx),
                // Words of the storybook's own, never framed as a sample.
                None => unframed(
                    div()
                        .w(band.1)
                        .child(meta_line("This part has no such state", cx)),
                    cx,
                ),
            }
        });
        // The columns' names in a row of their own, each as wide as its cell
        // and edged as it is, unseen, so each name stands over its cell: a
        // name that wraps lowers the whole row, never one sample.
        let names = Column::ALL.iter().map(|&column| {
            let marked = format!("name-{column:?}-{}-{percent}", band.0);
            unframed(
                div()
                    .debug_selector(move || marked.clone())
                    .w(band.1)
                    .child(meta_line(column.label(), cx)),
                cx,
            )
        });
        let title = format!(
            "{} {} · {} rem · zoom {percent}%",
            match band.0 {
                "wide" => "Widest",
                _ => "Narrowest",
            },
            place(part),
            band.1.0,
        );
        div()
            .v_flex()
            .gap_2()
            .child(div().font_medium().child(title))
            .child(div().h_flex().items_start().gap_4().children(names))
            .child(div().h_flex().items_start().gap_4().children(cells))
    });
    let grid = div()
        .flex_none()
        // Centred while the grid is narrower than the room; wider, the
        // margins give out and it starts at its first column, where a centred
        // grid would push its first columns out of the scroll's reach.
        .mx_auto()
        .v_flex()
        .gap_10()
        .px_8()
        .py_6()
        .child(heading(
            "Strain matrix",
            "Each column a hard case, each band a width and a zoom; a cell keeps its width and cuts what runs past it",
            cx,
        ))
        .child(section(
            part.label(),
            part.role(),
            div().v_flex().gap_10().children(bands),
            cx,
        ));
    // A row, not a column, and the grid not stretched: a stretched child is
    // exactly the box's width, which leaves nothing to scroll to sideways.
    // The gutters keep the last cells clear of the bars.
    let scrolled = div()
        .id("matrix")
        .size_full()
        .h_flex()
        .items_start()
        .pr(SCROLLBAR_W)
        .pb(SCROLLBAR_W)
        .overflow_scroll()
        .track_scroll(scroll)
        .child(grid);
    div()
        .id("matrix-frame")
        .relative()
        .size_full()
        .child(scrolled)
        .child(scrollbar(scroll).both_ways().always_shown())
        .into_any_element()
}

#[cfg(test)]
mod tests;
