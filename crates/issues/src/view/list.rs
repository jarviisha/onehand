//! The left half of the Issues mode: the search, the filters, a row per issue
//! and the sync footer under them.

use super::{IssuesView, LIST_CAP};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement,
    Rems, SharedString, StatefulInteractiveElement as _, Styled, Window, div, rems,
};
use onehand_core::issues::{self, Issues, LocalIssue};
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Named as _;
use onehand_ui::Paint;
use onehand_ui::Quiet as _;
use onehand_ui::Short as _;
use onehand_ui::ShortIcon as _;
use onehand_ui::search_input;
use onehand_ui::{ControlSize, action, end_fade, menu_below, menu_item, picker, status_ink};
use std::collections::BTreeSet;

/// How many labels the label filter offers, in name order. A project with more
/// is said to have them under the last one.
const LABELS_SHOWN: usize = 100;

/// The least the search is squeezed to, room for a short word; past it the
/// label picker gives way instead.
const SEARCH_MIN: Rems = rems(4.75);

/// The least width at which the filter bar spells itself out, *Clear filters*
/// in words and the count beside *Open* or *Closed*: under it the search at
/// its floor and those words would cut the pickers to a few letters. Not tied
/// to whether a filter is set, so the pickers keep their shape as *Clear
/// filters* comes and goes.
const BAR_WORDS_MIN: Rems = rems(36.);

/// The least the label picker is squeezed to, its caret and a few letters;
/// past it the pickers before it give way.
const LABEL_MIN: Rems = rems(3.);

/// Whether the filter bar spells itself out, being `width` wide.
fn bar_worded(width: Rems) -> bool {
    width.0 >= BAR_WORDS_MIN.0
}

/// Which half of the issues the list shows. Open by default: an open issue is
/// work, a closed one a record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Showing {
    #[default]
    Open,
    Closed,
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

impl IssuesView {
    /// The numbers of the rows the list draws, in its order.
    pub(super) fn rows_shown(&self, issues: &Issues, cx: &App) -> Vec<u64> {
        let text = self
            .query
            .as_ref()
            .map(|query| query.value(cx).to_string())
            .unwrap_or_default();
        let work = match self.work_filter {
            Some(_) => self.work_of_tab(cx),
            None => Default::default(),
        };
        let root = self.root.clone().unwrap_or_default();
        let narrowing = Narrowing {
            query: &text,
            label: self.label.as_deref(),
            work: self.work_filter,
            next: &|issue| self.next_of(&root, issue, work.get(&issue.number())),
        };
        listed(issues, &narrowing, self.showing)
            .0
            .iter()
            .take(LIST_CAP)
            .map(|issue| issue.number())
            .collect()
    }

    /// The list in front again, where it shows alone: a filter applied behind
    /// the issue changes nothing on screen. A form being written stays, since
    /// nothing on the list leads back to it.
    pub(super) fn show_list(&mut self) {
        if self.state_mut().is_none_or(|state| state.form.is_none()) {
            self.detail = false;
        }
    }

    /// Show the `half` picked.
    pub(super) fn show_half(&mut self, half: Showing, cx: &mut Context<Self>) {
        self.showing = half;
        self.show_list();
        cx.notify();
    }

