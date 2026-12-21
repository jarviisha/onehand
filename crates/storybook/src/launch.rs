//! Where the storybook opens: the view, the matrix's part, the palette, the
//! width, zoom and case the matrix narrows to (the zoom is also the one
//! every other page draws at), and whether outlines are drawn. Each is a `key=value` line in the file a run
//! leaves behind, so a rebuild opens where the last run was, and a
//! `key=value` argument, which `make storybook VIEW=matrix PART=named_row`
//! passes and which wins over the file.

use crate::frame::{Part, View};
use crate::matrix::{Band, Column, Focus, ZOOMS};
use onehand_ui::Mode;
use std::path::PathBuf;

/// What the storybook shows, as far as a run hands it to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) view: View,
    pub(crate) part: Part,
    pub(crate) focus: Focus,
    pub(crate) mode: Mode,
    /// Whether every box on the page is outlined, as gpui's debug builds
    /// can.
    pub(crate) outlines: bool,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            view: View::Rows,
            part: Part::NamedRow,
            focus: Focus::default(),
            mode: Mode::Light,
            outlines: false,
        }
    }
}

/// The file a run writes its place to: in the checkout's `target/`, so each
/// worktree keeps its own and git sees none.
pub(crate) fn file() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/storybook-place"
    ))
}

impl Place {
    /// `self` with each `key=value` in `pairs` laid over it. An empty value
    /// is skipped, as `make` passes one for each variable left unset; a key
    /// or value the storybook does not know is said on stderr and skipped.
    pub(crate) fn over<'a>(mut self, pairs: impl IntoIterator<Item = &'a str>) -> Self {
        for pair in pairs {
            let Some((key, value)) = pair.split_once('=') else {
                eprintln!("storybook: {pair:?} is not key=value");
                continue;
            };
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            if let Err(expected) = self.set(key.trim(), value) {
                eprintln!("storybook: {pair:?}: expected {expected}");
            }
        }
        self
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            "view" => self.view = pick(View::ALL, View::slug, value)?,
            "part" => self.part = pick(Part::ALL, |p| p.label().to_string(), value)?,
            "mode" => self.mode = pick([Mode::Light, Mode::Dark], mode_slug, value)?,
            "width" => self.focus.band = all_or(Band::ALL, |b| b.key().to_string(), value)?,
            "zoom" => self.focus.zoom = all_or(ZOOMS, |z| z.to_string(), value)?,
            "case" => self.focus.case = all_or(Column::ALL, Column::slug, value)?,
            "outlines" => self.outlines = pick([false, true], on_off, value)?,
            _ => return Err("a key among view, part, mode, width, zoom, case, outlines".into()),
        }
        Ok(())
    }

    /// The file's text for this place, which [`Place::over`] reads back.
    pub(crate) fn written(&self) -> String {
        let all = |slug: Option<String>| slug.unwrap_or_else(|| "all".into());
        format!(
            "view={}\npart={}\nmode={}\nwidth={}\nzoom={}\ncase={}\noutlines={}\n",
            self.view.slug(),
            self.part.label(),
            mode_slug(self.mode),
            all(self.focus.band.map(|b| b.key().to_string())),
            all(self.focus.zoom.map(|z| z.to_string())),
            all(self.focus.case.map(Column::slug)),
            on_off(self.outlines),
        )
    }
}

fn on_off(on: bool) -> String {
    match on {
        true => "on",
        false => "off",
    }
    .into()
}

fn mode_slug(mode: Mode) -> String {
    match mode {
        Mode::Light => "light",
        Mode::Dark => "dark",
    }
    .into()
}

/// The one of `all` whose slug is `value`, or the slugs it could have been.
fn pick<T: Copy, const N: usize>(
    all: [T; N],
    slug: impl Fn(T) -> String,
    value: &str,
) -> Result<T, String> {
    all.into_iter().find(|t| slug(*t) == value).ok_or_else(|| {
        let slugs: Vec<String> = all.into_iter().map(&slug).collect();
        format!("one of {}", slugs.join(", "))
    })
}

/// As [`pick`], with `all` for none in particular.
fn all_or<T: Copy, const N: usize>(
    all: [T; N],
    slug: impl Fn(T) -> String,
    value: &str,
) -> Result<Option<T>, String> {
    match value {
        "all" => Ok(None),
        _ => pick(all, slug, value)
            .map(Some)
            .map_err(|expected| format!("all or {expected}")),
    }
}

#[cfg(test)]
mod tests;
