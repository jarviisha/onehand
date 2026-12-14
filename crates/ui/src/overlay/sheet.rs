//! A sheet: a panel sliding in from the window's right over a dim, its
//! title and close along its top, its body scrolling under them.

use super::{DIALOG_MARGIN, TITLE_BAND, frame_content, layer};
use crate::{InSelectionScope as _, Layout as _, Paint as _, Scrolls as _, SelectionScope};
use crate::{Named as _, Quiet as _, ShortIcon as _};
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement, Pixels, RenderOnce, Styled as _, Window, anchored, div, point, px,
};
use std::time::Duration;

/// A sheet's width unless set.
const SHEET_W: Pixels = px(350.);
/// A sheet's entrance, and how far it slides in.
const SHEET_ENTRANCE: Duration = Duration::from_millis(150);
const SHEET_TRAVEL: Pixels = px(100.);

/// A sheet sliding in from the window's side.
pub struct Sheet {
    focus: FocusHandle,
    scope: SelectionScope,
    title: Option<AnyElement>,
    pub(super) size: gpui::DefiniteLength,
    children: Vec<AnyElement>,
}

impl Sheet {
    pub(super) fn new(focus: FocusHandle, scope: SelectionScope) -> Self {
        Self {
            focus,
            scope,
            title: None,
            size: SHEET_W.into(),
            children: Vec::new(),
        }
    }

    /// Its title.
    pub fn title(mut self, title: impl IntoElement) -> Self {
        self.title = Some(title.into_any_element());
        self
    }

    /// `size` across, in from the side it slides from.
    pub fn size(mut self, size: impl Into<gpui::DefiniteLength>) -> Self {
        self.size = size.into();
        self
    }
}

impl ParentElement for Sheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl IntoElement for Sheet {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        SheetFrame(self).into_any_element()
    }
}

#[derive(IntoElement)]
struct SheetFrame(Sheet);

impl RenderOnce for SheetFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let sheet = self.0;
        let palette = cx.palette().clone();
        let insets = frame_content(window);
        #[expect(
            clippy::disallowed_methods,
            reason = "a sheet stands over the whole window and is sized against it"
        )]
        let viewport = window.viewport_size();
        let size = viewport - gpui::size(insets.left + insets.right, insets.top + insets.bottom);
        let surface = div()
            .v_flex()
            .id("sheet-content")
            .absolute()
            .occlude()
            .bg(palette.background)
            .border_color(palette.border)
            .shadow_xl()
            .w(sheet.size)
            .top(TITLE_BAND)
            .right_0()
            .bottom_0()
            .border_l_1()
            .child(
                div()
                    .h_flex()
                    .justify_between()
                    .pl_4()
                    .pr_3()
                    .py_2()
                    .w_full()
                    .font_semibold()
                    .child(sheet.title.unwrap_or_else(|| div().into_any_element()))
                    .child(
                        crate::action("close")
                            .short_icon()
                            .quiet_icon(false, cx)
                            .icon(crate::glyph(crate::Icon::Close))
                            .named("Close")
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(layer::Cancel), cx);
                            }),
                    ),
            )
            .child(
                div().flex_1().overflow_hidden().child(
                    div()
                        .v_flex()
                        .size_full()
                        .pl(DIALOG_MARGIN)
                        .pr(DIALOG_MARGIN)
                        .children(sheet.children)
                        .scroll_y_with_bar(),
                ),
            )
            .with_animation("slide", Animation::new(SHEET_ENTRANCE), |this, delta| {
                this.right(-SHEET_TRAVEL + SHEET_TRAVEL * delta)
            })
            .in_selection_scope(sheet.scope);
        let trap = sheet.focus.clone();
        anchored().position(point(px(0.), px(0.))).child(
            div()
                .id("sheet-host")
                .absolute()
                .top(insets.top)
                .left(insets.left)
                .w(size.width)
                .h(size.height)
                .key_context(layer::SHEET)
                .track_focus(&sheet.focus)
                .on_action(|_: &layer::Cancel, window, cx| {
                    cx.propagate();
                    layer::Layer::close_sheet(window, cx);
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
                        .occlude()
                        .w(size.width)
                        .h(size.height)
                        .bg(palette.overlay),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .on_any_mouse_down(|event, window, cx| {
                            cx.stop_propagation();
                            if event.button == gpui::MouseButton::Left {
                                layer::Layer::close_sheet(window, cx);
                            }
                        }),
                )
                .child(surface),
        )
    }
}
