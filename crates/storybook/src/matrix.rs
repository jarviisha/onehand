//! One part drawn in every hard case at once: a group per case, a column per
//! width, a line per zoom.
//!
//! A cell's width is set outside its zoom, as a panel's dock keeps its width
//! when the panel is zoomed: at 150% a part gets the same pixels and fewer
//! rems, so zoom only ever strains it harder. A cell never shrinks or grows to
//! fit and clips what runs past it, so an overflow shows as clipping rather
//! than being absorbed; a faint line at each of its sides marks where it ends.
//!
//! Every column holds one width in every group, so the wide cells of one case
//! stand over the wide cells of the next, and a label column at the start
//! says the case and the zoom of each line. A bar above the grid stays put:
//! it names the part, and narrows the grid to a width, a zoom or a case,
//! so a part too wide for the window can be read without scrolling sideways.
//! Where the grid is still wider than the window, it scrolls both ways in a
//! plain box.

use crate::frame::{Handles, Part, Storybook};
use crate::layout::{heading, label, titled};
use crate::rows::{Case, row};
use crate::sample::{
    BOARD_COLUMN, DOCK_NARROWEST, DOCK_WIDE, LABEL_W, NARROW, NAV_NARROWEST, PAGE_NARROWEST, SHORT,
    WIDE, unbroken, words,
};
use crate::strips::{head, issue_tabs};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _, Rems,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, div,
};
use onehand_ui::tokens::{PAGE_WIDE, SCROLLBAR_W};
use onehand_ui::{
    ControlSize, Layout as _, Paint as _, choice_track, meta_line, page_top, scrollbar, segment,
    zoom::Zoom,
};

/// The hard cases, one group each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Column {
    Short,
    Words,
    Unbroken,
    Refusing,
    AtWork,
}

impl Column {
    pub(crate) const ALL: [Column; 5] = [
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

    /// The case's name in the bar, short enough for its choices to share a
    /// line.
    fn short_label(self) -> &'static str {
        match self {
            Column::Short => "Short",
            Column::Words => "Spaces",
            Column::Unbroken => "No spaces",
            Column::Refusing => "Refusing",
            Column::AtWork => "Busy",
        }
    }

    /// The case's name in the place a run writes down: its short name, in
    /// lower case and run together.
    pub(crate) fn slug(self) -> String {
        self.short_label().to_lowercase().replace(' ', "")
    }
}

/// Which widths, zooms and cases the grid shows: each `None` for all of
/// them, which is where it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Focus {
    pub(crate) band: Option<Band>,
    pub(crate) zoom: Option<u32>,
    pub(crate) case: Option<Column>,
}

/// One of the two widths a part is strained at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Band {
    Wide,
    Narrow,
}

impl Band {
    pub(crate) const ALL: [Band; 2] = [Band::Wide, Band::Narrow];

    /// The band's name in a cell's key, and in the place a run writes down.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Band::Wide => "wide",
            Band::Narrow => "narrow",
        }
    }
}

/// The zooms a part is drawn at.
pub(crate) const ZOOMS: [u32; 2] = [100, 150];

impl Focus {
    fn bands(self) -> impl Iterator<Item = Band> {
        Band::ALL
            .into_iter()
            .filter(move |band| self.band.is_none_or(|b| b == *band))
    }

    fn zooms(self) -> impl Iterator<Item = u32> {
        ZOOMS
            .into_iter()
            .filter(move |zoom| self.zoom.is_none_or(|z| z == *zoom))
    }

    fn cases(self) -> impl Iterator<Item = Column> {
        Column::ALL
            .into_iter()
            .filter(move |case| self.case.is_none_or(|c| c == *case))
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
        // A named row stands no narrower than a board's column, a lead row
        // than the Workbench (an issue's files); the rest as narrow as a
        // list pane goes.
        Part::NamedRow => (WIDE, BOARD_COLUMN),
        Part::LeadRow => (WIDE, DOCK_NARROWEST),
        Part::NavRow => (WIDE, NAV_NARROWEST),
        Part::FoldRow | Part::PickRow | Part::TreeRow | Part::ReadingLine => (WIDE, NARROW),
    }
}

fn width(part: Part, band: Band) -> Rems {
    let (wide, narrow) = widths(part);
    match band {
        Band::Wide => wide,
        Band::Narrow => narrow,
    }
}

