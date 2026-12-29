//! A step's prompt written in a dialog the size of a page, for a prompt too
//! long to write in the form's field.
//!
//! **A copy, written back on *Use prompt*.** The dialog holds a field of its own
//! filled from the step's: one field's state drawn in two places at once
//! would have both lay it out, and *Cancel* leaves the step as it was.

use super::WorkflowsPage;
use crate::controls::Quiet as _;
use crate::controls::Short as _;
use crate::controls::text_area;
use gpui::prelude::FluentBuilder as _;
use gpui::{App, Entity, ParentElement, Styled, Window, div};
use onehand_ui::Layout;
use onehand_ui::Locked as _;
use onehand_ui::Overlays as _;

/// How tall its field stands: most of a screen, scrolling past that.
const PROMPT_EDITOR_LINES: u8 = 22;

/// Open the dialog on `prompt`, the field of step `label`. A shipped
/// workflow's opens to be read, with *Close* alone.
pub(super) fn open(
    page: Entity<WorkflowsPage>,
    label: String,
    prompt: onehand_ui::TextArea,
    read_only: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let text = prompt.value(cx).to_string();
    let editor = onehand_ui::TextArea::new(window, cx, |b| b.default_value(text));
    let field = editor.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let done = {
            let (page, prompt, editor) = (page.clone(), prompt.clone(), editor.clone());
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                let text = editor.value(cx).to_string();
                prompt.set_value(text, window, cx);
                page.update(cx, |_, cx| cx.notify());
                window.close_dialog(cx);
            }
        };
        let dismiss = crate::controls::action("prompt-dialog-cancel")
            .short()
            .quiet(cx)
            .label(if read_only { "Close" } else { "Cancel" })
            .on_click(|_, window, cx| window.close_dialog(cx));
        let footer = onehand_ui::dialog_actions(dismiss).when(!read_only, |actions| {
            actions.primary(
                crate::controls::action("prompt-dialog-done")
                    .short()
                    .primary()
                    .label("Use prompt")
                    .on_click(done),
            )
        });
        let (title, editor) = (
            match label.is_empty() {
                true => "Prompt".to_string(),
                false => format!("Prompt · {label}"),
            },
            editor.clone(),
        );
        dialog
            .size(onehand_ui::DialogSize::Viewer, window)
            .p_4()
            .close_button(false)
            // A press beside it would throw the prompt being written away
            // without asking.
            .overlay_closable(false)
            .content(move |content, window, cx| {
                let body = div()
                    .v_flex()
                    .gap_4()
                    .child(super::form::variables_hint(cx))
                    .child(
                        text_area(&editor, cx)
                            .lines(PROMPT_EDITOR_LINES)
                            .locked(read_only),
                    );
                content.form("prompt-dialog-form", title.clone(), body, window, cx)
            })
            .actions(footer)
    });
    // After the dialog is up: it keeps what held the keyboard before it as
    // where the keyboard goes back to on closing, and takes the keyboard for
    // itself; the field then takes it from the dialog.
    field.focus(window, cx);
}
