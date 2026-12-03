//! What opens over a window: dialogs, alerts, sheets and toasts, the root
//! every window is drawn under, and the library set up before the first.
//!
//! The layers sit beside the window's view, not inside it: the root mounts
//! them, so every window is built through [`window_root`], after [`init`].

use gpui::{
    AnyElement, AnyView, App, AppContext as _, ClickEvent, Context, Entity, Global,
    InteractiveElement as _, IntoElement, ParentElement, Render, RenderOnce, StyleRefinement,
    Styled, Window, div,
};
use gpui_component::WindowExt as _;
use gpui_component::dialog::{AlertDialog, Dialog as LibDialog, DialogContent};
use gpui_component::notification::Notification;
use gpui_component::sheet::Sheet as LibSheet;

/// Set the library up: its theme, its key bindings, its layers. Runs once,
/// before the first window.
pub fn init(cx: &mut App) {
    gpui_component::init(cx);
}

/// The root a window's `view` is drawn under, with the dialog, sheet and
/// toast layers beside it and every hook [`hear_key_up`] registered.
pub fn window_root(
    view: AnyView,
    window: &mut Window,
    cx: &mut App,
) -> Entity<impl Render + use<>> {
    cx.new(|cx| gpui_component::Root::new(view, window, cx))
}

/// The view a window's root draws, given the root a window holds; none for a
/// window not built through [`window_root`].
pub fn root_view(root: AnyView, cx: &App) -> Option<AnyView> {
    let root = root.downcast::<gpui_component::Root>().ok()?;
    Some(root.read(cx).view().clone())
}

