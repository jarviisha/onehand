//! What opens over a window: dialogs, alerts, sheets and toasts, the root
//! every window is drawn under, and the parts set up before the first.
//!
//! The layers sit beside the window's view, not inside it: the root mounts
//! them, so every window is built through [`window_root`], after [`init`].

use crate::{Layout as _, Paint as _, Scrolls as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, BoxShadow, Edges, FocusHandle, Pixels,
    StatefulInteractiveElement as _, anchored, deferred, point, px, relative,
};
use gpui::{
    AnyElement, AnyView, App, AppContext as _, ClickEvent, Entity, Global, InteractiveElement as _,
    IntoElement, ParentElement, Render, RenderOnce, Styled, Window, div,
};
use std::rc::Rc;
use std::time::Duration;

mod dialog;
mod frame;
#[cfg(test)]
pub(crate) use frame::Drawn;
mod layer;
pub(crate) mod place;
mod root;
mod sheet;
mod title_bar;
mod toasts;

pub use sheet::Sheet;
pub use title_bar::{TitleBar, title_bar, window_options};
pub(crate) use toasts::Kind as ToastKind;
pub use toasts::Toast;

pub use dialog::{DialogActions, DialogRole, dialog_actions};

/// Set the parts up: their key bindings, the desktop's wish for less motion,
/// and the palette in the system's families, light, until the app installs
/// its fonts and chooses a mode. Runs once, before the first window.
pub fn init(cx: &mut App) {
    crate::field::bind_keys(cx);
    layer::bind_keys(cx);
    crate::menu::bind_keys(cx);
    root::bind_keys(cx);
    crate::selection::register(cx);
    crate::tooltip::forget_closed(cx);
    crate::motion::follow(cx);
    let (ui, mono) = crate::fonts::system(cx);
    crate::install(&ui, &mono, cx);
    crate::set_mode(crate::Mode::Light, None, cx);
}

/// The root a window's `view` is drawn under: the dialog, sheet and toast
/// layers over it, the window's frame and selection round it, and a key
/// released heard as [`hear_key_up`] asks.
pub fn window_root(
    view: AnyView,
    window: &mut Window,
    cx: &mut App,
) -> Entity<impl Render + use<>> {
    cx.new(|cx| root::Root::new(view, window, cx))
}

/// The view a window's root draws, given the root a window holds; none for a
/// window not built through [`window_root`].
pub fn root_view(root: AnyView, cx: &App) -> Option<AnyView> {
    let root = root.downcast::<root::Root>().ok()?;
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
        let view = view(window, cx).into();
        root::Root::new(view, window, cx)
    })
    .into()
}

/// The padding the window's frame draws round its content, which a part
/// sized against the window takes off.
pub fn window_frame(window: &Window) -> gpui::Edges<gpui::Pixels> {
    frame::insets(window.window_decorations(), window.client_inset())
}

/// What a key released anywhere in a window runs, with the window's view.
struct KeyUpHook(fn(&AnyView, &gpui::KeyUpEvent, &mut App));

impl Global for KeyUpHook {}

/// Run `heard` on every key released in any window, wherever focus went in
/// between.
pub fn hear_key_up(cx: &mut App, heard: fn(&AnyView, &gpui::KeyUpEvent, &mut App)) {
    cx.set_global(KeyUpHook(heard));
}

/// A dialog: a modal question or form.
#[derive(IntoElement)]
pub struct Dialog {
    focus: FocusHandle,
    layer: usize,
    /// Opened through the window's layer, rather than drawn in a view's
    /// own tree: only then is it dimmed under.
    managed: bool,
    alert: bool,
    role: DialogRole,
    /// Whether Enter anywhere but on a control answers an alert with its
    /// primary rather than closing it.
    enter_answers: bool,
    /// Whether what was written in it would be lost with it, asked as it is
    /// about to close.
    keeps: Option<Keeps>,
    on_close: Option<Closed>,
    header: Option<AnyElement>,
    foot: Option<DialogActions>,
    content: Option<BuildBody>,
    children: Vec<AnyElement>,
}

