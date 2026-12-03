//! How the width beside the rail is shared between the conversation and the
//! Workbench.
//!
//! The conversation never drops under [`CHAT_MIN`] beside a dock. When the
//! window cannot hold it beside the narrowest useful Workbench, the Workbench
//! takes the whole area under a way back, rather than leaving a thin strip of
//! chat that nobody can read. Under it, the terminal is never drawn so tall
//! that the conversation above it drops under a readable height.

use super::{FocusedPanel, Shell, workbench_slot};
use crate::tokens::BAR_H;
use gpui::{Context, Focusable as _, Rems, Window, px, rems};
use onehand_ui::kit::dock::DockPlacement;

/// The conversation's minimum beside a dock, before its zoom.
const CHAT_MIN: Rems = rems(30.);
/// The narrowest useful Workbench.
const DOCK_MIN: Rems = rems(24.);
/// How much more room a split needs to come back than to hold, so a window
/// resting on the threshold does not flicker between the two.
const SPLIT_SLACK: Rems = rems(1.);
/// The least the terminal is drawn at, and the least of the conversation it
/// leaves above it under the header: enough to read a few lines and reach the
/// composer.
const TERM_MIN_H: Rems = rems(6.);
const READING_MIN_H: Rems = rems(16.);

/// How the area beside the rail is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Presentation {
    /// The Workbench is closed or stepped aside; the conversation has it all.
    Conversation,
    /// Side by side, the Workbench drawn this wide.
    Split(Rems),
    /// The Workbench takes the whole area.
    WorkbenchFocus,
}

/// Choose the presentation for `avail` beside the rail.
///
/// `dock` is the width the person dragged the Workbench to. It is only ever
/// *read* here: when the window is too narrow for it the dock is drawn
/// narrower, down to [`DOCK_MIN`], and the dragged width comes back as soon as
/// there is room, so a narrow moment never overwrites the wide layout.
///
/// `zoom` is the conversation's: a zoomed conversation needs that much more
/// room to stay readable.
///
/// `was_split` gives the threshold its slack: a split already showing holds
/// until the dock would drop under [`DOCK_MIN`], one coming back needs
/// [`SPLIT_SLACK`] more.
fn presentation(
    avail: Rems,
    dock: Rems,
    workbench_open: bool,
    zoom: f32,
    was_split: bool,
) -> Presentation {
    let room = avail.0 - CHAT_MIN.0 * zoom;
    let needed = match was_split {
        true => DOCK_MIN.0,
        false => DOCK_MIN.0 + SPLIT_SLACK.0,
    };
    if !workbench_open {
        Presentation::Conversation
    } else if room >= needed {
        Presentation::Split(rems(dock.0.clamp(DOCK_MIN.0, room)))
    } else {
        Presentation::WorkbenchFocus
    }
}

/// How tall to draw the terminal in an area `area` high: the height dragged
/// to, cut where the conversation above it would drop under
/// [`READING_MIN_H`], never under [`TERM_MIN_H`]. Like the Workbench's width,
/// the dragged height is only read, so a short window never overwrites it.
fn terminal_height(wanted: Rems, area: Rems) -> Rems {
    rems(
        wanted
            .0
            .min(area.0 - BAR_H.0 - READING_MIN_H.0)
            .max(TERM_MIN_H.0),
    )
}

impl Shell {
    /// Share the area beside the rail for this frame, from the width the dock
    /// area measured on the last one.
    ///
    /// The dragged width is tracked here rather than read from the dock: a
    /// width the dock reports that is not the one this last drew is a drag,
    /// and only a drag changes what the person wants.
    pub(super) fn apply_presentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A panel maximized over the window owns the area; once it is
        // restored, the area is shared again from scratch. The conversation
        // is out of the centre only while it is the Workbench that fills it.
        if let Some(maximized) = self.app_maximized {
            self.presentation = Presentation::Conversation;
            workbench_slot::set_chat_shown(self, maximized != FocusedPanel::Workbench, cx);
            self.workbench
                .update(cx, |panel, cx| panel.set_fills_area(false, cx));
            return;
        }
        let rem = f32::from(window.rem_size());
        let dock = self.dock.read(cx);
        let avail = rems(f32::from(dock.bounds().size.width) / rem);
        // Nothing measured yet: the first frame has no bounds to share. An
        // open Workbench asks for the next one, so its width lands once the
        // area is laid out rather than whenever something else redraws.
        if avail.0 <= 0. {
            if self.workbench_open(cx) {
                window.request_animation_frame();
            }
            return;
        }
        let Some(size) = workbench_slot::width(dock, cx) else {
            return;
        };
        let open = self.workbench_open(cx);
        // Opened again by any other way in, the Workbench is no longer aside.
        if open {
            self.stepped_aside = false;
        }
        let zoom = self.chat.read(cx).zoom().factor();
        // A drag past the conversation's minimum is drawn at the most the
        // split allows, and kept as that, so the width wanted is one the
        // person saw.
        if open
            && let Some(drawn) = self.workbench_drawn
            && drawn != size
        {
            let most = (avail.0 - CHAT_MIN.0 * zoom).max(DOCK_MIN.0) * rem;
            self.window.workspace.layout_mut().workbench_w = f32::from(size).min(most);
        }
        let wanted = rems(self.window.workspace.layout.workbench_w / rem);
        let was_split = matches!(self.presentation, Presentation::Split(_));
        // A page puts the docks away and takes the conversation's place.
        let page = self.page_shown(cx);

