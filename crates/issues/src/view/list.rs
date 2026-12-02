//! The left half of the Issues mode: the search, the filters, a row per issue
//! and the sync footer under them.

use super::{IssuesView, LIST_CAP};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement, Rems, SharedString, StatefulInteractiveElement as _, Styled,
    Window, div, rems,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tag::Tag;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme, Icon, IconName, StyledExt};
use onehand_core::issues::{self, Issues, LocalIssue, OpenAs, State};
use onehand_ui::Named as _;
use onehand_ui::Quiet as _;
use onehand_ui::Refuses as _;
use onehand_ui::Short as _;
use onehand_ui::ShortIcon as _;
use onehand_ui::search_input;
use onehand_ui::{
    ControlSize, action, end_fade, menu_below, menu_item, picker, status_ink, switch,
};
use std::collections::BTreeSet;

/// How many labels the label filter offers, in name order. A project with more
/// is said to have them under the last one.
const LABELS_SHOWN: usize = 100;

/// The least the search is squeezed to, room for its hint to be read; past
/// it the label picker gives way instead.
const SEARCH_MIN: Rems = rems(6.);

/// The least width at which *New issue* keeps its word beside its `+`: under
/// it the search at its floor, the label picker and *Clear filters* leave no
/// room for the word, and the press would be cut off at the box's edge. Not
/// tied to whether a filter is set, so the button keeps its shape as
/// *Clear filters* comes and goes.
const NEW_ISSUE_WORD_MIN: Rems = rems(26.);

/// The least the Open/Closed switch is squeezed to, room for both its words
/// with counts in the hundreds whole; past it the state picker wraps under
/// it. The list's floor is this and the row's insets.
const SWITCH_MIN: Rems = rems(11.);

/// The state picker's slot: room for its widest pick, *In progress*, and its
/// caret.
const STATE_SLOT_W: Rems = rems(7.);

/// Whether *New issue* says its word, the bar being `width` wide.
fn new_issue_worded(width: Rems) -> bool {
    width.0 >= NEW_ISSUE_WORD_MIN.0
}

/// Which half of the issues the list shows. Open by default: an open issue is
/// work, a closed one a record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Showing {
    #[default]
    Open,
    Closed,
}

/// What the list is narrowed to: the search, a label if one is picked, and
/// an open state if one is. Whether an issue is open is decided apart, since
/// the counts on the open/closed switch are counts of what the search and
/// the label let through.
struct Narrowing<'a> {
    query: &'a str,
    label: Option<&'a str>,
    /// Read only while the open issues show.
    state: Option<OpenAs>,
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

/// The issue a query names outright — `#6` when the forge's `#6` is kept here —
/// which the search jumps to rather than only narrowing the list.
pub(super) fn named<'a>(issues: &'a Issues, query: &str) -> Option<&'a LocalIssue> {
    let query = query.trim();
    query.starts_with('#').then_some(())?;
    issues
        .listed()
        .into_iter()
        .find(|issue| issue.reference() == Some(query))
}

/// The rows the list draws and the counts its switch carries: the issues the
/// narrowing lets through on the side `showing` picks, in the core's order, and
/// how many it lets through open and closed.
fn listed<'a>(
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
fn showing_line(
    issues: &Issues,
    narrowing: &Narrowing<'_>,
    showing: Showing,
    drawn: usize,
) -> Option<String> {
    (narrowing.narrows(showing) && drawn > 0).then(|| {
        let of = issues
            .listed()
            .iter()
            .filter(|issue| issue.open() == (showing == Showing::Open))
            .count();
        let which = match showing {
            Showing::Open => "open",
            Showing::Closed => "closed",
        };
        format!("Showing {drawn} of {of} {which} issues")
    })
}

