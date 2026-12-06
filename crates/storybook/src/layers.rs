//! What opens over the window: a dialog by its role, the question a removal
//! asks, a toast by its kind, and the tooltips. Each opens from a button, as
//! it does in the app; nothing here opens on its own.

use crate::frame::Storybook;
use crate::layout::{page, section, states};
use crate::sample::{SHORT, unbroken, words};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use onehand_ui::tokens::PAGE_NARROW;
use onehand_ui::{
    Confirm, DialogSize, Layout as _, Overlays as _, Quiet as _, Short as _, Toast, action,
    confirm_on, dialog_actions, lines_tip, markdown, meta_line, surface_title, toast, wrapping_tip,
};

/// What a button of this view opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    Question,
    Refused,
    Form,
    TallForm,
    Viewer,
    Table,
    Alert,
}

impl Layer {
    pub(crate) const ALL: [Layer; 7] = [
        Layer::Question,
        Layer::Refused,
        Layer::Form,
        Layer::TallForm,
        Layer::Viewer,
        Layer::Table,
        Layer::Alert,
    ];

    fn label(self) -> &'static str {
        match self {
            Layer::Question => "Question",
            Layer::Refused => "Question, refused",
            Layer::Form => "Form",
            Layer::TallForm => "Form, taller than the window",
            Layer::Viewer => "Viewer",
            Layer::Table => "Table",
            Layer::Alert => "Alert",
        }
    }
}

/// What makes one toast.
type MakeToast = fn() -> Toast;

/// The toasts, one per kind, by the name each is shown under.
pub(crate) const TOASTS: [(&str, MakeToast); 5] = [
    ("Info", || toast::info("The branch is up to date")),
    ("Success", || toast::success("Merged")),
    ("Warning", || toast::warning("The host answered slowly")),
    ("Error", || {
        toast::error("The agent stopped: connection refused")
    }),
    ("Failed", || {
        toast::failed("save the note", "permission denied")
    }),
];

/// The question a removal asks, refused when something found stops it.
fn ask(this: &Entity<Storybook>, refused: bool, window: &mut Window, cx: &mut App) {
    let ask = Confirm {
        id: "storybook-confirm",
        title: "Remove the worktree?".into(),
        description: "Its branch and the files in it go; this cannot be undone".into(),
        act: "Remove",
        lines: match refused {
            true => vec!["2 files are not committed".into()],
            false => Vec::new(),
        },
        refused,
        alt: None,
    };
    confirm_on(this.clone(), ask, window, cx, |_, _, _| {});
}

/// A form of `lines` fields' worth of lines: its body scrolls when the window
/// is too short, its title and its foot kept in view.
fn form(id: &'static str, lines: usize, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, window, cx| {
        dialog
            .size(DialogSize::Form, window)
            .close_button(false)
            .content(move |content, window, cx| {
                let body = div().v_flex().gap_2().children(
                    (0..lines).map(|i| meta_line(format!("Line {} of the form", i + 1), cx)),
                );
                content.form(id, SHORT, body, window, cx)
            })
            .actions(
                dialog_actions(close("storybook-form-cancel", "Cancel", cx)).primary(
                    action("storybook-form-save")
                        .short()
                        .primary()
                        .label("Save")
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                ),
            )
    });
}

/// Something read whole in a dialog of `size`: a title, what is read, Close.
fn reader(
    size: DialogSize,
    title: &'static str,
    text: &'static str,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_dialog(cx, move |dialog, window, cx| {
        dialog
            .size(size, window)
            .close_button(false)
            .titled(title, cx)
            .child(markdown("storybook-reader-body", text).selectable(true))
            .actions(dialog_actions(close("storybook-reader-close", "Close", cx)))
    });
}

/// The quiet button that closes a dialog.
fn close(id: &'static str, label: &'static str, cx: &App) -> onehand_ui::Action {
    action(id)
        .short()
        .quiet(cx)
        .label(label)
        .on_click(|_, window, cx| window.close_dialog(cx))
}