        let mut open = open;
        // A caret put in the conversation while the Workbench has the area --
        // a session picked, the composer asked for -- is a request to see the
        // conversation, and drawn without it the caret would point at nothing.
        if open
            && self.presentation == Presentation::WorkbenchFocus
            && self.chat.read(cx).holds_caret(window, cx)
        {
            self.stepped_aside = true;
            workbench_slot::set_open(self, false, window, cx);
            open = false;
        }
        // Stepped aside, the split comes back by itself once there is room.
        if self.stepped_aside
            && !page
            && let Presentation::Split(_) = presentation(avail, wanted, true, zoom, false)
        {
            self.stepped_aside = false;
            workbench_slot::set_open(self, true, window, cx);
            open = true;
        }
        let next = presentation(avail, wanted, open && !page, zoom, was_split);
        let focus_before = self.presentation == Presentation::WorkbenchFocus;
        if let Presentation::Split(width) = next {
            let width = px(width.0 * rem);
            // Every frame, guarded inside: the conversation's slot is sized to
            // what the centre leaves, and a resized window moves that.
            self.dock.update(cx, |dock, cx| {
                workbench_slot::set_width(dock, width, window, cx)
            });
            self.workbench_drawn = Some(width);
        }
        let focus_now = next == Presentation::WorkbenchFocus;
        if focus_now != focus_before {
            // The conversation leaves the frame with the Workbench taking the
            // area, the terminal staying under it, so a caret in the
            // conversation moves into the Workbench first; left there, it
            // would point at nothing and no shortcut would reach the window.
            let leaving = self.chat.focus_handle(cx).contains_focused(window, cx);
            if focus_now && leaving {
                self.last_panel = FocusedPanel::Workbench;
                let workbench = self.workbench.clone();
                window.defer(cx, move |window, cx| {
                    workbench.update(cx, |panel, cx| panel.focus_active(window, cx));
                });
            }
            workbench_slot::set_chat_shown(self, !focus_now, cx);
        }
        // Every frame, guarded inside: a flag pushed only on a change goes
        // stale across a maximize that restored straight into a split.
        self.workbench
            .update(cx, |panel, cx| panel.set_fills_area(focus_now, cx));
        self.presentation = next;
    }

    /// Draw the terminal no taller than leaves the conversation above it
    /// readable, from the height the dock area measured on the last frame.
    ///
    /// The dragged height is tracked as the Workbench's width is: a height the
    /// dock reports that is not the one this last drew is a drag.
    pub(super) fn apply_terminal_height(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dock = self.dock.read(cx);
        let Some(size) = dock.dock_size(DockPlacement::Bottom) else {
            // Unmounted: the next mount starts from the height wanted.
            self.terminal_drawn = None;
            return;
        };
        let rem = f32::from(window.rem_size());
        let area = rems(f32::from(dock.bounds().size.height) / rem);
        // Nothing measured yet, or the terminal filling the window.
        if area.0 <= 0. || self.app_maximized.is_some() {
            return;
        }
        // A drag past the conversation's minimum is drawn at the most the
        // rule allows, and kept as that, so the height wanted is one the
        // person saw.
        if let Some(drawn) = self.terminal_drawn
            && drawn != size
        {
            let most = (area.0 - BAR_H.0 - READING_MIN_H.0).max(TERM_MIN_H.0) * rem;
            self.window.workspace.layout_mut().terminal_h = f32::from(size).min(most);
        }
        let wanted = rems(self.window.workspace.layout.terminal_h / rem);
        let height = px(terminal_height(wanted, area).0 * rem);
        if size != height {
            self.dock.update(cx, |dock, cx| {
                dock.set_dock_size(DockPlacement::Bottom, height, window, cx)
            });
        }
        self.terminal_drawn = Some(height);
    }

    /// The Workbench steps aside so the conversation can be read: it goes
    /// off screen without the Workbench being put away, so the header's button
    /// brings it straight back, and a wider window brings back the split.
    pub(super) fn step_aside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_workbench(window, cx);
        self.stepped_aside = true;
        self.last_panel = FocusedPanel::Chat;
        self.chat
            .update(cx, |pane, cx| pane.reclaim_focus(window, cx));
    }

    /// Give the area back to the conversation now, rather than on the next
    /// frame, when the Workbench that had taken it is put away.
    pub(super) fn leave_workbench_focus(&mut self, cx: &mut Context<Self>) {
        if self.presentation != Presentation::WorkbenchFocus {
            return;
        }
        self.presentation = Presentation::Conversation;
        workbench_slot::set_chat_shown(self, true, cx);
    }
}

#[cfg(test)]
mod tests;
