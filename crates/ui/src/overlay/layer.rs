//! The layer a window's dialogs and its sheet stand in: a stack of dialogs,
//! the last on top, and at most one sheet under them all, each rebuilt by
//! its builder on every frame it is up.
//!
//! The layer is a plugin of the window's root, drawn over the window's
//! view, beside it rather than inside it; what opens there takes the
//! keyboard on opening and gives it back to what held it on closing.

use super::{Dialog, Sheet};
use crate::SelectionScope;
use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, KeyBinding, ParentElement as _, Render,
    Styled as _, Window, div,
};
use std::rc::Rc;
use std::time::Duration;

gpui::actions!(
    dialog,
    [
        /// Close the dialog or sheet holding the keyboard, as Escape does.
        Cancel,
        /// Answer the dialog holding the keyboard, as Enter does.
        Confirm,
        /// The next control inside the dialog or sheet holding the keyboard.
        FocusNext,
        /// The control before, inside the dialog or sheet holding the keyboard.
        FocusPrev,
    ]
);

/// The key context a dialog holds; the app's keymap names it.
pub(crate) const DIALOG: &str = "Dialog";
/// The key context a sheet holds.
pub(crate) const SHEET: &str = "Sheet";

/// How long after a dialog answered by Enter the keyboard goes back: the
/// dialog's own entrance, so Enter's release lands on nothing new.
pub(crate) const SETTLE: Duration = Duration::from_millis(250);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(DIALOG)),
        KeyBinding::new("enter", Confirm, Some(DIALOG)),
        KeyBinding::new("tab", FocusNext, Some(DIALOG)),
        KeyBinding::new("shift-tab", FocusPrev, Some(DIALOG)),
        KeyBinding::new("escape", Cancel, Some(SHEET)),
        KeyBinding::new("tab", FocusNext, Some(SHEET)),
        KeyBinding::new("shift-tab", FocusPrev, Some(SHEET)),
    ]);
}

pub(super) type BuildDialog = Rc<dyn Fn(Dialog, &mut Window, &mut App) -> Dialog>;
pub(super) type BuildSheet = Rc<dyn Fn(Sheet, &mut Window, &mut App) -> Sheet>;

/// One dialog up.
struct Up {
    focus: FocusHandle,
    /// What held the keyboard before it opened.
    before: Option<FocusHandle>,
    scope: SelectionScope,
    build: BuildDialog,
    alert: bool,
}

/// The sheet up.
struct SheetUp {
    focus: FocusHandle,
    before: Option<FocusHandle>,
    scope: SelectionScope,
    build: BuildSheet,
}

/// A window's dialogs and sheet.
pub(crate) struct Layer {
    dialogs: Vec<Up>,
    sheet: Option<SheetUp>,
    /// How wide the sheet up was drawn, for the toasts to stand beside it.
    sheet_width: Option<gpui::DefiniteLength>,
}

