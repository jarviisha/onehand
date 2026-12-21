use super::actions;
use super::list::chip;
use super::mentions::FILE_LINK;
use super::work::PrRead;
use super::{FILES_SHOWN, HISTORY_SHOWN, IssuesView};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, HighlightStyle, InteractiveElement as _, IntoElement,
    ParentElement, Rems, SharedString, StatefulInteractiveElement as _, Styled, WeakEntity, Window,
    div, rems,
};
use onehand_core::issues::template::{IssueTemplate, lacking};
use onehand_core::issues::work::OnIssue;
use onehand_core::issues::{LocalIssue, State, sync};
use onehand_core::task::work::Held;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::MarkdownStyle;
use onehand_ui::Paint;
use onehand_ui::Quiet as _;
use onehand_ui::Short as _;
use onehand_ui::tokens::{CODE_TEXT, LEADING, LEADING_TIGHT, PAGE_PROSE};
use onehand_ui::{
    ControlSize, action, card_box, menu_below, menu_item, menu_refused, middle_ink, picker,
    status_ink, tab_chip,
};
use priority::{priority, priority_icon, priority_name};
use std::path::Path;

/// The slot an activity entry's age stands in, so every entry's words start
/// on one edge whether it says *2m* or *11mo*.
const AGE_W: Rems = rems(2.5);

/// The gutter inside a fenced block, wider than a row's so the code reads as
/// set in its well rather than on its edge.
const CODE_INSET: Rems = rems(0.75);

/// What is being done with an issue, and where it is drawn: the live session
/// its history names, and whether this is the Issues page.
pub(super) struct Doing {
    /// The tasks that work the issue.
    pub(super) work: OnIssue,
    /// Its rows' focus, in the order they are listed.
    pub(super) work_focus: Vec<gpui::FocusHandle>,
    /// The focus of the rows naming the body's files, handed down because
    /// the view, being drawn, cannot be read while it draws.
    pub(super) file_focus: Vec<gpui::FocusHandle>,
    /// The pull request of the task in hand, as read, when it has been asked
    /// for.
    pub(super) pr: Option<PrRead>,
    pub(super) session: Option<String>,
    /// What holds the issue.
    pub(super) held: Held,
    /// Drawn on the Issues page rather than in the Workbench's tab.
    pub(super) page: bool,
    /// The issue is being sent to its forge.
    pub(super) publishing: bool,
    /// The templates the issue's project offers, which its body is read
    /// against.
    pub(super) templates: Vec<IssueTemplate>,
    /// What the issue's project is called, for the trail over it.
    pub(super) project: SharedString,
    /// Which of the issue's sections shows under its head.
    pub(super) tab: IssueTab,
    /// On the Issues page, where the issue stands in the list and the way to
    /// close it, at the end of the trail.
    pub(super) nav: Option<AnyElement>,
    /// *Add to board*, while the issue's project has a board: offered, or
    /// refused for the reason given.
    pub(super) board: Option<Result<(), String>>,
    /// The project's board may start the issue once nothing holds it.
    pub(super) board_starts: bool,
    /// *Queue*, while the issue's project has a board and the issue is not
    /// accepted on it: offered, or refused for the reason given.
    pub(super) queue: Option<Result<(), String>>,
}

/// The sections an issue's head switches between: what it says, everything
/// that happened to it, and the tasks that worked it.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum IssueTab {
    #[default]
    Description,
    Activity,
    /// The tasks that worked the issue, drawn only while there are any.
    Work,
}

