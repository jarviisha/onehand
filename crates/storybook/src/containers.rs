//! The boxes a page groups its parts in, every state a list box has, the
//! surfaces under them, and the way back from a detail to its list.

use crate::frame::Handles;
use crate::layout::{framed, page, section, state};
use crate::sample::{SHORT, unbroken, words};
use gpui::{
    AnyElement, App, IntoElement as _, ParentElement as _, Pixels, Rems, Styled as _, div, px, rems,
};
use onehand_ui::tokens::PAGE_NARROW;
use onehand_ui::{
    Cut, Icon, Layout as _, Noun, back_link, capped, card_box, card_title, crumb_link, crumbs,
    end_fade, float_panel, foot_fade, form_box, input_surface, list_frame, meta_line, named_row,
    note_bar, page_card, plate, press_card, problems, problems_bar, record_box, region, ruled,
    strip_control, top_fade, under_title, waiting_box, waiting_edge, waiting_line, well,
};

/// The ceiling of the one box held to one: a few of its rows, and part of the
/// next.
const CEILING: Pixels = px(160.);
/// How far the waiting box runs under the field in its cell.
const TUCKED: Rems = rems(0.75);

/// Three plain rows, as a list box holds them.
fn rows(key: &str, handles: &Handles, cx: &App) -> Vec<AnyElement> {
    ["Notes", "Drafts", "Archive"]
        .into_iter()
        .map(|name| {
            let key = format!("{key}-{name}");
            named_row(key.clone(), &handles.of(&key, cx), name)
                .line("3 files")
                .into_any_element()
        })
        .collect()
}

/// The more control a box's title ends on.
fn more(key: &'static str, cx: &App) -> AnyElement {
    strip_control(key, Icon::Ellipsis, false, cx).into_any_element()
}

fn list_boxes(handles: &Handles, cx: &App) -> AnyElement {
    let issues = Noun::new("issue", "issues");
    let cases: Vec<(&str, AnyElement)> = vec![
        (
            "With rows",
            onehand_ui::list_box("Projects")
                .count(3)
                .control(more("boxes-list-more", cx))
                .rows(rows("boxes-list", handles, cx))
                .into_any_element(),
        ),
        (
            "Empty",
            onehand_ui::list_box("Sessions")
                .empty("No sessions yet")
                .into_any_element(),
        ),
        (
            "Waiting",
            onehand_ui::list_box("Hosts")
                .waiting(waiting_line("Reading the hosts…", cx))
                .into_any_element(),
        ),
        (
            "Failed",
            onehand_ui::list_box("Worktrees")
                .failed("Could not read the worktrees: permission denied")
                .into_any_element(),
        ),
        (
            "Past its cap, with a note",
            onehand_ui::list_box("Issues")
                .count(40)
                .rows(rows("boxes-cut", handles, cx))
                .cut(Cut::more(37).of(issues))
                .note("Closed issues are on the Closed tab")
                .into_any_element(),
        ),
        (
            "Unboxed, two rows in view",
            onehand_ui::list_box("Conversations")
                .count(3)
                .rows(["Notes", "Drafts", "Archive"].map(|name| {
                    let key = format!("boxes-scrolled-{name}");
                    onehand_ui::lead_row(key.clone(), &handles.of(&key, cx), name)
                        .lead_words("2h")
                        .into_any_element()
                }))
                .unboxed()
                .scrolls(2, &handles.1)
                .into_any_element(),
        ),
        (
            "Unbroken title",
            onehand_ui::list_box(unbroken())
                .count(3)
                .control(more("boxes-long-more", cx))
                .rows(rows("boxes-long", handles, cx))
                .into_any_element(),
        ),
    ];
    div()
        .v_flex()
        .gap_4()
        .children(
            cases
                .into_iter()
                .map(|(label, sample)| state(label, framed(sample, cx), cx)),
        )
        .into_any_element()
}