/// The state filter once the search jumped to an issue at `to`: dropped
/// where it would hide that issue's row, else kept, as it is under *Closed*.
fn after_jump(filter: Option<OpenAs>, to: State) -> Option<OpenAs> {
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
pub(super) fn state_filter(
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
    .accessibility_label(format!("Open issues in state: {words}"));
    if closed {
        return trigger
            .refuses(Some("Closed issues have no open state"))
            .into_any_element();
    }
    let trigger = trigger.tooltip("Show only open issues in a state");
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
    .into_any_element()
}

impl IssuesView {
    /// The numbers of the rows the list draws, in its order.
    pub(super) fn rows_shown(&self, issues: &Issues, cx: &App) -> Vec<u64> {
        let text = self
            .query
            .as_ref()
            .map(|query| query.read(cx).value().to_string())
            .unwrap_or_default();
        let narrowing = Narrowing {
            query: &text,
            label: self.label.as_deref(),
            state: self.state_filter,
        };
        listed(issues, &narrowing, self.showing)
            .0
            .iter()
            .take(LIST_CAP)
            .map(|issue| issue.number())
            .collect()
    }

    /// The search, the label and the state back to where they start; which
    /// half shows is a choice, not a filter, and stays.
    fn clear_tab_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(query) = self.query.clone() {
            query.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.label = None;
        self.state_filter = None;
        self.detail = false;
        cx.notify();
    }

    /// The search box, made on first draw since an input needs a window.
    pub(super) fn query(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(query) = &self.query {
            return query.clone();
        }
        // The page narrows to a reference; only the tab jumps to it.
        let hint = match self.page {
            Some(_) => "Search issues or #number",
            None => "Search issues, or #number to jump",
        };
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        onehand_ui::on_typed(&query, cx, |view: &mut Self, query, cx| {
            let text = query.read(cx).value().to_string();
            match view.page.as_mut() {
                // Typing is looking through the list, so a narrow tab
                // shows it: a filter applied behind the issue changes
                // nothing on screen.
                None => {
                    view.detail = false;
                    view.jump(&text, cx);
                }
                // A search is a filter: the page's list is drawn afresh.
                Some(page) => page.refilter(),
            }
            cx.notify();
        })
        .detach();
        // Focus and the rest redraw the box's surroundings.
        cx.subscribe(&query, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        self.query = Some(query.clone());
        query
    }

    /// Select the issue `query` names outright, and turn the filters so its
    /// row is in the list. Not while a form is open: a search is not a reason
    /// to throw away what is being written.
    fn jump(&mut self, query: &str, cx: &App) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.state_mut().is_none_or(|state| state.form.is_some()) {
            return;
        }
        let Some((number, state, labels)) = self
            .issues_of(&root, cx)
            .and_then(|kept| named(kept, query))
            .map(|issue| (issue.number(), issue.state(), issue.labels().to_vec()))
        else {
            return;
        };
        // Selected, not opened: the query may still be on its way to
        // another number (`#1` on the way to `#12`), so a narrow tab keeps
        // the list showing with the row marked, and a click opens it.
        if let Some(state) = self.state_mut() {
            state.selected = Some(number);
        }
        self.showing = if state.open() {
            Showing::Open
        } else {
            Showing::Closed
        };
        self.state_filter = after_jump(self.state_filter, state);
        if self
            .label
            .as_ref()
            .is_some_and(|label| !labels.contains(label))
        {
            self.label = None;
        }
    }

    /// The dock's filter bar, over the list and the issue both, so it stays
    /// in reach while the two show one at a time: the search, the label,
    /// *Clear filters*, and the way to start a new issue. Where the dock is
    /// too narrow for all, the search shrinks, then the label picker, and
    /// *New issue* keeps only its `+`.
    pub(super) fn search_bar(
        &mut self,
        issues: &Issues,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // A label no issue carries any more is dropped: its menu is gone with
        // it, and a filter nothing on screen can clear hides every issue.
        if let Some(label) = &self.label
            && !issues
                .listed()
                .iter()
                .any(|issue| issue.labels().contains(label))
        {
            self.label = None;
        }
        let query = self.query(window, cx);
        // The state counts while the closed issues show too: it is kept,
        // and *Clear filters* staying put keeps the bar still on a switch.
        let narrowed = !query.read(cx).value().is_empty()
            || self.label.is_some()
            || self.state_filter.is_some();
        // The form's *Save* holds the tab's one primary while it shows.
        let drafting = self.state_mut().is_some_and(|state| state.form.is_some());
        // The bar spans the tab, so the tab's width is the bar's.
        let worded = new_issue_worded(self.width.get());
        // A filter bar. A filter picked
        // behind the issue changes nothing on screen, so a narrow tab shows
        // the list it narrowed.
        div()
            .h_flex()
            .items_stretch()
            .w_full()
            .h(onehand_ui::tokens::BAR_H)
            .flex_none()
            .border_b_1()
            .border_color(cx.theme().border)
            // The search is bare and fills the bar, framed by the line over
            // the bar and the one under it; it shrinks, never wraps, and its
            // end fades into the filters rather than being cut.
            .child(
                div()
                    .flex_1()
                    .min_w(SEARCH_MIN)
                    // With the short field's own inset (a `2` step) this sets
                    // the search's glyph at the row inset, the filters' end
                    // inset on the other side.
                    .pl_2()
                    .relative()
                    .h_flex()
                    .child(
                        // No clearing cross: *Clear filters* after it clears
                        // the search and the label both.
                        search_input(&query, cx)
                            .appearance(false)
                            .cleanable(false)
                            .short()
                            .h_full(),
                    )
                    .child(end_fade(cx)),
            )
            // Kept to the row's end, past the search; *Clear filters* last of the filters, so
            // nothing moves as it comes and goes, and `+` at the very end. The
            // label picker is the part that gives way once the search is at
            // its floor, so the presses after it are never cut off.
            .child(
                div()
                    .min_w_0()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .px(onehand_ui::tokens::ROW_INSET)
                    .children(self.label_menu(issues, cx))
                    .when(narrowed, |group| {
                        group.child(
                            action("issues-clear-filters")
                                .short()
                                .secondary()
                                .label("Clear filters")
                                .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                                    view.clear_tab_filters(window, cx)
                                })),
                        )
                    })
                    .child(
                        // The tab's one primary, what it is for, but while
                        // the form it opened holds that.
                        action("issues-new")
                            .when(drafting, |button| button.secondary())
                            .when(!drafting, |button| button.primary())
                            .short()
                            .icon(Icon::new(IconName::Plus))
                            .map(|button| match worded {
                                true => button.label("New issue"),
                                false => button.short_icon().named("New issue"),
                            })
                            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                                view.open_form(None, window, cx)
                            })),
                    ),
            )
            .into_any_element()
    }

    /// The list: the open/closed choices, a row per issue, and the sync footer.
    pub(super) fn list(
        &mut self,
        issues: &Issues,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = self.query(window, cx);
        let text = query.read(cx).value().to_string();
        let narrowing = Narrowing {
            query: &text,
            label: self.label.as_deref(),
            state: self.state_filter,
        };
        let (rows, open, closed) = listed(issues, &narrowing, self.showing);
        let selected = self
            .root
            .as_ref()
            .and_then(|root| self.roots.get(root))
            .and_then(|state| state.selected);
        let muted = cx.theme().muted_foreground;

        let view = cx.entity();
        // The state narrows the open half only; it stands beside the switch,
        // at the row's end.
        let state = state_filter(
            "issues-state-filter",
            self.state_filter,
            self.showing == Showing::Closed,
            |view, state, cx| {
                view.state_filter = state;
                cx.notify();
            },
            cx,
        );
        let choices = div()
            .w_full()
            .flex_none()
            .h_flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px(onehand_ui::tokens::ROW_INSET)
            .py_2()
            .child(div().flex_1().min_w(SWITCH_MIN).child(switch(
                "issues-showing",
                &[
                    SharedString::from(format!("Open {open}")),
                    SharedString::from(format!("Closed {closed}")),
                ],
                match self.showing {
                    Showing::Open => 0,
                    Showing::Closed => 1,
                },
                ControlSize::Short,
                move |picked, _, cx| {
                    view.update(cx, |view, cx| {
                        view.showing = if *picked == 0 {
                            Showing::Open
                        } else {
                            Showing::Closed
                        };
                        cx.notify();
                    })
                },
                cx,
            )))
            // A slot as wide as the widest pick, so a pick never resizes the
            // switch; the picker ends it, and ends its own line when a narrow
            // list wraps it under the switch.
            .child(
                div()
                    .flex_none()
                    .w(STATE_SLOT_W)
                    .ml_auto()
                    .h_flex()
                    .justify_end()
                    .child(state),
            );

        let cut = rows.len().saturating_sub(LIST_CAP);
        let empty = if issues.listed().is_empty() {
            Some("No issues yet")
        } else if rows.is_empty() {
            Some("No issues match")
        } else {
            None
        };
        let now = issues::now();
        let work = self.work_of_tab(cx);
        let drawn: Vec<AnyElement> = rows
            .iter()
            .take(LIST_CAP)
            .map(|issue| {
                let mark = work
                    .get(&issue.number())
                    .and_then(|work| work.mark(issue.open()));
                self.row(issue, selected == Some(issue.number()), mark, now, cx)
            })
            .collect();
        let showing = showing_line(issues, &narrowing, self.showing, drawn.len());
        let footer = self.sync_footer(issues, cx);

        div()
            .size_full()
            .v_flex()
            .child(choices)
            .child(
                div()
                    .id("issues-list")
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .v_flex()
                            .gap_1()
                            .children(empty.map(|empty| {
                                div().px_2().py_1().text_xs().text_color(muted).child(empty)
                            }))
                            .children(drawn)
                            .when(cut > 0, |list| {
                                list.child(
                                    div()
                                        .px_2()
                                        .py_1()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(format!("… {cut} more not shown")),
                                )
                            })
                            .children(showing.map(|showing| {
                                div()
                                    .px_2()
                                    .py_1()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(showing)
                            })),
                    ),
            )
            .children(footer)
            .into_any_element()
    }

    /// The label filter: a menu of every label the project's issues carry, the
    /// one picked named on its trigger. Not drawn while no issue has a label.
    fn label_menu(&self, issues: &Issues, cx: &mut Context<Self>) -> Option<AnyElement> {
        let labels: Vec<String> = issues
            .listed()
            .iter()
            .flat_map(|issue| issue.labels().iter().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if labels.is_empty() {
            return None;
        }
        let left_out = labels.len().saturating_sub(LABELS_SHOWN);
        let picked = self.label.clone();
        let trigger = picker(
            "issues-label-filter",
            picked.clone().unwrap_or_else(|| "Label".to_string()),
            picked.is_some(),
            ControlSize::Short,
            cx,
        )
        .tooltip("Show only issues with a label")
        // Its name truncates where the bar is too narrow for every filter.
        .flex_shrink(1.)
        .min_w_0();
        let root = self.root.as_ref()?.display().to_string();
        let view = cx.entity();
        let pick = move |label: Option<String>| {
            let view = view.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let label = label.clone();
                view.update(cx, |view, cx| {
                    view.label = label;
                    view.detail = false;
                    cx.notify();
                })
            }
        };
        Some(
            menu_below(
                SharedString::from(format!("issues-label-menu-{root}")),
                trigger,
                move |menu, window, _| {
                    // In rems' worth of pixels, so a zoomed panel's menu keeps
                    // its proportion to the rows inside it.
                    let tall = window.rem_size() * 20.;
                    let mut menu = menu.scrollable(true).max_h(tall).item(
                        menu_item("All labels")
                            .checked(picked.is_none())
                            .on_click(pick(None)),
                    );
                    for label in labels.iter().take(LABELS_SHOWN) {
                        menu = menu.item(
                            menu_item(label.clone())
                                .checked(picked.as_ref() == Some(label))
                                .on_click(pick(Some(label.clone()))),
                        );
                    }
                    if left_out > 0 {
                        menu = menu.item(onehand_ui::menu_label(format!(
                            "… {left_out} more labels not shown"
                        )));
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
            .into_any_element(),
        )
    }

    /// The foot of the list: whether this project is kept in step with its
    /// forge, when it last was, and the controls for it — a sync now, and a
    /// pause. Drawn only where a forge serves the project; elsewhere there is
    /// nothing to be in step with.
    fn sync_footer(&self, issues: &Issues, cx: &mut Context<Self>) -> Option<AnyElement> {
        let file = self.roots.get(self.root.as_ref()?)?.file.read(cx);
        let (forge, syncing) = (file.forge?, file.syncing);
        let name = forge.name();
        let synced = file
            .synced
            .as_ref()
            .map(|(at, synced)| (*at, super::store::came_to(synced, name)));
        let on = issues.in_step_with(name);
        let muted = cx.theme().muted_foreground;
        let warning = status_ink(cx).warning;
        // A project that was kept in step once still holds its links, which is
        // what tells a pause from never having started.
        let paused = issues.listed().iter().any(|issue| issue.link().is_some());
        let (ink, line, detail) = match (on, syncing, &synced) {
            (true, true, _) => (
                muted,
                format!("Syncing with {name}…"),
                format!("Bringing in what changed on {name} and sending what changed here"),
            ),
            (true, false, Some((at, Ok(said)))) => (
                muted,
                format!(
                    "Synced with {name} · {}",
                    onehand_core::rel_time(issues::now(), *at)
                ),
                said.clone(),
            ),
            (true, false, Some((_, Err(why)))) => (
                warning,
                why.lines().next().unwrap_or_default().to_string(),
                why.clone(),
            ),
            (true, false, None) => (
                muted,
                format!("Kept in step with {name}"),
                format!("No sync with {name} has finished since onehand started"),
            ),
            (false, _, _) if paused => (
                muted,
                format!("Sync with {name} paused"),
                format!(
                    "Nothing is sent to or brought in from {name}; links to its issues are kept"
                ),
            ),
            (false, _, _) => (
                muted,
                format!("Not synced with {name}"),
                format!("These issues are kept here only; resume to keep them in step with {name}"),
            ),
        };
        let failed = on && !syncing && matches!(synced, Some((_, Err(_))));
        let status = div()
            .id("issues-sync-status")
            .flex_1()
            .min_w_0()
            .h_flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(ink)
                    .child(line),
            )
            .tooltip(onehand_ui::tip(move |window, cx| {
                Tooltip::new(detail.clone()).build(window, cx)
            }));
        let footer = div()
            .h_flex()
            .items_center()
            .gap_1()
            .w_full()
            .flex_none()
            .px(onehand_ui::tokens::ROW_INSET)
            .py_1()
            .child(status)
            // *Sync now* stays where it is while a sync runs, spinning: a
            // control that leaves as it is pressed moves the one beside it
            // under the pointer.
            .when(on, |footer| {
                footer.child(
                    if failed {
                        action("issues-sync-retry")
                            .short()
                            .quiet(cx)
                            .label("Retry")
                            .tooltip(format!("Sync with {name} again"))
                    } else {
                        action("issues-sync-now")
                            .short_icon()
                            .quiet_icon(false, cx)
                            .icon(Icon::new(IconName::Redo))
                            .loading(syncing)
                            .named("Sync now")
                    }
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.sync(true, cx))),
                )
            })
            .child(if on {
                action("issues-sync-pause")
                    .short_icon()
                    .quiet_icon(false, cx)
                    .icon(Icon::new(IconName::Pause))
                    .named("Pause auto-sync; links to issues are kept")
                    .on_click(
                        cx.listener(|view, _: &ClickEvent, _, cx| view.set_syncing(false, cx)),
                    )
            } else {
                action("issues-sync-resume")
                    .short_icon()
                    .quiet_icon(false, cx)
                    .icon(Icon::new(IconName::Play))
                    .named(if paused {
                        format!("Resume auto-sync with {name}")
                    } else {
                        format!(
                            "Sync with {name}: bring in its open issues and keep both sides in step"
                        )
                    })
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.set_syncing(true, cx)))
            });
        Some(footer.into_any_element())
    }
}

/// A label as a small tag, on a tint of its kind's hue.
pub(super) fn chip(label: String, cx: &App) -> Tag {
    onehand_ui::label_badge(label, cx)
}

mod row;

#[cfg(test)]
mod tests;
