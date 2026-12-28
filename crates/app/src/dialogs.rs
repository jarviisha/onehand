//! The modal windows: the conversation rename, the worktree split, the branch
//! rename, the workflow launcher, the agent form, the form that adds a
//! project on a host and *Start task…* on an issue.
//!
//! The window's dialog layer (`onehand_ui`) owns overlays, focus traps and
//! Escape handling.

use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use crate::controls::text_area;
use crate::controls::text_input;
use crate::shell::Shell;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement as _, Styled, Window, div, relative,
};
use onehand_core::base::{Choices, StartFrom};
use onehand_ui::Dialog;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::{Tall as _, TallLabel as _};

mod agent;
mod branch;
mod build_host;
mod column;
mod host_builds;
mod host_project;
mod link_pull;
mod merge;
mod offload;
mod push;
mod route;
mod start_task;

pub use agent::agent_form;

pub use branch::{new_worktree, rename_branch};

pub use host_project::add_host_project;
pub(crate) use host_project::{
    BROWSE_CAP, add_refusal, browse_refusal, browse_rows, busy_body, clone_refusal, clone_target,
    host_choices, host_menu,
};

pub(crate) use build_host::build_host;
pub(crate) use column::column;
pub(crate) use host_builds::host_builds;
pub(crate) use link_pull::link_pull;
pub(crate) use merge::merge;
pub(crate) use offload::offload;
pub(crate) use push::push;
pub(crate) use route::route;
pub(crate) use start_task::start_task;

/// How tall a form's details field stands: a paragraph in view.
const DETAILS_H: gpui::Rems = gpui::rems(8.);
/// How tall a form's instructions field stands: a line or two, since they are
/// optional and added to every step.
const INSTRUCTIONS_H: gpui::Rems = gpui::rems(4.);
/// How tall the first prompt's preview grows before it scrolls, so the form's
/// fields stay in reach under it.
const PREVIEW_MAX_H: gpui::Rems = gpui::rems(12.);
/// One line of a preflight finding: the extra small text size (0.75rem) at
/// the reading leading, so its mark sits on the first line's centre.
const FINDING_LINE: gpui::Rems = gpui::rems(0.75 * crate::tokens::LEADING);

/// What Enter does in a dialog of the shell's: from one of its one-line
/// `fields`, what its primary button does, while that button `takes` a
/// press; nothing while it refuses or works, nor from anywhere else.
///
/// Enter in a one-line field is not the field's: it reaches the dialog's
/// own confirm, which closes the dialog, and closing one of these clears
/// what put it on screen. Left to the dialog, a name typed and confirmed
/// with Enter was thrown away. Only from a field, because the confirm comes
/// before a focused button's own key: Enter on *Cancel* must not offload a
/// project. The dialog is never closed from here: the press clears the
/// shell's state when it is done, and keeps it while its work runs or when
/// what was typed is refused, which is what says whether the dialog stays.
pub(crate) fn enter_presses(
    shell: gpui::WeakEntity<Shell>,
    takes: bool,
    fields: Vec<gpui::FocusHandle>,
    press: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static {
    move |_, window, cx| {
        if takes && fields.iter().any(|field| field.is_focused(window)) {
            let _ = shell.update(cx, |shell, cx| press(shell, window, cx));
        }
        false
    }
}

/// One field of a dialog's form: the UI crate's, as Settings' are.
use onehand_ui::field;

/// The conversation-rename window.
///
/// **No trigger.** Every other dialog here is opened by a control that can
/// carry one, so `Dialog::trigger` ties the two together and "at most one open"
/// is structural. This one is opened from a menu entry, which is gone by the
/// time the dialog would appear — a `Dialog` built without a trigger renders
/// already open, so the shell decides whether it exists at all.
///
/// Until this existed the rename was unreachable: core could name a
/// conversation and the archive could store the name, and nothing anywhere
/// called either, so a conversation was stuck with the summary guessed from its
/// first prompt for good.
pub fn rename_session(shell: &Shell, cx: &mut Context<Shell>) -> Dialog {
    let input = shell.rename_input().clone();
    let resettable = shell.rename_is_override(cx);
    let empty = input.value(cx).trim().is_empty();

    Dialog::new(cx)
        .close_button(false)
        .on_ok(enter_presses(
            cx.entity().downgrade(),
            !empty,
            vec![input.focus_handle(cx)],
            |shell, _, cx| shell.commit_rename(cx),
        ))
        .content(move |content, window, cx: &mut App| {
            let body = field("Title", None, text_input(&input, cx).short(), cx);
            content.form(
                "rename-session-form",
                "Rename conversation",
                body,
                window,
                cx,
            )
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-rename")
                    .short()
                    .quiet(cx)
                    .label("Cancel")
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_rename(cx);
                    })),
            )
            .primary(
                crate::controls::action("save-rename")
                    .short()
                    .primary()
                    .label("Rename")
                    .refuses(empty.then_some("Name it first"))
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.commit_rename(cx);
                    })),
            )
            // Offered only when there is an override to drop. On a
            // conversation that never had one this button would look like
            // it clears the title, and it does not: the title comes back,
            // derived from the first prompt.
            .when(resettable, |actions| {
                actions.third(
                    crate::controls::action("reset-title")
                        .short()
                        .secondary()
                        .label("Use the automatic title")
                        .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                            shell.reset_conversation_title(cx);
                        })),
                )
            }),
        )
        // Esc and the close button both mean the same thing here, and both have
        // to clear the state that is putting this on screen -- otherwise the
        // dialog dismisses itself and the next frame renders it straight back.
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_rename(cx);
        }))
}