/// One issue, read: a trail naming it with its actions at the end; its state,
/// project and labels; the title; one line of facts; where the work on it
/// stands; then, before any of what it says, a conflict it waits on; and
/// under its tabs its description, its activity and the tasks on it.
pub(super) fn issue_view(
    root: &Path,
    issue: &LocalIssue,
    body: Option<(onehand_ui::MarkdownState, Vec<String>)>,
    publish_to: Option<&'static str>,
    mut doing: Doing,
    window: &mut Window,
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let nav = doing.nav.take();
    let number = issue.number();
    let theme = cx.palette();
    let muted = theme.muted_foreground;
    let next = actions::next_for(issue, &doing);
    // A local issue has no number anyone else knows it by: it is a draft.
    let named = issue.reference().unwrap_or("Draft").to_string();

    // The trail: the project, then the issue, and its actions at the end of
    // the same bar, so what to do is found where the issue is named. Where it
    // sits is muted; the issue itself, the place the person is, takes the
    // full ink.
    let trail = onehand_ui::workbench_strip(cx)
        .child(
            div()
                .h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_1()
                .text_color(muted)
                .child(div().min_w_0().truncate().child(doing.project.clone()))
                .child(onehand_ui::glyph(Icon::ChevronRight).beside_meta())
                .child(reference_link(issue, named, cx)),
        )
        .child(actions::actions(root, issue, &doing, &next, publish_to, cx))
        .children(nav);

    // What it is at a glance: its state, and what it is filed under. Where
    // it lives is the trail's to say.
    let tags = div()
        .h_flex()
        .flex_wrap()
        .items_center()
        .gap_1p5()
        .child(state_picker(root, number, issue.state(), doing.held, cx))
        .children(issue.labels().iter().map(|label| chip(label.clone(), cx)));

    // The title, the largest words on the issue: the whole of it, wrapped on
    // a title's leading.
    let title = div()
        .text_lg()
        .font_weight(onehand_ui::tokens::TITLE_WEIGHT)
        .line_height(gpui::relative(LEADING_TIGHT))
        .child(issue.title().to_string());

    // Its facts on one line: when it changed, and that it changed since the
    // task holding it started, how urgent the body says it is, and what a
    // template-written body left out.
    // The reference and the project are not among them: the trail names both.
    let fact = |text: String| div().flex_none().child(text).into_any_element();
    let mut said: Vec<AnyElement> = Vec::new();
    let changed = issue.changed();
    if changed > 0 {
        said.push(fact(format!(
            "Updated {}",
            onehand_core::rel_time(onehand_core::issues::now(), changed)
        )));
    }
    // Its task works on the text it started from, not on this: in the
    // warning ink, as its *Retry with current text* waits on a person.
    // A closed issue's text no longer asks for a retry.
    if issue.open() && (doing.work).changed_since_started(issue.held(), issue.title(), issue.body())
    {
        said.push(
            div()
                .flex_none()
                .text_color(onehand_ui::status_ink(cx).warning)
                .child("Changed since its task started")
                .into_any_element(),
        );
    }
    // Its mark and its word, in the line's own muted ink: the arrow says
    // which way it presses without a hue shouting it.
    said.extend(priority(issue.body()).map(|priority| {
        div()
            .flex_none()
            .h_flex()
            .items_center()
            .gap_1()
            .child(onehand_ui::glyph(priority_icon(&priority)).beside_meta())
            .child(format!("Priority: {}", priority_name(&priority)))
            .into_any_element()
    }));
    // Advice, never a refusal, and nothing at all for a body written its own
    // way.
    said.extend(
        lacking(issue.body(), &doing.templates).map(|lacks| fact(lacks.said().to_string())),
    );
    let mut facts = div()
        .h_flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(muted);
    for (i, said) in said.into_iter().enumerate() {
        if i > 0 {
            facts = facts.child(div().child("·"));
        }
        facts = facts.child(said);
    }

    let events = usize::from(issue.created() > 0) + issue.notes().len();
    let tasks = work::count(&doing.work);
    let mut tabs = vec![IssueTab::Description, IssueTab::Activity];
    if tasks > 0 {
        tabs.push(IssueTab::Work);
    }
    let at = tabs.iter().position(|tab| *tab == doing.tab).unwrap_or(0);
    let shown = tabs[at];
    let view = cx.entity();
    // Chips, as every strip of tabs here is: the chosen one on the selected
    // fill. Nothing slides between them. A narrow, zoomed tab wraps the last
    // one under the others rather than cutting it off.
    let picker = div()
        .h_flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .px_4()
        // A group's step from the head over it, wider than the head's own.
        .pt_6()
        .children(tabs.iter().enumerate().map(|(i, tab)| {
            let (name, count) = match tab {
                IssueTab::Description => ("Description", None),
                IssueTab::Activity => ("Activity", Some(events)),
                IssueTab::Work => ("Work", Some(tasks)),
            };
            let chosen = i == at;
            let view = view.clone();
            let tab = *tab;
            tab_chip(("issue-tab", i), name.into(), name.into(), chosen, cx)
                .pr_2()
                .children(count.map(|count| {
                    div()
                        .text_xs()
                        .text_color(match chosen {
                            true => middle_ink(onehand_ui::chosen_ink(cx), muted),
                            false => muted,
                        })
                        .child(count.to_string())
                }))
                .on_click(move |_, _, cx| {
                    view.update(cx, |view, cx| {
                        view.issue_tab = tab;
                        cx.notify();
                    })
                })
        }));

    let head = div()
        .v_flex()
        .gap_3()
        .px_4()
        .pt_4()
        .child(tags)
        .child(title)
        .child(facts)
        .children(work::work_line(&doing, &next, issue.open(), cx));

    let section = match shown {
        IssueTab::Description => div()
            .v_flex()
            .child(match &body {
                // Read as a document: the reading size on the reading leading.
                Some((parsed, _)) => div()
                    .px_4()
                    .py_3()
                    .text_size(onehand_ui::tokens::CHROME_TEXT)
                    .line_height(gpui::relative(LEADING))
                    .child(
                        onehand_ui::markdown_view(parsed)
                            .selectable(true)
                            .style(body_style(window.rem_size(), cx))
                            .on_link_click(on_link(cx.entity().downgrade())),
                    )
                    .into_any_element(),
                None => div()
                    .px_4()
                    .py_3()
                    .text_xs()
                    .text_color(muted)
                    .child("No description")
                    .into_any_element(),
            })
            .children(body.and_then(|(_, files)| referenced(files, &doing.file_focus, cx))),
        IssueTab::Activity => div().v_flex().child(activity(issue, cx)),
        IssueTab::Work => div()
            .v_flex()
            .child(work::work_list(&doing.work, &doing.work_focus, cx)),
    };

    // Under the trail everything scrolls as one, so a long title never pins
    // the description out of reach. What the issue waits on comes before its
    // tabs, whichever of them is showing.
    let content = div()
        .v_flex()
        .child(head)
        .children(conflict_view(issue, cx))
        .child(picker)
        .child(section);

    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .v_flex()
        .child(trail)
        // The scroll spans the column, so its bar stays on the column's edge
        // while what it scrolls keeps to the issue's width.
        .child(
            div()
                .id(("issue-content", number))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                // Else a sideways swipe over a wide table would scroll it
                // down as well.
                .restrict_scroll_to_axis()
                .child(centred(content)),
        )
        .into_any_element()
}

