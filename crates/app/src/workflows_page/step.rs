use super::draft::{Kind, StepDraft, WorkflowDraft, split_problems, step_facts};
use super::{SHIPPED, WorkflowsPage, click};
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::text_area;
use crate::controls::text_input;
use crate::settings::{about, field};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement as _, Styled, Window, div,
};
use onehand_ui::Locked as _;
use onehand_ui::ShortIcon as _;
use onehand_ui::{Tall as _, TallLabel as _};

use crate::controls::Named as _;
use gpui_component::{ActiveTheme, Icon, IconName, Sizable as _, StyledExt};
use onehand_core::workflow::{GateKind, Place};

mod settings;

/// The least a step's id or label takes before the line wraps under the kind.
const NAME_MIN: gpui::Rems = gpui::rems(10.);
/// The Limit field is a few digits wide, so it does not take a name's share.
const LIMIT_W: gpui::Rems = gpui::rems(6.);

/// What a later step's menus need to know of an earlier one.
pub(super) struct Earlier {
    pub(super) id: String,
    pub(super) agent: bool,
    pub(super) keeps: bool,
}

/// The steps as a run, read down a rail: a numbered dot each, joined to the
/// next, then its name, its kind and what it does on failure, read without
/// opening it; the one open is marked, its fields in the column beside.
pub(super) fn steps_box(
    handle: &Entity<WorkflowsPage>,
    draft: &WorkflowDraft,
    cx: &App,
) -> AnyElement {
    let specs: Vec<_> = draft.steps.iter().map(|step| step.to_spec(cx)).collect();
    let problems = split_problems(&draft.problem_list(cx), draft.steps.len());
    let rows = draft.steps.iter().enumerate().map(|(i, step)| {
        let row = StepRow {
            i,
            last: i + 1 == draft.steps.len(),
            open: draft.open_step == Some(i),
            shipped: draft.shipped,
            facts: step_facts(i, &specs),
            problem: problems[i].clone(),
        };
        step_row(handle, &row, step, cx)
    });
    div().v_flex().w_full().children(rows).into_any_element()
}

/// What a step's row is drawn from besides the step itself.
struct StepRow {
    i: usize,
    last: bool,
    open: bool,
    shipped: bool,
    facts: Vec<String>,
    problem: Option<String>,
}

