//! The sample values every view draws with, and the widths it draws at.

use gpui::{Rems, rems};

gpui::actions!(
    storybook,
    [
        /// The one command the storybook binds, which does nothing: it is
        /// there for a part that shows a command's key.
        Sample,
        /// A command nothing binds.
        Unbound
    ]
);

/// The key [`Sample`] is bound to.
pub(crate) const SAMPLE_KEY: &str = "ctrl-shift-o";

/// The context [`Sample`] is bound in.
pub(crate) const SAMPLE_CONTEXT: &str = "Storybook";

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

/// The storybook's column of labels beside the samples they name: room for
/// a builder's name or a hard case's on a line or two.
pub(crate) const LABEL_W: Rems = rems(9.);

/// The overview's column of row builders' names, set small: room for the
/// longest, `named_row`, and no more, so the samples stand near their names.
pub(crate) const ROW_LABEL_W: Rems = rems(5.5);

/// The narrowest pane the app gives a row: the least the Files tree and the
/// Markdown list may be dragged to, where tree rows stand.
pub(crate) const NARROW: Rems = rems(8.75);

/// The narrowest column a nav row stands in: Settings' list of pages.
pub(crate) const NAV_NARROWEST: Rems = rems(13.5);

/// A board's column, the narrowest place a named row stands: `COLUMN_W` in
/// `crates/app/src/board_page/column.rs`.
pub(crate) const BOARD_COLUMN: Rems = rems(17.);

/// The widest the app's list panes may be dragged to.
pub(crate) const WIDE: Rems = rems(26.25);

/// The narrowest the agent pane gets beside a dock, where a page and its head
/// are drawn: the conversation's least in `crates/app/src/shell/presentation.rs`.
pub(crate) const PAGE_NARROWEST: Rems = rems(30.);

/// The narrowest useful Workbench, where the tab bar sits: the dock's least in
/// `crates/app/src/shell/presentation.rs`.
pub(crate) const DOCK_NARROWEST: Rems = rems(24.);

/// A Workbench dragged to about half a wide screen. The app sets no most for
/// the dock, so this is a roomy width of the storybook's own.
pub(crate) const DOCK_WIDE: Rems = rems(48.);

/// The widest a prompt's bubble stands in the transcript: `BUBBLE_MAX` in
/// `crates/app/src/chat/transcript/metrics.rs`.
pub(crate) const BUBBLE_W: Rems = rems(28.);
