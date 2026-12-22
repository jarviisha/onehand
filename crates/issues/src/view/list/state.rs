//! The list's narrowing: what lets an issue through, the state picker
//! that narrows the open issues, and the line counting what is left.

use super::super::IssuesView;
use super::Showing;
use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement as _, IntoElement, SharedString,
    Styled as _, Window,
};
use onehand_core::issues::{self, Issues, LocalIssue, OpenAs, State};
use onehand_ui::Refuses as _;
use onehand_ui::{ControlSize, menu_below, menu_item, picker};

/// What the list is narrowed to: the search, a label if one is picked, and
/// an open state if one is. Whether an issue is open is decided apart, since
/// the counts on the open/closed switch are counts of what the search and
/// the label let through.
pub(super) struct Narrowing<'a> {
    pub(super) query: &'a str,
    pub(super) label: Option<&'a str>,
    /// Read only while the open issues show.
    pub(super) state: Option<OpenAs>,
}

impl Narrowing<'_> {
    /// Whether anything narrows the half that shows.
    fn narrows(&self, showing: Showing) -> bool {
        !self.query.is_empty()
            || self.label.is_some()
            || (showing == Showing::Open && self.state.is_some())
    }

    /// Whether `issue`, on the half that shows, is in the state picked.
    fn in_state(&self, issue: &LocalIssue, showing: Showing) -> bool {
        match showing {
            Showing::Open => issue.in_open_state(self.state),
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

/// The rows the list draws and the counts its switch carries: the issues the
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
            issue.open() == (showing == Showing::Open) && narrowing.in_state(issue, showing)
        })
        .collect();
    (rows, open, closed)
}

/// How many of the half that shows the list draws, `drawn`, of how many
/// there are, said only while something narrows it: unnarrowed, the count on
/// the choice says it.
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

/// The state filter once the search jumped to an issue at `to`: dropped
/// where it would hide that issue's row, else kept, as it is under *Closed*.
pub(super) fn after_jump(filter: Option<OpenAs>, to: State) -> Option<OpenAs> {
    match to {
        State::Open(now) => filter.filter(|open_as| *open_as == now),
        State::Closed(_) => filter,
    }
}

/// The picker narrowing the open issues to one state: *Any state* while
/// it narrows nothing, else the state's name on the secondary fill; `pick`
/// takes what is picked. While the closed issues show it stays in its place
/// with what was picked, kept for the return to the open ones, so nothing
/// beside it moves, and refuses: they have no open state.
pub(in crate::view) fn state_filter(
    id: &str,
    picked: Option<OpenAs>,
    closed: bool,
    pick: fn(&mut IssuesView, Option<OpenAs>, &mut Context<IssuesView>),
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let words = picked.map_or("Any state", |open_as| State::Open(open_as).words());
    let trigger = picker(
        SharedString::from(format!("{id}-trigger")),
        words,
        picked.is_some(),
        ControlSize::Short,
        cx,
    )
    .accessibility_label(format!("Open issues in state: {words}"))
    // Its words truncate where its bar is too narrow for every filter.
    .flex_shrink(1.)
    .min_w_0()
    .debug_selector(|| "issues-state-trigger".into());
    if closed {
        return trigger
            .refuses(Some("Closed issues have no open state"))
            .into_any_element();
    }
    // Cut on a narrow bar, the state picked is said whole here.
    let trigger = trigger.tooltip(match picked {
        Some(_) => format!("{words}: the state the open issues are narrowed to"),
        None => "Show only open issues in a state".to_string(),
    });
    let view = cx.entity();
    menu_below(
        SharedString::from(id.to_string()),
        trigger,
        move |menu, _, _| {
            let row = |words: &'static str, state: Option<OpenAs>| {
                let view = view.clone();
                menu_item(words).checked(picked == state).on_click(
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        view.update(cx, |view, cx| pick(view, state, cx))
                    },
                )
            };
            let mut menu = menu.item(row("Any state", None));
            for open_as in OpenAs::ALL {
                menu = menu.item(row(State::Open(open_as).words(), Some(open_as)));
            }
            menu
        },
    )
    // The wrapper the bar lays out gives way with the picker in it.
    .trigger_style(
        gpui::StyleRefinement::default()
            .flex()
            .min_w_0()
            .flex_shrink(1.),
    )
    .into_any_element()
}