/// `inner` at most [`PAGE_PROSE`] wide, centred with equal gutters either
/// side: on a wide page the issue reads as a column of its own, and on a
/// narrow one it simply takes the width.
fn centred(inner: gpui::Div) -> gpui::Div {
    div()
        .w_full()
        .h_flex()
        .justify_center()
        .child(inner.w_full().max_w(PAGE_PROSE))
}

/// The issue's state, a picker naming it in its words, on the set picker's
/// fill since an issue always has one, opening the six states: the open
/// ones, then the closed ones, the current one checked. Picking the current
/// one writes nothing, which core decides. A mark that would let the hold go
/// refuses while the holding task is at work, saying why, as core does.
fn state_picker(
    root: &Path,
    number: u64,
    now: State,
    held: Held,
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let trigger = picker("issue-state", now.words(), true, ControlSize::Short, cx)
        .accessibility_label(format!("State: {}", now.words()));
    let view = cx.entity();
    // Named by the project and the issue, so a menu held open across a switch
    // never marks whichever issue took its place.
    let id = SharedString::from(format!("issue-state-menu-{}-{number}", root.display()));
    div()
        .flex_none()
        .child(menu_below(id, trigger, move |mut menu, _, _| {
            for row in state_rows(now, held) {
                menu = match row {
                    StateRow::Separator => menu.separator(),
                    StateRow::Pick {
                        state,
                        refused: Some(why),
                        ..
                    } => menu.item(menu_refused(state.words(), why)),
                    StateRow::Pick {
                        state,
                        marked,
                        refused: None,
                    } => {
                        let view = view.clone();
                        menu.item(menu_item(state.words()).checked(marked).on_click(
                            move |_, _, cx: &mut App| {
                                view.update(cx, |view, cx| view.set_state(number, state, cx))
                            },
                        ))
                    }
                };
            }
            menu
        }))
        .into_any_element()
}