type BuildBody = Rc<dyn Fn(DialogBody, &mut Window, &mut App) -> DialogBody>;
type Keeps = Rc<dyn Fn(&App) -> bool>;
type Closed = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Leave = Rc<dyn Fn(&mut Window, &mut App)>;

/// The room a dialog keeps from the window's edges.
const DIALOG_MARGIN: Pixels = px(16.);
/// A dialog's padding, and the room between its parts.
const DIALOG_PAD: gpui::Rems = gpui::rems(1.);
/// How much lower each dialog stands than the one under it.
const LAYER_STEP: Pixels = px(16.);
/// The band along the window's top a press on a dialog's dim passes through,
/// to move the window: the title bar's height.
const TITLE_BAND: Pixels = px(34.);
/// A dialog's entrance.
const ENTRANCE: Duration = layer::SETTLE;
/// The ink of a dialog's two shadows at rest.
const DIALOG_SHADOW_INK: f32 = 0.1;
/// Its far shadow: how far down, how soft, how much drawn in.
const FAR_DROP: Pixels = px(20.);
const FAR_BLUR: Pixels = px(25.);
const FAR_SPREAD: Pixels = px(-5.);
/// Its near shadow.
const NEAR_DROP: Pixels = px(8.);
const NEAR_BLUR: Pixels = px(10.);
const NEAR_SPREAD: Pixels = px(-6.);
impl Dialog {
    /// A dialog playing `role`, drawn where it is placed, in a view's own tree.
    pub fn new(role: DialogRole, cx: &mut App) -> Self {
        Self::with(role, cx.focus_handle(), 0, false, false)
    }

    /// A dialog the window's layer opened, `layer` up from the bottom.
    fn opened(role: DialogRole, focus: FocusHandle, layer: usize, alert: bool) -> Self {
        Self::with(role, focus, layer, true, alert)
    }

    fn with(
        role: DialogRole,
        focus: FocusHandle,
        layer: usize,
        managed: bool,
        alert: bool,
    ) -> Self {
        Self {
            focus,
            layer,
            managed,
            alert,
            role,
            enter_answers: false,
            keeps: None,
            on_close: None,
            header: None,
            foot: None,
            content: None,
            children: Vec::new(),
        }
    }

    /// Holding a long text that is lost with it: while `written`, Escape, the
    /// close mark and the action that dismisses it ask before it goes.
    pub fn keeps(mut self, written: impl Fn(&App) -> bool + 'static) -> Self {
        self.keeps = Some(Rc::new(written));
        self
    }

    /// What closing it runs, by Escape or its close button.
    pub fn on_close(
        mut self,
        close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }

    /// Its body, drawn by `content`.
    pub fn content(
        mut self,
        content: impl Fn(DialogBody, &mut Window, &mut App) -> DialogBody + 'static,
    ) -> Self {
        self.content = Some(Rc::new(content));
        self
    }

    /// Its actions, in their one order, along its foot, at its role's size.
    pub fn actions(mut self, actions: DialogActions) -> Self {
        self.foot = Some(actions);
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

/// The two shadows a dialog stands on, `delta` of their ink.
#[expect(
    clippy::disallowed_methods,
    reason = "a shadow is black thinned, the one colour a shadow is made of"
)]
fn dialog_shadow(delta: f32) -> Vec<BoxShadow> {
    let ink = gpui::black().alpha(DIALOG_SHADOW_INK * delta);
    vec![
        BoxShadow {
            color: ink,
            offset: point(px(0.), FAR_DROP),
            blur_radius: FAR_BLUR,
            spread_radius: FAR_SPREAD,
            inset: false,
        },
        BoxShadow {
            color: ink,
            offset: point(px(0.), NEAR_DROP),
            blur_radius: NEAR_BLUR,
            spread_radius: NEAR_SPREAD,
            inset: false,
        },
    ]
}

