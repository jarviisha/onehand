//! Every role a button plays against every state it can stand in, on one grid:
//! a role that drifts from its row, or a state from its column, shows at once.

use crate::layout::{framed, page, section, state};
use crate::sample::unbroken;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Rems, Styled as _, div, rems};
use onehand_ui::tokens::PAGE_WIDE;
use onehand_ui::{
    Action, Icon, Layout as _, Locked as _, Quiet as _, Refuses as _, Short as _, ShortIcon as _,
    Tall as _, TallLabel as _, TextArea, TextBox, action, glyph, meta_line, text_area, text_input,
};

/// The column a role's name stands in, and the one a state's cell does.
const NAME_W: Rems = rems(6.);
const CELL_W: Rems = rems(5.);
/// A box too narrow for the words in it.
const TIGHT_W: Rems = rems(6.);

/// What a row of the grid shows, and how it is asked for.
type Role = (&'static str, fn(Action, &App) -> Action);

const ROLES: [Role; 7] = [
    ("primary", |button, _| button.primary()),
    ("secondary", |button, _| button.secondary()),
    ("removes", |button, cx| button.removes(cx)),
    ("danger", |button, _| button.danger()),
    ("quiet", |button, cx| button.quiet(cx)),
    ("link", |button, _| button.link()),
    ("words_only", |button, _| button.words_only()),
];

/// The states across the grid, in the order a control meets them.
const STATES: [&str; 7] = [
    "Rest",
    "Icon",
    "Selected",
    "Refused",
    "Busy",
    "Busy, icon",
    "Tall",
];

fn cell(role: Role, state: &'static str, cx: &App) -> AnyElement {
    let (name, wear) = role;
    let button = action(gpui::SharedString::from(format!("roles-{name}-{state}")));
    let button = match state {
        "Tall" => button.tall().tall_label("Merge"),
        _ => button.short().label("Merge"),
    };
    let button = wear(button, cx)
        .when(state.ends_with("con"), |button| {
            button.icon(glyph(Icon::Folder))
        })
        .selected(state == "Selected")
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
                    .min_w_0()
                    .flex_shrink_1()
                    .icon(glyph(Icon::Folder))
                    .label(unbroken()),
            ),
            cx,
        ))
        .into_any_element()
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
            )),
        cx,
    )
}
