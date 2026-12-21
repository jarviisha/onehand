//! The session's *Permissions* and *Plan* chips, in the strip under its
//! composer. *Permissions* says what this session's agent may do without
//! asking and opens the composer's list of levels, the one `/permissions`
//! opens; not on a host's session, whose host answers per folder. *Plan*
//! says whether the agent plans before it changes anything, a press
//! flipping it; only on an agent that has a plan switch.

use super::attachments::chip;
use super::{Composer, Overlay};
use crate::chat::session::ChatSession;
use gpui::prelude::FluentBuilder as _;
use gpui::{Context, Entity, InteractiveElement as _, ParentElement, SharedString, Styled};
use onehand_core::chat::Permissions;
use onehand_ui::{Action, Paint};

/// The level's chip for `session`, `open` while its list is, or none on a
/// host's.
pub(super) fn permissions_chip(
    session: &Entity<ChatSession>,
    open: bool,
    cx: &mut Context<Composer>,
) -> Option<Action> {
    if !super::presentation::permissions_offered(session, cx) {
        return None;
    }
    let chat = session.read(cx).chat();
    let level = chat.permissions();
    let said = chat
        .level_note()
        .unwrap_or_else(|| chat.level_means(level).to_string());
    let shown = chat.level_said();
    // The ink is of what the agent may do now, not of the level asked for.
    let ink = match chat.looser().unwrap_or(level) {
        Permissions::Manual => cx.palette().muted_foreground,
        Permissions::AllowEdits | Permissions::Auto | Permissions::Bypass => {
            crate::theme::status_ink(cx).warning
        }
    };
    let tip = SharedString::from(format!("Permissions: {shown}. {said}"));
    let session = session.clone();
    Some(
        chip("session-permissions", open, cx)
            .max_w(super::rows::OPTION_MAX_W)
            .flex_shrink_1()
            .min_w_0()
            .accessibility_label(format!("Permissions: {shown}"))
            .debug_selector(|| "session-permissions".into())
            .child(
                onehand_ui::glyph(onehand_ui::Icon::Shield)
                    .beside_chrome()
                    .text_color(ink),
            )
            .child(super::card::chip_text(shown))
            .dropdown_caret(true)
            // The level has a key that steps through it, which its tooltip
            // says.
            .when(!open, |chip| {
                chip.tooltip_with_action(tip, &crate::shell::CyclePermissions, None)
            })
            .on_click(cx.listener(move |composer: &mut Composer, _, window, cx| {
                composer.toggle_picker(Overlay::Permissions, &session, window, cx);
            })),
    )
}

/// The plan switch for `session`: *Plan*, a check before it and the full ink
/// while on, the muted ink while off. None where the agent has no plan
/// switch.
pub(super) fn plan_chip(
    session: &Entity<ChatSession>,
    cx: &mut Context<Composer>,
) -> Option<Action> {
    let chat = session.read(cx).chat();
    if !chat.has_plan() {
        return None;
    }
    let on = chat.plan();
    let ink = match on {
        true => cx.palette().foreground,
        false => cx.palette().muted_foreground,
    };
    let tip = match on {
        true => "Plan is on: the agent plans before it changes anything. Press to turn it off",
        false => "Plan is off. Press to have the agent plan before it changes anything",
    };
    let session = session.clone();
    Some(
        // Its one short word never shrinks: the level beside it gives way.
        chip("session-plan", false, cx)
            .accessibility_label(match on {
                true => "Plan: on",
                false => "Plan: off",
            })
            .when(on, |chip| {
                chip.child(
                    onehand_ui::glyph(onehand_ui::Icon::Check)
                        .beside_chrome()
                        .text_color(ink),
                )
            })
            .child(super::card::chip_text("Plan").text_color(ink))
            .tooltip(tip)
            .on_click(cx.listener(move |_: &mut Composer, _, _, cx| {
                session.update(cx, |session, cx| {
                    session.drive(cx, |chat, _| ((), chat.set_plan(!on)))
                });
                cx.notify();
            })),
    )
}