/// The entrance's curve, CSS's `cubic-bezier(1/3, 0.72, 2/3, 1)`: its time
/// runs straight, so the curve is its second coordinate alone.
fn settle(t: f32) -> f32 {
    let u = 1. - t;
    3. * u * u * t * 0.72 + 3. * u * t * t + t * t * t
}

/// The room inside the window's frame, its shadow and its line both taken
/// off, for a part laid flush against the frame.
fn frame_content(window: &Window) -> Edges<Pixels> {
    frame::content_insets(window.window_decorations(), window.client_inset())
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.palette().clone();
        let layer = self.layer;
        let topmost = layer + 1 == layer::Layer::dialogs(window, cx);
        let frame = window_frame(window);
        #[expect(
            clippy::disallowed_methods,
            reason = "a dialog floats over the whole window and is sized against it"
        )]
        let viewport = window.viewport_size();
        let view = viewport - gpui::size(frame.left + frame.right, frame.top + frame.bottom);
        let offset = LAYER_STEP * layer as f32;
        let y = view.height / 10. + offset;
        let width = self.role.width(view.width, window.rem_size());
        let x = (view.width - width) / 2.;
        let max_height = (view.height - DIALOG_MARGIN * 2. - offset).max(px(0.));
        let animated = !cx.reduce_motion();

        let pad = DIALOG_PAD.to_pixels(window.rem_size());

        let closed = self
            .on_close
            .clone()
            .unwrap_or_else(|| Rc::new(|_, _, _| {}));
        // Escape, the close mark and a press beside it.
        let leave: Leave = {
            let keeps = self.keeps.clone();
            Rc::new(move |window, cx| {
                let closed = closed.clone();
                dialog::unless_written(&keeps, window, cx, move |window, cx| {
                    layer::Layer::close_dialog(false, window, cx);
                    closed(&ClickEvent::default(), window, cx);
                });
            })
        };
        let pressed_away = !self.alert && self.role.is_read() && topmost;
        let foot = self
            .foot
            .map(|foot| foot.sized(self.role.controls()).guarded(&self.keeps));
        let answers = dialog::Answers::of(foot.as_ref(), self.alert, self.enter_answers);
        let dimmed = self.managed && topmost;
        let trap = self.focus.clone();

        let surface = div()
            .v_flex()
            .id(layer)
            .debug_selector(move || format!("dialog-{layer}"))
            .bg(palette.popover)
            .border_1()
            .border_color(palette.border)
            .rounded(palette.radius_lg)
            .min_h_24()
            .py(pad)
            .gap(pad)
            .occlude()
            .w(width)
            .max_h(max_height)
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .overflow_hidden()
                    .gap_y_2()
                    .when_some(self.header, |this, header| {
                        this.child(div().px(pad).child(header))
                    })
                    .when_some(self.content, |this, content| {
                        let body = DialogBody::new(pad);
                        this.child(content(body, window, cx))
                    })
                    .when(!self.children.is_empty(), |this| {
                        this.child(
                            div().flex_1().overflow_hidden().child(
                                div()
                                    .v_flex()
                                    .size_full()
                                    .px(pad)
                                    .children(self.children)
                                    .scroll_y_with_bar(),
                            ),
                        )
                    }),
            )
            .when_some(foot, |this, foot| this.child(div().px(pad).child(foot)))
            .map(|surface| match animated {
                true => surface
                    .with_animation(
                        "slide-down-shadow",
                        Animation::new(ENTRANCE).with_easing(settle),
                        |surface, delta| surface.shadow(dialog_shadow(delta)),
                    )
                    .into_any_element(),
                false => surface.shadow(dialog_shadow(1.)).into_any_element(),
            });

        let at = move |delta: f32| point(frame.left + x, frame.top + y * delta);
        let popup = place::placed(at(1.), DIALOG_MARGIN).child(surface);
        let popup = match animated {
            true => popup
                .with_animation(
                    "slide-down",
                    Animation::new(ENTRANCE).with_easing(settle),
                    move |popup, delta| popup.at(at(delta)),
                )
                .into_any_element(),
            false => popup.into_any_element(),
        };

        let host = div()
            .id(("dialog-host", layer))
            .absolute()
            .top_0()
            .left_0()
            .w(viewport.width)
            .h(viewport.height)
            .role(match self.alert {
                true => gpui::Role::AlertDialog,
                false => gpui::Role::Dialog,
            })
            .track_focus(&self.focus)
            .key_context(layer::DIALOG)
            .on_action({
                let leave = leave.clone();
                move |_: &layer::Cancel, window, cx| leave(window, cx)
            })
            .on_action({
                let trap = trap.clone();
                move |_: &layer::Confirm, window, cx| answers.hear(&trap, window, cx)
            })
            .on_action({
                let trap = trap.clone();
                move |_: &layer::FocusNext, window, cx| layer::advance(&trap, true, window, cx)
            })
            .on_action(move |_: &layer::FocusPrev, window, cx| {
                layer::advance(&trap, false, window, cx)
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .on_any_mouse_down(move |event, window, cx| {
                        if event.position.y < TITLE_BAND {
                            return;
                        }
                        cx.stop_propagation();
                        if event.button == gpui::MouseButton::Left && pressed_away {
                            leave(window, cx);
                        }
                    })
                    .child(
                        div()
                            .absolute()
                            .size_full()
                            .window_control_area(gpui::WindowControlArea::Drag)
                            .when(dimmed, |dim| dim.bg(palette.overlay)),
                    ),
            )
            .child(popup);

        let layer_box = div()
            .id("dialog")
            .occlude()
            .w(view.width)
            .h(view.height)
            .child(
                deferred(anchored().position(point(px(0.), px(0.))).child(host))
                    .with_priority(10 + layer),
            );
        let layer_box = match animated {
            true => layer_box
                .with_animation(
                    "fade-in",
                    Animation::new(ENTRANCE).with_easing(settle),
                    |layer, delta| layer.opacity(delta),
                )
                .into_any_element(),
            false => layer_box.into_any_element(),
        };
        anchored()
            .position(point(frame.left, frame.top))
            .snap_to_window()
            .child(layer_box)
    }
}

