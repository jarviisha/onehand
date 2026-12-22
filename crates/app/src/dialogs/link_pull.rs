//! The dialog *Link pull request…* on an issue opens: which pull request its
//! work delivered, and whether its merge closes the issue.

use super::field;
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::text_input;
use crate::shell::Shell;
use gpui::prelude::FluentBuilder as _;
use gpui::{App, ClickEvent, Context, ParentElement, Styled, Window, div};
use onehand_ui::Dialog;
use onehand_ui::Layout as _;
use onehand_ui::Locked as _;
use onehand_ui::{ControlSize, Tall as _, TallLabel as _};

/// How many of the pull requests a lookup found the menu lists.
const FOUND_SHOWN: usize = 20;

/// The *Link pull request…* dialog. **No trigger**, for the other forms'
/// reason: the shell decides whether it exists.
pub(crate) fn link_pull(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(draft) = shell.link_pull_draft() else {
        return Dialog::new(cx);
    };
    let typed = draft.typed.clone();
    let (linking, error) = (draft.linking, draft.error.clone());
    let refusal = (typed.value(cx).trim().is_empty())
        .then(|| "Type a pull request's number or address".to_string());
    let (issue, closes, closes_itself) =
        (draft.on.title.clone(), draft.closes, draft.on.closes_itself);
    let more = draft.found.len().saturating_sub(FOUND_SHOWN);
    let found: Vec<(u64, String)> = (draft.found.iter())
        .take(FOUND_SHOWN)
        .map(|pull| (pull.number, format!("#{} {}", pull.number, pull.title)))
        .collect();
    let weak = cx.entity().downgrade();

    Dialog::new(cx)
        .size(onehand_ui::DialogSize::Form, window)
        .close_button(false)
        .on_ok(super::enter_presses(
            weak.clone(),
            refusal.is_none() && !linking,
            vec![typed.focus_handle(cx)],
            |shell, _, cx| shell.commit_link_pull(cx),
        ))
        .content(move |content, window, cx: &mut App| {
            let muted = onehand_ui::Paint::palette(cx).muted_foreground;
            let picker = (!found.is_empty()).then(|| {
                let (found, weak) = (found.clone(), weak.clone());
                let trigger = onehand_ui::picker(
                    "link-pull-found-trigger",
                    "Pull requests found",
                    false,
                    ControlSize::Tall,
                    cx,
                );
                crate::controls::menu_below("link-pull-found", trigger, move |mut menu, _, _| {
                    for (number, words) in found.clone() {
                        let weak = weak.clone();
                        let row = crate::controls::menu_item(words);
                        menu = menu.item(row.on_click(move |_, window, cx| {
                            let _ = weak
                                .update(cx, |shell, cx| shell.pick_link_pull(number, window, cx));
                        }));
                    }
                    menu.cut(&onehand_ui::Cut::more(more))
                })
            });
            let body = div()
                .v_flex()
                .gap_4()
                // The issue as its views name it, by its title, whole.
                .child(
                    div()
                        .text_size(crate::tokens::CHROME_TEXT)
                        .child(issue.clone()),
                )
                .child(field(
                    "Pull request",
                    crate::settings::about("Its number, or its address on the forge"),
                    div()
                        .h_flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(text_input(&typed, cx).tall().locked(linking)),
                        )
                        .children(picker),
                    cx,
                ))
                .child(match closes_itself {
                    true => div()
                        .text_xs()
                        .text_color(muted)
                        .child("Its forge closes this issue, not the merge"),
                    false => closes_tick(closes, linking, &weak, cx),
                })
                .when_some(error.clone(), |form, why| {
                    form.child(onehand_ui::problem_line(why, cx))
                });
            content.form("link-pull-form", "Link a pull request", body, window, cx)
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-link-pull")
                    .tall()
                    .quiet(cx)
                    .tall_label("Cancel")
                    .refuses(linking.then(|| "The pull request is being read".to_string()))
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_link_pull(cx);
                    })),
            )
            .primary(
                crate::controls::action("commit-link-pull")
                    .tall()
                    .primary()
                    .tall_label("Link")
                    .loading(linking)
                    .refuses(refusal)
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.commit_link_pull(cx);
                    })),
            ),
        )
        // Esc clears the state putting this on screen, or the next frame
        // renders it straight back.
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_link_pull(cx);
        }))
}

/// *Close issue when merged*, `locked` while the link is on its way, over
/// what it does to one merged already.
fn closes_tick(on: bool, locked: bool, weak: &gpui::WeakEntity<Shell>, cx: &App) -> gpui::Div {
    let weak = weak.clone();
    let muted = onehand_ui::Paint::palette(cx).muted_foreground;
    div()
        .v_flex()
        .gap_1()
        .child(div().h_flex().child(onehand_ui::labelled_toggle(
            "link-pull-closes",
            on,
            "Close issue when merged",
            locked,
            move |on: &bool, _, cx: &mut App| {
                let on = *on;
                let _ = weak.update(cx, |shell, cx| shell.tick_link_closes(on, cx));
            },
            cx,
        )))
        .child(div().text_xs().text_color(muted).child(match on {
            true => "One merged already closes the issue at once",
            false => "The issue stays open once it merges",
        }))
}