/// The project-rename window, opened from a project's menu as the
/// conversation's is, and with no trigger for the same reason. The name is
/// the project's alone: its folder stays as it is.
pub fn rename_project(shell: &Shell, cx: &mut Context<Shell>) -> Dialog {
    let Some(input) = shell.project_rename_input().cloned() else {
        return Dialog::new(cx);
    };
    let empty = input.value(cx).trim().is_empty();
    Dialog::new(cx)
        .close_button(false)
        .on_ok(enter_presses(
            cx.entity().downgrade(),
            !empty,
            vec![input.focus_handle(cx)],
            |shell, _, cx| shell.commit_project_rename(cx),
        ))
        .content(move |content, window, cx: &mut App| {
            let body = field("Name", None, text_input(&input, cx).short(), cx);
            content.form("rename-project-form", "Rename project", body, window, cx)
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-project-rename")
                    .short()
                    .quiet(cx)
                    .label("Cancel")
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_project_rename(cx);
                    })),
            )
            .primary(
                crate::controls::action("save-project-rename")
                    .short()
                    .primary()
                    .label("Rename")
                    .refuses(empty.then_some("Name it first"))
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.commit_project_rename(cx);
                    })),
            ),
        )
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_project_rename(cx);
        }))
}

/// The workflow launcher: which template, what to do, and what to ask of
/// every step.
///
/// **No trigger**, for the rename's reason: it is opened from a menu entry or
/// a key, so the shell decides whether it exists.
///
/// Where the run works is the template's to say, and said under its name, so
/// nobody presses *Run* expecting a checkout and gets a new worktree.
pub fn run_workflow(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(launcher) = shell.workflow_launcher() else {
        return Dialog::new(cx);
    };
    let entries = crate::workflow::templates(cx);
    let picked = entries.get(launcher.template).cloned();
    let heading = format!("Run a workflow on {}", launcher.project);
    let (title, body, instructions) = (
        launcher.title.clone(),
        launcher.body.clone(),
        launcher.instructions.clone(),
    );
    let preview = launcher.preview;
    let launch = shell.launch();
    let error = launch.error().map(str::to_string);
    let kept = launch.kept().map(|kept| kept.way_on());
    let (fetching, cutting) = (launch.press().settling(), launch.press().making());
    let busy = fetching || cutting;
    let found = shell.launcher_preflight(cx).unwrap_or_default();
    let blocking = found.iter().filter(|f| f.blocks).count();
    let about = match picked.as_ref().map(|entry| &entry.template) {
        Some(Ok(template)) => format!(
            "{} {}",
            template.description.trim(),
            match template.place {
                onehand_core::workflow::Place::Checkout => "It works in this checkout",
                onehand_core::workflow::Place::Worktree => {
                    "It works on a new branch, in a worktree of its own"
                }
            }
        ),
        Some(Err(why)) => format!("This workflow cannot be read: {why}"),
        None => "No workflow is on offer yet".to_string(),
    };
    // Asked only of a workflow that cuts a branch.
    let base = (picked.as_ref())
        .and_then(|entry| entry.template.as_ref().ok())
        .filter(|template| template.place == onehand_core::workflow::Place::Worktree)
        .zip(shell.workflow_base(cx))
        .map(|(_, from)| BaseField {
            id: "workflow-base",
            size: onehand_ui::ControlSize::Tall,
            choices: (launcher.ground.as_ref())
                .map_or_else(Choices::unread, |ground| ground.bases.clone()),
            rule: crate::projects::start_from(&launcher.root, cx),
            from,
            fetching,
            refused: busy.then_some(STARTING),
        });
    let handle = cx.entity();
    let left_out = entries
        .len()
        .saturating_sub(crate::workflow::TEMPLATES_SHOWN);
    let names: Vec<(usize, String, bool)> = entries
        .iter()
        .take(crate::workflow::TEMPLATES_SHOWN)
        .enumerate()
        .map(|(at, entry)| (at, entry.name(), entry.file.is_none()))
        .collect();
    let current = launcher.template;
    let runnable = picked
        .as_ref()
        .and_then(|entry| entry.template.clone().ok());
    let picker_name = picked.map_or_else(|| "Pick a workflow".to_string(), |e| e.name());

    Dialog::new(cx)
        .size(onehand_ui::DialogSize::Form, window)
        .p_4()
        .close_button(false)
        .on_ok(enter_presses(
            cx.entity().downgrade(),
            !busy && blocked(blocking).is_none(),
            vec![title.focus_handle(cx)],
            |shell, window, cx| shell.commit_workflow(window, cx),
        ))
        .content(move |content, window, cx: &mut App| {
            // Read here, as it is typed, so the preview follows the brief.
            let shown = runnable.as_ref().map(|template| {
                let brief = crate::shell::brief(&title, &body, &instructions, cx);
                workflow_preview(
                    template,
                    &brief,
                    preview,
                    Shell::toggle_workflow_preview,
                    true,
                    &handle,
                    cx,
                )
            });
            let lines: Vec<_> = found
                .iter()
                .enumerate()
                .map(|(at, finding)| finding_line(at, finding, None, cx))
                .collect();
            let from_pick = handle.clone();
            let handle = handle.clone();
            let names = names.clone();
            let trigger = onehand_ui::picker(
                "workflow-template-trigger",
                picker_name.clone(),
                true,
                onehand_ui::ControlSize::Tall,
                cx,
            );
            // What is being started is the one that was picked.
            let picker = match busy {
                true => trigger.refuses(Some(STARTING)).into_any_element(),
                false => crate::controls::menu_below(
                    "workflow-template",
                    trigger,
                    move |mut menu, _, _| {
                        for (at, name, shipped) in &names {
                            let (at, handle) = (*at, handle.clone());
                            let label = match shipped {
                                true => format!("{name} (built in)"),
                                false => name.clone(),
                            };
                            menu = menu.item(
                                crate::controls::menu_item(label)
                                    .checked(at == current)
                                    .on_click(move |_, _, cx: &mut App| {
                                        handle.update(cx, |shell: &mut Shell, cx| {
                                            shell.pick_workflow_template(at, cx)
                                        });
                                    }),
                            );
                        }
                        menu = menu.cut(
                            &onehand_ui::Cut::more(left_out)
                                .of(onehand_ui::Noun::new("workflow", "workflows")),
                        );
                        menu
                    },
                )
                .into_any_element(),
            };
            let column = div()
                .v_flex()
                .gap_4()
                .w_full()
                // What it runs, what it is asked, and what stands
                // in the way: each a section of its own.
                .child(sections(
                    [
                        Some(
                            div()
                                .v_flex()
                                .gap_4()
                                .child(field(
                                    "Workflow",
                                    Some(about.clone().into_any_element()),
                                    div().h_flex().child(picker),
                                    cx,
                                ))
                                .children(base.as_ref().map(|base| {
                                    base.field(&from_pick, cx, |shell, from, cx| {
                                        shell.pick_workflow_base(from, cx)
                                    })
                                }))
                                .children(shown)
                                .into_any_element(),
                        ),
                        Some(
                            div()
                                .v_flex()
                                .gap_4()
                                .child(field("Title", None, text_input(&title, cx).tall(), cx))
                                .child(field(
                                    "Details",
                                    None,
                                    text_area(&body, cx).h(DETAILS_H),
                                    cx,
                                ))
                                .child(field(
                                    "Instructions",
                                    None,
                                    text_area(&instructions, cx).h(INSTRUCTIONS_H),
                                    cx,
                                ))
                                .into_any_element(),
                        ),
                        // What blocks it, above the footer's primary.
                        (!lines.is_empty() || error.is_some()).then(|| {
                            div()
                                .v_flex()
                                .gap_2()
                                .children(lines)
                                .when_some(error.clone(), |col, why| {
                                    col.child(onehand_ui::problem_line(why, cx))
                                })
                                .children(kept.clone().map(|label| {
                                    way_on(label, &from_pick, |shell, window, cx| {
                                        shell.commit_workflow_from_kept(window, cx)
                                    })
                                }))
                                .into_any_element()
                        }),
                    ]
                    .into_iter()
                    .flatten(),
                    cx,
                ))
                // How many of them block it, last, standing over
                // the footer's primary.
                .children(blocking_note(blocking, cx));
            content.form(
                "workflow-launcher-body",
                heading.clone(),
                column,
                window,
                cx,
            )
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-workflow")
                    .tall()
                    .quiet(cx)
                    .tall_label("Cancel")
                    // A fetch is called off; a worktree being made is not.
                    .refuses(cutting.then_some(STARTING))
                    .on_click(
                        cx.listener(|shell: &mut Shell, _: &ClickEvent, window, cx| {
                            shell.cancel_workflow(window, cx);
                        }),
                    ),
            )
            .primary({
                let run = crate::controls::action("run-workflow")
                    .tall()
                    .primary()
                    .tall_label("Run")
                    .loading(busy);
                let why = match busy {
                    true => Some(STARTING.to_string()),
                    false => blocked(blocking),
                };
                match why {
                    Some(why) => run.refuses(Some(why)),
                    None => run.on_click(cx.listener(
                        |shell: &mut Shell, _: &ClickEvent, window, cx| {
                            shell.commit_workflow(window, cx);
                        },
                    )),
                }
            }),
        )
        // Esc and the close button have to clear what is putting this on
        // screen, or it renders straight back.
        .on_close(cx.listener(|shell: &mut Shell, _, window, cx| {
            shell.cancel_workflow(window, cx);
        }))
}