/// A test window drawn under the root, `view` its view: the root a window
/// opened with [`window_root`] has, for a test of a part that opens dialogs
/// or toasts.
#[cfg(any(test, feature = "test-support"))]
pub fn add_root_window<V: Render>(
    cx: &mut gpui::TestAppContext,
    view: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> gpui::AnyWindowHandle {
    cx.add_window(|window, cx| {
        let view = view(window, cx);
        gpui_component::Root::new(view, window, cx)
    })
    .into()
}

/// The window options a window drawing its own title bar opens with.
pub fn window_options() -> gpui::WindowOptions {
    gpui_component::TitleBar::window_options()
}

/// The window's own title bar, its window controls the library's where the
/// app decorates the window: what [`title_bar`] makes.
#[derive(IntoElement)]
pub struct TitleBar(gpui_component::TitleBar);

/// A title bar for the caller to fill.
pub fn title_bar() -> TitleBar {
    TitleBar(gpui_component::TitleBar::new())
}

impl TitleBar {
    /// What its close control runs, in place of removing the window.
    pub fn on_close_window(
        self,
        close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self(self.0.on_close_window(close))
    }
}

impl Styled for TitleBar {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

impl RenderOnce for TitleBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// The padding the window's frame draws round its content, which a part
/// sized against the window takes off.
pub fn window_frame(window: &Window) -> gpui::Edges<gpui::Pixels> {
    gpui_component::window_paddings(window)
}

/// What a key released anywhere in a window runs, with the window's view.
struct KeyUpHook(fn(&AnyView, &gpui::KeyUpEvent, &mut App));

impl Global for KeyUpHook {}

/// The layer that hears a key released wherever focus is: wrapped round the
/// whole root surface, the dialog layer included, which the root mounts
/// beside the window's view rather than inside it.
struct KeyUpLayer;

impl Render for KeyUpLayer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

impl gpui_base::RootPlugin for KeyUpLayer {
    fn decorate(
        &self,
        surface: AnyElement,
        root: &gpui_base::Root,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let Some(heard) = cx.try_global::<KeyUpHook>().map(|hook| hook.0) else {
            return surface;
        };
        let view = root.view().clone();
        // `size_full`: this sits outside the library's window border too,
        // and a wrapper sized by its content shrinks the window's to it.
        div()
            .size_full()
            .capture_key_up(move |event: &gpui::KeyUpEvent, _, cx| heard(&view, event, cx))
            .child(surface)
            .into_any_element()
    }
}

/// Run `heard` on every key released in any window opened from here on,
/// wherever focus went in between. A root copies the registered layers when
/// it is built, so this runs before the first window.
pub fn hear_key_up(cx: &mut App, heard: fn(&AnyView, &gpui::KeyUpEvent, &mut App)) {
    cx.set_global(KeyUpHook(heard));
    gpui_base::Root::register_plugin::<KeyUpLayer>(cx, |_, _| KeyUpLayer);
}

/// A toast: what [`crate::toast`] makes.
pub struct Toast(pub(crate) Notification);

/// A dialog: a modal question or form.
#[derive(IntoElement)]
pub struct Dialog(LibDialog);

impl Dialog {
    /// A dialog the window's dialog layer draws.
    pub fn new(cx: &mut App) -> Self {
        Self(LibDialog::new(cx))
    }

    fn map(self, f: impl FnOnce(LibDialog) -> LibDialog) -> Self {
        Self(f(self.0))
    }

    /// With or without the close button in its corner.
    pub fn close_button(self, shown: bool) -> Self {
        self.map(|d| d.close_button(shown))
    }

    /// Closed or not by a press outside it.
    pub fn overlay_closable(self, closable: bool) -> Self {
        self.map(|d| d.overlay_closable(closable))
    }

    /// What Enter runs; `true` closes it.
    pub fn on_ok(self, ok: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static) -> Self {
        self.map(|d| d.on_ok(ok))
    }

    /// What closing it runs, by Escape or its close button.
    pub fn on_close(self, close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.map(|d| d.on_close(close))
    }

    /// Its body, drawn by `content`.
    pub fn content(
        self,
        content: impl Fn(DialogBody, &mut Window, &mut App) -> DialogBody + 'static,
    ) -> Self {
        self.map(|d| d.content(move |body, window, cx| content(DialogBody(body), window, cx).0))
    }

    /// Its title row.
    pub fn title(self, title: impl IntoElement) -> Self {
        self.map(|d| d.title(title))
    }

    /// Its footer.
    pub fn footer(self, footer: impl IntoElement) -> Self {
        self.map(|d| d.footer(footer))
    }

    /// `width` wide, the window allowing.
    pub fn width(self, width: impl Into<gpui::Pixels>) -> Self {
        self.map(|d| d.width(width))
    }

    /// At most `width` wide.
    pub fn max_w(self, width: impl Into<gpui::Pixels>) -> Self {
        self.map(|d| d.max_w(width))
    }

    /// `width` wide.
    pub fn w(self, width: impl Into<gpui::Pixels>) -> Self {
        self.map(|d| d.w(width))
    }
}

impl Styled for Dialog {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

impl RenderOnce for Dialog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// A dialog's body: what its `content` fills.
pub struct DialogBody(DialogContent);

impl Styled for DialogBody {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for DialogBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

/// An alert: a dialog asking one thing, answered by its buttons.
pub struct Alert(AlertDialog);

impl Alert {
    fn map(self, f: impl FnOnce(AlertDialog) -> AlertDialog) -> Self {
        Self(f(self.0))
    }

    /// Its title.
    pub fn title(self, title: impl IntoElement) -> Self {
        self.map(|a| a.title(title))
    }

    /// The line under its title.
    pub fn description(self, words: impl Into<gpui::SharedString>) -> Self {
        let words: gpui::SharedString = words.into();
        self.map(|a| a.description(words))
    }

    /// What Enter runs; `true` closes it.
    pub fn on_ok(self, ok: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static) -> Self {
        self.map(|a| a.on_ok(ok))
    }

    /// Its footer, in place of the library's buttons.
    pub fn footer(self, footer: impl IntoElement) -> Self {
        self.map(|a| a.footer(footer))
    }
}

impl ParentElement for Alert {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

/// A sheet sliding in from the window's side.
pub struct Sheet(LibSheet);

impl Sheet {
    /// Its title.
    pub fn title(self, title: impl IntoElement) -> Self {
        Self(self.0.title(title))
    }

    /// `size` across, in from the side it slides from.
    pub fn size(self, size: impl Into<gpui::DefiniteLength>) -> Self {
        Self(self.0.size(size))
    }
}

impl ParentElement for Sheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

/// A dialog's title, as its title row holds it.
#[derive(IntoElement)]
pub struct DialogTitle(gpui_component::dialog::DialogTitle);

/// A dialog's title, for its title row.
pub fn dialog_title() -> DialogTitle {
    DialogTitle(gpui_component::dialog::DialogTitle::new())
}

impl Styled for DialogTitle {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for DialogTitle {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

impl RenderOnce for DialogTitle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// An alert's footer, its buttons in a row.
#[derive(IntoElement)]
pub struct DialogFooter(gpui_component::dialog::DialogFooter);

/// An alert's footer.
pub fn dialog_footer() -> DialogFooter {
    DialogFooter(gpui_component::dialog::DialogFooter::new())
}

impl Styled for DialogFooter {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for DialogFooter {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

impl RenderOnce for DialogFooter {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// `control`, closing the dialog it stands in when pressed, as Escape does.
pub fn dialog_close(control: impl IntoElement) -> AnyElement {
    gpui_component::dialog::DialogClose::new()
        .child(control)
        .into_any_element()
}

/// Hearing the dialog's confirm key on a part inside it.
pub trait OnDialogConfirm: gpui::InteractiveElement + Sized {
    /// What the dialog's confirm key, pressed while this part holds the
    /// keyboard, runs.
    fn on_dialog_confirm(self, heard: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_action(move |_: &gpui_component::dialog::Confirm, window, cx| heard(window, cx))
    }
}

impl<E: gpui::InteractiveElement> OnDialogConfirm for E {}

/// What opens over a window.
pub trait Overlays {
    /// Show `toast` in the window's toast layer.
    fn toast(&mut self, toast: Toast, cx: &mut App);

    /// Open the dialog `build` makes.
    fn open_dialog(
        &mut self,
        cx: &mut App,
        build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
    );

    /// Open the alert `build` makes.
    fn open_alert(
        &mut self,
        cx: &mut App,
        build: impl Fn(Alert, &mut Window, &mut App) -> Alert + 'static,
    );

    /// Open the sheet `build` makes.
    fn open_sheet(
        &mut self,
        cx: &mut App,
        build: impl Fn(Sheet, &mut Window, &mut App) -> Sheet + 'static,
    );

    /// Close the dialog on top.
    fn close_dialog(&mut self, cx: &mut App);

    /// Whether a dialog is open.
    fn has_dialog(&mut self, cx: &mut App) -> bool;

    /// Whether a sheet is open.
    fn has_sheet(&mut self, cx: &mut App) -> bool;
}

/// How many toasts stand in `window`, for a test of a part that says
/// something in one.
#[cfg(any(test, feature = "test-support"))]
pub fn toasts_shown(window: &mut Window, cx: &mut App) -> usize {
    window.notifications(cx).len()
}

impl Overlays for Window {
    fn toast(&mut self, toast: Toast, cx: &mut App) {
        self.push_notification(toast.0, cx);
    }

    fn open_dialog(
        &mut self,
        cx: &mut App,
        build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
    ) {
        gpui_component::WindowExt::open_dialog(self, cx, move |dialog, window, cx| {
            build(Dialog(dialog), window, cx).0
        });
    }

    fn open_alert(
        &mut self,
        cx: &mut App,
        build: impl Fn(Alert, &mut Window, &mut App) -> Alert + 'static,
    ) {
        self.open_alert_dialog(cx, move |alert, window, cx| {
            build(Alert(alert), window, cx).0
        });
    }

    fn open_sheet(
        &mut self,
        cx: &mut App,
        build: impl Fn(Sheet, &mut Window, &mut App) -> Sheet + 'static,
    ) {
        gpui_component::WindowExt::open_sheet(self, cx, move |sheet, window, cx| {
            build(Sheet(sheet), window, cx).0
        });
    }

    fn close_dialog(&mut self, cx: &mut App) {
        gpui_component::WindowExt::close_dialog(self, cx);
    }

    fn has_dialog(&mut self, cx: &mut App) -> bool {
        self.has_active_dialog(cx)
    }

    fn has_sheet(&mut self, cx: &mut App) -> bool {
        self.has_active_sheet(cx)
    }
}

#[cfg(test)]
mod tests;
