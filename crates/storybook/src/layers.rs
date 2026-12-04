//! What opens over the window: a dialog by its role, the question a removal
//! asks, a toast by its kind, and the tooltips. Each opens from a button, as
//! it does in the app; nothing here opens on its own.

use crate::frame::Storybook;
use crate::layout::{frame, page, section, state};
use crate::sample::{SHORT, unbroken, words};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div,
};
use onehand_ui::{
    Confirm, DialogSize, Layout as _, Overlays as _, Quiet as _, Short as _, action, confirm_on,
    dialog_actions, lines_tip, meta_line, toast, wrapping_tip,
};

/// Samples side by side, each under the name of its state.
fn states(samples: Vec<(&str, AnyElement)>, cx: &App) -> AnyElement {
    div()
        .h_flex()
        .flex_wrap()
        .items_start()
        .gap_4()
        .children(
            samples
                .into_iter()
                .map(|(label, sample)| state(label, frame(sample, cx), cx)),
        )
        .into_any_element()
}

/// A button that opens a dialog of `size`, its body `lines` long.
fn opens_dialog(
    key: &'static str,
    label: &'static str,
    size: DialogSize,
    lines: usize,
) -> AnyElement {
    action(key)
        .short()
        .secondary()
        .label(label)
        .on_click(move |_, window, cx| {
            window.open_dialog(cx, move |dialog, window, cx| {
                dialog
                    .size(size, window)
                    .close_button(false)
                    .content(move |content, window, cx| {
                        let body =
                            div().v_flex().gap_2().children((0..lines).map(|i| {
                                meta_line(format!("Line {} of what it holds", i + 1), cx)
                            }));
                        content.form("storybook-dialog-form", SHORT, body, window, cx)
                    })
                    .actions(
                        dialog_actions(
                            action("storybook-dialog-cancel")
                                .short()
                                .quiet(cx)
                                .label("Cancel")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .primary(
                            action("storybook-dialog-save")
                                .short()
                                .primary()
                                .label("Save")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        ),
                    )
            });
        })
        .into_any_element()
}

fn dialogs(this: &Entity<Storybook>) -> AnyElement {
    let asks = |key: &'static str, label: &'static str, refused: bool| {
        let this = this.clone();
        action(key)
            .short()
            .secondary()
            .label(label)
            .on_click(move |_, window, cx| {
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
            })
            .into_any_element()
    };
    div()
        .h_flex()
        .flex_wrap()
        .gap_2()
        .child(asks("layers-confirm", "Question", false))
        .child(asks("layers-confirm-refused", "Question, refused", true))
        .child(opens_dialog("layers-form", "Form", DialogSize::Form, 3))
        .child(opens_dialog(
            "layers-form-long",
            "Form, too tall",
            DialogSize::Form,
            60,
        ))
        .child(opens_dialog(
            "layers-viewer",
            "Viewer",
            DialogSize::Viewer,
            8,
        ))
        .child(opens_dialog("layers-table", "Table", DialogSize::Table, 8))
        .into_any_element()
}

fn toasts() -> AnyElement {
    let shows = |key: &'static str, label: &'static str, make: fn() -> onehand_ui::Toast| {
        action(key)
            .short()
            .secondary()
            .label(label)
            .on_click(move |_, window, cx| window.toast(make(), cx))
    };
    div()
        .h_flex()
        .flex_wrap()
        .gap_2()
        .child(shows("layers-toast-info", "Info", || {
            toast::info("The branch is up to date")
        }))
        .child(shows("layers-toast-success", "Success", || {
            toast::success("Merged")
        }))
        .child(shows("layers-toast-warning", "Warning", || {
            toast::warning("The host answered slowly")
        }))
        .child(shows("layers-toast-error", "Error", || {
            toast::error("The agent stopped: connection refused")
        }))
        .child(shows("layers-toast-failed", "Failed", || {
            toast::failed("save the note", "permission denied")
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
            "A dialog sized by its role; a removal asks first through confirm_on",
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
        div().v_flex().gap_10().children(sections),
        cx,
    )
}
