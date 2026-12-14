//! What opens over a window: dialogs, alerts, sheets and toasts, the root
//! every window is drawn under, and the library set up before the first.
//!
//! The layers sit beside the window's view, not inside it: the root mounts
//! them, so every window is built through [`window_root`], after [`init`].

use crate::{InSelectionScope as _, Layout as _, Paint as _, Scrolls as _, SelectionScope};
use crate::{Named as _, Quiet as _, ShortIcon as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, BoxShadow, Edges, FocusHandle, Pixels, Refineable as _,
    StatefulInteractiveElement as _, anchored, deferred, point, px, relative,
};
use gpui::{
    AnyElement, AnyView, App, AppContext as _, ClickEvent, Context, Entity, Global,
    InteractiveElement as _, IntoElement, ParentElement, Render, RenderOnce, StyleRefinement,
    Styled, Window, div,
};
use std::rc::Rc;
use std::time::Duration;

mod dialog;
mod layer;
pub(crate) mod place;
mod sheet;
mod toasts;

pub use sheet::Sheet;
pub(crate) use toasts::Kind as ToastKind;
pub use toasts::Toast;

pub use dialog::{DialogActions, DialogSize, dialog_actions};

/// Set the library up: its theme, its key bindings, its layers, and the
/// palette in the library's own families, light, until the app installs its
/// fonts and chooses a mode. Runs once, before the first window.
pub fn init(cx: &mut App) {
    gpui_component::init(cx);
    layer::bind_keys(cx);
    crate::menu::bind_keys(cx);
    layer::register(cx);
    // After the dialogs' layer, so toasts are drawn over them.
    toasts::register(cx);
    let theme = gpui_component::Theme::global(cx);
    let (ui, mono) = (theme.font_family.clone(), theme.mono_font_family.clone());
    crate::install(&ui, &mono, cx);
    crate::set_mode(crate::Mode::Light, None, cx);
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

/// A dialog: a modal question or form.
#[derive(IntoElement)]
pub struct Dialog {
    focus: FocusHandle,
    scope: SelectionScope,
    layer: usize,
    /// Opened through the window's layer, rather than drawn in a view's
    /// own tree: only then is it dimmed under.
    managed: bool,
    alert: bool,
    width: Pixels,
    close_button: bool,
    overlay_closable: bool,
    on_ok: Option<Decide>,
    on_close: Option<Closed>,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    content: Option<BuildBody>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

type BuildBody = Rc<dyn Fn(DialogBody, &mut Window, &mut App) -> DialogBody>;
type Decide = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) -> bool>;
type Closed = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A dialog's width unless its role sets one: a question's.
const QUESTION_W: Pixels = px(448.);
/// The room a dialog keeps from the window's edges, and its padding.
const DIALOG_MARGIN: Pixels = px(16.);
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
/// The least room between a dialog's parts.
const PART_GAP_MIN: Pixels = px(8.);
/// How far the close mark stands into the padding, and the least it keeps
/// from the edge.
const CLOSE_IN: Pixels = px(10.);
const CLOSE_EDGE_MIN: Pixels = px(8.);
/// The frame's own line, inside its padding, on each side not tiled.
const FRAME_LINE: Pixels = px(1.);

impl Dialog {
    /// A dialog drawn where it is placed, in a view's own tree.
    pub fn new(cx: &mut App) -> Self {
        Self::with(
            cx.focus_handle(),
            SelectionScope::default(),
            0,
            false,
            false,
        )
    }

    /// A dialog the window's layer opened, `layer` up from the bottom.
    fn opened(focus: FocusHandle, scope: SelectionScope, layer: usize, alert: bool) -> Self {
        Self::with(focus, scope, layer, true, alert)
    }

    fn with(
        focus: FocusHandle,
        scope: SelectionScope,
        layer: usize,
        managed: bool,
        alert: bool,
    ) -> Self {
        Self {
            focus,
            scope,
            layer,
            managed,
            alert,
            width: QUESTION_W,
            close_button: !alert,
            overlay_closable: !alert,
            on_ok: None,
            on_close: None,
            header: None,
            footer: None,
            content: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// With or without the close button in its corner.
    pub fn close_button(mut self, shown: bool) -> Self {
        self.close_button = shown;
        self
    }

    /// Closed or not by a press outside it.
    pub fn overlay_closable(mut self, closable: bool) -> Self {
        // An alert is answered, never pressed away.
        self.overlay_closable = closable && !self.alert;
        self
    }

    /// What Enter runs; `true` closes it.
    pub fn on_ok(
        mut self,
        ok: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_ok = Some(Rc::new(ok));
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

    fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }
}

impl Styled for Dialog {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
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
    let mut insets = window_frame(window);
    if let gpui::Decorations::Client { tiling } = window.window_decorations() {
        let line = |tiled: bool| if tiled { px(0.) } else { FRAME_LINE };
        insets.top += line(tiling.top);
        insets.bottom += line(tiling.bottom);
        insets.left += line(tiling.left);
        insets.right += line(tiling.right);
    }
    insets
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
        let width = self
            .width
            .min((view.width - DIALOG_MARGIN * 2.).max(px(0.)));
        let x = (view.width - width) / 2.;
        let max_height = (view.height - DIALOG_MARGIN * 2. - offset).max(px(0.));
        let animated = !cx.reduce_motion();

        let (font, rem) = (window.text_style().font_size, window.rem_size());
        let side = |length: Option<gpui::DefiniteLength>| {
            length.map_or(DIALOG_MARGIN, |l| l.to_pixels(font, rem))
        };
        let pad = Edges {
            top: side(self.style.padding.top),
            bottom: side(self.style.padding.bottom),
            left: side(self.style.padding.left),
            right: side(self.style.padding.right),
        };

        let ok = self
            .on_ok
            .clone()
            .unwrap_or_else(|| Rc::new(|_, _, _| true));
        let closed = self
            .on_close
            .clone()
            .unwrap_or_else(|| Rc::new(|_, _, _| {}));
        let overlay_closable = self.overlay_closable && topmost;
        let dimmed = self.managed && topmost;
        let trap = self.focus.clone();

        let surface = div()
            .v_flex()
            .id(layer)
            .debug_selector(move || format!("dialog-{layer}"))
            .bg(palette.background)
            .border_1()
            .border_color(palette.border)
            .rounded(palette.radius_lg)
            .min_h_24()
            .pt(pad.top)
            .pb(pad.bottom)
            .gap(pad.top.max(PART_GAP_MIN))
            .map(|mut surface| {
                surface.style().refine(&self.style);
                surface
            })
            .px_0()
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
                        this.child(div().pl(pad.left).pr(pad.right).child(header))
                    })
                    .when_some(self.content, |this, content| {
                        let body = DialogBody::new().gap(pad.bottom).pl(pad.left).pr(pad.right);
                        this.child(content(body, window, cx))
                    })
                    .when(!self.children.is_empty(), |this| {
                        this.child(
                            div().flex_1().overflow_hidden().child(
                                div()
                                    .v_flex()
                                    .size_full()
                                    .pl(pad.left)
                                    .pr(pad.right)
                                    .children(self.children)
                                    .scroll_y_with_bar(),
                            ),
                        )
                    }),
            )
            .when_some(self.footer, |this, footer| {
                this.child(div().pl(pad.left).pr(pad.right).child(footer))
            })
            .when(self.close_button, |this| {
                let top = (pad.top - CLOSE_IN).max(CLOSE_EDGE_MIN);
                let right = (pad.right - CLOSE_IN).max(CLOSE_EDGE_MIN);
                this.child(
                    div().absolute().top(top).right(right).child(dialog_close(
                        crate::action("close")
                            .short_icon()
                            .quiet_icon(false, cx)
                            .icon(crate::glyph(crate::Icon::Close))
                            .named("Close"),
                    )),
                )
            })
            .map(|surface| match animated {
                true => surface
                    .with_animation(
                        "slide-down-shadow",
                        Animation::new(ENTRANCE).with_easing(settle),
                        |surface, delta| surface.shadow(dialog_shadow(delta)),
                    )
                    .in_selection_scope(self.scope),
                false => surface
                    .shadow(dialog_shadow(1.))
                    .in_selection_scope(self.scope),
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
                let closed = closed.clone();
                move |_: &layer::Cancel, window, cx| {
                    layer::Layer::close_dialog(false, window, cx);
                    closed(&ClickEvent::default(), window, cx);
                }
            })
            .on_action({
                let closed = closed.clone();
                move |_: &layer::Confirm, window, cx| {
                    let event = ClickEvent::default();
                    if ok(&event, window, cx) {
                        layer::Layer::close_dialog(true, window, cx);
                        closed(&event, window, cx);
                    }
                }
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
                        if event.button == gpui::MouseButton::Left && overlay_closable {
                            layer::Layer::close_dialog(false, window, cx);
                            closed(&ClickEvent::default(), window, cx);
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
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl DialogBody {
    fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }
}

impl Styled for DialogBody {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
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
        let mut body = div().v_flex().w_full().flex_1();
        body.style().refine(&self.style);
        body.children(self.children)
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

    /// What Enter runs; `true` closes it.
    pub fn on_ok(
        mut self,
        ok: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.dialog = self.dialog.on_ok(ok);
        self
    }

    pub(crate) fn footer(mut self, footer: impl IntoElement) -> Self {
        self.dialog = self.dialog.footer(footer);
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
                                    #[expect(
                                        clippy::disallowed_methods,
                                        reason = "an alert's line under its title, as the library letters it"
                                    )]
                                    let line = div().text_sm();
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
    reason = "a dialog title's own lettering, as the library letters it; a title row sets its own"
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
    toasts::Toasts::shown(window, cx)
}

impl Overlays for Window {
    fn toast(&mut self, toast: Toast, cx: &mut App) {
        toasts::Toasts::push(toast, self, cx);
    }

    fn open_dialog(
        &mut self,
        cx: &mut App,
        build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
    ) {
        layer::Layer::open_dialog(Rc::new(build), false, self, cx);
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
        layer::Layer::open_dialog(Rc::new(build), true, self, cx);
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
