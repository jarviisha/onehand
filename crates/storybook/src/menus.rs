//! Menus under strain, each built as a menu in the app is: short actions, a
//! long action, a menu of sessions, of background work, of issues to add,
//! of recent workspaces, refusals and removals, and a row a caller draws by
//! hand. Each opens on a press, so it lands where a menu lands in the app.

use crate::layout::states;
use crate::sample::{SAMPLE_CONTEXT, Sample, unbroken};
use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, Window, div};
use onehand_ui::{
    Icon, Layout as _, Menu, MenuCx, Paint as _, Short as _, action, glyph, mark_slot, menu_below,
    menu_command, menu_entry, menu_item, menu_label, menu_refused, menu_row, menu_still,
};

const LONG_ACTION: &str = "Open this session's transcript in a new window beside the current one";

const LONG_NAME: &str =
    "Refactor the workflow engine's retry policy so a failed step waits before it runs again";

/// A trigger opening `build`'s menu, keyed `id`, worded `label`.
fn opens(
    id: &'static str,
    label: &'static str,
    build: impl Fn(Menu, &mut Window, &mut MenuCx) -> Menu + 'static,
) -> AnyElement {
    let trigger = action((id, 0usize))
        .short()
        .secondary()
        .dropdown_caret(true)
        .label(label);
    menu_below((id, 1usize), trigger, build).into_any_element()
}

/// Every case, a trigger each.
pub(crate) fn menu_cases(cx: &App) -> AnyElement {
    states(
        vec![
            (
                "Short actions",
                opens("menu-short", "Actions", |menu, _, _| {
                    menu.item(menu_item("Rename"))
                        .item(menu_item("Duplicate"))
                        .separator()
                        .removal("Remove", |_, _, _| {})
                }),
            ),
            (
                "Long action",
                opens("menu-long", "Open", |menu, _, _| {
                    menu.item(menu_item("Open"))
                        .item(menu_item(LONG_ACTION))
                        .item(menu_command(LONG_ACTION, Box::new(Sample), SAMPLE_CONTEXT))
                }),
            ),
            (
                "Sessions",
                opens("menu-sessions", "Workers", |menu, _, _| {
                    let rows = [
                        (Icon::Star, "Notes".to_string()),
                        (Icon::Hand, LONG_NAME.to_string()),
                        (Icon::TriangleAlert, unbroken()),
                    ];
                    rows.into_iter()
                        .enumerate()
                        .fold(menu, |menu, (i, (icon, name))| {
                            menu.item(
                                menu_entry(("session", i), name)
                                    .lead(move |_, _| mark_slot(glyph(icon)))
                                    .acts(),
                            )
                        })
                }),
            ),
            (
                "Background work",
                opens("menu-background", "Running", |menu, _, _| {
                    let rows = [
                        ("sleep 30", "12s"),
                        (LONG_NAME, "3 minutes"),
                        ("cargo test --workspace --locked", "1 hour"),
                    ];
                    rows.into_iter()
                        .enumerate()
                        .fold(menu, |menu, (i, (name, aside))| {
                            menu.item(
                                menu_entry(("work", i), name)
                                    .aside(aside)
                                    .act("Stop")
                                    .acts(),
                            )
                        })
                }),
            ),
            (
                "Issues to add",
                opens("menu-issues", "Add issue", |menu, _, cx| {
                    let meta = onehand_ui::meta_ink(cx);
                    (0..14usize).fold(menu.scrollable(true), |menu, i| {
                        let number = 1000 + i;
                        let title = match i % 3 {
                            0 => "Fix the tab bar's close".to_string(),
                            1 => LONG_NAME.to_string(),
                            _ => unbroken(),
                        };
                        menu.item(
                            menu_entry(("issue", i), title)
                                .lead(move |_, _| {
                                    div().text_color(meta).child(format!("#{number}"))
                                })
                                .acts(),
                        )
                    })
                }),
            ),
            (
                "Recent workspaces",
                opens("menu-recent", "Recent", |menu, _, _| {
                    menu.item(menu_label("Recent workspaces"))
                        .item(menu_entry("recent-0", "onehand").still().checked(true))
                        .item(
                            menu_entry("recent-1", format!("~/development/{LONG_NAME}"))
                                .aside("Cannot be read")
                                .acts(),
                        )
                        .item(menu_entry("recent-2", "notes").acts())
                }),
            ),
            (
                "Refusing, removing",
                opens("menu-refusing", "Plugin", |menu, _, _| {
                    menu.item(menu_item("Update"))
                        .item(menu_refused(
                            "Enable for every project in this workspace and the ones after it",
                            "Another change is running",
                        ))
                        .separator()
                        .removal(
                            "Uninstall from the user scope and every project scope it is in…",
                            |_, _, _| {},
                        )
                }),
            ),
            (
                "A row drawn by hand",
                opens("menu-hand", "Hand-drawn", |menu, _, cx| {
                    let muted = cx.palette().muted_foreground;
                    menu.item(menu_row(move |_, _| {
                        div()
                            .h_flex()
                            .gap_2()
                            .child(div().flex_none().child(unbroken()))
                            .child(div().flex_none().text_color(muted).child("aside"))
                    }))
                    .item(menu_still(|_, _| div().child(LONG_ACTION)))
                }),
            ),
        ],
        cx,
    )
}
