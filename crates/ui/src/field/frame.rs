//! The frame a box is drawn in: its fill, edge and corner, its paddings at
//! its size, what leads and ends it, the clear mark, a locked box's look,
//! and the menu a right-click opens.

use super::state::{FieldState, keys};
use crate::Paint as _;
use crate::menu::{ContextMenu as _, Menu, menu_item};
use gpui::Refineable as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Entity, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, Pixels, Rems, RenderOnce, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, px, rems,
};
use std::rc::Rc;

/// Every box's line, whatever the size of its words.
const LINE: Rems = rems(1.25);
/// A small box's paddings and the gap to what leads or ends it.
const SMALL_PAD_X: Pixels = px(8.);
const SMALL_PAD_Y: Pixels = px(2.);
const SMALL_GAP: Pixels = px(4.);
/// A box at its own size: paddings and gap.
const PAD_X: Pixels = px(10.);
const PAD_Y: Pixels = px(8.);
const GAP: Pixels = px(6.);
/// The clear mark's glyph.
const CLEAR: Rems = rems(0.75);
/// A locked box's frame and what it holds, against an open one.
const LOCKED: f32 = 0.5;

/// What a paste into an area runs first; `true` keeps the text out.
type Paste = Rc<dyn Fn(&ClipboardItem, &mut Window, &mut App) -> bool>;

/// A left press on the frame: one the words did not take puts the caret
/// at the nearest place, so a box's padding and an area's room below its
/// rows act as its words do. A locked box takes none.
fn press(
    state: &Entity<FieldState>,
    locked: bool,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let state = state.clone();
    move |event, window, cx| {
        if locked {
            cx.stop_propagation();
            return;
        }
        state.update(cx, |state, cx| {
            if !std::mem::take(&mut state.took_press) {
                state.press(event, window, cx);
            }
        });
    }
}

/// Tell `state` whether it is locked, as the frame drawing it says.
fn lock(state: &Entity<FieldState>, locked: bool, cx: &mut App) {
    state.update(cx, |state, cx| {
        if state.disabled != locked {
            state.disabled = locked;
            cx.notify();
        }
    });
}

/// A box's right-click menu: Cut, Copy, Paste, Select All, each as its key.
fn edit_menu(
    state: &Entity<FieldState>,
) -> impl Fn(Menu, &mut Window, &mut crate::menu::MenuCx) -> Menu + 'static {
    let state = state.clone();
    move |menu, _, cx| {
        let field = state.read(cx);
        let open = !field.disabled;
        let copyable = field.copyable().is_some();
        let focus = field.focus_handle_ref().clone();
        let row = |label: &'static str, action: Rc<dyn gpui::Action>, live: bool| {
            let focus = focus.clone();
            menu_item(label)
                .still(!live)
                .on_click(move |_, window, cx| {
                    window.focus(&focus, cx);
                    focus.dispatch_action(action.as_ref(), window, cx);
                })
        };
        menu.item(row("Cut", Rc::new(keys::Cut), open && copyable))
            .item(row("Copy", Rc::new(keys::Copy), copyable))
            .item(row("Paste", Rc::new(keys::Paste), open))
            .separator()
            .item(row("Select All", Rc::new(keys::SelectAll), true))
    }
}

/// A box of one line drawn: what [`text_input`](super::text_input) and
/// [`search_input`](super::search_input) make.
#[derive(IntoElement)]
pub struct Field {
    state: Entity<FieldState>,
    small: bool,
    framed: bool,
    locked: bool,
    clear: bool,
    lead: Option<AnyElement>,
    end: Option<AnyElement>,
    style: StyleRefinement,
}

impl Field {
    pub(crate) fn new(state: Entity<FieldState>) -> Self {
        Self {
            state,
            small: false,
            framed: true,
            locked: false,
            clear: false,
            lead: None,
            end: None,
            style: StyleRefinement::default(),
        }
    }

    /// At the small size: the size the dense rows and the forms take.
    pub(crate) fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// `lead` before its words.
    pub(crate) fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }

    /// Its fill, edge and corner left off, for a box a bar's own lines frame
    /// (the Issues tab's filter bar).
    pub fn unframed(mut self) -> Self {
        self.framed = false;
        self
    }

    /// `end` after its words, before any clear mark.
    pub(crate) fn end(mut self, end: impl IntoElement) -> Self {
        self.end = Some(end.into_any_element());
        self
    }

    /// The key that reaches it, shown at its end.
    pub fn key_at_end(mut self, key: gpui::Keystroke) -> Self {
        self.end = Some(crate::key_cap(key).into_any_element());
        self
    }

    /// A clear mark at its end, for a box a person empties often.
    pub fn with_clear(mut self) -> Self {
        self.clear = true;
        self
    }

    /// A search with no clear mark, where the bar it sits in clears it
    /// another way.
    pub fn without_clear(mut self) -> Self {
        self.clear = false;
        self
    }
}

