//! What a dialog is made of beyond its frame: what its role decides,
//! what Enter does in it, its title row with the close mark, a form's body that scrolls, and
//! its actions in their one order.
//!
//! Decided here so no dialog sets a width by number, writes its own title
//! row or lays its own footer: each was a place for one dialog to drift
//! from the rest.

use super::{Dialog, DialogBody};
use crate::Layout as _;
use crate::{Action, ControlSize, Icon, Named as _, Quiet as _, ShortIcon as _, tokens};
use gpui::{
    App, ClickEvent, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};

/// The room a dialog leaves the window on each side, in rems, where the
/// window is narrower than the dialog's width.
const SIDE_MARGIN: f32 = 3.;

/// A question's width, one field or a line or two.
const QUESTION_W: Pixels = gpui::px(448.);

/// The width of what is read or written whole, wide enough for a line of code
/// at the window's usual size.
const PROSE_W: gpui::Rems = gpui::rems(60.);

/// A table's width: as wide as most windows, for its columns.
const TABLE_W: gpui::Rems = gpui::rems(96.);

/// What a dialog is for: how wide it stands, how tall its actions, and
/// whether a press beside it puts it away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogRole {
    /// One question, or one field: a question's width, its controls short.
    Question,
    /// A form: its fields at a form's width, its controls tall.
    Form,
    /// One long text being written: a note, a prompt.
    Editor,
    /// Something read in it: a file's code, an image, an answer. Nothing is
    /// lost with it, so a press beside it closes it.
    Reader,
    /// A table read whole, closed as a [`Self::Reader`] is.
    Table,
}

impl DialogRole {
    /// How wide it stands in a window `room` wide, never past its sides: a
    /// dialog is centred by its width and never shrunk below it.
    pub(super) fn width(self, room: Pixels, rem: Pixels) -> Pixels {
        let (width, side) = match self {
            Self::Question => (QUESTION_W, super::DIALOG_MARGIN),
            Self::Form => (rem * tokens::DIALOG_FORM.0, rem * SIDE_MARGIN),
            Self::Editor | Self::Reader => (rem * PROSE_W.0, rem * SIDE_MARGIN),
            Self::Table => (rem * TABLE_W.0, rem * SIDE_MARGIN),
        };
        width.min((room - side * 2.).max(gpui::px(0.)))
    }

    /// The size of the actions along its foot.
    pub(super) fn controls(self) -> ControlSize {
        match self {
            Self::Form => ControlSize::Tall,
            Self::Question | Self::Editor | Self::Reader | Self::Table => ControlSize::Short,
        }
    }

    /// Whether it is only read, so that closing it loses nothing.
    pub(super) fn is_read(self) -> bool {
        match self {
            Self::Reader | Self::Table => true,
            Self::Question | Self::Form | Self::Editor => false,
        }
    }
}

/// `leave`, asked about first while what `keeps` watches was written.
pub(super) fn unless_written(
    keeps: &Option<super::Keeps>,
    window: &mut Window,
    cx: &mut App,
    leave: impl Fn(&mut Window, &mut App) + 'static,
) {
    if !keeps.as_ref().is_some_and(|written| written(cx)) {
        leave(window, cx);
        return;
    }
    let ask = crate::Confirm {
        id: "discard-written",
        title: "Discard what you wrote?".into(),
        description: "It is not kept anywhere else".into(),
        act: "Discard",
        ..Default::default()
    };
    crate::confirm::ask(ask, window, cx, move |_, window, cx| leave(window, cx));
}

/// What Enter does in a dialog.
pub(super) struct Answers {
    /// The primary's press, while it takes one.
    primary: Option<crate::button::Press>,
    dismiss: Option<crate::button::Press>,
    alert: bool,
    enter_answers: bool,
}

impl Answers {
    pub(super) fn of(foot: Option<&DialogActions>, alert: bool, enter_answers: bool) -> Self {
        Self {
            primary: foot.and_then(|foot| foot.primary.as_ref()?.live_press()),
            dismiss: foot.and_then(|foot| foot.dismiss.live_press()),
            alert,
            enter_answers,
        }
    }

    /// Enter, heard by the dialog whose focus is `trap`. In a one-line field
    /// it presses the primary action, and nothing while that refuses or
    /// works; on a control it is the control's own key, so it goes on to it.
    /// Elsewhere it answers an alert, and does nothing in any other dialog.
    pub(super) fn hear(&self, trap: &FocusHandle, window: &mut Window, cx: &mut App) {
        // A box of several lines taking text keeps Enter for itself, so what
        // is heard from a field comes from one line.
        let in_field = window
            .context_stack()
            .last()
            .is_some_and(|context| context.contains(crate::field::INPUT_CONTEXT));
        let press = match (in_field, self.alert) {
            (true, _) => self.primary.as_ref(),
            (false, _) if !trap.is_focused(window) && trap.contains_focused(window, cx) => {
                cx.propagate();
                return;
            }
            // The Enter that opened it, held on, answers nothing.
            (false, true) if super::layer::Layer::held(window, cx) => None,
            (false, true) if self.enter_answers => self.primary.as_ref(),
            (false, true) => self.dismiss.as_ref(),
            (false, false) => None,
        };
        if let Some(press) = press.cloned() {
            super::layer::Layer::by_key(window, cx, |window, cx| {
                press(&ClickEvent::default(), window, cx)
            });
        }
    }
}

impl Dialog {
    /// Its title row, as [`DialogBody::titled`] draws it, for a dialog that
    /// lays its body out itself.
    pub fn titled(self, name: impl Into<SharedString>, cx: &App) -> Self {
        self.child(title_row(name.into(), cx))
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
                .child(super::DialogClose(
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
        or: None,
        primary: None,
        third: None,
    }
}

/// What [`dialog_actions`] draws.
#[derive(IntoElement)]
pub struct DialogActions {
    dismiss: Action,
    or: Option<Action>,
    primary: Option<Action>,
    third: Option<Action>,
}

impl DialogActions {
    /// Its one primary action (or its danger word), at the end.
    pub fn primary(mut self, action: Action) -> Self {
        self.primary = Some(action);
        self
    }

    /// A lesser way ahead, between the one that dismisses it and the primary.
    pub fn or(mut self, action: Action) -> Self {
        self.or = Some(action);
        self
    }

    /// Each at `size`.
    pub(super) fn sized(self, size: ControlSize) -> Self {
        Self {
            dismiss: size.on(self.dismiss),
            or: self.or.map(|action| size.on(action)),
            primary: self.primary.map(|action| size.on(action)),
            third: self.third.map(|action| size.on(action)),
        }
    }

    /// Its dismissing action asking first while what `keeps` watches was
    /// written.
    pub(super) fn guarded(mut self, keeps: &Option<super::Keeps>) -> Self {
        if keeps.is_some() {
            let keeps = keeps.clone();
            self.dismiss = self.dismiss.pressed_through(move |press, window, cx| {
                unless_written(&keeps, window, cx, move |window, cx| {
                    press(&ClickEvent::default(), window, cx)
                });
            });
        }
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
            .children(self.or.map(|or| slot("dialog-or", or)))
            .children(self.primary.map(|primary| slot("dialog-primary", primary)))
    }
}