    /// The search and every filter back to where they start.
    pub(super) fn clear_tab_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(query) = self.query.clone() {
            query.set_value("", window, cx);
        }
        self.label = None;
        self.work_filter = None;
        self.showing = Showing::Open;
        self.show_list();
        cx.notify();
    }

    /// The search box, made on first draw since an input needs a window.
    pub(super) fn query(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> onehand_ui::TextBox {
        if let Some(query) = &self.query {
            return query.clone();
        }
        // The page narrows to a reference; only the tab jumps to it.
        let hint = match self.page {
            Some(_) => "Search issues or #number",
            None => "Search issues, or #number to jump",
        };
        let query = onehand_ui::TextBox::new(window, cx, |b| b.placeholder(hint));
        onehand_ui::on_typed(&query, cx, |view: &mut Self, query, cx| {
            let text = query.value(cx).to_string();
            match view.page.as_mut() {
                // Typing is looking through the list, so a narrow tab
                // shows it.
                None => {
                    view.show_list();
                    view.jump(&text, cx);
                }
                // A search is a filter: the page's list is drawn afresh.
                Some(page) => page.refilter(),
            }
            cx.notify();
        })
        .detach();
        // Focus and the rest redraw the box's surroundings.
        query.subscribe(cx, |_, _, cx| cx.notify()).detach();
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
        let Some(issue) = self
            .issues_of(&root, cx)
            .and_then(|kept| named(kept, query))
            .cloned()
        else {
            return;
        };
        // Selected, not opened: the query may still be on its way to
        // another number (`#1` on the way to `#12`), so a narrow tab keeps
        // the list showing with the row marked, and a click opens it.
        if let Some(state) = self.state_mut() {
            state.selected = Some(issue.number());
        }
        self.showing = if issue.open() {
            Showing::Open
        } else {
            Showing::Closed
        };
        let to = (issue.open() && self.work_filter.is_some()).then(|| {
            let work = self.work_of_tab(cx);
            self.next_of(&root, &issue, work.get(&issue.number()))
        });
        self.work_filter = after_jump(self.work_filter, to.as_ref());
        if self
            .label
            .as_ref()
            .is_some_and(|label| !issue.labels().contains(label))
        {
            self.label = None;
        }
    }

    /// The dock's filter bar, over the list and the issue both, so it stays
    /// in reach while the two show one at a time: the search, open or closed,
    /// the work, the label and *Clear filters*. Where the dock is too narrow
    /// for all, the search shrinks, then the label picker, then the two others,
    /// *Clear filters* keeps only its icon and the count goes.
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
        // The work filter counts while the closed issues show too: it is kept.
        let text = query.value(cx).to_string();
        let narrowed = !text.is_empty()
            || self.label.is_some()
            || self.work_filter.is_some()
            || self.showing == Showing::Closed;
        // The switch counts what the search and the label let through.
        let narrowing = Narrowing {
            query: &text,
            label: self.label.as_deref(),
            work: None,
            next: &|issue| self.next_of(std::path::Path::new(""), issue, None),
        };
        let (_, open, closed) = listed(issues, &narrowing, self.showing);
        // The bar spans the tab, so the tab's width is the bar's.
        let worded = bar_worded(self.width.get());
        let root = self.root.as_deref();
        let half = half_filter(root, self.showing, (open, closed), worded, cx);
        // The work narrows the open half only, and refuses over the closed.
        let by_work = work_filter(
            "issues-work-filter",
            self.work_filter,
            self.showing == Showing::Closed,
            |view, filter, cx| {
                view.work_filter = filter;
                view.show_list();
                cx.notify();
            },
            cx,
        );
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
            .border_color(cx.palette().border)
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
                        // No clearing cross: *Clear filters* clears the
                        // search with every filter.
                        search_input(&query, cx)
                            .unframed()
                            .without_clear()
                            .short()
                            .h_full(),
                    )
                    .child(end_fade(cx)),
            )
            // Kept to the row's end, past the search; *Clear filters* last of the
            // filters. The pickers give way once the search is at its floor, the
            // label first, so the press after them is not cut off.
            .child(
                div()
                    .min_w_0()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .px(onehand_ui::tokens::ROW_INSET)
                    .child(
                        div()
                            .min_w_0()
                            .h_flex()
                            .debug_selector(|| "issues-half".into())
                            .child(half),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .h_flex()
                            .debug_selector(|| "issues-work".into())
                            .child(by_work),
                    )
                    .children(self.label_menu(issues, cx).map(|label| {
                        // Gives way before the work filter does.
                        div()
                            .min_w(LABEL_MIN)
                            .flex_shrink(1000.)
                            .h_flex()
                            .debug_selector(|| "issues-label".into())
                            .child(label)
                    }))
                    .when(narrowed, |group| {
                        group.child(
                            action("issues-clear-filters")
                                .debug_selector(|| "issues-clear".into())
                                .short()
                                .secondary()
                                .map(|button| match worded {
                                    true => button.label("Clear filters"),
                                    false => button
                                        .short_icon()
                                        .icon(onehand_ui::glyph(Icon::Close))
                                        .named("Clear filters"),
                                })
                                .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                                    view.clear_tab_filters(window, cx)
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    /// The list: its head of actions, a row per issue, and the sync footer.
    pub(super) fn list(
        &mut self,
        issues: &Issues,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The form's *Save* holds the tab's one primary while it shows.
        let drafting = self.state_mut().is_some_and(|state| state.form.is_some());
        let query = self.query(window, cx);
        let text = query.value(cx).to_string();
        let work = self.work_of_tab(cx);
        let root = self.root.clone().unwrap_or_default();
        let this = &*self;
        let next_of = |issue: &LocalIssue| this.next_of(&root, issue, work.get(&issue.number()));
        let narrowing = Narrowing {
            query: &text,
            label: self.label.as_deref(),
            work: self.work_filter,
            next: &next_of,
        };
        let (rows, ..) = listed(issues, &narrowing, self.showing);
        let selected = self
            .root
            .as_ref()
            .and_then(|root| self.roots.get(root))
            .and_then(|state| state.selected);
        let muted = cx.palette().muted_foreground;

        // While choosing, its bar stands in the head's place, over the rows it
        // chooses among.
        let board = (self.root.as_deref()).is_some_and(|root| self.has_board(root, cx));
        let choosing = (self.choosing()).then(|| {
            let shown: Vec<(std::path::PathBuf, u64)> = (self.root.clone().into_iter())
                .flat_map(|root| {
                    (rows.iter().take(LIST_CAP)).map(move |issue| (root.clone(), issue.number()))
                })
                .collect();
            self.choose_bar(shown, cx)
        });
        // *New issue* starts the line, its fill on the rows' text edge, and
        // *Queue several*, a ghost, ends it.
        let head = div()
            .w_full()
            .flex_none()
            .h_flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px(onehand_ui::tokens::ROW_INSET)
            .pt_2()
            .pb_1()
            .child(
                // The tab's one primary, what it is for, but while the form
                // it opened holds that.
                action("issues-new")
                    .debug_selector(|| "issues-new".into())
                    .when(drafting, |button| button.secondary())
                    .when(!drafting, |button| button.primary())
                    .short()
                    .icon(onehand_ui::glyph(Icon::Plus))
                    .label("New issue")
                    .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                        view.open_form(None, window, cx)
                    })),
            )
            .when(board, |head| {
                head.child(
                    div()
                        .flex_none()
                        .ml_auto()
                        .debug_selector(|| "issues-queue-several".into())
                        .child(self.choose_button(cx)),
                )
            });
        let head = match choosing {
            Some(bar) => div()
                .w_full()
                .flex_none()
                .px(onehand_ui::tokens::ROW_INSET)
                .pt_2()
                .pb_1()
                .child(bar)
                .into_any_element(),
            None => head.into_any_element(),
        };

        let cut = rows.len().saturating_sub(LIST_CAP);
        let empty = if issues.listed().is_empty() {
            Some("No issues yet")
        } else if rows.is_empty() {
            Some("No issues match")
        } else {
            None
        };
        let drawn: Vec<AnyElement> = rows
            .iter()
            .take(LIST_CAP)
            .map(|issue| {
                let choice =
                    (self.root.as_deref()).and_then(|root| self.choice_of(root, issue, cx));
                self.row(
                    issue,
                    selected == Some(issue.number()),
                    work.get(&issue.number()),
                    next_of(issue),
                    choice,
                    cx,
                )
            })
            .collect();
        let showing = showing_line(issues, &narrowing, self.showing, drawn.len());
        let footer = self.sync_footer(issues, cx);

        div()
            .size_full()
            .v_flex()
            .child(head)
            .child(
                // The rows melt into the head and the foot they scroll under.
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .v_flex()
                    .child(
                        div()
                            .id("issues-list")
                            .flex_1()
                            .min_h_0()
                            // As far down and up as the fades reach, so the first and
                            // the last row stand clear of them at rest.
                            .px_2()
                            .py(onehand_ui::tokens::BAR_FADE)
                            .overflow_y_scroll()
                            .child(
                                div()
                                    .debug_selector(|| "issues-rows".into())
                                    .v_flex()
                                    .gap_1()
                                    .children(empty.map(|empty| {
                                        div().px_2().py_1().text_xs().text_color(muted).child(empty)
                                    }))
                                    .children(drawn)
                                    .children(
                                        onehand_ui::cut_line(&onehand_ui::Cut::more(cut), cx)
                                            .map(|line| div().px_2().py_1().child(line)),
                                    )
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
                    .child(onehand_ui::top_fade(cx).debug_selector(|| "issues-top-fade".into()))
                    .when(footer.is_some(), |rows| {
                        rows.child(onehand_ui::foot_fade(cx))
                    }),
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
        // Cut on a narrow bar, the label picked is said whole here.
        .tooltip(match &picked {
            Some(label) => format!("{label}: the label the issues are narrowed to"),
            None => "Show only issues with a label".to_string(),
        })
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
                    view.show_list();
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
                    menu = menu.cut(
                        &onehand_ui::Cut::more(left_out)
                            .of(onehand_ui::Noun::new("label", "labels")),
                    );
                    menu
                },
            )
            .trigger_style(gives_way())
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
        let muted = cx.palette().muted_foreground;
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
                onehand_ui::Tip::new(detail.clone()).build(window, cx)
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
                            .icon(onehand_ui::glyph(Icon::Redo))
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
                    .icon(onehand_ui::glyph(Icon::Pause))
                    .named("Pause auto-sync; links to issues are kept")
                    .on_click(
                        cx.listener(|view, _: &ClickEvent, _, cx| view.set_syncing(false, cx)),
                    )
            } else {
                action("issues-sync-resume")
                    .short_icon()
                    .quiet_icon(false, cx)
                    .icon(onehand_ui::glyph(Icon::Play))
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
pub(super) fn chip(label: String, cx: &App) -> onehand_ui::Badge {
    onehand_ui::label_badge(label, cx)
}

mod row;
mod state;

pub(super) use state::work_filter;
use state::{Narrowing, after_jump, gives_way, half_filter, listed, showing_line};

#[cfg(test)]
mod tests;
