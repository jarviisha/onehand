//! What a person presses, flips, picks and types into: the buttons by role
//! and state, the toggles and choices, the fields, and the menus they open.

use crate::layout::{framed, page, section, state, states};
use crate::sample::{SAMPLE_CONTEXT, SHORT, Sample, unbroken};
use gpui::{
    Anchor, AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, Window, div,
};
use onehand_ui::tokens::PAGE_NARROW;
use onehand_ui::{
    CodeBuffer, ControlSize, Icon, Layout as _, Locked as _, Named as _, Paint as _, Quiet as _,
    Refuses as _, RowAct, Short as _, ShortIcon as _, TextArea, TextBox, action, choice,
    choice_mark, choice_track, code_buffer_view, field, fold_toggle, glyph, labelled_toggle,
    menu_below, menu_command, menu_item, menu_label, menu_refused, menu_row, menu_still,
    page_search, path_link, picker, popup, row_more, search_input, segment, split_action, switch,
    text_area, text_input, toggle, warned_picker,
};
use std::rc::Rc;

/// The boxes the fields sample type into, made once the window is there and
/// kept from frame to frame, so what is typed stays.
pub(crate) struct Fields {
    input: TextBox,
    search: TextBox,
    /// Apart from `search`: one box drawn twice in a frame would take the
    /// size of whichever drew last.
    page_search: TextBox,
    empty: TextBox,
    area: TextArea,
    /// Apart, for the reason `page_search` is: one drawn open, one locked.
    code: CodeBuffer,
    code_locked: CodeBuffer,
    /// A field over an area, one pair drawn open and one locked.
    pairs: [(TextBox, TextArea); 2],
}

impl Fields {
    pub(crate) fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            input: TextBox::new(window, cx, |spec| spec.default_value(SHORT)),
            search: TextBox::new(window, cx, |spec| spec.placeholder("Search issues")),
            page_search: TextBox::new(window, cx, |spec| spec.placeholder("Search tasks")),
            empty: TextBox::new(window, cx, |spec| {
                spec.placeholder("A name for the project")
            }),
            area: TextArea::new(window, cx, |spec| {
                spec.auto_grow(3, 6).placeholder("What the task is for")
            }),
            code: CodeBuffer::new(CODE, "rust", window, cx),
            code_locked: CodeBuffer::new(CODE, "rust", window, cx),
            pairs: std::array::from_fn(|_| {
                (
                    TextBox::new(window, cx, |spec| spec.default_value("Fix the build")),
                    TextArea::new(window, cx, |spec| {
                        spec.auto_grow(2, 4)
                            .default_value("It fails on a clean checkout")
                    }),
                )
            }),
        }
    }
}

/// What the code buffers hold.
const CODE: &str = "fn main() {\n    let notes = std::fs::read_to_string(\"notes.md\");\n    println!(\"{notes:?}\");\n}\n";

/// A code buffer open to typing, and one read only.
fn code(fields: &Fields, cx: &App) -> AnyElement {
    let drawn = |buffer: &CodeBuffer, locked: bool| {
        framed(div().h_32().child(code_buffer_view(buffer, locked)), cx)
    };
    div()
        .v_flex()
        .gap_4()
        .child(state("Open", drawn(&fields.code, false), cx))
        .child(state("Locked", drawn(&fields.code_locked, true), cx))
        .into_any_element()
}

fn buttons(cx: &App) -> AnyElement {
    let run = |key: &'static str| action(key).short().label("Run check");
    states(
        vec![
            (
                "Primary",
                run("controls-primary").primary().into_any_element(),
            ),
            (
                "Secondary",
                run("controls-secondary").secondary().into_any_element(),
            ),
            ("Quiet", run("controls-quiet").quiet(cx).into_any_element()),
            (
                "Danger",
                action("controls-danger")
                    .short()
                    .danger()
                    .label("Remove…")
                    .into_any_element(),
            ),
            (
                "Link",
                action("controls-link")
                    .link()
                    .label("Open the log")
                    .into_any_element(),
            ),
            (
                "A path that opens its file",
                path_link("controls-path", "crates/ui/src/lib.rs", cx).into_any_element(),
            ),
            (
                "Icon only",
                action("controls-icon")
                    .short_icon()
                    .quiet_icon(false, cx)
                    .icon(glyph(Icon::Plus))
                    .named("Add")
                    .into_any_element(),
            ),
            (
                "Refusing",
                run("controls-refusing")
                    .secondary()
                    .refuses(Some("Not while it runs"))
                    .into_any_element(),
            ),
            (
                "Busy",
                run("controls-busy")
                    .secondary()
                    .loading(true)
                    .into_any_element(),
            ),
        ],
        cx,
    )
}

