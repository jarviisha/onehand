//! The dialog *Push…* on the branch chip opens: which commits go to `origin`,
//! what stays here, and what stands in the way.

use super::scrolled;
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::shell::Shell;
use gpui::{
    App, ClickEvent, Context, InteractiveElement as _, IntoElement as _, ParentElement,
    StatefulInteractiveElement as _, Styled, Window, div,
};
use onehand_core::push::{COMMITS_SHOWN, Plan};
use onehand_ui::Dialog;
use onehand_ui::Layout as _;
use onehand_ui::{Tall as _, TallLabel as _};

/// How tall the commits stand before they scroll.
const COMMITS_H: gpui::Rems = gpui::rems(12.);

/// The *Push…* dialog. **No trigger**, for the other forms' reason: the shell
/// decides whether it exists.
pub(crate) fn push(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(form) = shell.push_form() else {
        return Dialog::new(cx);
    };
    let (plan, why) = (form.plan().cloned(), form.why().map(str::to_string));
    let (reading, sending, stopping) = (form.reading(), form.sending(), form.stopping());
    let refusal = match reading {
        true => Some("What origin has is being read".to_string()),
        false => plan.as_ref().and_then(Plan::refuses),
    };
    // Nothing could be read, so the button reads again.
    let again = plan.is_none() && !reading;
    let keys = shell.push_focus().clone();

    Dialog::new(cx)
        .size(onehand_ui::DialogSize::Form, window)
        .close_button(false)
        // It has no field to press from, and Enter must not put it away.
        .on_ok(super::enter_presses(
            cx.entity().downgrade(),
            false,
            Vec::new(),
            |_, _, _| {},
        ))
        .content(move |content, window, cx: &mut App| {
            // What refuses for something to be done about it is said; that
            // nothing is left to send, its own line says.
            let behind = plan.as_ref().filter(|plan| plan.is_behind());
            let problem = why.clone().or_else(|| behind?.refuses());
            let body = div()
                .track_focus(&keys)
                .v_flex()
                .gap_4()
                .w_full()
                .children(
                    plan.as_ref()
                        .filter(|_| !reading)
                        .map(|plan| goes(plan, cx)),
                )
                .children(reading.then(|| onehand_ui::waiting_line("Reading what origin has…", cx)))
                .children(sending.then(|| {
                    let words = match stopping {
                        true => "Reading whether it reached origin…",
                        false => "Pushing to origin…",
                    };
                    onehand_ui::waiting_line(words, cx)
                }))
                .children(
                    problem
                        .filter(|_| !reading)
                        .map(|why| onehand_ui::problem_line(why, cx)),
                );
            content.form("push-form", "Push a branch", body, window, cx)
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-push")
                    .tall()
                    .quiet(cx)
                    .tall_label(match sending {
                        true => "Stop",
                        false => "Cancel",
                    })
                    .refuses(stopping.then_some("Reading whether it reached origin"))
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_push(cx);
                    })),
            )
            .primary(
                crate::controls::action("commit-push")
                    .tall()
                    .primary()
                    .tall_label(match again {
                        true => "Try again",
                        false => "Push",
                    })
                    .loading(sending)
                    .refuses(refusal)
                    .on_click(
                        cx.listener(|shell: &mut Shell, _: &ClickEvent, window, cx| {
                            shell.press_push(window, cx);
                        }),
                    ),
            ),
        )
        // Esc puts the form away, and never stops a push under way.
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            if shell.push_form().is_some_and(|form| !form.sending()) {
                shell.cancel_push(cx);
            }
        }))
}

/// Where it goes, what goes and what stays.
fn goes(plan: &Plan, cx: &App) -> gpui::Div {
    let muted = onehand_ui::Paint::palette(cx).muted_foreground;
    let mono = onehand_ui::Paint::palette(cx).mono_font_family.clone();
    let rows = plan.commits.iter().enumerate().map(|(at, commit)| {
        div()
            .id(("push-commit", at))
            .debug_selector(move || format!("push-commit-{at}"))
            .h_flex()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex_none()
                    .text_color(muted)
                    .font_family(mono.clone())
                    .child(commit.short.clone()),
            )
            .child(div().min_w_0().truncate().child(commit.subject.clone()))
            .tooltip(onehand_ui::wrapping_tip(commit.subject.clone()))
    });
    let cut = onehand_ui::Cut::more(plan.count - plan.count.min(COMMITS_SHOWN))
        .of(onehand_ui::Noun::new("commit", "commits"));
    let list = (!plan.commits.is_empty()).then(|| {
        let rows = div().v_flex().gap_1().text_xs().children(rows);
        let list = rows.children(onehand_ui::cut_line(&cut, cx));
        scrolled("push-commits", COMMITS_H, list).into_any_element()
    });
    div()
        .v_flex()
        .gap_4()
        .w_full()
        .child(
            div()
                .v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(crate::tokens::CHROME_TEXT)
                        .child(format!("{} to origin", plan.branch)),
                )
                .child(onehand_ui::meta_line(plan.address.clone(), cx))
                .children(plan.base.then(|| {
                    let words = format!("Goes straight to {}", plan.branch);
                    div()
                        .debug_selector(|| "push-base".into())
                        .text_xs()
                        .text_color(onehand_ui::status_ink(cx).warning)
                        .child(words)
                })),
        )
        .child(
            div()
                .v_flex()
                .gap_2()
                .child(
                    div()
                        .text_size(crate::tokens::CHROME_TEXT)
                        .child(plan.said()),
                )
                .children(list)
                .children(plan.stays().map(|words| onehand_ui::meta_line(words, cx))),
        )
}