/// One row of the state's menu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum StateRow {
    Pick {
        state: State,
        marked: bool,
        /// Why marking it is refused, if it is.
        refused: Option<&'static str>,
    },
    /// Between the open states and the closed ones.
    Separator,
}

/// The six states as the state's menu offers them, in order, the one `now`
/// marked, the closed ones parted from the open ones, each refused as core
/// refuses it on an issue held as `held`.
fn state_rows(now: State, held: Held) -> Vec<StateRow> {
    let mut rows = Vec::new();
    let mut was_open = None;
    for state in State::ALL {
        if was_open.is_some_and(|open| open != state.open()) {
            rows.push(StateRow::Separator);
        }
        was_open = Some(state.open());
        rows.push(StateRow::Pick {
            state,
            marked: state == now,
            refused: state.refused(held),
        });
    }
    rows
}

/// The issue's reference in the trail: in the link's ink and opening it on
/// its forge where it is linked, in full ink where it is not.
#[expect(
    clippy::disallowed_methods,
    reason = "a reference that opens its issue, made by hand, which no shared builder draws"
)]
fn reference_link(issue: &LocalIssue, named: String, cx: &mut Context<IssuesView>) -> AnyElement {
    let number = issue.number();
    let mono = cx.palette().mono_font_family.clone();
    match (issue.reference(), &issue.link()) {
        (Some(_), Some(link)) => div()
            .id("issue-reference")
            .flex_none()
            .font_family(mono)
            .text_color(cx.palette().link)
            .cursor_pointer()
            .hover(|reference| reference.underline())
            .tooltip(onehand_ui::tip({
                let tip = format!("Open on {}", link.connector);
                move |window, cx| onehand_ui::Tip::new(tip.clone()).build(window, cx)
            }))
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                view.with_url(number, |url, cx| cx.open_url(&url), cx)
            }))
            .child(named)
            .into_any_element(),
        _ => div()
            .flex_none()
            .font_family(mono)
            .text_color(cx.palette().foreground)
            .child(named)
            .into_any_element(),
    }
}

