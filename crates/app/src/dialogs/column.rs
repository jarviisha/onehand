//! The form that adds or changes one of a board's columns.

use super::field;
use crate::controls::Quiet as _;
use crate::controls::text_input;
use crate::shell::Shell;
use gpui::prelude::FluentBuilder as _;
use gpui::{App, ClickEvent, Context, ParentElement, Styled, Window, div};
use onehand_core::board::{MovesOn, Starts};
use onehand_ui::Dialog;
use onehand_ui::Layout as _;
use onehand_ui::{ControlSize, Tall as _, TallLabel as _};

/// One choice of a track: its words, whether it is the one picked, and what
/// picking it sets.
type Choice = (&'static str, bool, fn(&mut Shell, &mut Context<Shell>));

/// The column form. **No trigger**, for the other forms' reason: the shell
/// decides whether it exists.
pub(crate) fn column(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(draft) = shell.column_draft() else {
        return Dialog::new(cx);
    };
    let (name, limit) = (draft.name.clone(), draft.limit.clone());
    let (title, act) = match draft.editing {
        Some(_) => (format!("A column of {}", draft.label), "Save"),
        None => (format!("Add a column to {}", draft.label), "Add"),
    };
    let (person, starts, moves_on) = (draft.person, draft.starts, draft.moves_on);
    let error = draft.error.clone();
    let templates = crate::workflow::library(cx);
    let offered: Vec<(String, String)> = templates
        .iter()
        .filter_map(|entry| entry.template.as_ref().ok())
        .map(|t| (t.id.clone(), t.name.clone()))
        .collect();
    let picked = draft.workflow.clone();
    let picked_name = picked.as_ref().map(|id| {
        crate::workflow::find(templates, id)
            .map_or_else(|| format!("{id} (gone)"), |t| t.name.clone())
    });
    // A column that runs a workflow is offered twice the team: room for the
    // team at work and as many waiting to come back.
    let team = crate::projects::of(&draft.root, cx).and_then(|p| {
        crate::state::Shared::global(cx)
            .boards
            .board(&p.id)
            .map(|b| b.team)
    });
    let limit_about = match (person, team) {
        (false, Some(team)) => format!(
            "How many issues it holds at most; twice the team is {}. Empty for no limit: a waiting run keeps its team place",
            u32::from(team) * 2
        ),
        (true, _) | (false, None) => {
            "How many issues it holds at most; empty for no limit".to_string()
        }
    };
    let weak = cx.entity().downgrade();

    Dialog::new(cx)
        .size(onehand_ui::DialogSize::Form, window)
        .close_button(false)
        // What is wrong with the entry is said in the form, which stays.
        .on_ok(super::enter_presses(
            weak.clone(),
            true,
            vec![name.focus_handle(cx), limit.focus_handle(cx)],
            |shell, window, cx| shell.save_column(window, cx),
        ))
        .content(move |content, window, cx: &mut App| {
            let pick = |set: fn(&mut Shell, &mut Context<Shell>)| {
                let weak = weak.clone();
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    let _ = weak.update(cx, set);
                }
            };
            let track = |id: &'static str, choices: [Choice; 2], cx: &App| {
                onehand_ui::choice_track(
                    choices
                        .into_iter()
                        .enumerate()
                        .map(|(at, (label, on, set))| {
                            onehand_ui::segment((id, at), label, on, ControlSize::Tall, cx)
                                .on_click(pick(set))
                        }),
                    cx,
                )
            };
            let work = track(
                "column-work",
                [
                    ("A person", person, |s, cx| s.set_column_work(true, cx)),
                    ("A workflow", !person, |s, cx| s.set_column_work(false, cx)),
                ],
                cx,
            );
            let workflow = (!person).then(|| {
                let more = offered
                    .len()
                    .saturating_sub(crate::workflow::TEMPLATES_SHOWN);
                let (offered, picked, weak) = (offered.clone(), picked.clone(), weak.clone());
                let label = picked_name
                    .clone()
                    .unwrap_or_else(|| "Pick a workflow".into());
                field(
                    "Workflow",
                    crate::settings::about("What each issue entering the column runs"),
                    crate::controls::menu_below(
                        "column-workflow",
                        onehand_ui::picker(
                            "column-workflow-trigger",
                            label,
                            picked.is_some(),
                            ControlSize::Tall,
                            cx,
                        ),
                        move |mut menu, _, _| {
                            for (id, name) in offered.iter().take(crate::workflow::TEMPLATES_SHOWN)
                            {
                                let (weak, id) = (weak.clone(), id.clone());
                                let on = picked.as_deref() == Some(id.as_str());
                                menu = menu.item(
                                    crate::controls::menu_item(name.clone())
                                        .checked(on)
                                        .on_click(move |_, _, cx| {
                                            let _ = weak.update(cx, |shell, cx| {
                                                shell.set_column_workflow(id.clone(), cx)
                                            });
                                        }),
                                );
                            }
                            menu = menu.cut(&onehand_ui::Cut::more(more));
                            menu
                        },
                    ),
                    cx,
                )
            });
            let starts = (!person).then(|| {
                field(
                    "Starts",
                    crate::settings::about("When an issue's run begins in it"),
                    track(
                        "column-starts",
                        [
                            ("When it enters", starts == Starts::OnEntry, |s, cx| {
                                s.set_column_starts(Starts::OnEntry, cx)
                            }),
                            (
                                "When Start is pressed",
                                starts == Starts::OnPress,
                                |s, cx| s.set_column_starts(Starts::OnPress, cx),
                            ),
                        ],
                        cx,
                    ),
                    cx,
                )
            });
            let moves = field(
                "Moves on",
                crate::settings::about("How an issue ready to leave it goes to the next column"),
                track(
                    "column-moves",
                    [
                        ("By itself", moves_on == MovesOn::ByItself, |s, cx| {
                            s.set_column_moves_on(MovesOn::ByItself, cx)
                        }),
                        (
                            "A person moves it",
                            moves_on == MovesOn::ByPerson,
                            |s, cx| s.set_column_moves_on(MovesOn::ByPerson, cx),
                        ),
                    ],
                    cx,
                ),
                cx,
            );
            let body = div()
                .v_flex()
                .gap_4()
                .child(field(
                    "Name",
                    crate::settings::about("What its head says on the board"),
                    text_input(&name, cx).tall(),
                    cx,
                ))
                .child(field(
                    "Work",
                    crate::settings::about("Who works the issues in it"),
                    work,
                    cx,
                ))
                .children(workflow)
                .children(starts)
                .child(moves)
                .child(field(
                    "Limit",
                    Some(gpui::IntoElement::into_any_element(limit_about.clone())),
                    text_input(&limit, cx).tall(),
                    cx,
                ))
                .when_some(error.clone(), |form, why| {
                    form.child(onehand_ui::problem_line(why, cx))
                });
            content.form("column-form", title.clone(), body, window, cx)
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-column")
                    .tall()
                    .quiet(cx)
                    .tall_label("Cancel")
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_column(cx);
                    })),
            )
            .primary(
                crate::controls::action("save-column")
                    .tall()
                    .primary()
                    .tall_label(act)
                    .on_click(
                        cx.listener(|shell: &mut Shell, _: &ClickEvent, window, cx| {
                            shell.save_column(window, cx);
                        }),
                    ),
            ),
        )
        // Esc clears the state putting this on screen, or the next frame
        // renders it straight back.
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_column(cx);
        }))
}