impl Styled for Field {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl crate::Locked for Field {
    fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

impl RenderOnce for Field {
    #[expect(
        clippy::disallowed_methods,
        reason = "a box letters its words as gpui-component 0.8.0's did, and its clear mark is a press that acts"
    )]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        lock(&self.state, self.locked, cx);
        let p = cx.palette();
        let (pad_x, pad_y, gap) = match self.small {
            true => (SMALL_PAD_X, SMALL_PAD_Y, SMALL_GAP),
            false => (PAD_X, PAD_Y, GAP),
        };
        let field = self.state.read(cx);
        let clear = (self.clear && !self.locked && field.text.len() > 0).then(|| {
            let state = self.state.clone();
            let ink = p.foreground;
            div()
                .id("clear")
                .cursor_pointer()
                .text_color(ink.opacity(0.9))
                .hover(move |style| style.text_color(ink))
                .active(move |style| style.text_color(ink.opacity(0.7)))
                .child(crate::glyph(crate::Icon::Close).at(CLEAR))
                // Its press is its own, not the box's.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    state.update(cx, |state, cx| state.clear(window, cx));
                })
        });
        let ends = clear.is_some() || self.end.is_some();
        let mut frame = div()
            .id(("field", self.state.entity_id()))
            .flex()
            .items_center()
            .w_full()
            .line_height(LINE)
            .px(pad_x)
            .py(pad_y)
            .gap(gap)
            .text_sm()
            .map(|frame| match self.small {
                true => frame.h_6(),
                false => frame.h_8(),
            })
            .when(self.framed, |frame| {
                let fill = match self.locked {
                    true => super::disabled_field_fill(cx).opacity(LOCKED),
                    false => super::field_fill(&p),
                };
                frame
                    .bg(fill)
                    .rounded(p.radius)
                    .border_1()
                    .border_color(p.border_strong)
            })
            .children(self.lead.map(|lead| {
                div()
                    .flex_none()
                    .when(self.locked, |lead| lead.opacity(LOCKED))
                    .child(lead)
            }))
            .child(div().flex_1().min_w_0().child(self.state.clone()))
            .when(ends, |frame| {
                frame.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(gap)
                        .cursor_default()
                        .when(self.locked, |row| row.opacity(LOCKED))
                        .children(clear)
                        .children(self.end),
                )
            })
            .on_mouse_down(MouseButton::Left, press(&self.state, self.locked));
        frame.style().refine(&self.style);
        frame.context_menu(edit_menu(&self.state))
    }
}

/// A field of several lines drawn: what [`text_area`](super::text_area) makes.
#[derive(IntoElement)]
pub struct AreaField {
    state: Entity<FieldState>,
    locked: bool,
    paste: Option<Paste>,
    style: StyleRefinement,
}

impl AreaField {
    pub(crate) fn new(state: Entity<FieldState>) -> Self {
        Self {
            state,
            locked: false,
            paste: None,
            style: StyleRefinement::default(),
        }
    }

    /// What a paste into it runs, before the pasted text goes in; `true`
    /// keeps the text out.
    pub fn on_paste(
        mut self,
        paste: impl Fn(&ClipboardItem, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.paste = Some(Rc::new(paste));
        self
    }
}

impl Styled for AreaField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl crate::Locked for AreaField {
    fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

impl RenderOnce for AreaField {
    #[expect(
        clippy::disallowed_methods,
        reason = "a box letters its words as gpui-component 0.8.0's did"
    )]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        lock(&self.state, self.locked, cx);
        let p = cx.palette();
        let paste = self.paste.filter(|_| !self.locked);
        let mut frame = div()
            .id(("area", self.state.entity_id()))
            .flex()
            .w_full()
            .bg(super::field_fill(&p))
            .border_1()
            .border_color(p.border_strong)
            .rounded(p.radius)
            .line_height(LINE)
            .px(PAD_X)
            .py(PAD_Y)
            .text_sm()
            .when(!self.locked, |frame| frame.cursor_text())
            .when_some(paste, |frame, paste| {
                frame.capture_action(move |_: &keys::Paste, window, cx| {
                    if let Some(item) = cx.read_from_clipboard()
                        && paste(&item, window, cx)
                    {
                        cx.stop_propagation();
                    }
                })
            })
            .child(self.state.clone())
            .on_mouse_down(MouseButton::Left, press(&self.state, self.locked));
        frame.style().refine(&self.style);
        frame.context_menu(edit_menu(&self.state))
    }
}

#[cfg(test)]
mod tests;
