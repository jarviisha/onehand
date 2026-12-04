//! The palette's helpers as the app names them. The palette, its values and
//! what is derived from them are the UI crate's, since a feature crate draws
//! with them too; every call site in the app already says
//! `crate::theme::status_ink` and its neighbours.

use gpui::App;

pub(crate) use onehand_ui::{
    composer_lift, dock_surface, hue_ink, inset, meta_ink, raised, status_ink,
};

/// The palette in both modes, set in the app's own fonts. Runs at boot,
/// before a mode is chosen, because choosing one applies the config the mode
/// names.
pub(crate) fn install(cx: &mut App) {
    onehand_ui::install(
        onehand_ui::fonts::UI_FAMILY,
        onehand_ui::fonts::MONO_FAMILY,
        cx,
    );
}
