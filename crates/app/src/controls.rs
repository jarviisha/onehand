//! The app's names for `onehand_ui`'s controls.
//!
//! ## The pointer is the only thing that says "this does something"
//!
//! The platform convention draws a button with the **arrow** cursor. This app
//! does not follow it: a session row, a completion candidate, a selector chip,
//! an ask choice and a fold strip all show a pointer, because that is the one
//! feedback a control gets *before* it is pressed.
//! Half the actions answering the pointer and half not is worse than either
//! rule applied whole — the cursor stops meaning anything, and the only way
//! left to find out whether something is clickable is to click it.
//!
//! So actions go through [`action`]. One place decides it, a guard keeps it
//! that way, and the pointer is given exactly once rather than at forty call
//! sites that each have to remember.

use gpui::{App, ElementId, IntoElement, SharedString};
use onehand_core::config::TranscriptView;

mod setting_row;
use onehand_ui::Action;
pub(crate) use setting_row::{Picked, SettingPick, level_row, plan_row, setting_row};

/// A button that answers the pointer, which is every button this app draws.
///
/// The rule and its reasoning live with the definition in
/// [`onehand_ui::action`], which is where a feature crate can reach
/// them too — a feature crate draws buttons and cannot reach into the binary hosting
/// it, and two copies of this is two places for the arrow cursor to come back.
/// This is the name the app's own call sites already use.
///
/// **Refuse through [`Refuses`] on anything that can be disabled.** A pointer
/// over a control that refuses is the same lie as a Send that stays lit over a
/// prompt it will discard: it promises a press will do something.
pub(crate) fn action(id: impl Into<ElementId>) -> Action {
    onehand_ui::action(id)
}

/// Menu rows that answer the pointer, and a menu that opens below its
/// trigger. The rules and their reasoning live with the definitions in
/// [`onehand_ui`], which is where a feature crate can reach them too
/// — a feature crate that draws a menu cannot reach into the binary hosting it, and a
/// second copy is a second place for the arrow cursor to come back.
pub(crate) use onehand_ui::{
    menu_below, menu_command, menu_item, menu_label, menu_row, menu_still,
};

/// A text field at a control's corner. The rule and its reasoning live with
/// the definition in [`onehand_ui`], where a feature crate's fields
/// reach it too.
pub(crate) use onehand_ui::text_input;

/// A search field and a field of several lines, on a field's corner and
/// surface. The rules and their reasoning live with the definitions in
/// [`onehand_ui`], where a feature crate's fields reach them too.
pub(crate) use onehand_ui::text_area;

/// A ghost button hovering on the selected step. The rule and its reasoning
/// live with the definition in [`onehand_ui`], where a feature crate's
/// buttons reach it too.
pub(crate) use onehand_ui::Quiet;

/// An icon-only button named in its tooltip and to a screen reader at once.
/// The rule and its reasoning live with the definition in [`onehand_ui`],
/// where a feature crate's buttons reach it too.
pub(crate) use onehand_ui::Named;

/// A control at a dialog's or a form's scale. The rule and its reasoning live
/// with the definition in [`onehand_ui`], where a feature crate's
/// controls reach it too.
pub(crate) use onehand_ui::Short;

/// Refusing, and looking like it: the cursor half and the behaviour half in
/// one call. The rule and its reasoning live with the definitions in
/// [`onehand_ui`], where a feature crate's buttons reach them too.
pub(crate) use onehand_ui::Refuses;

/// Tooltips put away when what they stood for may have gone, and a native
/// tooltip's builder that keeps it away over a press. The rules and their
/// reasoning live with the definitions in [`onehand_ui`], where a feature
/// crate's tooltips reach them too.
pub(crate) use onehand_ui::{put_tooltips_away, tooltip_guard};

/// The two views a conversation is read in, the one in force chosen: every
/// window's, so its header and Settings change one thing.
pub(crate) fn transcript_views(
    id: &'static str,
    size: onehand_ui::ControlSize,
    // Whether the key that switches them works where this stands.
    keyed: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let current = crate::state::Shared::global(cx).settings.transcript;
    onehand_ui::choice_track(
        TranscriptView::ALL
            .into_iter()
            .enumerate()
            .map(|(i, view)| {
                let segment = onehand_ui::segment((id, i), view.label(), view == current, size, cx);
                let about = SharedString::from(view.about());
                match keyed {
                    true => segment.tooltip_with_action(
                        about,
                        &crate::shell::SwitchTranscript,
                        Some("Shell"),
                    ),
                    false => segment.tooltip(about),
                }
                .on_click(move |_, window, cx| crate::saves::set_transcript(view, window, cx))
            }),
        cx,
    )
}
