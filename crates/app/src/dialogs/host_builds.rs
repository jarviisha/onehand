//! The form that sets how a declared host builds.

use super::field;
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::text_input;
use crate::shell::Shell;
use gpui::prelude::FluentBuilder as _;
use gpui::{App, ClickEvent, Context, IntoElement as _, ParentElement, Styled, Window, div};
use onehand_ui::Dialog;
use onehand_ui::Layout as _;
use onehand_ui::{Tall as _, TallLabel as _};

/// The host builds form. **No trigger**, for the other forms' reason: the
/// shell decides whether it exists.
pub(crate) fn host_builds(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(draft) = shell.host_builds_draft() else {
        return Dialog::new(cx);
    };
    let (max, keep_free) = (draft.max.clone(), draft.keep_free.clone());
    let (unprotected, reading) = (draft.unprotected, draft.reading);
    let title = format!("Builds on {}", draft.host);
    let read_from = draft.host.clone();
    let error = draft.error.clone();
    let weak = cx.entity().downgrade();

    Dialog::new(cx)
        .size(onehand_ui::DialogSize::Form, window)
        .close_button(false)
        .on_ok(super::enter_presses(
            weak.clone(),
            !reading,
            vec![max.focus_handle(cx), keep_free.focus_handle(cx)],
            |shell, window, cx| shell.save_host_builds(window, cx),
        ))
        .content(move |content, window, cx: &mut App| {
            let flip = weak.clone();
            // Said once the read outlasts a glance, in the field's place.
            let says = onehand_ui::wait::waiting("host-builds-read", reading, cx);
            let count = match says {
                true => onehand_ui::waiting_line(format!("Reading it from {read_from}…"), cx),
                false => text_input(&max, cx).tall().into_any_element(),
            };
            let body = div()
                .v_flex()
                .gap_4()
                .child(field(
                    "Builds at once",
                    crate::settings::about(
                        "How many builds the host runs together; more wait for a slot",
                    ),
                    count,
                    cx,
                ))
                .child(field(
                    "Keep free (GiB)",
                    crate::settings::about(
                        "A build is refused, or stopped, when the disk falls under this",
                    ),
                    text_input(&keep_free, cx).tall(),
                    cx,
                ))
                .child(
                    div()
                        .v_flex()
                        .gap_1()
                        .child(onehand_ui::labelled_toggle(
                            "host-unprotected",
                            unprotected,
                            "Unprotected",
                            false,
                            move |on: &bool, _: &mut Window, cx: &mut App| {
                                let _ = flip
                                    .update(cx, |shell, cx| shell.set_host_unprotected(*on, cx));
                            },
                            cx,
                        ))
                        .children(crate::settings::about(
                            "For a host without flock: builds there run with no limit on how many",
                        )),
                )
                .when_some(error.clone(), |form, why| {
                    form.child(onehand_ui::problem_line(why, cx))
                });
            content.form("host-builds-form", title.clone(), body, window, cx)
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-host-builds")
                    .tall()
                    .quiet(cx)
                    .tall_label("Cancel")
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_host_builds(cx);
                    })),
            )
            .primary(
                crate::controls::action("save-host-builds")
                    .tall()
                    .primary()
                    .tall_label("Save")
                    .refuses(reading.then_some("Reading how many builds it runs at once"))
                    .on_click(
                        cx.listener(|shell: &mut Shell, _: &ClickEvent, window, cx| {
                            shell.save_host_builds(window, cx);
                        }),
                    ),
            ),
        )
        // Esc clears the state putting this on screen, or the next frame
        // renders it straight back.
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_host_builds(cx);
        }))
}
