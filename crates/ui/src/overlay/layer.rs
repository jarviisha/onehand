//! The layer a window's dialogs and its sheet stand in: a stack of dialogs,
//! the last on top, and at most one sheet under them all, each rebuilt by
//! its builder on every frame it is up.
//!
//! The layer is a plugin of the window's root, drawn over the window's
//! view, beside it rather than inside it; what opens there takes the
//! keyboard on opening and gives it back to what held it on closing.

use super::{Dialog, DialogRole, Sheet};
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
    build: BuildDialog,
    role: DialogRole,
    alert: bool,
    /// An Enter pressed before it opened is down still.
    held: bool,
}

/// The sheet up.
struct SheetUp {
    focus: FocusHandle,
    before: Option<FocusHandle>,
    build: BuildSheet,
}

/// A window's dialogs and sheet.
pub(crate) struct Layer {
    dialogs: Vec<Up>,
    sheet: Option<SheetUp>,
    /// Where the keyboard goes back to once a closed dialog settles; a dialog
    /// opened meanwhile takes it over.
    settling: Option<FocusHandle>,
    /// Enter is running a press: a dialog it closes settles first.
    by_key: bool,
    /// Enter is down: the last key pressed, and not let go.
    down: bool,
}

impl Layer {
    pub(super) fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            dialogs: Vec::new(),
            sheet: None,
            settling: None,
            by_key: false,
            down: false,
        }
    }

    /// The layer of `window`; none for a window not built under the root.
    pub(super) fn of(window: &Window, cx: &App) -> Option<Entity<Self>> {
        Some(super::root::Root::of(window)?.read(cx).layer().clone())
    }

    pub(super) fn has_dialog(window: &Window, cx: &App) -> bool {
        Self::of(window, cx).is_some_and(|layer| !layer.read(cx).dialogs.is_empty())
    }

    pub(super) fn has_sheet(window: &Window, cx: &App) -> bool {
        Self::of(window, cx).is_some_and(|layer| layer.read(cx).sheet.is_some())
    }

    /// `press` run by Enter rather than by the pointer: the keyboard goes
    /// back from a dialog it closes once that settles, so a key held on
    /// lands on nothing.
    pub(super) fn by_key(
        window: &mut Window,
        cx: &mut App,
        press: impl FnOnce(&mut Window, &mut App),
    ) {
        let layer = Self::of(window, cx);
        let set = |on: bool, cx: &mut App| {
            if let Some(layer) = &layer {
                layer.update(cx, |layer, _| layer.by_key = on);
            }
        };
        set(true, cx);
        press(window, cx);
        set(false, cx);
    }

    /// A key went down in `window`, or came up: `down` where that was Enter
    /// pressed.
    pub(super) fn key_went(down: bool, window: &Window, cx: &mut App) {
        if let Some(layer) = Self::of(window, cx) {
            layer.update(cx, |layer, _| {
                layer.down = down;
                if !down {
                    layer.dialogs.iter_mut().for_each(|up| up.held = false);
                }
            });
        }
    }

    /// Whether the dialog on top opened under an Enter that is down still.
    pub(super) fn held(window: &Window, cx: &App) -> bool {
        Self::of(window, cx)
            .is_some_and(|layer| layer.read(cx).dialogs.last().is_some_and(|up| up.held))
    }

    /// How many dialogs are up, for a dialog asking whether it is on top.
    pub(super) fn dialogs(window: &Window, cx: &App) -> usize {
        Self::of(window, cx).map_or(0, |layer| layer.read(cx).dialogs.len())
    }

    pub(super) fn open_dialog(
        build: BuildDialog,
        role: DialogRole,
        alert: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(layer) = Self::of(window, cx) else {
            return;
        };
        let focused = window.focused(cx);
        let focus = cx.focus_handle();
        layer.update(cx, |layer, cx| {
            let before = layer.settling.take().or(focused);
            layer.dialogs.push(Up {
                focus: focus.clone(),
                before,
                build,
                role,
                alert,
                held: layer.down,
            });
            cx.notify();
        });
        // Cached views too, for the page's text to stand aside.
        window.refresh();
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
                build,
            });
            cx.notify();
        });
        // Cached views too, for the page's text to stand aside.
        window.refresh();
        window.focus(&focus, cx);
    }

    /// Close the dialog on top, the keyboard back at once, or, closed by
    /// Enter, after [`SETTLE`] (a dialog opened meanwhile takes it over).
    pub(super) fn close_dialog(window: &mut Window, cx: &mut App) {
        let Some(layer) = Self::of(window, cx) else {
            return;
        };
        let Some(up) = layer.update(cx, |layer, cx| {
            cx.notify();
            layer.dialogs.pop()
        }) else {
            return;
        };
        window.refresh();
        let Some(before) = up.before else {
            return;
        };
        if !layer.read(cx).by_key {
            window.focus(&before, cx);
            return;
        }
        layer.update(cx, |layer, _| layer.settling = Some(before));
        let layer = layer.downgrade();
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(SETTLE).await;
                _ = cx.update(|window, cx| {
                    let back = layer
                        .upgrade()
                        .and_then(|layer| layer.update(cx, |layer, _| layer.settling.take()));
                    if let Some(back) = back {
                        window.focus(&back, cx);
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
        window.refresh();
        if let Some(before) = up.and_then(|up| up.before) {
            window.focus(&before, cx);
        }
    }
}

impl Render for Layer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sheet = self.sheet.as_ref().map(|up| {
            let sheet = Sheet::new(up.focus.clone());
            (up.build)(sheet, window, cx)
        });
        let sheet = sheet.map(IntoElement::into_any_element);
        let dialogs = self.dialogs.iter().enumerate().map(|(ix, up)| {
            let dialog = Dialog::opened(up.role, up.focus.clone(), ix, up.alert);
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

// The layers' text takes part in the window's own selection scope; the
// page keeps out of a drag begun in a layer by drawing its regions aside
// while one is up.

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
        self.0.dispatch_action(action, window, cx);
    }
}

#[cfg(test)]
mod tests;