/// Every box and surface in a section of its own, no two boxes titled
/// alike: a box keys its title's tooltip by its words.
pub(crate) fn containers(handles: &Handles, cx: &App) -> AnyElement {
    let card = page_card(SHORT, Some(2), Some(more("boxes-card-more", cx)), cx)
        .child(under_title(ruled(rows("boxes-card", handles, cx), cx)));
    let long_card = page_card(
        "y".repeat(200),
        Some(2),
        Some(more("boxes-long-card-more", cx)),
        cx,
    )
    .child(under_title(ruled(rows("boxes-long-card", handles, cx), cx)));
    // Text running past its box, melting into what follows rather than cut.
    let faded = div()
        .relative()
        .overflow_hidden()
        .whitespace_nowrap()
        .p_2()
        .child(words())
        .child(end_fade(cx));
    // Rows running under a pinned head and foot, melting into both.
    let pinned = div()
        .relative()
        .h_20()
        .overflow_hidden()
        .child(div().v_flex().children((0..6).map(|_| words())))
        .child(top_fade(cx))
        .child(foot_fade(cx));
    let held = capped(
        "boxes-capped",
        handles.2.show(1_000, |ix| {
            div()
                .truncate()
                .child(format!("Row {}: {}", ix + 1, words()))
        }),
        CEILING,
    );
    let titled = card_box(cx)
        .child(card_title("Drafts", None, None, cx))
        .child(
            div()
                .p_2()
                .child(meta_line("What a card holds under its title", cx)),
        );
    let back = back_link("boxes-back", "Issues");
    let sections = [
        section(
            "list_box",
            "A page's group of rows, titled and counted, in every state a list has",
            list_boxes(handles, cx),
            cx,
        ),
        section(
            "page_card",
            "A box grouping one thing on a page; ruled parts its rows by hairlines",
            div()
                .v_flex()
                .gap_4()
                .child(state("Short title", framed(card, cx), cx))
                .child(state(
                    "Unbroken title, said whole on a hover",
                    framed(long_card, cx),
                    cx,
                ))
                .into_any_element(),
            cx,
        ),
        section(
            "card_box",
            "A box's bare surface, under a card_title",
            framed(titled, cx),
            cx,
        ),
        section(
            "form_box",
            "Where a form groups its fields, a step roomier than a card",
            framed(
                form_box(
                    Some("How it runs"),
                    Some("A line about the group".into()),
                    cx,
                )
                .child("A field")
                .child("Another field"),
                cx,
            ),
            cx,
        ),
        section(
            "press_card",
            "A card pressed whole: the pointer raises its edge, the keyboard rings it",
            framed(
                press_card(
                    "boxes-press-card",
                    Some(&handles.of("boxes-press-card", cx)),
                )
                .on_click(|_, _, _| {})
                .child(SHORT)
                .child(meta_line("App · 4 steps", cx)),
                cx,
            ),
            cx,
        ),
        section(
            "list_frame",
            "Rows that are the whole of their view, their fills standing off its edge",
            framed(list_frame(rows("boxes-list-frame", handles, cx), cx), cx),
            cx,
        ),
        section(
            "record_box",
            "A block of reading content, on a hairline",
            framed(
                record_box(cx).child(div().p_3().child("The agent stopped at its limit")),
                cx,
            ),
            cx,
        ),
        section(
            "input_surface, waiting_box",
            "Where words are typed, and a question resting on it, one more waiting behind",
            framed(
                div()
                    .v_flex()
                    .child(div().h_2().mx_3().child(waiting_edge(cx)))
                    .child(waiting_box(TUCKED, cx).child(div().p_3().child("Permission required")))
                    .child(
                        div()
                            .mt(-TUCKED)
                            .child(input_surface(cx).child(div().p_2().child("Ask the agent…"))),
                    ),
                cx,
            ),
            cx,
        ),
        section(
            "float_panel",
            "Content opened over the page it came from",
            framed(
                div()
                    .v_flex()
                    .p_4()
                    .child(float_panel(cx).child(div().p_3().child("A subagent's transcript"))),
                cx,
            ),
            cx,
        ),
        section(
            "plate",
            "One attached file: it opens, it only names itself, it could not be read",
            framed(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        plate("boxes-plate-opens", None, "notes.md")
                            .holds(&handles.of("boxes-plate-opens", cx))
                            .tip("Open this file in the Workbench")
                            .opens(|_, _| {}),
                    )
                    .child(plate("boxes-plate-named", None, unbroken()))
                    .child(plate("boxes-plate-fault", None, "data.bin").fault(Some("unreadable"))),
                cx,
            ),
            cx,
        ),
        section(
            "well",
            "A sunken surface for what a part holds apart: output, a preview",
            framed(well(cx).p_2().child("cargo test: 412 passed"), cx),
            cx,
        ),
        section(
            "end_fade",
            "The band over a field's end, where text running past melts into the box's fill",
            framed(faded, cx),
            cx,
        ),
        section(
            "top_fade, foot_fade",
            "The bands where rows scroll under a pinned head and above a pinned foot",
            framed(pinned, cx),
            cx,
        ),
        section(
            "capped",
            "Rows held to a ceiling: they fade where more lies past, their bar under the pointer",
            framed(held, cx),
            cx,
        ),
        section(
            "region",
            "One of the window's regions, parted from the next by the gap",
            framed(region(cx).p_2().h_20().child(SHORT), cx),
            cx,
        ),
        section(
            "note_bar",
            "A note across the top of a view, a line each",
            framed(
                note_bar(
                    ["This project is read-only", "Its agent is not installed"],
                    cx,
                ),
                cx,
            ),
            cx,
        ),
        section(
            "problems",
            "What blocks a form, beside its submit; problems_bar is the bar across a view",
            div()
                .v_flex()
                .gap_4()
                .child(state(
                    "problems",
                    framed(
                        problems(["The name is taken", "Pick an agent"], cx)
                            .unwrap_or_else(|| meta_line("Nothing blocks it", cx)),
                        cx,
                    ),
                    cx,
                ))
                .child(state(
                    "problems_bar",
                    framed(
                        problems_bar(["The config could not be read"], cx)
                            .unwrap_or_else(|| meta_line("Nothing blocks it", cx)),
                        cx,
                    ),
                    cx,
                ))
                .into_any_element(),
            cx,
        ),
        section(
            "crumbs",
            "The way back from a detail: back_link alone, or crumbs after a crumb_link",
            div()
                .v_flex()
                .gap_4()
                .child(state("back_link", framed(back, cx), cx))
                .child(state(
                    "crumbs",
                    framed(
                        crumbs(
                            crumb_link("boxes-crumb", "Tasks"),
                            ["Release 0.4".into(), "Build".into()],
                            cx,
                        ),
                        cx,
                    ),
                    cx,
                ))
                .into_any_element(),
            cx,
        ),
    ];
    page(
        "Boxes and surfaces",
        "Each box and surface at the page's width, a list box in every state",
        PAGE_NARROW,
        div().v_flex().gap_6().children(sections),
        cx,
    )
}
