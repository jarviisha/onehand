//! The window's own title bar: a band along the window's top that moves the
//! window when dragged, maximises it on a double click, and, where the app
//! decorates the window, carries the window's controls at its end.
//!
//! Under the compositor's decorations the compositor draws the controls and
//! the bar draws none, nor opens the window's menu.

use super::TITLE_BAND;
use crate::palette::Mix as _;
use crate::{Layout as _, Paint as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Background, ClickEvent, Decorations, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement, Pixels, Refineable as _, RenderOnce,
    StatefulInteractiveElement as _, StyleRefinement, Styled, TitlebarOptions, Window,
    WindowControlArea, WindowOptions, div, linear_color_stop, linear_gradient, px,
};
use std::rc::Rc;

/// How far in from the window's left edge the bar's content starts: past
/// the traffic lights on macOS.
#[cfg(target_os = "macos")]
const BAR_INSET: Pixels = px(80.);
#[cfg(not(target_os = "macos"))]
const BAR_INSET: Pixels = px(12.);

/// How much of the bar's top is its own fill rather than the page's.
const TOP_MIX: f32 = 0.55;

/// Where macOS sets the window's traffic lights.
const TRAFFIC_LIGHTS: Pixels = px(9.);

/// What the close control runs.
type Close = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The window options a window drawing its own title bar opens with: the
/// bar moves the window and answers its double click itself.
pub fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(gpui::point(TRAFFIC_LIGHTS, TRAFFIC_LIGHTS)),
        }),
        app_owns_titlebar_drag: true,
        ..Default::default()
    }
}

/// The window's own title bar: what [`title_bar`] makes.
#[derive(IntoElement)]
pub struct TitleBar {
    style: StyleRefinement,
    children: Vec<AnyElement>,
    on_close_window: Option<Close>,
}

/// A title bar for the caller to fill.
pub fn title_bar() -> TitleBar {
    TitleBar {
        style: StyleRefinement::default(),
        children: Vec::new(),
        on_close_window: None,
    }
}

impl TitleBar {
    /// What its close control runs, in place of removing the window.
    pub fn on_close_window(
        mut self,
        close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close_window = Some(Rc::new(close));
        self
    }
}

impl Styled for TitleBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

/// The bar's fill: its own at the foot, blended toward the page at the top.
fn fill(bar: Hsla, page: Hsla) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(bar.mix_srgb(page, TOP_MIX), 0.),
        linear_color_stop(bar, 1.),
    )
}

/// Whether a press is waiting for the pointer to move before the window does.
struct Moving(bool);

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.palette().clone();
        let decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        let linux = cfg!(target_os = "linux");
        let web = cfg!(target_family = "wasm");
        let moving = window.use_state(cx, |_, _| Moving(false));
        let mut bar = div()
            .id("title-bar")
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(TITLE_BAND)
            .pl(BAR_INSET)
            .border_b_1()
            .border_color(palette.border)
            .bg(fill(palette.sidebar, palette.background));
        bar.style().refine(&self.style);
        div().flex_shrink_0().child(
            bar.on_click(|event, window, _| {
                if event.click_count() == 2 {
                    zoom(window);
                }
            })
            .on_mouse_down_out(window.listener_for(&moving, |moving, _, _, _| moving.0 = false))
            .on_mouse_down(
                MouseButton::Left,
                window.listener_for(&moving, |moving, _, _, _| moving.0 = true),
            )
            .on_mouse_up(
                MouseButton::Left,
                window.listener_for(&moving, |moving, _, _, _| moving.0 = false),
            )
            .on_mouse_move(window.listener_for(&moving, |moving, _, window, _| {
                if moving.0 {
                    moving.0 = false;
                    window.start_window_move();
                }
            }))
            .child(
                div()
                    .id("bar")
                    .h_flex()
                    .h_full()
                    .justify_between()
                    .flex_shrink_0()
                    .flex_1()
                    .when(!web, |this| {
                        this.window_control_area(WindowControlArea::Drag)
                            .when(window.is_fullscreen(), |this| this.pl_3())
                            .when(linux && decorated, |this| {
                                this.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .left_0()
                                        .size_full()
                                        .on_mouse_down(MouseButton::Right, |event, window, _| {
                                            window.show_window_menu(event.position)
                                        }),
                                )
                            })
                    })
                    .children(self.children),
            )
            .child(controls(self.on_close_window, decorated, window)),
        )
    }
}