/// Everything that happened to the issue, oldest first under its arrival:
/// each with how long ago, the date and minute on hover, and for one a
/// session took up, a way to open that session. The latest ones only, with
/// the cut said.
fn activity(issue: &LocalIssue, cx: &mut Context<IssuesView>) -> AnyElement {
    let muted = cx.palette().muted_foreground;
    let now = onehand_core::issues::now();
    let arrived = (issue.created() > 0).then(|| (issue.created(), issue.arrival(), None));
    let entries: Vec<(u64, String, Option<String>)> = arrived
        .into_iter()
        .chain(
            issue
                .notes()
                .iter()
                .map(|note| (note.at, note.text.clone(), note.session.clone())),
        )
        .collect();
    let left_out = entries.len().saturating_sub(HISTORY_SHOWN);
    div()
        .flex_none()
        .v_flex()
        .gap_2()
        .px_4()
        .py_3()
        .when(entries.is_empty(), |list| {
            list.child(onehand_ui::meta_line("Nothing yet", cx))
        })
        .children(onehand_ui::cut_line(
            &onehand_ui::Cut::earlier(left_out).above(),
            cx,
        ))
        .children(
            entries
                .into_iter()
                .skip(left_out)
                .enumerate()
                .map(|(i, (at, text, session))| {
                    div()
                        .h_flex()
                        .items_start()
                        .gap_2()
                        .text_size(onehand_ui::tokens::CHROME_TEXT)
                        .child(
                            div()
                                .id(("issue-history-at", i))
                                .flex_none()
                                .w(AGE_W)
                                .text_color(muted)
                                .tooltip(onehand_ui::tip(move |window, cx| {
                                    onehand_ui::Tip::new(moment(at)).build(window, cx)
                                }))
                                .child(onehand_core::rel_time(now, at)),
                        )
                        .child(div().flex_1().min_w_0().child(text))
                        .children(session.map(|session| {
                            action(("issue-history-session", i))
                                .short()
                                .quiet(cx)
                                .label("Open session")
                                .tooltip("Show the conversation that took this issue up")
                                .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                                    view.open_session(session.clone(), window, cx)
                                }))
                        }))
                }),
        )
        .into_any_element()
}

/// `secs` since the epoch as a date and minute in the machine's own time zone,
/// which is the one the person reading it lives in.
pub(super) fn moment(secs: u64) -> String {
    i64::try_from(secs)
        .ok()
        .and_then(|secs| chrono::DateTime::from_timestamp(secs, 0))
        .map(|at| {
            at.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// What a person has to decide about an issue both sides changed: each field in
/// conflict, as it reads here and as it reads on the forge, and the two ways
/// out. `None` for an issue with nothing to decide.
fn conflict_view(issue: &LocalIssue, cx: &mut Context<IssuesView>) -> Option<AnyElement> {
    let link = issue.link()?;
    let theirs = link.conflict.as_ref()?;
    let ours = issue.snapshot();
    let number = issue.number();
    let forge = link.connector.clone();
    let open = |open: bool| if open { "open" } else { "closed" }.to_string();
    let lines: Vec<String> = sync::merge(&link.base, &ours, theirs)
        .conflicts
        .into_iter()
        .map(|field| match field {
            sync::Field::Title => {
                format!("Title · here: {}; on {forge}: {}", ours.title, theirs.title)
            }
            sync::Field::State => format!(
                "State · here: {}; on {forge}: {}",
                open(ours.open),
                open(theirs.open)
            ),
            sync::Field::Description => {
                let (here, there) = (excerpt(&ours.body), excerpt(&theirs.body));
                if here == there {
                    // Both begin alike and part further on, past what the line
                    // shows: said, or the two would read as one.
                    format!("Description · the two differ further on; here it begins: {here}")
                } else {
                    format!("Description · here: {here}\non {forge}: {there}")
                }
            }
        })
        .collect();
    let ink = status_ink(cx).warning;
    // A box like every other on a page, its hairline the box's own: the
    // warning is in its words, which name what needs the person.
    Some(
        card_box(cx)
            .flex_none()
            .mx_4()
            .mt_3()
            .child(
                div()
                    .text_size(onehand_ui::tokens::CHROME_TEXT)
                    .text_color(ink)
                    .child(format!("Changed here and on {forge} since the last sync")),
            )
            .children(
                lines
                    .into_iter()
                    .map(|line| div().text_size(onehand_ui::tokens::CHROME_TEXT).child(line)),
            )
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        action("issue-keep-mine")
                            .short()
                            .quiet(cx)
                            .label("Keep mine")
                            .tooltip(format!("Send what it says here to {forge}"))
                            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                                view.resolve(number, true, cx)
                            })),
                    )
                    .child(
                        action("issue-take-theirs")
                            .short()
                            .quiet(cx)
                            .label(format!("Take {forge}'s"))
                            .tooltip("Replace what it says here with the other side")
                            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                                view.resolve(number, false, cx)
                            })),
                    ),
            )
            .into_any_element(),
    )
}

