//! The list's narrowing: what lets an issue through, the picker that narrows
//! the open issues by the work on them, and the line counting what is left.

use super::super::IssuesView;
use super::Showing;
use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement as _, IntoElement, SharedString,
    Styled as _, Window,
};
use onehand_core::issues::{self, Issues, LocalIssue};
use onehand_core::task::work::{Next, WorkFilter};
use onehand_ui::Refuses as _;
use onehand_ui::{ControlSize, menu_below, menu_item, picker};

/// What an issue reads as.
pub(super) type Reads<'a> = &'a dyn Fn(&LocalIssue) -> Next;

/// What the list is narrowed to: the search, a label if one is picked, and
/// how its work stands if that is. Whether an issue is open is decided apart,
/// since the counts of the open and the closed are counts of what the search
/// and the label let through.
pub(super) struct Narrowing<'a> {
    pub(super) query: &'a str,
    pub(super) label: Option<&'a str>,
    /// The filter, and what an issue reads as; read only while the open
    /// issues show.
    pub(super) work: Option<(WorkFilter, Reads<'a>)>,
}

impl Narrowing<'_> {
    /// Whether anything narrows the half that shows.
    fn narrows(&self, showing: Showing) -> bool {
        !self.query.is_empty()
            || self.label.is_some()
            || (showing == Showing::Open && self.work.is_some())
    }

    /// Whether `issue`, on the half that shows, stands as picked.
    fn stands(&self, issue: &LocalIssue, showing: Showing) -> bool {
        match showing {
            Showing::Open => (self.work).is_none_or(|(filter, next)| next(issue).passes(filter)),
            Showing::Closed => true,
        }
    }

    /// Whether `issue` gets through. A query starting with `#` is a forge
    /// reference and matches by its start, so `#1` finds `#12` while typing;
    /// anything else is looked for in the title, case aside.
    fn lets_through(&self, issue: &LocalIssue) -> bool {
        issues::matches_query(issue, self.query)
            && self
                .label
                .is_none_or(|label| issue.labels().iter().any(|l| l == label))
    }
}

/// The rows the list draws and the counts its picker carries: the issues the
/// narrowing lets through on the side `showing` picks, in the core's order, and
/// how many it lets through open and closed.
pub(super) fn listed<'a>(
    issues: &'a Issues,
    narrowing: &Narrowing<'_>,
    showing: Showing,
) -> (Vec<&'a LocalIssue>, usize, usize) {
    let through: Vec<&LocalIssue> = issues
        .listed()
        .into_iter()
        .filter(|issue| narrowing.lets_through(issue))
        .collect();
    let open = through.iter().filter(|issue| issue.open()).count();
    let closed = through.len() - open;
    let rows = through
        .into_iter()
        .filter(|issue| {
            issue.open() == (showing == Showing::Open) && narrowing.stands(issue, showing)
        })
        .collect();
    (rows, open, closed)
}

/// How many of the half that shows the list draws, `drawn`, of how many
/// there are, said only while something narrows it: unnarrowed, the count of
/// the half picked says it.
pub(super) fn showing_line(
    issues: &Issues,
    narrowing: &Narrowing<'_>,
    showing: Showing,
    drawn: usize,
) -> Option<String> {
    (narrowing.narrows(showing) && drawn > 0)
        .then_some(())
        .and_then(|()| {
            let of = issues
                .listed()
                .iter()
                .filter(|issue| issue.open() == (showing == Showing::Open))
                .count();
            let which = match showing {
                Showing::Open => "open",
                Showing::Closed => "closed",
            };
            onehand_ui::shown_of(drawn, of).map(|shown| format!("{shown} {which} issues"))
        })
}

/// The work filter once the search jumped to an issue reading as `to`, or a
/// closed one with none: dropped where it would hide that issue's row, else
/// kept, as it is under *Closed*.
pub(super) fn after_jump(filter: Option<WorkFilter>, to: Option<&Next>) -> Option<WorkFilter> {
    filter.filter(|filter| to.is_none_or(|next| next.passes(*filter)))
}