/// One step's line on the rail: its dot, its name, its kind and what it does
/// on failure; the one open beside marked.
fn step_row(
    handle: &Entity<WorkflowsPage>,
    row: &StepRow,
    step: &StepDraft,
    cx: &App,
) -> AnyElement {
    let (i, last, shipped, open) = (row.i, row.last, row.shipped, row.open);
    // Its number and one ⋯ holding what is done to the step itself: moved
    // up or down, refusing at the ends, or removed.
    let more = {
        let (up, down, remove) = (handle.clone(), handle.clone(), handle.clone());
        let danger = crate::theme::status_ink(cx).danger;
        crate::controls::menu_below(
            ("step-more", i),
            crate::controls::action(("step-more-trigger", i))
                .short_icon()
                .quiet_icon(false, cx)
                .icon(IconName::Ellipsis)
                .named("Move or remove this step"),
            move |menu, _, _| {
                let (up, down, remove) = (up.clone(), down.clone(), remove.clone());
                menu.item(
                    crate::controls::menu_item("Move up")
                        .disabled(i == 0)
                        .on_click(move |_, window: &mut Window, cx: &mut App| {
                            up.update(cx, |page, cx| {
                                page.edit_workflow_draft(window, cx, |d, _, _| d.move_step(i, true))
                            })
                        }),
                )
                .item(
                    crate::controls::menu_item("Move down")
                        .disabled(last)
                        .on_click(move |_, window: &mut Window, cx: &mut App| {
                            down.update(cx, |page, cx| {
                                page.edit_workflow_draft(window, cx, |d, _, _| {
                                    d.move_step(i, false)
                                })
                            })
                        }),
                )
                .separator()
                .item(
                    crate::controls::menu_row(move |_, _| div().text_color(danger).child("Remove"))
                        .on_click(move |_, window: &mut Window, cx: &mut App| {
                            remove.update(cx, |page, cx| {
                                page.edit_workflow_draft(window, cx, |d, _, _| {
                                    d.remove_step(i);
                                })
                            })
                        }),
                )
            },
        )
    };
    // On the open step's fill the quieter ink is taken under that fill's own.
    let muted = match open {
        true => onehand_ui::middle_ink(onehand_ui::chosen_ink(cx), cx.theme().muted_foreground),
        false => crate::theme::meta_ink(cx),
    };
    let danger = crate::theme::status_ink(cx).danger;
    let label = step.label.read(cx).value().trim().to_string();
    let name = match label.is_empty() {
        true => step.id.read(cx).value().trim().to_string(),
        false => label,
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "a step's head that opens it, made by hand, which no shared builder draws"
    )]
    let head = div()
        .id(("step-row", i))
        .h_flex()
        .items_center()
        .gap_3()
        .min_h(onehand_ui::STEP_LINE_H)
        .px_2()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        // The step open beside is marked as a picked row is.
        .map(|row| match open {
            true => row
                .bg(onehand_ui::chosen_fill(cx))
                .text_color(onehand_ui::chosen_ink(cx)),
            false => row.hover(|row| row.bg(cx.theme().list_hover)),
        })
        .on_click(click(handle, move |page, window, cx| {
            page.edit_open_step(window, cx, |d| d.toggle_step(i))
        }))
        .child(div().min_w_0().truncate().font_medium().child(name.clone()))
        .child(
            onehand_ui::badge(
                step.kind.label(),
                onehand_ui::Tint {
                    fill: cx.theme().secondary,
                    ink: cx.theme().secondary_foreground,
                },
            )
            .flex_none(),
        )
        .child(div().flex_1())
        .when(!row.facts.is_empty(), |head| {
            head.child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(muted)
                    .child(row.facts.join(" · ")),
            )
        })
        .children(row.problem.clone().map(|problem| {
            div()
                .min_w_0()
                .h_flex()
                .gap_1()
                .text_xs()
                .text_color(danger)
                .child(Icon::new(IconName::TriangleAlert).xsmall().flex_none())
                .child(div().truncate().child(problem))
        }))
        // A press on the ⋯ stays on it, or the row under it would open or
        // close the step on the same click.
        .when(!shipped, |head| {
            head.child(
                div()
                    .id(("step-more-hold", i))
                    .flex_none()
                    .on_mouse_up(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(more),
            )
        });
    let mark = match open {
        true => onehand_ui::StepMark::Picked(i + 1),
        false => onehand_ui::StepMark::Waiting(i + 1),
    };
    onehand_ui::step_line(
        i == 0,
        last,
        onehand_ui::step_dot(mark, cx),
        head.into_any_element(),
        cx,
    )
}