/// What pressing a link in the body does: a file it names opens in the editor,
/// and anything else goes to the system, as it would without this hook.
fn on_link(
    view: WeakEntity<IssuesView>,
) -> impl Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + Send + Sync + 'static {
    move |url, _, window, cx| match url.strip_prefix(FILE_LINK) {
        Some(path) => {
            let _ = view.update(cx, |view, cx| view.open_path(path, window, cx));
        }
        None => cx.open_url(url),
    }
}

/// The focus handles for the files an issue's body names, one per row the
/// list draws.
pub(super) fn file_rows(cx: &mut App) -> Vec<gpui::FocusHandle> {
    (0..FILES_SHOWN)
        .map(|_| cx.focus_handle().tab_stop(true))
        .collect()
}

/// The files the body names, under it: each once, in the order it names them,
/// a row pressed to open in the editor. `None` for a body that names none.
fn referenced(
    files: Vec<String>,
    rows: &[gpui::FocusHandle],
    cx: &mut Context<IssuesView>,
) -> Option<AnyElement> {
    if files.is_empty() {
        return None;
    }
    let left_out = files.len().saturating_sub(FILES_SHOWN);
    Some(
        div()
            .flex_none()
            .v_flex()
            .gap_2()
            .px_4()
            .pt_6()
            .pb_3()
            .child(div().font_semibold().child("Files it names"))
            .child(
                div()
                    .v_flex()
                    .children(
                        files
                            .into_iter()
                            .zip(rows)
                            .enumerate()
                            .map(|(i, (path, focus))| {
                                let open = path.clone();
                                onehand_ui::lead_row(format!("issue-file-{i}"), focus, path)
                                    .code_title()
                                    .opens(std::rc::Rc::new(cx.listener(
                                        move |view, _: &ClickEvent, window, cx| {
                                            view.open_path(&open, window, cx)
                                        },
                                    )))
                            }),
                    ),
            )
            .children(onehand_ui::cut_line(
                &onehand_ui::Cut::more(left_out).of(onehand_ui::Noun::new("file", "files")),
                cx,
            ))
            .into_any_element(),
    )
}

/// Body styling. The renderer sizes its headings from an absolute pixel base,
/// which the panel's rem-base zoom cannot reach by itself, so the base in force
/// is written in by hand, and each level is scaled from it here: the
/// renderer's own scale tops out at twice the body, which over an issue reads
/// as a page title shouting from inside the description.
fn body_style(rem: gpui::Pixels, cx: &App) -> MarkdownStyle {
    let theme = cx.palette();
    MarkdownStyle::document(rem)
        .code_block(
            gpui::StyleRefinement::default()
                .p(CODE_INSET)
                .text_size(CODE_TEXT)
                .bg(theme.muted)
                .border_0(),
        )
        // Inline code on the well, the quiet fill, rather than the renderer's
        // own fallback to the selected one, which in the dark palette is a
        // slab louder than the prose around it. The renderer styles inline
        // code through a highlight, which carries colour and background but
        // no font family and no padding, so those two are out of reach here.
        .inline_code(HighlightStyle {
            background_color: Some(theme.muted),
            ..HighlightStyle::default()
        })
}

/// The start of a description, for the line that sets two of them side by
/// side: enough to tell them apart, bounded so a long one does not push the
/// choice off the panel.
fn excerpt(text: &str) -> String {
    const SHOWN: usize = 160;
    match text.char_indices().nth(SHOWN) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None if text.is_empty() => "(empty)".to_string(),
        None => text.to_string(),
    }
}

pub(super) mod priority;
pub(super) mod work;

#[cfg(test)]
mod tests;
