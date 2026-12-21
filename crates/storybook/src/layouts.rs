//! Parts put together as a screen puts them: a list beside its detail, a
//! page's top over its content, a form. Each stands at a roomy width and at
//! the narrowest its place in the app takes, inside a faint edge that marks
//! the container, so how the parts line up, how far apart they stand, how
//! dense they read and what gives way when the room runs short all show.
//!
//! The values are plain samples, and a press changes nothing: these are the
//! shapes of screens, not screens.

use crate::frame::Handles;
use crate::layout::{AROUND, page_at_least, state, titled};
use crate::sample::{DOCK_NARROWEST, DOCK_WIDE, PAGE_NARROWEST};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Rems,
    Styled as _, Window, div,
};
use onehand_ui::tokens::{PAGE_NARROW, PAGE_PROSE, PAGE_WIDE};
use onehand_ui::{
    ControlSize, Cut, Layout as _, ListWidths, Noun, Paint as _, Refuses as _, Short as _,
    SplitState, Tall as _, TallLabel as _, TextBox, action, back_link, choice, field, h_resizable,
    labelled_toggle, list_detail, meta_line, named_row, page_card, page_head, page_search,
    page_top, pick_row, picker, problems, split_panel, surface_title, text_input,
};

/// The list's widths beside its detail: the Markdown mode's document list,
/// though that list stands after its detail and this one before it.
const LIST: ListWidths = ListWidths::new(13.75, 8.75, 26.25);

/// What the list in a list-and-detail sample holds: names of the lengths a
/// real list has, one long enough to be cut.
const ISSUES: [&str; 6] = [
    "Tabs lose their order after a restart",
    "Search skips files under a symlink",
    "A name long enough, with words, to run on past the width of the list pane",
    "The scrollbar thumb is hard to see in dark",
    "Two agents may share a name",
    "Remove a worktree that is still open",
];

/// The issues shown in a list box before its cap, and how many there are.
const SHOWN: usize = 4;
const OPEN: usize = 12;

/// What the samples keep from frame to frame: where each split's divider
/// stands, and the boxes typed into, one per sample, since one box drawn
/// twice in a frame takes the size of whichever drew last.
pub(crate) struct Layouts {
    wide: SplitState,
    narrow: SplitState,
    search_wide: TextBox,
    search_narrow: TextBox,
    name_wide: TextBox,
    name_narrow: TextBox,
}

impl Layouts {
    pub(crate) fn new(window: &mut Window, cx: &mut App) -> Self {
        let search = |window: &mut Window, cx: &mut App| {
            TextBox::new(window, cx, |spec| spec.placeholder("Search issues"))
        };
        let name = |window: &mut Window, cx: &mut App| {
            TextBox::new(window, cx, |spec| spec.placeholder("A name for the task"))
        };
        Self {
            wide: SplitState::new(cx),
            narrow: SplitState::new(cx),
            search_wide: search(window, cx),
            search_narrow: search(window, cx),
            name_wide: name(window, cx),
            name_narrow: name(window, cx),
        }
    }
}

/// The container a sample stands in, `width` wide (the page's whole width
/// where `None`), with a faint edge of the storybook's own marking where it
/// ends; the parts inside stand on the page's fill.
fn stage(
    key: &'static str,
    width: Option<Rems>,
    inner: impl gpui::IntoElement,
    cx: &App,
) -> AnyElement {
    let stage = div()
        .debug_selector(move || key.into())
        .flex_none()
        .border_1()
        .border_color(cx.palette().border)
        .overflow_hidden()
        .child(inner);
    match width {
        Some(width) => stage.w(width),
        None => stage.w_full(),
    }
    .into_any_element()
}