/// A dialog's body: what its `content` fills.
pub struct DialogBody {
    pad: Pixels,
    shrinks: bool,
    children: Vec<AnyElement>,
}

impl DialogBody {
    fn new(pad: Pixels) -> Self {
        Self {
            pad,
            shrinks: false,
            children: Vec::new(),
        }
    }
}

impl ParentElement for DialogBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl IntoElement for DialogBody {
    type Element = gpui::Div;

    fn into_element(self) -> Self::Element {
        div()
            .v_flex()
            .w_full()
            .flex_1()
            .gap(self.pad)
            .px(self.pad)
            .when(self.shrinks, |body| body.min_h_0())
            .children(self.children)
    }
}

/// An alert: a dialog asking one thing, answered by its buttons.
pub struct Alert {
    dialog: Dialog,
    title: Option<AnyElement>,
    description: Option<gpui::SharedString>,
}

impl Alert {
    /// Its title, in the dialog title's lettering: an alert asks one thing
    /// and has no close mark, since it is answered.
    pub fn title(mut self, words: impl Into<gpui::SharedString>) -> Self {
        self.title = Some(crate::surface_title(words.into()).into_any_element());
        self
    }

    /// The line under its title.
    pub fn description(mut self, words: impl Into<gpui::SharedString>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Answered with its primary action by Enter, unless a control holds the
    /// keyboard; without it, Enter puts the alert away as its dismissing
    /// action does.
    pub fn enter_answers(mut self) -> Self {
        self.dialog.enter_answers = true;
        self
    }

    /// Its actions, in their one order, along its foot.
    pub fn actions(mut self, actions: DialogActions) -> Self {
        self.dialog = self.dialog.actions(actions);
        self
    }

    /// The dialog it is drawn as: its title and line over its children.
    fn into_dialog(self, cx: &App) -> Dialog {
        let Self {
            mut dialog,
            title,
            description,
        } = self;
        if title.is_some() || description.is_some() {
            let muted = cx.palette().muted_foreground;
            dialog.header = Some(
                div()
                    .v_flex()
                    .gap_2()
                    .child(
                        div().h_flex().gap_2().items_start().child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .when_some(title, |this, title| {
                                    this.child(dialog_title().child(title))
                                })
                                .when_some(description, |this, words| {
                                    let line = div().text_size(crate::tokens::CHROME_TEXT);
                                    this.child(line.text_color(muted).child(words))
                                }),
                        ),
                    )
                    .into_any_element(),
            );
        }
        dialog
    }
}