/// Maximise or restore, as the platform answers a title bar's double click.
fn zoom(window: &mut Window) {
    #[cfg(target_os = "macos")]
    window.titlebar_double_click();
    #[cfg(not(target_os = "macos"))]
    window.zoom_window();
}

/// One of the window's controls.
#[derive(Clone, Copy, PartialEq)]
enum Control {
    Minimize,
    Restore,
    Maximize,
    Close,
}

impl Control {
    fn id(self) -> &'static str {
        match self {
            Self::Minimize => "minimize",
            Self::Restore => "restore",
            Self::Maximize => "maximize",
            Self::Close => "close",
        }
    }

    /// The mark it draws, from the window-control set the window serves.
    fn mark(self) -> &'static str {
        match self {
            Self::Minimize => "icons/window-minimize.svg",
            Self::Restore => "icons/window-restore.svg",
            Self::Maximize => "icons/window-maximize.svg",
            Self::Close => "icons/window-close.svg",
        }
    }

    fn area(self) -> WindowControlArea {
        match self {
            Self::Minimize => WindowControlArea::Min,
            Self::Restore | Self::Maximize => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }
}

/// A control's fill and ink under the pointer, and its fill pressed.
fn control_look(control: Control, palette: &crate::Palette) -> (Hsla, Hsla, Hsla) {
    match control {
        Control::Close => (
            palette.danger,
            palette.danger_foreground,
            palette.danger_active,
        ),
        _ => (
            palette.secondary_hover,
            palette.secondary_foreground,
            palette.secondary_active,
        ),
    }
}

fn control(control: Control, close: Option<Close>, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.palette();
    let (hover, ink, pressed) = control_look(control, &palette);
    div()
        .id(control.id())
        .debug_selector(move || format!("window-control-{}", control.id()))
        .flex()
        .w(TITLE_BAND)
        .h_full()
        .flex_shrink_0()
        .justify_center()
        .content_center()
        .items_center()
        .text_color(palette.foreground)
        .hover(move |style| style.bg(hover).text_color(ink))
        .active(move |style| style.bg(pressed).text_color(ink))
        .when(cfg!(target_os = "windows"), |this| {
            this.window_control_area(control.area())
        })
        .when(cfg!(target_os = "linux"), |this| {
            this.on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                match control {
                    Control::Minimize => window.minimize_window(),
                    Control::Restore | Control::Maximize => window.zoom_window(),
                    Control::Close => match &close {
                        Some(close) => close(&ClickEvent::default(), window, cx),
                        None => window.remove_window(),
                    },
                }
            })
        })
        .child(crate::glyph_at(control.mark()).at(crate::button::ICON_S))
}

/// The window's controls: none on macOS, nor where the compositor decorates
/// the window and so draws its own; else those the window manager honours,
/// close always.
fn controls(close: Option<Close>, decorated: bool, window: &mut Window) -> AnyElement {
    let none = || div().id("window-controls").into_any_element();
    if cfg!(target_os = "macos") || cfg!(target_family = "wasm") {
        return none();
    }
    if cfg!(target_os = "linux") && !decorated {
        return none();
    }
    let supported = window.window_controls();
    let size = match window.is_maximized() {
        true => Control::Restore,
        false => Control::Maximize,
    };
    let shown = [
        supported.minimize.then_some(Control::Minimize),
        supported.maximize.then_some(size),
        Some(Control::Close),
    ];
    ControlRow {
        controls: shown.into_iter().flatten().collect(),
        close,
    }
    .into_any_element()
}

/// The row the controls stand in.
#[derive(IntoElement)]
struct ControlRow {
    controls: Vec<Control>,
    close: Option<Close>,
}

impl RenderOnce for ControlRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let close = self.close;
        div()
            .id("window-controls")
            .h_flex()
            .items_center()
            .flex_shrink_0()
            .h_full()
            .children(
                self.controls
                    .into_iter()
                    .map(|c| control(c, close.clone(), cx)),
            )
    }
}

#[cfg(test)]
mod tests;
