//! The dialog *Start task…* on an issue opens: which workflow its task runs.

use super::{field, footer_row};
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::shell::Shell;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Context, FocusHandle, InteractiveElement as _, IntoElement as _,
    ParentElement, SharedString, Styled, Window, div,
};
use onehand_ui::kit::StyledExt as _;
use onehand_ui::kit::button::ButtonVariants;
use onehand_ui::kit::dialog::Dialog;
use onehand_ui::{ControlSize, Tall as _, TallLabel as _};

/// The *Start task…* dialog. **No trigger**, for the other forms' reason:
/// the shell decides whether it exists.
pub(crate) fn start_task(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(draft) = shell.start_task_draft() else {
        return Dialog::new(cx);
    };
    let offers = crate::shell::start_task_offers(cx);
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
    // Nothing on offer blocks the dialog whole, said over its submit; with
    // something on offer, the picker's own caption asks for a pick.
    let blocked = offers
        .is_empty()
        .then_some("No workflow that works on a branch of its own is on offer");
    let refusal = match (blocked, &template) {
        (Some(why), _) => Some(why.to_string()),
        (None, None) => Some("Pick a workflow".to_string()),
        (None, Some(_)) => None,
    };
    let (starting, error) = (draft.starting, draft.error.clone());
    let issue = draft.title.clone();
    let (finishes, closes_itself) = (draft.finishes, draft.closes_itself);
    let (focus, seat) = (draft.focus.clone(), draft.seat.clone());
    let danger = crate::theme::status_ink(cx).danger;
    let weak = cx.entity().downgrade();

    Dialog::new(cx)
        .w(super::form_width(window))
        .close_button(false)
        // No field to type in: Enter presses nothing, and leaves the dialog
        // up rather than closing it as the library's own confirm would.
        .on_ok(super::enter_presses(
            weak.clone(),
            false,
            Vec::new(),
            |_, _, _| {},
        ))
        .content(move |content, window, cx: &mut App| {
            // Drawn now: the keyboard goes to the first control, once.
            if seat.replace(false) {
                let focus = focus.clone();
                window.defer(cx, move |window, cx| first_control(&focus, window, cx));
            }
            // Locked while nothing is on offer, which starts nothing, and while
            // the start is on its way, which already carries the tick.
            let locked = starting || blocked.is_some();
            let tick = finishes_tick(finishes, closes_itself, locked, &weak, cx);
            let (offered, picked, weak) = (offered.clone(), picked.clone(), weak.clone());
            let trigger = onehand_ui::picker(
                "start-task-workflow-trigger",
                label.clone(),
                picked.is_some(),
                ControlSize::Tall,
                cx,
            );
            // Nothing on offer: the picker refuses, saying what the note
            // under it says, rather than opening an empty menu.
            let picker = match blocked {
                Some(why) => trigger.refuses(Some(why)).into_any_element(),
                None => crate::controls::menu_below(
                    "start-task-workflow",
                    trigger,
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
                )
                .into_any_element(),
            };
            let muted = onehand_ui::kit::ActiveTheme::theme(cx).muted_foreground;
            let body = div()
                .track_focus(&focus)
                .v_flex()
                .gap_4()
                // The issue as its views name it, by its title, whole.
                .child(
                    div()
                        .v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_size(crate::tokens::CHROME_TEXT)
                                .child(issue.clone()),
                        )
                        .child(div().text_xs().text_color(muted).child(
                            "It starts a supervised task from the issue's brief; the task \
                             holds the issue while it works.",
                        )),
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
                .child(tick)
                .when_some(
                    error.clone().or(blocked.map(str::to_string)),
                    |form, why| form.child(div().text_xs().text_color(danger).child(why)),
                );
            super::form(content, "start-task-form", "Start a task", body, window, cx)
        })
        .footer(
            footer_row()
                .child(div().flex_1())
                .child(
                    crate::controls::action("cancel-start-task")
                        .tall()
                        .quiet(cx)
                        .tall_label("Cancel")
                        .refuses(starting.then(|| "The task is starting".to_string()))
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

/// *Mark done when the run succeeds*, `locked` while no start can be made
/// or one is on its way; under it, for an issue a forge closes, that the
/// run will not close it.
fn finishes_tick(
    on: bool,
    closes_itself: bool,
    locked: bool,
    weak: &gpui::WeakEntity<Shell>,
    cx: &App,
) -> gpui::Div {
    let weak = weak.clone();
    let muted = onehand_ui::kit::ActiveTheme::theme(cx).muted_foreground;
    div()
        .v_flex()
        .gap_1()
        .child(div().h_flex().child(onehand_ui::labelled_toggle(
            "start-task-finishes",
            on,
            "Mark done when the run succeeds",
            locked,
            move |on: &bool, _, cx: &mut App| {
                let on = *on;
                let _ = weak.update(cx, |shell, cx| shell.tick_start_finishes(on, cx));
            },
            cx,
        )))
        .when(closes_itself, |tick| {
            tick.child(div().text_xs().text_color(muted).child(
                "A forge closes this issue when its pull request merges; the run leaves it in \
                 review.",
            ))
        })
}

/// Move the keyboard from `body`, which holds it as the dialog opens, to the
/// first control inside it that Tab reaches. With none there (the picker
/// refusing), it stays on `body`, whose keys are still the dialog's.
fn first_control(body: &FocusHandle, window: &mut Window, cx: &mut App) {
    if !body.is_focused(window) {
        return;
    }
    window.focus_next(cx);
    let first = window.focused(cx);
    while !body.contains_focused(window, cx) || body.is_focused(window) {
        window.focus_next(cx);
        if window.focused(cx) == first {
            body.focus(window, cx);
            return;
        }
    }
}
