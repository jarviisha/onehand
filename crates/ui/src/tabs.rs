//! Tabs: one of several and the list they stand in, the select that names one
//! of several and opens the rest, and the cross that closes one.

use crate::Layout as _;
use crate::Named as _;
use crate::Quiet as _;
use crate::Short as _;
use crate::ShortIcon as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Rems, SharedString,
    StatefulInteractiveElement as _, Styled as _, rems,
};

use std::cell::Cell;
use std::rc::Rc;

/// A tab never grows past this; a longer name truncates and says itself in
/// full on hover.
const TAB_MAX_W: Rems = rems(10.);
/// A width a view measures of one of its boxes, as last laid out, and reads on
/// the next frame.
pub type Measured = Rc<Cell<Rems>>;

/// A width not measured yet: wider than anything, so the first frame draws as
/// though there were room.
pub fn unmeasured() -> Measured {
    Rc::new(Cell::new(rems(f32::INFINITY)))
}

/// Measure the width of the box this is put in into `into`, and redraw `view`
/// when it changes: the view reads it on the next frame. Put it in a
/// `relative` box that takes its width from its parent, never from what it
/// holds, or the measurement feeds itself.
pub fn measure_width<T: 'static>(
    into: Measured,
    view: gpui::WeakEntity<T>,
) -> impl gpui::IntoElement {
    gpui::canvas(
        move |bounds, window, cx| {
            let width = rems(bounds.size.width / window.rem_size());
            if into.replace(width) != width {
                // Prepaint runs inside the view's own frame; notifying from it
                // directly would update an entity already being updated.
                cx.defer(move |cx| {
                    let _ = view.update(cx, |_, cx| cx.notify());
                });
            }
        },
        |_, _: (), _, _| {},
    )
    .absolute()
    .size_full()
}

/// A strip's select (the Workbench's modes, when narrow; the Editor's open
/// file): a ghost button naming the current one and the picker's caret, at a
/// strip's size and capped like a tab, saying `hint` in full on hover. The
/// caller hangs what it opens on it: the modes' menu, the project's tree.
pub fn tab_select(
    id: &'static str,
    label: gpui::SharedString,
    hint: gpui::SharedString,
    cx: &gpui::App,
) -> crate::Action {
    crate::action(id)
        .quiet(cx)
        .short()
        .gives_way_to(TAB_MAX_W)
        .tooltip(hint)
        .dropdown_caret(true)
        // Children and not `label`, so it truncates; named here instead.
        .accessibility_label(label.clone())
        .child(gpui::div().min_w_0().truncate().child(label))
}

/// One tab of several, made by [`tab`].
#[derive(IntoElement)]
pub struct Tab {
    press: crate::Action,
    name: SharedString,
    chosen: bool,
    count: Option<usize>,
}

/// A tab named `name`, `chosen` while its content shows: a button at a small
/// control's height, muted, the chosen one on the selected fill in the content
/// ink. A name past [`TAB_MAX_W`] is cut and said whole on hover.
pub fn tab(id: impl Into<ElementId>, name: impl Into<SharedString>, chosen: bool) -> Tab {
    let name = name.into();
    Tab {
        press: crate::action(id)
            .tab(chosen)
            .short()
            .gives_way_to(TAB_MAX_W)
            .label(name.clone()),
        name,
        chosen,
        count: None,
    }
}

impl Tab {
    /// How many of what it names there are, after the name.
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }

    /// Shows its content.
    pub fn on_click(
        mut self,
        press: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static,
    ) -> Self {
        self.press = self.press.on_click(press);
        self
    }

    /// Findable by `selector` in a test's window.
    pub fn debug_selector(mut self, selector: impl FnOnce() -> String) -> Self {
        self.press = self.press.debug_selector(selector);
        self
    }
}

impl gpui::RenderOnce for Tab {
    fn render(self, _: &mut gpui::Window, cx: &mut App) -> impl gpui::IntoElement {
        let Self {
            press,
            name,
            chosen,
            count,
        } = self;
        press.when_some(count, |press, n| {
            press.accessibility_label(format!("{name}, {n}")).child(
                gpui::div()
                    .flex_none()
                    .text_xs()
                    .text_color(crate::row_muted(chosen, cx))
                    .child(n.to_string()),
            )
        })
    }
}

/// Tabs side by side, said to be a list of them. The caller lays them out.
pub fn tab_list(id: impl Into<ElementId>) -> gpui::Stateful<gpui::Div> {
    gpui::div()
        .id(id)
        .role(gpui::Role::TabList)
        .h_flex()
        .items_center()
        .gap_1()
}

/// The cross closing a tab, always shown, its glyph muted. The caller's press
/// should stop the click there, or it also picks the tab it closes.
pub fn tab_close(id: impl Into<ElementId>, hint: &'static str, cx: &App) -> crate::Action {
    crate::action(id)
        .quiet_icon(false, cx)
        .short_icon()
        .icon(crate::Icon::Close)
        .named(hint)
}

#[cfg(test)]
mod tests;
