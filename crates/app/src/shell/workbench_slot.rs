//! The Workbench's place in the window: the right slot of the dock area's
//! centre, beside the conversation.
//!
//! In the centre rather than the right dock because the area draws the bottom
//! dock under the centre alone, so a terminal under a right dock stopped at
//! the Workbench's edge. Beside the conversation in one split, it spans both.
//!
//! A slot is put away by its panel answering `visible` with `false`, never by
//! taking it out of the tree: a hidden slot takes no room, and the tab group
//! around it, its focus and the split's sizes all survive until it comes back.
//! The same switch on the conversation's slot is how the Workbench takes the
//! whole centre, narrow or maximized, with the terminal left under it.
//!
//! The split grows its last drawn slot, which is the Workbench's whenever it
//! shows: its width is held by sizing the conversation's slot to whatever the
//! centre leaves.

use super::Shell;
use gpui::{Context, Focusable as _, Window};

/// Put the Workbench on screen or away.
///
/// The caret is given back to the conversation while the Workbench is still
/// drawn, when it was in there: a handle no frame draws answers no key.
pub(super) fn set_open(
    shell: &mut Shell,
    open: bool,
    window: &mut Window,
    cx: &mut Context<Shell>,
) {
    if !open
        && shell
            .workbench
            .focus_handle(cx)
            .contains_focused(window, cx)
    {
        shell.last_panel = super::FocusedPanel::Chat;
        shell
            .chat
            .update(cx, |pane, cx| pane.reclaim_focus(window, cx));
    }
    if shell.workbench.read(cx).shown() == open {
        return;
    }
    shell
        .workbench
        .update(cx, |panel, cx| panel.set_shown(open, cx));
    shell.dock.refresh(cx);
}

/// Show the conversation's slot or hide it, the Workbench then taking the
/// whole centre over the terminal.
pub(super) fn set_chat_shown(shell: &mut Shell, shown: bool, cx: &mut Context<Shell>) {
    if onehand_ui::DockPanel::panel_visible(shell.chat.read(cx), cx) == shown {
        return;
    }
    shell.chat.update(cx, |pane, cx| pane.set_shown(shown, cx));
    shell.dock.refresh(cx);
}

#[cfg(test)]
mod tests;
