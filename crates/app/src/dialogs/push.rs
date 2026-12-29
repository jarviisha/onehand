//! The dialog *Push…* on the branch chip opens: which commits go to `origin`,
//! what stays here, what stands in the way, and the pull request it updates or
//! can open.

use super::{field, scrolled};
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::{text_area, text_input};
use crate::shell::Shell;
use gpui::{
    App, ClickEvent, Context, InteractiveElement as _, IntoElement as _, ParentElement,
    StatefulInteractiveElement as _, Styled, Window, div,
};
use onehand_core::push::request::Standing;
use onehand_core::push::{COMMITS_SHOWN, Plan};
use onehand_ui::Dialog;
use onehand_ui::Layout as _;
use onehand_ui::{Locked as _, Tall as _, TallLabel as _};

/// How tall the commits stand before they scroll.
const COMMITS_H: gpui::Rems = gpui::rems(12.);

/// The *Push…* dialog. **No trigger**, for the other forms' reason: the shell
/// decides whether it exists.
pub(crate) fn push(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(form) = shell.push_form() else {
        return Dialog::new(cx);
    };
    let (title, words) = shell.push_words();
    let (title, words) = (title.clone(), words.clone());
    let (plan, why) = (form.plan().cloned(), form.why().map(str::to_string));
    let (reading, sending, stopping) = (form.reading(), form.sending(), form.stopping());
    let refusal = match reading {
        true => Some("What origin has is being read".to_string()),
        false => form.refuses(&title.value(cx)),
    };
    let (opening, wanted) = (form.opening(), form.wanted());
    let busy = sending || opening;
    let standing = form.standing().cloned();
    // What the button does: with nothing left to send, the draft alone.
    let sends = plan.as_ref().is_none_or(|plan| plan.refuses().is_none());
    // Nothing could be read, so the button reads again.
    let again = plan.is_none() && !reading;
    let keys = shell.push_focus().clone();
    let weak = cx.entity().downgrade();

    Dialog::new(cx)
        .size(onehand_ui::DialogSize::Form, window)
        .close_button(false)
        .on_ok(super::enter_presses(
            weak.clone(),
            wanted && refusal.is_none() && !busy,
            vec![title.focus_handle(cx)],
            |shell, window, cx| shell.press_push(window, cx),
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
                .children(plan.as_ref().filter(|_| !reading).and_then(|plan| {
                    let draft = Draft {
                        into: plan.into.clone(),
                        wanted,
                        locked: busy,
                        sends: plan.count > 0,
                        title: title.clone(),
                        body: words.clone(),
                    };
                    pull_request(standing.as_ref(), draft, &weak, cx)
                }))
                .children(reading.then(|| onehand_ui::waiting_line("Reading what origin has…", cx)))
                .children(sending.then(|| {
                    let words = match stopping {
                        true => "Reading whether it reached origin…",
                        false => "Pushing to origin…",
                    };
                    onehand_ui::waiting_line(words, cx)
                }))
                .children(
                    opening.then(|| onehand_ui::waiting_line("Opening the pull request…", cx)),
                )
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
                    .refuses(match (stopping, opening) {
                        (true, _) => Some("Reading whether it reached origin"),
                        (false, true) => Some("The pull request is being opened"),
                        (false, false) => None,
                    })
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_push(cx);
                    })),
            )
            .primary(
                crate::controls::action("commit-push")
                    .tall()
                    .primary()
                    .tall_label(match (again, wanted, sends) {
                        (true, _, _) => "Try again",
                        (false, true, true) => "Push and open",
                        (false, true, false) => "Open pull request",
                        (false, false, _) => "Push",
                    })
                    .loading(busy)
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
            if shell
                .push_form()
                .is_some_and(|form| !form.sending() && !form.opening())
            {
                shell.cancel_push(cx);
            }
        }))
}

/// The draft a form can open.
struct Draft {
    into: Option<String>,
    wanted: bool,
    locked: bool,
    /// There are commits here the push would send.
    sends: bool,
    title: onehand_ui::TextBox,
    body: onehand_ui::TextArea,
}

/// The branch's pull request: the one the push updates, or the tick that opens
/// a draft with its fields. Nothing where none is the branch's to have.
fn pull_request(
    standing: Option<&Standing>,
    draft: Draft,
    weak: &gpui::WeakEntity<Shell>,
    cx: &mut App,
) -> Option<gpui::AnyElement> {
    let line = |words: String, cx: &App| Some(onehand_ui::meta_line(words, cx));
    match standing {
        None => Some(onehand_ui::waiting_line("Reading its pull request…", cx)),
        Some(Standing::NotOffered) => None,
        Some(Standing::Several(n)) => {
            line(format!("{n} pull requests are open from this branch"), cx)
        }
        Some(Standing::Elsewhere) => line(
            "Its pull requests are in another repository than origin: open one from there"
                .to_string(),
            cx,
        ),
        Some(Standing::Unread(why)) => {
            line(format!("Its pull request could not be read: {why}"), cx)
        }
        Some(Standing::Open { number, title, url }) => {
            let (url, merged) = (url.clone(), url.clone());
            let weak = weak.clone();
            let merge = crate::controls::action("push-merge")
                .tall()
                .secondary()
                .flex_none()
                .tall_label("Merge…")
                .debug_selector(|| "push-merge".into())
                // Merged now, the commits listed would be left behind.
                .refuses(match (draft.locked, draft.sends) {
                    (true, _) => Some("The branch is being pushed"),
                    (false, true) => Some("Push its commits first"),
                    (false, false) => None,
                })
                .on_click(move |_: &ClickEvent, window, cx: &mut App| {
                    let _ = weak.update(cx, |shell, cx| shell.merge_pushed(&merged, window, cx));
                });
            Some(
                div()
                    .h_flex()
                    .gap_2()
                    .min_w_0()
                    .child(
                        crate::controls::action("push-pull-request")
                            .link()
                            .min_w_0()
                            .flex_shrink_1()
                            .debug_selector(|| "push-updates".into())
                            .label(match draft.sends {
                                true => format!("Updates #{number}, {title}"),
                                false => format!("#{number}, {title}"),
                            })
                            .tooltip(format!("Open #{number} on the forge: {title}"))
                            .on_click(move |_: &ClickEvent, _, cx: &mut App| cx.open_url(&url)),
                    )
                    .child(merge)
                    .into_any_element(),
            )
        }
        Some(Standing::None { .. }) => {
            let label = match &draft.into {
                Some(into) => format!("Open a draft pull request into {into}"),
                None => "Open a draft pull request into the forge's default branch".to_string(),
            };
            let weak = weak.clone();
            let tick = onehand_ui::labelled_toggle(
                "push-wants-pull",
                draft.wanted,
                label,
                draft.locked,
                move |on: &bool, window, cx: &mut App| {
                    let on = *on;
                    let _ = weak.update(cx, |shell, cx| shell.want_pull_request(on, window, cx));
                },
                cx,
            );
            let fields = draft.wanted.then(|| {
                let title = text_input(&draft.title, cx).tall().locked(draft.locked);
                let body = text_area(&draft.body, cx).locked(draft.locked);
                div()
                    .v_flex()
                    .gap_4()
                    .debug_selector(|| "push-draft".into())
                    .child(field("Title", None, title, cx))
                    .child(field("Text", None, body, cx))
            });
            Some(
                div()
                    .v_flex()
                    .gap_4()
                    .child(div().h_flex().child(tick))
                    .children(fields)
                    .into_any_element(),
            )
        }
    }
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