/// The list of issues as a list pane draws it, the first one picked.
pub(crate) fn issue_list(key: &str) -> AnyElement {
    let marked = format!("{key}-list");
    let rows = ISSUES
        .iter()
        .enumerate()
        .map(|(i, title)| pick_row(format!("{key}-{i}"), i == 0, *title).into_any_element());
    // A plain box that clips what runs past the pane's foot, the column
    // standing inside it: a clipping flex column would squeeze its rows to
    // fit the pane's height instead.
    div()
        .debug_selector(move || marked)
        .size_full()
        .min_w_0()
        .overflow_hidden()
        .child(div().v_flex().p_1().children(rows))
        .into_any_element()
}

/// The first issue read in full: its name, a line of facts, then its words,
/// in a column a reading measure at most.
pub(crate) fn issue_detail(key: &str, cx: &App) -> AnyElement {
    let marked = format!("{key}-detail");
    // Clipped at its pane's edges: a pane dragged short cuts what it holds,
    // as the app's do, rather than painting it over the pane beside it.
    let words = div()
        .debug_selector(move || marked)
        .v_flex()
        .w_full()
        .min_w_0()
        .gap_3()
        .p_4()
        .max_w(PAGE_PROSE)
        .child(surface_title(ISSUES[0]))
        .child(meta_line("#214 · opened 2 hours ago · 3 comments", cx))
        .child(
            "After a restart the Workbench opens its tabs in the order they were made, \
             not the order they were left in.",
        )
        .child("Expected: the tabs come back as they stood, the chosen one chosen.");
    div()
        .size_full()
        .min_w_0()
        .overflow_hidden()
        .child(words)
        .into_any_element()
}

/// A list beside its detail in a container `width` wide, or the detail alone
/// under the way back when the two do not fit.
fn list_and_detail(
    key: &'static str,
    split: &SplitState,
    width: Rems,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let layout = list_detail(&split.sizes(cx), &LIST, width, window.rem_size());
    let drawn = match layout.side_by_side {
        true => h_resizable(key)
            .with_state(split)
            .child(
                split_panel()
                    .size(layout.start)
                    .size_range(layout.range)
                    .flex_none()
                    .child(issue_list(key)),
            )
            .child(
                split_panel()
                    .size_range(layout.detail)
                    .child(issue_detail(key, cx)),
            )
            .into_any_element(),
        false => div()
            .v_flex()
            .p_2()
            // In a row, as the reader's header holds it, so it keeps its
            // own width.
            .child(div().h_flex().child(back_link(key, "Issues", cx)))
            .child(issue_detail(key, cx))
            .into_any_element(),
    };
    stage(key, Some(width), div().h_72().child(drawn), cx)
}

/// A page's top (its head, then its search and filters) over a list box,
/// the way a list in a box stands on a page.
fn top_and_content(
    key: &'static str,
    search: &TextBox,
    width: Option<Rems>,
    handles: &Handles,
    cx: &App,
) -> AnyElement {
    let new = action(format!("{key}-new"))
        .short()
        .primary()
        .label("New issue")
        .into_any_element();
    let head = page_head(
        "Issues",
        Some(meta_line(format!("{OPEN} open"), cx)),
        vec![new],
        cx,
    );
    let filters = ["Open", "Closed", "Mine"]
        .into_iter()
        .enumerate()
        .map(|(i, word)| choice((key, i), word, i == 0, ControlSize::Short, cx));
    let search_row = div()
        .h_flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(page_search(search, cx))
        // At the row's end, on the next line too when the row wraps.
        .child(div().ml_auto().h_flex().gap_1().children(filters));
    let rows = ISSUES.iter().take(SHOWN).enumerate().map(|(i, title)| {
        let row = format!("{key}-row-{i}");
        named_row(row.clone(), &handles.of(&row, cx), *title)
            .line("opened 2 hours ago")
            .into_any_element()
    });
    let list = onehand_ui::list_box("Open")
        .count(OPEN)
        .rows(rows)
        .cut(Cut::more(OPEN - SHOWN).of(Noun::new("issue", "issues")));
    let drawn = div()
        .v_flex()
        .child(page_top(
            None,
            [head.into_any_element(), search_row.into_any_element()],
        ))
        .child(div().px_8().py_6().child(list));
    stage(key, width, drawn, cx)
}

