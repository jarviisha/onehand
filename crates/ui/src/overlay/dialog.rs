//! What a dialog is made of beyond its frame: the size its role
//! takes, its title row with the close mark, a form's body that scrolls, and
//! its actions in their one order.
//!
//! Decided here so no dialog sets a width by number, writes its own title
//! row or lays its own footer: each was a place for one dialog to drift
//! from the rest.

use super::{Alert, Dialog, DialogBody};
use crate::Layout as _;
use crate::{Action, Icon, Named as _, Quiet as _, ShortIcon as _, tokens};
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};

/// The room a dialog leaves the window on each side, in rems, where the
/// window is narrower than the dialog's size.
const SIDE_MARGIN: f32 = 3.;

/// A code or an image viewer's width, wide enough for a line of code at the
/// window's usual size.
const VIEWER_W: gpui::Rems = gpui::rems(60.);

/// A table viewer's width: as wide as most windows, for a table's columns.
const TABLE_W: gpui::Rems = gpui::rems(96.);

/// How wide a dialog stands, by what it is for.
#[derive(Clone, Copy, Debug)]
pub enum DialogSize {
    /// One question: a question's width, its controls short.
    Question,
    /// A form: its fields at a form's width, its controls tall.
    Form,
    /// Something read in it: a file's code, an image, a prompt.
    Viewer,
    /// A table read whole.
    Table,
}

/// `width`, or the window less a dialog's margin on each side when that is
/// narrower: a dialog is centred by its width and never shrunk below it.
fn width_in(window: &Window, width: gpui::Rems) -> gpui::Pixels {
    let rem = window.rem_size();
    let frame = super::window_frame(window);
    #[expect(
        clippy::disallowed_methods,
        reason = "a dialog floats over the whole window and is sized against it"
    )]
    let room = window.viewport_size().width - frame.left - frame.right - rem * SIDE_MARGIN * 2.;
    (rem * width.0).min(room).max(gpui::px(0.))
}

impl Dialog {
    /// It stands at the width its role takes, held inside `window`.
    pub fn size(self, size: DialogSize, window: &Window) -> Self {
        let width = match size {
            DialogSize::Question => return self,
            DialogSize::Form => tokens::DIALOG_FORM,
            DialogSize::Viewer => VIEWER_W,
            DialogSize::Table => TABLE_W,
        };
        let width = width_in(window, width);
        self.width(width)
    }

    /// Its actions, in their one order, along its foot.
    pub fn actions(self, actions: DialogActions) -> Self {
        self.footer(actions)
    }

    /// Its title row, as [`DialogBody::titled`] draws it, for a dialog that
    /// lays its body out itself.
    pub fn titled(self, name: impl Into<SharedString>, cx: &App) -> Self {
        self.child(title_row(name.into(), cx))
    }
}

impl Alert {
    /// Its actions, in their one order, along its foot.
    pub fn actions(self, actions: DialogActions) -> Self {
        self.footer(actions)
    }
}

impl DialogBody {
    /// Giving way to a window too short for it, for a body whose own part
    /// scrolls.
    fn shrinking(mut self) -> Self {
        self.shrinks = true;
        self
    }

    /// Its title row: the name a step over the chrome, as a page's title is,
    /// and the close mark, muted and named, at its end.
    ///
    /// The close sends the dialog's cancel, as Escape does, so what clears a
    /// half-finished form still runs.
    pub fn titled(self, name: impl Into<SharedString>, cx: &App) -> Self {
        self.child(title_row(name.into(), cx))
    }

    /// A form's body: its title row, then `body`, which scrolls when the
    /// window is too short to hold it, the title and the foot kept in view.
    ///
    /// The dialog is held inside the window, but its body is a column that
    /// never shrinks, so a long form would be cut off at the window's foot.
    /// Here what shrinks is a box that scrolls with a bar,
    /// `body` inside it at its own height; the box reaches back through the
    /// dialog's padding on the right, so the thumb runs in the padding and
    /// over none of the fields.
    pub fn form(
        self,
        id: &'static str,
        name: impl Into<SharedString>,
        body: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let scroll = window
            .use_keyed_state(id, cx, |_, _| gpui::ScrollHandle::new())
            .read(cx)
            .clone();
        let lane = tokens::SCROLLBAR_W;
        self.shrinking().titled(name, cx).child(
            div()
                .relative()
                .flex()
                .flex_col()
                .min_h_0()
                .mr(-lane)
                .debug_selector(move || format!("{id}-frame"))
                .child(
                    div()
                        .id(id)
                        .pr(lane)
                        .overflow_y_scroll()
                        // Else a sideways swipe over a wide table in it
                        // would scroll it down as well.
                        .restrict_scroll_to_axis()
                        .track_scroll(&scroll)
                        .child(div().debug_selector(move || id.to_string()).child(body)),
                )
                .child(
                    crate::scrollbar(&scroll)
                        .id(gpui::ElementId::Name(format!("{id}-bar").into()))
                        // Shown at rest, and only when the body runs past
                        // its room: the cut can fall between two fields,
                        // where nothing else says that more lies under it.
                        .always_shown(),
                ),
        )
    }
}

fn title_row(name: SharedString, cx: &App) -> impl IntoElement {
    div()
        .debug_selector(|| "dialog-title".into())
        .h_flex()
        .items_center()
        .justify_between()
        .gap_2()
        .w_full()
        .child(
            super::dialog_title()
                .min_w_0()
                .truncate()
                .text_size(tokens::TITLE_TEXT)
                .font_weight(tokens::TITLE_WEIGHT)
                .child(name),
        )
        .child(
            // A box of its own holds the close's `size_full`, which would
            // otherwise take the row from the name beside it.
            div()
                .debug_selector(|| "dialog-close".into())
                .flex_none()
                .size(tokens::CONTROL_H)
                .child(super::dialog_close(
                    crate::action("dialog-close")
                        .short_icon()
                        .quiet_icon(false, cx)
                        .icon(crate::glyph(Icon::Close))
                        .named("Close"),
                )),
        )
}

/// A dialog's actions: the one that dismisses it, then its primary, and a
/// third at the start, apart from the two that close it.
pub fn dialog_actions(dismiss: Action) -> DialogActions {
    DialogActions {
        dismiss,
        primary: None,
        third: None,
    }
}

/// What [`dialog_actions`] draws.
#[derive(IntoElement)]
pub struct DialogActions {
    dismiss: Action,
    primary: Option<Action>,
    third: Option<Action>,
}

impl DialogActions {
    /// Its one primary action (or its danger word), at the end.
    pub fn primary(mut self, action: Action) -> Self {
        self.primary = Some(action);
        self
    }

    /// An action that does not close it, at the start.
    pub fn third(mut self, action: Action) -> Self {
        self.third = Some(action);
        self
    }
}

impl RenderOnce for DialogActions {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let slot = |mark: &'static str, action: Action| {
            div()
                .flex_none()
                .debug_selector(move || mark.to_string())
                .child(action)
        };
        div()
            .debug_selector(|| "dialog-actions".into())
            .h_flex()
            // Wrapped, for a window too narrow to hold three on one line.
            .flex_wrap()
            .items_center()
            .gap_2()
            .w_full()
            .children(self.third.map(|third| slot("dialog-third", third)))
            .child(div().flex_1())
            .child(slot("dialog-dismiss", self.dismiss))
            .children(self.primary.map(|primary| slot("dialog-primary", primary)))
    }
}
