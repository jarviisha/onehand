//! The sample values every view draws with, and the widths it draws at.

use gpui::{Rems, rems};

/// A name of the length most names are.
pub(crate) const SHORT: &str = "Notes";

/// Two hundred characters of words, which a line may break between.
pub(crate) fn words() -> String {
    "word ".repeat(40)
}

/// Two hundred characters with nowhere to break.
pub(crate) fn unbroken() -> String {
    "x".repeat(200)
}

/// The list of views down the window's start.
pub(crate) const VIEWS_W: Rems = rems(12.5);

/// The narrowest pane the app gives a row: the least the Files tree and the
/// Markdown list may be dragged to.
pub(crate) const NARROW: Rems = rems(8.75);

/// The widest the app's list panes may be dragged to.
pub(crate) const WIDE: Rems = rems(26.25);