impl ParentElement for Alert {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.dialog.extend(elements)
    }
}

/// A dialog's title, as its title row holds it.
#[expect(
    clippy::disallowed_methods,
    reason = "a dialog title's own lettering, as gpui-component 0.8.0 lettered it; a title row sets its own"
)]
pub(crate) fn dialog_title() -> gpui::Stateful<gpui::Div> {
    div()
        .id("dialog-title")
        .text_base()
        .font_semibold()
        .line_height(relative(1.25))
}

/// `control`, closing the dialog it stands in when pressed, as Escape does.
pub(crate) fn dialog_close(control: impl IntoElement) -> AnyElement {
    DialogClose(control.into_any_element()).into_any_element()
}

#[derive(IntoElement)]
struct DialogClose(AnyElement);

impl RenderOnce for DialogClose {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let anchor = layer::Anchor::new("dialog-close-anchor", window, cx);
        div()
            .id("dialog-close")
            .size_full()
            .child(anchor.element())
            .child(self.0)
            .on_click(move |_, window, cx| anchor.send(&layer::Cancel, window, cx))
    }
}

/// Hearing the dialog's confirm key on a part inside it.
pub trait OnDialogConfirm: gpui::InteractiveElement + Sized {
    /// What the dialog's confirm key, pressed while this part holds the
    /// keyboard, runs.
    fn on_dialog_confirm(self, heard: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_action(move |_: &layer::Confirm, window, cx| heard(window, cx))
    }
}

impl<E: gpui::InteractiveElement> OnDialogConfirm for E {}

/// What opens over a window.
pub trait Overlays {
    /// Show `toast` in the window's toast layer.
    fn toast(&mut self, toast: Toast, cx: &mut App);

    /// Open the dialog `build` makes, playing `role`.
    fn open_dialog(
        &mut self,
        role: DialogRole,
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
    toasts::Toasts::shown(window, cx)
}

impl Overlays for Window {
    fn toast(&mut self, toast: Toast, cx: &mut App) {
        toasts::Toasts::push(toast, self, cx);
    }

    fn open_dialog(
        &mut self,
        role: DialogRole,
        cx: &mut App,
        build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
    ) {
        layer::Layer::open_dialog(Rc::new(build), role, false, self, cx);
    }

    fn open_alert(
        &mut self,
        cx: &mut App,
        build: impl Fn(Alert, &mut Window, &mut App) -> Alert + 'static,
    ) {
        let build = move |dialog: Dialog, window: &mut Window, cx: &mut App| {
            let alert = Alert {
                dialog,
                title: None,
                description: None,
            };
            build(alert, window, cx).into_dialog(cx)
        };
        layer::Layer::open_dialog(Rc::new(build), DialogRole::Question, true, self, cx);
    }

    fn open_sheet(
        &mut self,
        cx: &mut App,
        build: impl Fn(Sheet, &mut Window, &mut App) -> Sheet + 'static,
    ) {
        layer::Layer::open_sheet(Rc::new(build), self, cx);
    }

    fn close_dialog(&mut self, cx: &mut App) {
        layer::Layer::close_dialog(false, self, cx);
    }

    fn has_dialog(&mut self, cx: &mut App) -> bool {
        layer::Layer::has_dialog(self, cx)
    }

    fn has_sheet(&mut self, cx: &mut App) -> bool {
        layer::Layer::has_sheet(self, cx)
    }
}

#[cfg(test)]
mod tests;
