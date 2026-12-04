//! The terminal's zoom. A panel's zoom is the UI crate's (`onehand_ui::zoom`);
//! this adds the terminal's half of it.
//!
//! The terminal is deliberately not zoomed this way: its glyph grid is sized
//! in pixels by `TerminalConfig::font_size`, and changing that is what
//! re-measures the cell and resizes the PTY (see [`crate::terminal`]).

use gpui::{Pixels, px};

pub(crate) use onehand_ui::zoom::Zoom;
#[cfg(test)]
pub(crate) use onehand_ui::zoom::{MAX, STEP};

/// The terminal's own zoom: a font size in pixels, because a glyph grid is
/// measured, not laid out. The base is `TerminalConfig`'s default.
pub const TERM_FONT: Pixels = px(14.);

pub fn term_font_size(zoom: Zoom) -> Pixels {
    TERM_FONT * zoom.factor()
}