/// What a form's *From* is set to, and what it offers.
struct BaseField {
    id: &'static str,
    /// The size of the form's fields.
    size: onehand_ui::ControlSize,
    choices: Choices,
    /// What the project says, which heads the menu.
    rule: StartFrom,
    from: StartFrom,
    fetching: bool,
    /// Why it takes no pick: a start is on its way, from what it was set to.
    refused: Option<&'static str>,
}

impl BaseField {
    fn field(
        &self,
        handle: &Entity<Shell>,
        cx: &App,
        then: impl Fn(&mut Shell, StartFrom, &mut Context<Shell>) + 'static,
    ) -> gpui::Div {
        let key = gpui::SharedString::from(format!("{}-{}-fetch", handle.entity_id(), self.id));
        let says = onehand_ui::wait::waiting(key, self.fetching, cx);
        let about = match (self.choices.fetched(&self.from), says) {
            (Some(name), true) => format!("Fetching {name}…"),
            (Some(_), false) => "Where its new branch starts, fetched first".to_string(),
            (None, _) => "Where its new branch starts".to_string(),
        };
        let handle = handle.clone();
        let picker = crate::base_picker::base_picker(
            self.id,
            crate::base_picker::Stands::InForm(self.size),
            &self.choices,
            &self.rule,
            &self.from,
            true,
            self.refused,
            cx,
            move |from, _, cx| handle.update(cx, |shell, cx| then(shell, from.clone(), cx)),
        );
        field(
            "From",
            Some(about.into_any_element()),
            div()
                .h_flex()
                .w_full()
                .debug_selector(|| "base-field".into())
                .child(picker),
            cx,
        )
    }
}