impl Layer {
    fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            dialogs: Vec::new(),
            sheet: None,
            sheet_width: None,
        }
    }

    /// The layer of `window`; none for a window not built under the root.
    pub(super) fn of(window: &Window, cx: &App) -> Option<Entity<Self>> {
        window
            .root::<gpui_base::Root>()
            .flatten()?
            .read(cx)
            .plugin::<Self>()
    }

    pub(super) fn has_dialog(window: &Window, cx: &App) -> bool {
        Self::of(window, cx).is_some_and(|layer| !layer.read(cx).dialogs.is_empty())
    }

    pub(super) fn has_sheet(window: &Window, cx: &App) -> bool {
        Self::of(window, cx).is_some_and(|layer| layer.read(cx).sheet.is_some())
    }

    /// How wide the sheet up was last drawn; none with no sheet up.
    pub(super) fn sheet_width(window: &Window, cx: &App) -> Option<gpui::DefiniteLength> {
        let layer = Self::of(window, cx)?;
        let layer = layer.read(cx);
        layer.sheet.as_ref().and(layer.sheet_width)
    }

    /// How many dialogs are up, for a dialog asking whether it is on top.
    pub(super) fn dialogs(window: &Window, cx: &App) -> usize {
        Self::of(window, cx).map_or(0, |layer| layer.read(cx).dialogs.len())
    }

    pub(super) fn open_dialog(build: BuildDialog, alert: bool, window: &mut Window, cx: &mut App) {
        let Some(layer) = Self::of(window, cx) else {
            return;
        };
        let before = window.focused(cx);
        let focus = cx.focus_handle();
        layer.update(cx, |layer, cx| {
            layer.dialogs.push(Up {
                focus: focus.clone(),
                before,
                scope: SelectionScope::new(),
                build,
                alert,
            });
            cx.notify();
        });
        window.focus(&focus, cx);
    }

    pub(super) fn open_sheet(build: BuildSheet, window: &mut Window, cx: &mut App) {
        let Some(layer) = Self::of(window, cx) else {
            return;
        };
        let focus = cx.focus_handle();
        let focused = window.focused(cx);
        layer.update(cx, |layer, cx| {
            // A second sheet takes the first one's place, and gives the
            // keyboard back where the first would have.
            let before = match layer.sheet.take() {
                Some(was) => was.before,
                None => focused,
            };
            layer.sheet = Some(SheetUp {
                focus: focus.clone(),
                before,
                scope: SelectionScope::new(),
                build,
            });
            cx.notify();
        });
        window.focus(&focus, cx);
    }

    /// Close the dialog on top, the keyboard back at once or after
    /// [`SETTLE`] (unless another dialog opened meanwhile).
    pub(super) fn close_dialog(settle: bool, window: &mut Window, cx: &mut App) {
        let Some(layer) = Self::of(window, cx) else {
            return;
        };
        let Some(up) = layer.update(cx, |layer, cx| {
            cx.notify();
            layer.dialogs.pop()
        }) else {
            return;
        };
        let Some(before) = up.before else {
            return;
        };
        if !settle {
            window.focus(&before, cx);
            return;
        }
        let open = layer.read(cx).dialogs.len();
        let layer = layer.downgrade();
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(SETTLE).await;
                _ = cx.update(|window, cx| {
                    let still = layer
                        .upgrade()
                        .is_some_and(|layer| layer.read(cx).dialogs.len() == open);
                    if still {
                        window.focus(&before, cx);
                    }
                });
            })
            .detach();
    }

    pub(super) fn close_sheet(window: &mut Window, cx: &mut App) {
        let Some(layer) = Self::of(window, cx) else {
            return;
        };
        let up = layer.update(cx, |layer, cx| {
            cx.notify();
            layer.sheet.take()
        });
        if let Some(before) = up.and_then(|up| up.before) {
            window.focus(&before, cx);
        }
    }
}

impl Render for Layer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sheet = self.sheet.as_ref().map(|up| {
            let sheet = Sheet::new(up.focus.clone(), up.scope);
            (up.build)(sheet, window, cx)
        });
        self.sheet_width = sheet.as_ref().map(|sheet| sheet.size);
        let sheet = sheet.map(IntoElement::into_any_element);
        let dialogs = self.dialogs.iter().enumerate().map(|(ix, up)| {
            let dialog = Dialog::opened(up.focus.clone(), up.scope, ix, up.alert);
            (up.build)(dialog, window, cx).into_any_element()
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_0()
            .children(sheet)
            .children(dialogs.collect::<Vec<_>>())
    }
}

impl gpui_base::RootPlugin for Layer {
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A selection keeps to the layer on top; with none up, the window's
        // own scope stands, as the library's layer set it.
        let scope = match (self.dialogs.last(), &self.sheet) {
            (Some(up), _) => up.scope,
            (None, Some(up)) => up.scope,
            (None, None) => return,
        };
        crate::selection::activate(scope, window, cx);
    }
}

pub(super) fn register(cx: &mut App) {
    gpui_base::Root::register_plugin::<Layer>(cx, Layer::new);
}

/// Step the keyboard along the window's tab order until it lands inside
/// `trap`, at most once round; a trap with nothing to tab to keeps it.
pub(super) fn advance(trap: &FocusHandle, forward: bool, window: &mut Window, cx: &mut App) {
    let step = |window: &mut Window, cx: &mut App| match forward {
        true => window.focus_next(cx),
        false => window.focus_prev(cx),
    };
    step(window, cx);
    let first = window.focused(cx);
    while !trap.contains_focused(window, cx) {
        step(window, cx);
        if window.focused(cx) == first {
            window.focus(trap, cx);
            break;
        }
    }
}

/// A zero-sized mark inside a dialog that an action is sent from, so a
/// press reaches the dialog it sits in whatever holds the keyboard.
pub(super) struct Anchor(FocusHandle);

impl Anchor {
    pub(super) fn new(key: &'static str, window: &mut Window, cx: &mut App) -> Self {
        Self(
            window
                .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone(),
        )
    }

    pub(super) fn element(&self) -> impl IntoElement {
        use gpui::InteractiveElement as _;
        div().absolute().size_0().track_focus(&self.0)
    }

    pub(super) fn send(&self, action: &dyn gpui::Action, window: &mut Window, cx: &mut App) {
        // A handle the drawn frame does not hold sends nothing.
        if self.0.is_focused(window) || self.0.contains(&self.0, window) {
            self.0.dispatch_action(action, window, cx);
        } else {
            window.dispatch_action(action.boxed_clone(), cx);
        }
    }
}

#[cfg(test)]
mod tests;