/// A button whose words never break, framed at the page's width so where it
/// runs past is seen rather than the page widening.
fn unbroken_button(cx: &App) -> AnyElement {
    state(
        "Unbroken words, framed at the page's width",
        framed(
            action("controls-long")
                .short()
                .secondary()
                .label(unbroken()),
            cx,
        ),
        cx,
    )
}

fn toggles(cx: &App) -> AnyElement {
    states(
        vec![
            (
                "Off",
                toggle("controls-toggle-off", false).into_any_element(),
            ),
            ("On", toggle("controls-toggle-on", true).into_any_element()),
            (
                "Locked",
                toggle("controls-toggle-locked", true)
                    .locked(true)
                    .into_any_element(),
            ),
            (
                "Labelled",
                labelled_toggle(
                    "controls-labelled",
                    true,
                    "Agent controls onehand",
                    false,
                    |_, _, _| {},
                    cx,
                )
                .into_any_element(),
            ),
            (
                "Labelled, locked",
                labelled_toggle(
                    "controls-labelled-locked",
                    false,
                    "Build on hosts",
                    true,
                    |_, _, _| {},
                    cx,
                )
                .into_any_element(),
            ),
            (
                "Fold",
                fold_toggle("controls-fold", "Details", true).into_any_element(),
            ),
        ],
        cx,
    )
}

fn choices(cx: &App) -> AnyElement {
    let size = ControlSize::Short;
    let modes: [gpui::SharedString; 3] = ["List".into(), "Board".into(), "Calendar".into()];
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri"]
        .into_iter()
        .enumerate()
        .map(|(i, day)| segment(("controls-day", i), day, i == 2, size, cx));
    let chips = ["Open", "Closed", "All"]
        .into_iter()
        .enumerate()
        .map(|(i, word)| choice(("controls-chip", i), word, i == 0, size, cx));
    states(
        vec![
            (
                "switch",
                switch("controls-switch", &modes, 1, size, |_, _, _| {}, cx),
            ),
            (
                "choice_track of segments",
                choice_track(days, cx).into_any_element(),
            ),
            (
                "choice, as filter chips",
                div().h_flex().gap_1().children(chips).into_any_element(),
            ),
            (
                "picker",
                picker("controls-picker", "Claude Code", true, size, cx).into_any_element(),
            ),
            (
                "picker, unset",
                picker("controls-picker-unset", "Pick an agent", false, size, cx)
                    .into_any_element(),
            ),
            (
                "warned_picker",
                warned_picker("controls-warned", "Host gone", size, cx).into_any_element(),
            ),
            (
                "choice_mark",
                div()
                    .h_flex()
                    .gap_2()
                    .child(choice_mark(true, true, cx))
                    .child(choice_mark(false, true, cx))
                    .child(choice_mark(true, false, cx))
                    .child(choice_mark(false, false, cx))
                    .into_any_element(),
            ),
        ],
        cx,
    )
}

fn fields(fields: &Fields, cx: &App) -> AnyElement {
    div()
        .v_flex()
        .gap_4()
        .child(state(
            "text_input",
            framed(text_input(&fields.input, cx), cx),
            cx,
        ))
        .child(state(
            "search_input",
            framed(search_input(&fields.search, cx), cx),
            cx,
        ))
        .child(state(
            "text_area",
            framed(text_area(&fields.area, cx), cx),
            cx,
        ))
        .child(state(
            "field: a title, a line on it, the box",
            framed(
                field(
                    "Name",
                    Some(onehand_ui::meta_line("Shown in the rail", cx)),
                    text_input(&fields.empty, cx),
                    cx,
                ),
                cx,
            ),
            cx,
        ))
        .child(state(
            "A field over an area",
            crate::roles::pair(&fields.pairs[0], false, cx),
            cx,
        ))
        .child(state(
            "The same, locked",
            crate::roles::pair(&fields.pairs[1], true, cx),
            cx,
        ))
        .child(state(
            "page_search",
            framed(page_search(&fields.page_search, cx), cx),
            cx,
        ))
        .into_any_element()
}