/// How the wrapper a bar lays out gives way with the picker in it.
pub(super) fn gives_way() -> gpui::StyleRefinement {
    gpui::StyleRefinement::default()
        .flex()
        .min_w_0()
        .flex_shrink(1.)
}

/// The tab's picker of the half that shows, `open` and `closed` counting what
/// the search and the label let through of each: a ghost on *Open*, where it
/// starts, and on the secondary fill on *Closed*. The half's count stands
/// beside its name where the bar is `worded`, and in the menu always.
pub(super) fn half_filter(
    root: Option<&std::path::Path>,
    showing: Showing,
    (open, closed): (usize, usize),
    worded: bool,
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let (name, count) = match showing {
        Showing::Open => ("Open", open),
        Showing::Closed => ("Closed", closed),
    };
    let counted = format!("{name} {count}");
    let trigger = picker(
        "issues-half-filter-trigger",
        match worded {
            true => counted.clone(),
            false => name.to_string(),
        },
        showing == Showing::Closed,
        ControlSize::Short,
        cx,
    )
    .accessibility_label(format!("Issues shown: {counted}"))
    .tooltip(format!("{counted}: show the open or the closed issues"))
    // Its words truncate where its bar is too narrow for every filter.
    .flex_shrink(1.)
    .min_w_0()
    .debug_selector(|| "issues-half-trigger".into());
    let view = cx.entity();
    // The project's own, so a switch of project closes its counts.
    let id = format!(
        "issues-half-filter-{}",
        root.unwrap_or("".as_ref()).display()
    );
    menu_below(SharedString::from(id), trigger, move |menu, _, _| {
        let row = |words: String, half: Showing| {
            let view = view.clone();
            menu_item(words).checked(showing == half).on_click(
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    view.update(cx, |view, cx| view.show_half(half, cx))
                },
            )
        };
        menu.item(row(format!("Open {open}"), Showing::Open))
            .item(row(format!("Closed {closed}"), Showing::Closed))
    })
    .trigger_style(gives_way())
    .into_any_element()
}

/// The picker narrowing the open issues by how the work on them stands:
/// *Any work* while it narrows nothing, else what was picked on the secondary
/// fill; `pick` takes what is picked. While the closed issues show it stays in
/// its place with what was picked, kept for the return to the open ones, so
/// nothing beside it moves, and refuses: their work is over.
pub(in crate::view) fn work_filter(
    id: &str,
    picked: Option<WorkFilter>,
    closed: bool,
    pick: fn(&mut IssuesView, Option<WorkFilter>, &mut Context<IssuesView>),
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let words = picked.map_or("Any work", WorkFilter::words);
    let trigger = picker(
        SharedString::from(format!("{id}-trigger")),
        words,
        picked.is_some(),
        ControlSize::Short,
        cx,
    )
    .accessibility_label(format!("Open issues by their work: {words}"))
    // Its words truncate where its bar is too narrow for every filter.
    .flex_shrink(1.)
    .min_w_0()
    .debug_selector(|| "issues-work-trigger".into());
    if closed {
        return trigger
            .refuses(Some("Closed issues have no work to narrow by"))
            .into_any_element();
    }
    // Cut on a narrow bar, what is picked is said whole here.
    let trigger = trigger.tooltip(match picked {
        Some(_) => format!("Open issues by their work: {words}"),
        None => "Narrow the open issues by their work".to_string(),
    });
    let view = cx.entity();
    menu_below(
        SharedString::from(id.to_string()),
        trigger,
        move |menu, _, _| {
            let row = |words: &'static str, filter: Option<WorkFilter>| {
                let view = view.clone();
                menu_item(words).checked(picked == filter).on_click(
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        view.update(cx, |view, cx| pick(view, filter, cx))
                    },
                )
            };
            let mut menu = menu.item(row("Any work", None));
            for filter in WorkFilter::ALL {
                menu = menu.item(row(filter.words(), Some(filter)));
            }
            menu
        },
    )
    .trigger_style(gives_way())
    .into_any_element()
}