/// Where the app draws `part` at `band`'s end, which its width is taken
/// from.
fn place(part: Part, band: Band) -> &'static str {
    match (part, band) {
        (Part::PageHead, _) => "agent pane",
        (Part::TabChip, _) | (Part::LeadRow, Band::Narrow) => "Workbench",
        (Part::NamedRow, Band::Narrow) => "board column",
        (Part::NavRow, Band::Narrow) => "Settings' list",
        _ => "list pane",
    }
}

/// What a column's head says: the place, which end of it, and its width.
fn band_name(part: Part, band: Band) -> String {
    let end = match band {
        Band::Wide => "Widest",
        Band::Narrow => "Narrowest",
    };
    format!("{end} {} · {} rem", place(part, band), width(part, band).0)
}

/// A column's slot: `inner` with a line at each side, which marks where a
/// cell ends. A head takes the same slot with its lines unseen, so the two
/// stand on one axis.
fn slot(inner: impl gpui::IntoElement, seen: bool, cx: &App) -> gpui::Div {
    let edge = match seen {
        true => cx.palette().border,
        false => cx.palette().transparent,
    };
    div()
        .flex_none()
        .border_x_1()
        .border_color(edge)
        .child(inner)
}

/// One cell: `part` in `column`, `width` wide whatever its zoom, or the
/// storybook's own words where the part has no such case.
fn cell(
    part: Part,
    column: Column,
    band: Band,
    percent: u32,
    handles: &Handles,
    cx: &App,
) -> AnyElement {
    let key = format!("cell-{}-{column:?}-{}-{percent}", part.label(), band.key());
    let width = width(part, band);
    let Some(drawn) = content(part, column, &key, handles, cx) else {
        // Words of the storybook's own, on its own fill, so they are never
        // read as a sample's line.
        let marked = format!("none-{}-{column:?}-{}-{percent}", part.label(), band.key());
        return slot(
            div()
                .debug_selector(move || marked.clone())
                .w(width)
                .px_2()
                .py_1()
                .rounded(cx.palette().radius)
                .bg(cx.palette().window)
                .child(meta_line("This part has no such state", cx)),
            false,
            cx,
        )
        .into_any_element();
    };
    let drawn = Zoom::at(percent as f32 / 100.).scale(drawn);
    let sample = format!("{key}-sample");
    let drawn = div().debug_selector(move || sample.clone()).child(drawn);
    slot(
        div()
            .debug_selector(move || key.clone())
            .w(width)
            .overflow_hidden()
            .child(drawn),
        true,
        cx,
    )
    .into_any_element()
}

/// The label column's slot, as wide for every line, so the cells beside it
/// start on one axis.
fn label_slot(inner: impl gpui::IntoElement) -> gpui::Div {
    div().flex_none().w(LABEL_W).child(inner)
}

/// One case's group: its name over the label column and each width's name
/// over its column, then a line per zoom.
fn group(part: Part, column: Column, focus: Focus, handles: &Handles, cx: &App) -> AnyElement {
    let heads = focus.bands().map(|band| {
        let marked = format!("head-{column:?}-{}", band.key());
        slot(
            div()
                .debug_selector(move || marked.clone())
                .w(width(part, band))
                .child(meta_line(band_name(part, band), cx)),
            false,
            cx,
        )
    });
    let lines = focus.zooms().map(|percent| {
        let cells = focus
            .bands()
            .map(move |band| cell(part, column, band, percent, handles, cx));
        div()
            .h_flex()
            .items_start()
            .gap_4()
            .child(label_slot(meta_line(format!("Zoom {percent}%"), cx)))
            .children(cells)
    });
    div()
        .v_flex()
        .gap_2()
        .child(
            div()
                .h_flex()
                .items_end()
                .gap_4()
                .child(label_slot(div().font_medium().child(column.label())))
                .children(heads),
        )
        .children(lines)
        .into_any_element()
}