/// A form in a box on a page: its fields, what blocks it, then its submit,
/// which refuses and says why.
fn form(key: &'static str, name: &TextBox, width: Rems, cx: &App) -> AnyElement {
    let blocked = "A task needs a name";
    let submit = action(format!("{key}-create"))
        .primary()
        .tall()
        .tall_label("Create task")
        .refuses(Some(blocked));
    let card = page_card("New task", None, None, cx).child(
        div()
            .v_flex()
            .gap_4()
            .child(field(
                "Name",
                Some(meta_line("Shown in the rail and on the board", cx)),
                text_input(name, cx).tall(),
                cx,
            ))
            .child(field(
                "Agent",
                None,
                picker(
                    format!("{key}-agent"),
                    "Claude Code",
                    true,
                    ControlSize::Tall,
                    cx,
                ),
                cx,
            ))
            .child(labelled_toggle(
                format!("{key}-worktree"),
                true,
                "Work in a worktree of its own",
                false,
                |_, _, _| {},
                cx,
            ))
            .children(problems([blocked], cx))
            .child(div().h_flex().justify_end().child(submit)),
    );
    stage(key, Some(width), div().p_4().child(card), cx)
}

/// Each sample at a roomy width, then at the narrowest its place takes.
pub(crate) fn layouts(
    layouts: &Layouts,
    handles: &Handles,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let pair = |roomy: AnyElement, roomy_label: &str, narrow: AnyElement, narrow_label: &str| {
        div()
            .v_flex()
            .gap_4()
            .child(state(roomy_label, roomy, cx))
            .child(state(narrow_label, narrow, cx))
    };
    let sections = [
        titled(
            "List and detail",
            "A list pane beside the issue it picked: side by side while the container holds both, else the detail alone under the way back",
            pair(
                list_and_detail("layouts-detail-wide", &layouts.wide, DOCK_WIDE, window, cx),
                &format!("A Workbench dragged wide · {} rem", DOCK_WIDE.0),
                list_and_detail(
                    "layouts-detail-narrow",
                    &layouts.narrow,
                    DOCK_NARROWEST,
                    window,
                    cx,
                ),
                &format!("The narrowest Workbench · {} rem", DOCK_NARROWEST.0),
            ),
            cx,
        ),
        titled(
            "A page's top over its content",
            "The head names the page and holds its one primary; the search leads the row under it, the filters at its end; a list box under both, cut at its cap",
            pair(
                top_and_content("layouts-top-wide", &layouts.search_wide, None, handles, cx),
                "As wide as this page",
                top_and_content(
                    "layouts-top-narrow",
                    &layouts.search_narrow,
                    Some(PAGE_NARROWEST),
                    handles,
                    cx,
                ),
                &format!("The narrowest agent pane · {} rem", PAGE_NARROWEST.0),
            ),
            cx,
        ),
        titled(
            "Form",
            "Fields stacked on one axis, what blocks the form above its submit, the submit refusing with the reason; drawn as it stands once a change left the name empty",
            pair(
                form("layouts-form-wide", &layouts.name_wide, PAGE_NARROW, cx),
                &format!("A column page's narrow column · {} rem", PAGE_NARROW.0),
                form(
                    "layouts-form-narrow",
                    &layouts.name_narrow,
                    DOCK_NARROWEST,
                    cx,
                ),
                &format!("The narrowest Workbench · {} rem", DOCK_NARROWEST.0),
            ),
            cx,
        ),
    ];
    page_at_least(
        "Layouts",
        "Parts put together as screens put them, each at a roomy width and at the narrowest its place takes; the faint edge is the container's",
        PAGE_WIDE,
        Some(gpui::rems(DOCK_WIDE.0 + AROUND.0)),
        div().v_flex().gap_6().children(sections),
        cx,
    )
}

#[cfg(test)]
mod tests;
