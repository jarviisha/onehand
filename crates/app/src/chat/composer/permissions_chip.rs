//! The session's *Permissions* chip, in the strip under its composer: what this
//! session answers of its cards by itself, and the menu that changes it for
//! this session alone. Not on a host's session, whose host answers per folder.

use super::Composer;
use super::attachments::chip;
use crate::chat::session::ChatSession;
use gpui::{App, Context, Entity, IntoElement, ParentElement, SharedString, Styled};
use onehand_core::chat::Permissions;
use onehand_ui::Paint;

/// The chip for `session`, or none on a host's.
pub(super) fn permissions_chip(
    session: &Entity<ChatSession>,
    cx: &mut Context<Composer>,
) -> Option<gpui::AnyElement> {
    let read = session.read(cx);
    if read.on_host {
        return None;
    }
    let level = read.chat().permissions();
    let ink = match level {
        Permissions::Manual => cx.palette().muted_foreground,
        Permissions::AllowEdits | Permissions::Auto | Permissions::Bypass => {
            crate::theme::status_ink(cx).warning
        }
    };
    let tip = SharedString::from(format!("Permissions: {}. {}", level.label(), level.about()));
    let session = session.clone();
    Some(
        onehand_ui::menu_below(
            "session-permissions",
            chip("session-permissions-trigger", false, cx)
                .child(
                    onehand_ui::glyph(onehand_ui::Icon::Shield)
                        .beside_chrome()
                        .text_color(ink),
                )
                .child(super::card::chip_text(level.label()))
                .tooltip(tip),
            move |mut menu, _, _| {
                menu = menu.item(crate::controls::menu_label(
                    "Permissions, this session only",
                ));
                for choice in Permissions::ALL {
                    let session = session.clone();
                    menu = menu.item(
                        crate::controls::menu_item(format!(
                            "{} · {}",
                            choice.label(),
                            choice.about()
                        ))
                        .checked(choice == level)
                        .on_click(move |_, _, cx: &mut App| {
                            session.update(cx, |session, cx| {
                                session.drive(cx, |chat, _| ((), chat.set_permissions(choice)));
                            });
                        }),
                    );
                }
                menu
            },
        )
        // Above the chip, its right edge on the chip's, as every menu of the
        // strip at the bottom of the pane opens.
        .anchor(gpui::Anchor::BottomRight)
        .into_any_element(),
    )
}