/// The column the open step's fields stand in, beside the steps: its head
/// names the step, steps to the one before or after, and closes it; then
/// the step's kind, id and label, and its kind's own fields. While no step
/// is open it says what to pick.
pub(super) fn step_panel(
    handle: &Entity<WorkflowsPage>,
    draft: &WorkflowDraft,
    place: Place,
    cwd: Option<&std::path::Path>,
    cx: &App,
) -> AnyElement {
    let Some(i) = draft.open_step.filter(|i| *i < draft.steps.len()) else {
        return onehand_ui::hint("Pick a step to change it", cx);
    };
    let step = &draft.steps[i];
    let shipped = draft.shipped;
    let last = i + 1 == draft.steps.len();
    // Every earlier agent step by id, for what a command goes back to and an
    // approval approves.
    let earlier: Vec<Earlier> = draft.steps[..i]
        .iter()
        .map(|step| Earlier {
            id: step.id.read(cx).value().trim().to_string(),
            agent: step.kind == Kind::Agent,
            keeps: step.keep_answer,
        })
        .collect();
    let earlier = &earlier[..];
    let label = step.label.read(cx).value().trim().to_string();
    let name = match label.is_empty() {
        true => step.id.read(cx).value().trim().to_string(),
        false => label,
    };
    let kind_trigger = onehand_ui::picker(
        ("step-kind-trigger", i),
        step.kind.label(),
        true,
        onehand_ui::ControlSize::Tall,
        cx,
    );
    // A built-in workflow's refuses, as its fields are disabled.
    let kind_menu = if shipped {
        kind_trigger.refuses(Some(SHIPPED)).into_any_element()
    } else {
        let handle = handle.clone();
        crate::controls::menu_below(("step-kind", i), kind_trigger, move |mut menu, _, _| {
            for kind in Kind::ALL {
                let handle = handle.clone();
                menu = menu.item(crate::controls::menu_item(kind.label()).on_click(
                    move |_, window: &mut Window, cx: &mut App| {
                        handle.update(cx, |page, cx| {
                            page.edit_workflow_draft(window, cx, |d, _, _| d.steps[i].kind = kind)
                        });
                    },
                ));
            }
            menu
        })
        .into_any_element()
    };
    // Each sets which step is open: the one before, the one after, or none.
    // A step past either end refuses, saying there is none.
    let go = |id: &'static str,
              icon: IconName,
              tip: &'static str,
              key: &'static dyn gpui::Action,
              to: Option<usize>,
              refused: Option<&'static str>| {
        let handle = handle.clone();
        crate::controls::action((id, i))
            .short_icon()
            .quiet_icon(false, cx)
            .icon(Icon::new(icon))
            .named_with_action(tip, key, Some("WorkflowsPage"))
            .refuses(refused.map(str::to_string))
            .on_click(move |_, window: &mut Window, cx: &mut App| {
                handle.update(cx, |page, cx| {
                    page.edit_open_step(window, cx, |d| d.open_step = to)
                })
            })
    };
    let head = div()
        .h_flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_semibold()
                .child(format!("Step {} · {name}", i + 1)),
        )
        .child(
            onehand_ui::badge(
                step.kind.label(),
                onehand_ui::Tint {
                    fill: cx.theme().secondary,
                    ink: cx.theme().secondary_foreground,
                },
            )
            .flex_none(),
        )
        .child(div().flex_1())
        .child(go(
            "step-panel-up",
            IconName::ChevronUp,
            "The step before",
            &super::WorkflowStepUp,
            i.checked_sub(1),
            (i == 0).then_some("This is the first step"),
        ))
        .child(go(
            "step-panel-down",
            IconName::ChevronDown,
            "The step after",
            &super::WorkflowStepDown,
            (!last).then_some(i + 1),
            last.then_some("This is the last step"),
        ))
        .child(go(
            "step-panel-close",
            IconName::Close,
            "Close the step",
            &super::CloseWorkflowForm,
            None,
            None,
        ));
    // The kind picker is the first field: it decides every field after it.
    let names = div()
        .h_flex()
        .flex_wrap()
        .gap_4()
        .child(
            div()
                .flex_none()
                .child(field("Kind", None, div().h_flex().child(kind_menu), cx)),
        )
        .child(div().flex_1().min_w(NAME_MIN).child(field(
            "Id",
            None,
            text_input(&step.id, cx).tall().disabled(shipped),
            cx,
        )))
        .child(div().flex_1().min_w(NAME_MIN).child(field(
            "Label",
            None,
            text_input(&step.label, cx).tall().disabled(shipped),
            cx,
        )))
        .child(div().flex_none().w(LIMIT_W).child(field(
            "Limit",
            None,
            text_input(&step.limit, cx).tall().disabled(shipped),
            cx,
        )));

    let body = match step.kind {
        kind @ (Kind::Agent | Kind::Review) => {
            // A prompt too long for the field is written in a dialog the
            // size of a page, at the field's end where the eye leaves it.
            let open_larger = {
                let (page, prompt, name) = (handle.clone(), step.prompt.clone(), name.clone());
                crate::controls::action(("step-prompt-larger", i))
                    .tall()
                    .quiet(cx)
                    .icon(Icon::new(IconName::Maximize))
                    .tall_label(if shipped {
                        "Read larger…"
                    } else {
                        "Write larger…"
                    })
                    .on_click(move |_, window: &mut Window, cx: &mut App| {
                        super::prompt_dialog::open(
                            page.clone(),
                            name.clone(),
                            prompt.clone(),
                            shipped,
                            window,
                            cx,
                        )
                    })
            };
            #[expect(
                clippy::disallowed_methods,
                reason = "a switch's label that flips it, made by hand, which no shared builder draws"
            )]
            let gates = GateKind::ALL
                .iter()
                .filter(|gate| gate.fits(place) || step.gates.contains(gate))
                .map(|gate| {
                    let gate = *gate;
                    let on = step.gates.contains(&gate);
                    let handle = handle.clone();
                    div()
                        .flex_none()
                        .when(!shipped, |d| d.cursor_pointer())
                        .child(
                            onehand_ui::toggle(
                                SharedString::from(format!("gate-{i}-{gate:?}")),
                                on,
                            )
                            .label(gate.label())
                            .locked(shipped)
                            .on_click(
                                move |_: &bool, window: &mut Window, cx: &mut App| {
                                    handle.update(cx, |page, cx| {
                                        page.edit_workflow_draft(window, cx, |d, _, _| {
                                            let gates = &mut d.steps[i].gates;
                                            match gates.iter().position(|g| *g == gate) {
                                                Some(at) => {
                                                    gates.remove(at);
                                                }
                                                None => gates.push(gate),
                                            }
                                        })
                                    });
                                },
                            ),
                        )
                })
                .collect::<Vec<_>>();
            #[expect(
                clippy::disallowed_methods,
                reason = "a switch's label that flips it, made by hand, which no shared builder draws"
            )]
            let keep = {
                let handle = handle.clone();
                div()
                    .flex_none()
                    .when(!shipped, |d| d.cursor_pointer())
                    .child(
                        onehand_ui::toggle(("keep-answer", i), step.keep_answer)
                            .label("Keep its answer")
                            .locked(shipped)
                            .on_click(move |_: &bool, window: &mut Window, cx: &mut App| {
                                handle.update(cx, |page, cx| {
                                    page.edit_workflow_draft(window, cx, |d, _, _| {
                                        d.steps[i].keep_answer = !d.steps[i].keep_answer
                                    })
                                });
                            }),
                    )
            };
            let review = kind == Kind::Review;
            div()
                .v_flex()
                .gap_4()
                .when(review, |col| {
                    col.child(field(
                        "Reviews",
                        None,
                        div().h_flex().child(step_picker(
                            handle,
                            i,
                            "step-of",
                            step.target.clone(),
                            "Pick a step",
                            None,
                            agent_ids(earlier),
                            shipped,
                            move |d, id| d.steps[i].target = id,
                            cx,
                        )),
                        cx,
                    ))
                    .child(field(
                        "Sends back to",
                        None,
                        div().h_flex().child(step_picker(
                            handle,
                            i,
                            "step-reject",
                            step.reject.clone(),
                            "The step it reviews",
                            Some("The step it reviews"),
                            agent_ids(earlier),
                            shipped,
                            move |d, id| d.steps[i].reject = id,
                            cx,
                        )),
                        cx,
                    ))
                })
                .child(field(
                    "Prompt",
                    None,
                    div()
                        .v_flex()
                        .gap_2()
                        .child(
                            text_area(&step.prompt, cx)
                                .disabled(shipped)
                                .when(shipped, |area| area.bg(onehand_ui::disabled_field_fill(cx))),
                        )
                        .child(div().h_flex().justify_end().child(open_larger)),
                    cx,
                ))
                .when(!review, |col| {
                    col.child(field(
                        "Gates",
                        about("Checked when its turn ends"),
                        div().h_flex().flex_wrap().gap_3().children(gates),
                        cx,
                    ))
                    .child(div().h_flex().child(keep))
                })
                .child(settings::agent_field(handle, i, step, shipped, cx))
                .child(settings::agent_settings(handle, i, step, shipped, cwd, cx))
                .into_any_element()
        }
        Kind::Push => div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("onehand pushes the commit the check passed on, as the run's branch")
            .into_any_element(),
        Kind::PullRequest => div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(
                "onehand opens a draft pull request from the run's branch, or takes the open one",
            )
            .into_any_element(),
        kind @ (Kind::Command | Kind::Approval | Kind::StatusChecks) => {
            let needs_keep = kind == Kind::Approval;
            let title = match needs_keep {
                true => "Approves the answer of",
                false => "On failure, back to",
            };
            let choices: Vec<String> = earlier
                .iter()
                .filter(|step| step.agent && (!needs_keep || step.keeps))
                .map(|step| step.id.clone())
                .collect();
            let target = step_picker(
                handle,
                i,
                "step-target",
                step.target.clone(),
                "Pick a step",
                None,
                choices,
                shipped,
                move |d, id| d.steps[i].target = id,
                cx,
            );
            div()
                .v_flex()
                .gap_4()
                .when(kind == Kind::Command, |col| {
                    col.child(field(
                        "Command",
                        about("Run by onehand in the work, through sh"),
                        text_input(&step.command, cx).tall().disabled(shipped),
                        cx,
                    ))
                    .child(field(
                        "Timeout",
                        // The default is the field's placeholder, from core.
                        about("Such as 30m or 2h, or none; the default when empty"),
                        text_input(&step.timeout, cx).tall().disabled(shipped),
                        cx,
                    ))
                })
                .when(kind == Kind::StatusChecks, |col| {
                    col.child(field(
                        "Wait at most",
                        about("Such as 45m or 2h; passing all, the pull request leaves draft"),
                        text_input(&step.wait, cx).tall().disabled(shipped),
                        cx,
                    ))
                })
                .child(field(title, None, div().h_flex().child(target), cx))
                .into_any_element()
        }
    };

    div()
        .v_flex()
        .gap_4()
        .child(head)
        .child(names)
        .child(body)
        .into_any_element()
}