/// The one way on past what a form was refused, `label` its words.
fn way_on(
    label: String,
    handle: &Entity<Shell>,
    then: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> gpui::Div {
    let handle = handle.clone();
    div().h_flex().child(
        crate::controls::action("way-on")
            .short()
            .secondary()
            .label(label.clone())
            .tooltip(label)
            .flex_shrink_1()
            .min_w_0()
            .debug_selector(|| "way-on".into())
            .on_click(move |_, window, cx| handle.update(cx, |shell, cx| then(shell, window, cx))),
    )
}

/// A part of a dialog's body that scrolls by itself, `body` up to `max_h`
/// tall, with a bar of its own, so it still scrolls when the dialog body
/// around it overflows too.
///
/// The frame reaches back through the dialog's own padding and the body gives
/// that much back, so the thumb runs in the padding: `body` is as wide as it
/// was, and nothing of it lies under the thumb.
pub(crate) fn scrolled(id: &'static str, max_h: gpui::Rems, body: impl IntoElement) -> gpui::Div {
    use onehand_ui::Scrolls as _;
    let lane = crate::tokens::SCROLLBAR_W;
    div().mr(-lane).child(
        div()
            .id(id)
            .max_h(max_h)
            .pr(lane)
            .child(body)
            .scroll_y_with_bar(),
    )
}

/// A form's sections, a hairline between each two: what a run is, where it
/// works and what blocks it run together as one paragraph on space alone.
/// The line sits on a wrapper of the section's own, as a box's rows' does.
fn sections(groups: impl IntoIterator<Item = AnyElement>, cx: &App) -> gpui::Div {
    let rule = cx.palette().border;
    div()
        .v_flex()
        .gap_4()
        .w_full()
        .children(groups.into_iter().enumerate().map(|(i, group)| {
            div()
                .w_full()
                .when(i > 0, |section| {
                    section.border_t_1().border_color(rule).pt_4()
                })
                .child(group)
        }))
}

/// One thing the preflight found: in the danger ink when it blocks, muted
/// when it only says, with where it is changed.
pub(crate) fn finding_line(
    at: usize,
    finding: &onehand_core::preflight::Finding,
    ask: Option<&crate::agent_check::Ask>,
    cx: &App,
) -> impl IntoElement {
    let text = match finding
        .change
        .and_then(onehand_core::preflight::Change::said)
    {
        Some(change) => format!("{}{change}", finding.text),
        None => finding.text.clone(),
    };
    let (danger, muted) = (
        crate::theme::status_ink(cx).danger,
        cx.palette().muted_foreground,
    );
    let (mark, ink) = match finding.blocks {
        true => (Icon::TriangleAlert, danger),
        false => (Icon::Info, muted),
    };
    div()
        .h_flex()
        .gap_2()
        .items_center()
        .w_full()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_flex()
                .items_start()
                .gap_2()
                .text_xs()
                .line_height(relative(crate::tokens::LEADING))
                .text_color(ink)
                // The mark says whether it blocks the start or only tells,
                // centred on the first line's height when the text wraps.
                .child(onehand_ui::mark_slot(onehand_ui::glyph(mark).beside_meta()).h(FINDING_LINE))
                .child(div().flex_1().min_w_0().child(text)),
        )
        // What is not known only because the agent itself has not come up
        // can be learned now, at the cost of an agent start, and only on a
        // press.
        .children(
            ask.filter(|_| finding.checkable)
                .map(|ask| crate::agent_check::button(at, ask, cx)),
        )
}