/// A row of choices in the bar, `chosen` among `labels`, each pick handing
/// its index to `pick`.
fn choices(
    id: &'static str,
    labels: &[&'static str],
    chosen: usize,
    pick: impl Fn(usize, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let pick = std::rc::Rc::new(pick);
    let segments = labels.iter().enumerate().map(|(i, label)| {
        let pick = pick.clone();
        segment((id, i), *label, i == chosen, ControlSize::Short, cx)
            .on_click(move |_, _, cx| pick(i, cx))
    });
    choice_track(segments, cx).into_any_element()
}

/// One of the bar's settings: its name, then its choices.
fn setting(name: &'static str, control: AnyElement, cx: &App) -> AnyElement {
    div()
        .h_flex()
        .items_center()
        .gap_2()
        .child(meta_line(name, cx))
        .child(control)
        .into_any_element()
}

/// The bar above the grid, on the storybook's fill: the part's name, then
/// what narrows the grid. It wraps in a narrow window rather than hiding a
/// choice.
fn bar(part: Part, focus: Focus, this: &Entity<Storybook>, cx: &App) -> AnyElement {
    let set = |change: fn(&mut Focus, usize)| {
        let this = this.downgrade();
        move |i: usize, cx: &mut App| {
            this.update(cx, |this, cx| {
                let mut focus = this.focus();
                change(&mut focus, i);
                this.set_focus(focus, cx);
            })
            .ok();
        }
    };
    let band = match focus.band {
        None => 0,
        Some(Band::Wide) => 1,
        Some(Band::Narrow) => 2,
    };
    let zoom = match focus.zoom {
        None => 0,
        Some(percent) => 1 + ZOOMS.iter().position(|z| *z == percent).unwrap_or(0),
    };
    let case = focus
        .case
        .and_then(|case| Column::ALL.iter().position(|c| *c == case))
        .map_or(0, |i| i + 1);
    let cases: Vec<&'static str> = std::iter::once("All")
        .chain(Column::ALL.iter().map(|c| c.short_label()))
        .collect();
    let name = part.label();
    div()
        .flex_none()
        .h_flex()
        .flex_wrap()
        .items_center()
        .gap_x_6()
        .gap_y_2()
        .px_8()
        .py_2()
        .bg(cx.palette().window)
        .border_b_1()
        .border_color(cx.palette().border)
        .child(
            div()
                .debug_selector(|| "matrix-part".into())
                .child(label(name, cx)),
        )
        .child(setting(
            "Width",
            choices(
                "matrix-width",
                &["Both", "Widest", "Narrowest"],
                band,
                set(|focus, i| {
                    focus.band = [None, Some(Band::Wide), Some(Band::Narrow)][i];
                }),
                cx,
            ),
            cx,
        ))
        .child(setting(
            "Zoom",
            choices(
                "matrix-zoom",
                &["Both", "100%", "150%"],
                zoom,
                set(|focus, i| focus.zoom = i.checked_sub(1).map(|i| ZOOMS[i])),
                cx,
            ),
            cx,
        ))
        .child(setting(
            "Case",
            choices(
                "matrix-case",
                &cases,
                case,
                set(|focus, i| focus.case = i.checked_sub(1).map(|i| Column::ALL[i])),
                cx,
            ),
            cx,
        ))
        .into_any_element()
}

/// `part` in the cases, widths and zooms `focus` leaves in: a group per
/// case, each a line per zoom and a column per width, under a bar that
/// stays put while the grid scrolls.
pub(crate) fn matrix(
    part: Part,
    focus: Focus,
    this: &Entity<Storybook>,
    handles: &Handles,
    scroll: &ScrollHandle,
    cx: &App,
) -> AnyElement {
    let groups = focus
        .cases()
        .map(|column| group(part, column, focus, handles, cx));
    let grid = div()
        .flex_none()
        // Centred while the grid is narrower than the room; wider, the
        // margins give out and it starts at its first column, where a centred
        // grid would push its first columns out of the scroll's reach.
        .mx_auto()
        .v_flex()
        .gap_8()
        .px_8()
        .py_6()
        .child(heading(
            "Strain matrix",
            "A group per hard case, a column per width, a line per zoom; a cell keeps its width and cuts what runs past it, a faint line at each side",
            cx,
        ))
        // Named once, in the bar that stays; the section says what the
        // part is for.
        .child(titled(
            "Its hard cases",
            part.role(),
            div().v_flex().gap_8().children(groups),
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
        .size_full()
        .v_flex()
        .child(bar(part, focus, this, cx))
        .child(
            div()
                .id("matrix-frame")
                .relative()
                .flex_1()
                .min_h_0()
                .child(scrolled)
                .child(scrollbar(scroll).both_ways().always_shown()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests;
