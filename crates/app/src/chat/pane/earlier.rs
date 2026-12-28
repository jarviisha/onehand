//! The way to the messages of a conversation that were not read back with it:
//! a row over the first of them.

use crate::chat::session::ChatSession;
use crate::controls::{Quiet as _, Short as _};
use gpui::{
    App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, div,
};
use onehand_core::chat::Earlier;
use onehand_ui::Layout as _;

/// What the row and the list of prompts both call it.
pub(super) const WORDS: &str = "Show earlier messages";

pub(super) fn row(session: &Entity<ChatSession>, earlier: Earlier, cx: &App) -> gpui::AnyElement {
    let session = session.clone();
    div()
        .h_flex()
        .justify_center()
        .w_full()
        .child(
            crate::controls::action("earlier-messages")
                .quiet(cx)
                .short()
                .debug_selector(|| "earlier-messages".into())
                .label(WORDS)
                .loading(earlier == Earlier::Reading)
                .on_click(move |_, _, cx| {
                    session.update(cx, |session, cx| session.read_earlier(cx));
                }),
        )
        .into_any_element()
}
