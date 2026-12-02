//! The dialog *Start task…* on an issue opens: which workflow its task runs.

use super::{field, footer_row};
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::shell::Shell;
use crate::workflow::Entry;
use gpui::prelude::FluentBuilder as _;
use gpui::{App, ClickEvent, Context, ParentElement, SharedString, Styled, Window, div};
use gpui_component::StyledExt as _;
use gpui_component::button::ButtonVariants;
use gpui_component::dialog::Dialog;
use onehand_core::workflow::Template;
use onehand_ui::{ControlSize, Tall as _, TallLabel as _};

/// The workflow an issue is worked with first.
const FIRST: &str = "builtin:issue";

/// The workflows a task on an issue may run, from those on offer: the ones a
/// board would run, on a worktree of their own, so it never takes over a
/// checkout a person works in; *Work an issue* first.
pub(crate) fn start_offers(entries: &[Entry]) -> Vec<&Template> {
    let mut offered: Vec<&Template> = (entries.iter())
        .filter_map(|entry| entry.template.as_ref().ok())
        .filter(|template| onehand_core::board::usable(Some(template)).is_ok())
        .collect();
    offered.sort_by_key(|template| template.id != FIRST);
    offered
}

/// The *Start task…* dialog. **No trigger**, for the other forms' reason:
/// the shell decides whether it exists.
pub(crate) fn start_task(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(draft) = shell.start_task_draft() else {
        return Dialog::new(cx);
    };
    let entries = crate::workflow::library(cx);
    let offers = start_offers(entries);
    let more = offers
        .len()
        .saturating_sub(crate::workflow::TEMPLATES_SHOWN);
    let offered: Vec<(String, String)> = (offers.iter())
        .take(crate::workflow::TEMPLATES_SHOWN)
        .map(|t| (t.id.clone(), t.name.clone()))
        .collect();
    let picked = draft.workflow.clone();
    let template = picked
        .as_deref()
        .and_then(|id| offers.iter().find(|t| t.id == id));
    let label = template.map_or_else(|| "Pick a workflow".to_string(), |t| t.name.clone());
    let about = template.map(|t| t.description.trim().to_string());
    let refusal = match (&picked, offers.is_empty()) {
        (_, true) => Some("No workflow that works on a branch of its own is on offer".to_string()),
        (None, false) => Some("Pick a workflow".to_string()),
        (Some(_), false) => None,
    };
    let (starting, error) = (draft.starting, draft.error.clone());
    let title = format!("Start a task on #{}", draft.number);
    let danger = crate::theme::status_ink(cx).danger;
    let weak = cx.entity().downgrade();

    Dialog::new(cx)
        .w(super::form_width(window))
        .close_button(false)
        .content(move |content, window, cx: &mut App| {
            let (offered, picked, weak) = (offered.clone(), picked.clone(), weak.clone());
            let picker = crate::controls::menu_below(
                "start-task-workflow",
                onehand_ui::picker(
                    "start-task-workflow-trigger",
                    label.clone(),
                    picked.is_some(),
                    ControlSize::Tall,
                    cx,
                ),
                move |mut menu, _, _| {
                    for (id, name) in &offered {
                        let (weak, id) = (weak.clone(), id.clone());
                        let on = picked.as_deref() == Some(id.as_str());
                        menu = menu.item(
                            crate::controls::menu_item(name.clone())
                                .checked(on)
                                .on_click(move |_, _, cx| {
                                    let _ = weak.update(cx, |shell, cx| {
                                        shell.pick_start_workflow(id.clone(), cx)
                                    });
                                }),
                        );
                    }
                    if more > 0 {
                        menu = menu.label(SharedString::from(format!("{more} more not shown")));
                    }
                    menu
                },
            );
            let muted = gpui_component::ActiveTheme::theme(cx).muted_foreground;
            let body = div()
                .v_flex()
                .gap_4()
                .child(
                    div()
                        .text_size(crate::tokens::CHROME_TEXT)
                        .text_color(muted)
                        .child("A supervised task from the issue, holding it while it works."),
                )
                .child(field(
                    "Workflow",
                    crate::settings::about("What the task runs"),
                    picker,
                    cx,
                ))
                .when_some(about.clone().filter(|a| !a.is_empty()), |form, about| {
                    form.child(div().text_xs().text_color(muted).child(about))
                })
                .when_some(error.clone(), |form, why| {
                    form.child(div().text_xs().text_color(danger).child(why))
                });
            super::form(content, "start-task-form", title.clone(), body, window, cx)
        })
        .footer(
            footer_row()
                .child(div().flex_1())
                .child(
                    crate::controls::action("cancel-start-task")
                        .tall()
                        .quiet(cx)
                        .tall_label("Cancel")
                        .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                            shell.cancel_start_task(cx);
                        })),
                )
                .child(
                    crate::controls::action("commit-start-task")
                        .tall()
                        .primary()
                        .tall_label("Start")
                        .loading(starting)
                        .refuses(refusal)
                        .on_click(
                            cx.listener(|shell: &mut Shell, _: &ClickEvent, window, cx| {
                                shell.commit_start_task(window, cx);
                            }),
                        ),
                ),
        )
        // Esc clears the state putting this on screen, or the next frame
        // renders it straight back.
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_start_task(cx);
        }))
}
