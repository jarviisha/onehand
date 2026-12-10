//! The window's asset source: onehand's own icons, layered over the bundle of
//! the UI library (`gpui-kit-assets`), whose components still draw their own
//! chrome (a select's chevron, a dialog's close) from `icons/…`. onehand's set
//! is served under `onehand/icons/`, so the two namespaces cannot collide.

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// The window's asset source.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = super::embedded(path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit_assets::Assets.list(path)?;
        paths.extend(
            super::all_paths()
                .into_iter()
                .filter(|candidate| candidate.starts_with(path)),
        );
        Ok(paths)
    }
}