/// Why *Run* is spent, said once, at the end of the form and so above the
/// footer: how many things above block the start. What each is, and where it
/// is changed, is in the form.
fn blocking_note(blocking: usize, cx: &App) -> Option<impl IntoElement + use<>> {
    let why = match blocking {
        0 => return None,
        1 => "One thing above blocks the start".to_string(),
        n => format!("{n} things above block the start"),
    };
    Some(onehand_ui::problem_line(why, cx))
}

/// *Run*'s refusal while something above blocks the start: what answers it,
/// leaving the count to the note over the footer rather than saying it twice.
fn blocked(blocking: usize) -> Option<String> {
    (blocking > 0).then(|| BLOCKED.to_string())
}

// Why a dialog's controls refuse while its work runs: what is being made cannot
// be called back, nor asked for a second time.
const STARTING: &str = "The run is starting";
const BLOCKED: &str = "Clear what blocks the start first";

/// How many steps the launcher's preview lists before saying how many more
/// there are.
const PREVIEW_STEPS: usize = 12;

/// What a run of `template` on `brief` starts with, behind a toggle that
/// calls `toggle`: where it works and its limits when `head` asks for them
/// (a form that shows them above leaves them out), a line per step, and the
/// first prompt exactly as the agent would receive it.
fn workflow_preview(
    template: &onehand_core::workflow::Template,
    brief: &onehand_core::workflow::Brief,
    open: bool,
    toggle: fn(&mut Shell, &mut Context<Shell>),
    head: bool,
    handle: &Entity<Shell>,
    cx: &App,
) -> AnyElement {
    let muted = cx.palette().muted_foreground;
    let toggle = {
        let handle = handle.clone();
        onehand_ui::fold_toggle("workflow-preview", "Preview", open).on_click(
            move |_, _, cx: &mut App| {
                handle.update(cx, toggle);
            },
        )
    };
    let column = div()
        .v_flex()
        .gap_1()
        .w_full()
        .child(div().h_flex().child(toggle));
    if !open {
        return column.into_any_element();
    }
    let head = head.then(|| {
        format!(
            "{} · {} · {} misses allowed · version {}",
            template.place.label(),
            match template.timeout_limit() {
                Some(_) => format!("times out after {}", template.timeout_said()),
                None => "no time limit".to_string(),
            },
            template.misses,
            template.version
        )
    });
    let left_out = template.steps.len().saturating_sub(PREVIEW_STEPS);
    let steps = template
        .steps
        .iter()
        .take(PREVIEW_STEPS)
        .enumerate()
        .map(|(at, step)| {
            div()
                .text_xs()
                .child(format!("{}. {}: {}", at + 1, step.label, step.summary()))
        });
    let prompt = onehand_core::workflow::first_prompt(template, brief)
        .unwrap_or_else(|| "No step prompts the agent".to_string());
    column
        .children(head.map(|head| div().text_xs().text_color(muted).child(head)))
        .children(steps)
        .children(onehand_ui::cut_line(
            &onehand_ui::Cut::more(left_out).of(onehand_ui::Noun::new("step", "steps")),
            cx,
        ))
        .child(div().text_xs().text_color(muted).child("The first prompt"))
        // The prompt as the agent receives it: machine text, in a well.
        .child(
            onehand_ui::well(cx)
                .id("workflow-preview-prompt")
                .max_h(PREVIEW_MAX_H)
                .overflow_y_scroll()
                .p_2()
                .child(prompt),
        )
        .into_any_element()
}

#[cfg(test)]
pub(crate) mod tests;