fn menus(cx: &App) -> AnyElement {
    let build = |menu: onehand_ui::Menu, _: &mut Window, _: &mut onehand_ui::MenuCx| {
        menu.item(menu_label("Sort by"))
            .item(menu_item("Name").checked(true))
            .item(menu_item("Last used"))
            .separator()
            .item(menu_item("Open folder").icon(glyph(Icon::Folder)))
            .item(menu_refused("Remove…", "Not while a session runs"))
            .separator()
            .item(menu_command(
                "Open sample",
                Box::new(Sample),
                SAMPLE_CONTEXT,
            ))
            .item(menu_row(|_, _| {
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(glyph(Icon::Star))
                    .child("Drawn by its caller")
            }))
            .item(menu_still(|_, _| "Synced 2 minutes ago"))
    };
    let trigger = action("controls-menu-trigger")
        .short()
        .secondary()
        .dropdown_caret(true)
        .label("Sort");
    let pop = popup(
        "controls-popup",
        action("controls-popup-trigger")
            .short()
            .secondary()
            .label("Details"),
        |_, cx| {
            div()
                .p_2()
                .text_color(cx.palette().foreground)
                .child("What a popup holds: any element, under its trigger")
        },
    );
    let split = split_action(
        "controls-split",
        action("controls-split-main")
            .short()
            .primary()
            .label("Merge"),
        action("controls-split-caret")
            .short_icon()
            .primary()
            .icon(glyph(Icon::ChevronDown))
            .named("Other ways to merge"),
        cx.palette().background,
        Anchor::TopRight,
        |menu, _, _| {
            menu.item(menu_item("Squash and merge"))
                .item(menu_item("Rebase"))
        },
    );
    let noop = || -> onehand_ui::Press { Rc::new(|_, _, _| {}) };
    let acts: Rc<[RowAct]> = Rc::from([
        RowAct::new("Rename", noop()),
        RowAct::new("Remove", noop()).danger(),
    ]);
    states(
        vec![
            (
                "menu_below",
                menu_below("controls-menu", trigger, build).into_any_element(),
            ),
            ("popup", pop.into_any_element()),
            ("split_action", split.into_any_element()),
            (
                "row_more",
                row_more("controls-row-more", "Notes", acts, cx).into_any_element(),
            ),
        ],
        cx,
    )
}

/// Every control in a section of its own, each in the states it has.
pub(crate) fn controls(fields_of: &Fields, cx: &App) -> AnyElement {
    let sections = [
        section(
            "action",
            "A button: its variant names its role, and it refuses or waits on itself",
            div()
                .v_flex()
                .gap_4()
                .child(buttons(cx))
                .child(unbroken_button(cx)),
            cx,
        ),
        section(
            "toggle",
            "What flips a setting on or off, alone or with its words",
            toggles(cx),
            cx,
        ),
        section(
            "switch",
            "Picking one of a few: a switch, a track of segments, filter chips, a picker",
            choices(cx),
            cx,
        ),
        section(
            "text_input",
            "Where a person types, a field's words over its box",
            fields(fields_of, cx),
            cx,
        ),
        section(
            "code_buffer_view",
            "A file's code as the editor holds it, open or read only",
            code(fields_of, cx),
            cx,
        ),
        section(
            "menu_below",
            "What opens from a control: a menu (menu_item, menu_command, menu_row, menu_still), a popup, a split action, a row's ⋯",
            menus(cx),
            cx,
        ),
        section(
            "menu_entry",
            "Menus under strain, as the app builds them: each row is cut inside its menu, and a menu is as wide as its rows up to its bound",
            crate::menus::menu_cases(cx),
            cx,
        ),
    ];
    page(
        "Controls",
        "Each control by its role and in each state it has; menus open on a press",
        PAGE_NARROW,
        div().v_flex().gap_6().children(sections),
        cx,
    )
}
