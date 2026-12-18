//! The window's asset source: onehand's own icons, served under
//! `onehand/icons/`.

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// The window's asset source.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(super::embedded(path).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(super::all_paths()
            .into_iter()
            .filter(|candidate| candidate.starts_with(path))
            .collect())
    }
}