/// Open `layer` over the window.
pub(crate) fn open(layer: Layer, this: &Entity<Storybook>, window: &mut Window, cx: &mut App) {
    match layer {
        Layer::Question => ask(this, false, window, cx),
        Layer::Refused => ask(this, true, window, cx),
        Layer::Form => form("storybook-form", 3, window, cx),
        Layer::TallForm => form("storybook-tall-form", 60, window, cx),
        Layer::Viewer => reader(
            DialogSize::Viewer,
            "rust",
            "```rust\nfn main() {\n    println!(\"read whole\");\n}\n```",
            window,
            cx,
        ),
        Layer::Table => reader(
            DialogSize::Table,
            "Table",
            "| Name | Runs | Last |\n|---|---|---|\n| Build | 12 | 2 hours ago |\n| Review | 3 | yesterday |",
            window,
            cx,
        ),
        Layer::Alert => window.open_alert(cx, |alert, _, _| {
            alert
                .title("The run stopped")
                .description("The agent's session ended before the step did")
                .on_ok(|_, _, _| true)
        }),
    }
}

/// Open the sheet the layers view shows, in from the window's side.
pub(crate) fn open_sheet(window: &mut Window, cx: &mut App) {
    window.open_sheet(cx, |sheet, _, cx| {
        sheet
            .title(surface_title(SHORT))
            .size(SHEET_W)
            .child(meta_line(
                "What a sheet holds: a thing's details, read beside the view",
                cx,
            ))
    });
}

/// How far the sheet comes in: as far as the Plugins mode's drawer, in
/// `crates/claude-plugins/src/view/details.rs`.
const SHEET_W: gpui::Rems = gpui::rems(26.25);

fn dialogs(this: &Entity<Storybook>) -> AnyElement {
    let sheet = action("layers-sheet")
        .short()
        .secondary()
        .label("Sheet")
        .on_click(|_, window, cx| open_sheet(window, cx));
    div()
        .h_flex()
        .flex_wrap()
        .gap_2()
        .children(Layer::ALL.into_iter().map(|layer| {
            let this = this.clone();
            action(("layers-dialog", layer as usize))
                .short()
                .secondary()
                .label(layer.label())
                .on_click(move |_, window, cx| open(layer, &this, window, cx))
        }))
        .child(sheet)
        .into_any_element()
}

fn toasts() -> AnyElement {
    div()
        .h_flex()
        .flex_wrap()
        .gap_2()
        .children(TOASTS.into_iter().enumerate().map(|(i, (label, make))| {
            action(("layers-toast", i))
                .short()
                .secondary()
                .label(label)
                .on_click(move |_, window, cx| window.toast(make(), cx))
        }))
        .into_any_element()
}

fn tooltips(cx: &App) -> AnyElement {
    let over = |key: &'static str, words: &'static str| {
        div().id(key).px_2().py_1().child(SharedString::from(words))
    };
    states(
        vec![
            (
                "On a button",
                action("layers-tip-action")
                    .short()
                    .secondary()
                    .label("Hover me")
                    .tooltip("Runs the project's checks")
                    .into_any_element(),
            ),
            (
                "wrapping_tip",
                over("layers-tip-wrapping", "Long words")
                    .tooltip(wrapping_tip(words()))
                    .into_any_element(),
            ),
            (
                "wrapping_tip, unbroken",
                over("layers-tip-unbroken", "Unbroken words")
                    .tooltip(wrapping_tip(unbroken()))
                    .into_any_element(),
            ),
            (
                "lines_tip",
                over("layers-tip-lines", "A cut name")
                    .tooltip(lines_tip(vec![
                        unbroken().into(),
                        "2 hours ago".into(),
                        "main".into(),
                    ]))
                    .into_any_element(),
            ),
        ],
        cx,
    )
}

/// The layers, each opened from a button of its own.
pub(crate) fn layers(this: &Entity<Storybook>, cx: &App) -> AnyElement {
    let sections = [
        section(
            "Dialog",
            "A dialog sized by its role, an alert, a sheet; a removal asks first through confirm_on",
            dialogs(this),
            cx,
        ),
        section(
            "toast",
            "A note that comes and goes, its kind what it means",
            toasts(),
            cx,
        ),
        section(
            "wrapping_tip",
            "What the pointer is told: a button's tooltip, words that wrap, lines",
            tooltips(cx),
            cx,
        ),
    ];
    page(
        "layers",
        "Dialogs, toasts and tips",
        "Each layer opens from its button; hover the samples for their tooltips",
        PAGE_NARROW,
        div().v_flex().gap_6().children(sections),
        cx,
    )
}