/// The ids of the earlier agent steps, which a review reviews or sends back to.
fn agent_ids(earlier: &[Earlier]) -> Vec<String> {
    earlier
        .iter()
        .filter(|step| step.agent)
        .map(|step| step.id.clone())
        .collect()
}

/// A picker of one of `choices` (earlier steps, by id), shut with `current`
/// or `placeholder`; `first`, when given, is an entry before them that picks
/// the empty id. `set` writes the pick into the draft.
#[allow(clippy::too_many_arguments)]
fn step_picker(
    handle: &Entity<WorkflowsPage>,
    i: usize,
    id: &'static str,
    current: String,
    placeholder: &'static str,
    first: Option<&'static str>,
    choices: Vec<String>,
    shipped: bool,
    set: impl Fn(&mut WorkflowDraft, String) + Clone + 'static,
    cx: &App,
) -> AnyElement {
    let trigger = onehand_ui::picker(
        (SharedString::from(format!("{id}-trigger")), i),
        if current.is_empty() {
            placeholder.to_string()
        } else {
            current.clone()
        },
        !current.is_empty(),
        onehand_ui::ControlSize::Tall,
        cx,
    );
    if shipped {
        return trigger.refuses(Some(SHIPPED)).into_any_element();
    }
    let handle = handle.clone();
    crate::controls::menu_below((id, i), trigger, move |mut menu, _, _| {
        let entries = first
            .map(|label| (label.to_string(), String::new()))
            .into_iter()
            .chain(choices.iter().map(|id| (id.clone(), id.clone())));
        for (label, pick) in entries {
            let (handle, set) = (handle.clone(), set.clone());
            menu = menu.item(
                crate::controls::menu_item(label)
                    .checked(pick == current)
                    .on_click(move |_, window: &mut Window, cx: &mut App| {
                        let (pick, set) = (pick.clone(), set.clone());
                        handle.update(cx, |page, cx| {
                            page.edit_workflow_draft(window, cx, move |d, _, _| set(d, pick))
                        });
                    }),
            );
        }
        if choices.is_empty() {
            menu = menu.item(crate::controls::menu_label("No earlier step fits"));
        }
        menu
    })
    .into_any_element()
}
