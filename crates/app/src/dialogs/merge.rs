//! The dialog *Merge…* on a pull request opens: what it is, what the forge
//! says of it, and the way it is merged.

use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::shell::Shell;
use gpui::{
    App, ClickEvent, Context, InteractiveElement as _, ParentElement, SharedString, Styled, Window,
    div,
};
use onehand_core::merge::Merging;
use onehand_ui::Dialog;
use onehand_ui::Layout as _;
use onehand_ui::{Tall as _, TallLabel as _};

/// The *Merge…* dialog. **No trigger**, for the other forms' reason: the shell
/// decides whether it exists.
pub(crate) fn merge(shell: &Shell, window: &Window, cx: &mut Context<Shell>) -> Dialog {
    let Some(form) = shell.merge_form() else {
        return Dialog::new(cx);
    };
    let (shown, way) = (form.shown().cloned(), form.way());
    let why = form.why().map(str::to_string);
    let (reading, merging) = (form.reading(), form.merging());
    let (readying, acting) = (form.readying(), form.acting());
    let draft = shown.as_ref().is_some_and(Merging::draft);
    let refusal = match (reading, draft) {
        (true, _) => Some("The pull request is being read"),
        // The button marks it ready.
        (false, true) => None,
        (false, false) => shown.as_ref().and_then(Merging::refuses),
    };
    // Nothing could be read, so the button reads again.
    let again = shown.is_none() && !reading;
    let keys = shell.merge_focus().clone();
    let weak = cx.entity().downgrade();

    Dialog::new(cx)
        .size(onehand_ui::DialogSize::Form, window)
        .close_button(false)
        // It has no field to press from, and Enter must not put it away.
        .on_ok(super::enter_presses(
            weak.clone(),
            false,
            Vec::new(),
            |_, _, _| {},
        ))
        .content(move |content, window, cx: &mut App| {
            let shown = shown.as_ref().filter(|_| !reading);
            let picks = |shown: &&Merging| shown.ways.len() > 1 && !shown.queue;
            let ways = shown.filter(picks).map(|shown| {
                let labels: Vec<SharedString> =
                    (shown.ways.iter()).map(|way| way.label().into()).collect();
                let at = shown.ways.iter().position(|of| Some(*of) == way);
                let (ways, weak) = (shown.ways.clone(), weak.clone());
                let switch = onehand_ui::switch(
                    "merge-way",
                    &labels,
                    at.unwrap_or(0),
                    onehand_ui::ControlSize::Tall,
                    move |at: &usize, _, cx: &mut App| {
                        let way = ways[*at];
                        let _ = weak.update(cx, |shell, cx| shell.pick_merge(way, cx));
                    },
                    cx,
                );
                onehand_ui::locked_switch(switch, acting)
            });
            let stuck = shown.filter(|shown| !shown.draft());
            let refuses = stuck.and_then(Merging::refuses).map(str::to_string);
            let problems = [why.clone(), refuses];
            let problems = problems.into_iter().flatten().filter(|_| !reading);
            let body = div()
                .track_focus(&keys)
                .v_flex()
                .gap_4()
                .w_full()
                .children(shown.map(|shown| facts(shown, cx)))
                .children(ways)
                .children(
                    reading.then(|| onehand_ui::waiting_line("Reading the pull request…", cx)),
                )
                .children(readying.then(|| onehand_ui::waiting_line("Marking it ready…", cx)))
                .children(merging.then(|| onehand_ui::waiting_line("Merging…", cx)))
                .children(problems.map(|why| onehand_ui::problem_line(why, cx)));
            content.form("merge-form", "Merge a pull request", body, window, cx)
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-merge")
                    .tall()
                    .quiet(cx)
                    .tall_label("Cancel")
                    .refuses(match (merging, readying) {
                        (true, _) => Some("The pull request is being merged"),
                        (false, true) => Some("The pull request is being marked ready"),
                        (false, false) => None,
                    })
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_merge(cx);
                    })),
            )
            .primary(
                crate::controls::action("commit-merge")
                    .tall()
                    .primary()
                    .debug_selector(|| "commit-merge".into())
                    .tall_label(match (again, draft) {
                        (true, _) => "Try again",
                        (false, true) => "Mark ready",
                        (false, false) => "Merge",
                    })
                    .loading(acting)
                    .refuses(refusal)
                    .on_click(
                        cx.listener(|shell: &mut Shell, _: &ClickEvent, window, cx| {
                            shell.press_merge(window, cx);
                        }),
                    ),
            ),
        )
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_merge(cx);
        }))
}

/// What it is, where it goes, and what the forge says of it.
fn facts(shown: &Merging, cx: &App) -> gpui::Div {
    let lacks = shown.lacks().filter(|_| shown.refuses().is_none());
    let lacks = lacks.map(|words| format!("{words}: the forge decides whether it takes it"));
    let draft = shown.refuses().filter(|_| shown.draft());
    let warning = draft.map(str::to_string).or(lacks);
    div()
        .debug_selector(|| "merge-facts".into())
        .v_flex()
        .gap_1()
        .w_full()
        .child(
            div()
                .text_size(crate::tokens::CHROME_TEXT)
                .child(shown.pull.title.clone()),
        )
        .child(onehand_ui::meta_line(
            format!("{} into {}", shown.from, shown.into),
            cx,
        ))
        .child(onehand_ui::meta_line(shown.said(), cx))
        .children(
            shown
                .only_way()
                .map(|words| onehand_ui::meta_line(words, cx)),
        )
        .children(warning.map(|words| {
            div()
                .debug_selector(|| "merge-warning".into())
                .text_xs()
                .text_color(onehand_ui::status_ink(cx).warning)
                .child(words)
        }))
}
