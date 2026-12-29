//! Every role a button plays against every state it can stand in, on one grid:
//! a role that drifts from its row, or a state from its column, shows at once.

use crate::layout::{framed, page, section, state};
use crate::sample::unbroken;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Rems, Styled as _, div, rems};
use onehand_ui::tokens::PAGE_WIDE;
use onehand_ui::{
    Action, Icon, Layout as _, Locked as _, Quiet as _, Refuses as _, Short as _, ShortIcon as _,
    Tall as _, TextArea, TextBox, action, glyph, meta_line, picker_row, text_area, text_input,
};

/// The column a role's name stands in, and the one a state's cell does.
const NAME_W: Rems = rems(6.);
const CELL_W: Rems = rems(5.);
/// A box too narrow for the words in it.
pub(crate) const TIGHT_W: Rems = rems(6.);

/// How wide the list of picker rows stands.
const PICKER_W: Rems = rems(18.);

/// What a row of the grid shows, and how it is asked for.
type Role = (&'static str, fn(Action, &App) -> Action);

const ROLES: [Role; 9] = [
    ("primary", |button, _| button.primary()),
    ("secondary", |button, _| button.secondary()),
    ("removes", |button, _| button.removes()),
    ("danger", |button, _| button.danger()),
    ("quiet", |button, cx| button.quiet(cx)),
    ("quiet_muted", |button, _| button.quiet_muted()),
    ("quiet_warning", |button, _| button.quiet_warning()),
    ("link", |button, _| button.link()),
    ("words_only", |button, _| button.words_only()),
];

/// The states across the grid, in the order a control meets them.
const STATES: [&str; 8] = [
    "Rest",
    "Icon",
    "Selected",
    "Open",
    "Refused",
    "Busy",
    "Busy, icon",
    "Tall",
];

fn cell(role: Role, state: &'static str, cx: &App) -> AnyElement {
    let (name, wear) = role;
    let button = action(gpui::SharedString::from(format!("roles-{name}-{state}")));
    let button = match state {
        "Tall" => button.tall().label("Merge"),
        _ => button.short().label("Merge"),
    };
    let button = wear(button, cx)
        .when(state.ends_with("con"), |button| {
            button.icon(glyph(Icon::Folder))
        })
        .map(|button| match state {
            "Selected" => button.selected(true),
            "Open" => button.opened(true),
            _ => button,
        })
        .loading(state.starts_with("Busy"))
        .refuses((state == "Refused").then_some("Not while it runs"));
    div()
        .flex_none()
        .w(CELL_W)
        .h_flex()
        .child(button)
        .into_any_element()
}

/// The grid of roles and states.
fn grid(cx: &App) -> AnyElement {
    let line = || div().h_flex().items_center().gap_2();
    let head = line()
        .child(div().flex_none().w(NAME_W))
        .children(STATES.map(|state| div().flex_none().w(CELL_W).child(meta_line(state, cx))));
    div()
        .v_flex()
        .gap_2()
        .child(head)
        .children(ROLES.map(|role| {
            line()
                .child(div().flex_none().w(NAME_W).child(meta_line(role.0, cx)))
                .children(STATES.map(|state| cell(role, state, cx)))
        }))
        .into_any_element()
}

/// Icons alone, on and off and busy, and a cut label beside a fixed one.
fn tight(cx: &App) -> AnyElement {
    let icon = |key: &'static str, on: bool| {
        action(key)
            .short_icon()
            .quiet_icon(on, cx)
            .icon(glyph(Icon::Star))
    };
    div()
        .v_flex()
        .gap_4()
        .child(state(
            "An icon alone: off, on, busy",
            div()
                .h_flex()
                .gap_2()
                .child(icon("roles-icon-off", false))
                .child(icon("roles-icon-on", true))
                .child(icon("roles-icon-busy", false).loading(true)),
            cx,
        ))
        .child(state(
            "In a box too narrow for its words",
            div().h_flex().w(TIGHT_W).child(
                action("roles-tight")
                    .short()
                    .secondary()
                    .gives_way()
                    .icon(glyph(Icon::Folder))
                    .label(unbroken()),
            ),
            cx,
        ))
        .into_any_element()
}

/// The rows of a list picked from: the row its keys are on, the value in
/// force, both at once, refused, and an answer whose words wrap.
fn picker(cx: &App) -> AnyElement {
    let words = |words: &'static str| div().flex_1().min_w_0().truncate().child(words);
    let row = |id: &'static str, highlighted: bool| picker_row(id, highlighted, cx);
    let list = div()
        .w(PICKER_W)
        .v_flex()
        .p_1()
        .child(row("roles-picker-rest", false).child(words("At rest")))
        .child(row("roles-picker-keys", true).child(words("Under the list's keys")))
        .child(
            row("roles-picker-value", false)
                .selected(true)
                .child(words("The value in force")),
        )
        .child(
            row("roles-picker-both", true)
                .selected(true)
                .child(words("Both, as a list opens")),
        )
        .child(
            row("roles-picker-refused", false)
                .child(words("Refused"))
                .refuses(Some("Not while it runs")),
        )
        .child(
            row("roles-picker-answer", false)
                .choice(true)
                .selected(true)
                .wraps()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child("An answer the app did not write, in as many lines as it needs"),
                ),
        );
    framed(list, cx)
}

/// A field over an area, `locked` or open: whether their words, insets and
/// locked look line up. `boxes` is the pair's own, as a box is drawn once a
/// frame.
pub(crate) fn pair(boxes: &(TextBox, TextArea), locked: bool, cx: &App) -> AnyElement {
    let (field, area) = boxes;
    let stacked = div()
        .v_flex()
        .gap_2()
        .child(text_input(field, cx).short().locked(locked))
        .child(text_area(area, cx).locked(locked));
    framed(stacked, cx)
}

/// Every role against every state, then what is squeezed or has no words.
pub(crate) fn roles(cx: &App) -> AnyElement {
    page(
        "Roles and states",
        "A button's roles down, its states across; hover one, press one, and walk them with Tab",
        PAGE_WIDE,
        div()
            .v_flex()
            .gap_6()
            .child(section(
                "action",
                "Each role in each state it can stand in",
                grid(cx),
                cx,
            ))
            .child(section(
                "quiet_icon",
                "With no words, and with no room for them",
                tight(cx),
                cx,
            ))
            .child(section(
                "picker_row",
                "The row under the keys and the value in force are two marks; Tab shows a third",
                picker(cx),
                cx,
            )),
        cx,
    )
}
