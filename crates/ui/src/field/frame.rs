//! The frame a box is drawn in: its fill, edge and corner, its paddings at
//! its size, what leads and ends it, the clear mark, a locked box's look,
//! and the menu a right-click opens.

use super::state::{FieldState, keys};
use crate::Paint as _;
use crate::menu::{ContextMenu as _, Menu, menu_item};
use crate::tokens;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Entity, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, Pixels, Rems, RenderOnce, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rems,
};
use std::rc::Rc;

/// Every box's line, whatever the size of its words.
const LINE: Rems = rems(1.25);
/// Every box's inset at its sides, so a field's words and an area's under it
/// read down one edge, and the gap to what leads or ends a field.
const PAD_X: Pixels = px(8.);
const GAP: Pixels = px(4.);
/// An area's room above and below its words.
const AREA_PAD_Y: Pixels = px(8.);
/// An area's edge, above and below.
const EDGES: Pixels = px(2.);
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
        let row = |label: &'static str, action: Rc<dyn gpui::Action>, why: Option<&'static str>| {
            let focus = focus.clone();
            menu_item(label)
                .refuses(why)
                .on_click(move |_, window, cx| {
                    window.focus(&focus, cx);
                    focus.dispatch_action(action.as_ref(), window, cx);
                })
        };
        let locked = (!open).then_some("It takes no change now");
        let nothing = (!copyable).then_some("Nothing is selected");
        menu.item(row("Cut", Rc::new(keys::Cut), locked.or(nothing)))
            .item(row("Copy", Rc::new(keys::Copy), nothing))
            .item(row("Paste", Rc::new(keys::Paste), locked))
            .separator()
            .item(row("Select All", Rc::new(keys::SelectAll), None))
    }
}

/// A box of one line drawn: what [`text_input`](super::text_input) and
/// [`search_input`](super::search_input) make.
#[derive(IntoElement)]
pub struct Field {
    state: Entity<FieldState>,
    height: Rems,
    place: Place,
    locked: bool,
    clear: bool,
    lead: Option<AnyElement>,
    end: Option<AnyElement>,
}

/// What a field stands on, which says how much of a frame it draws.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// Among other controls: its fill, edge and corner.
    Page,
    /// The whole of a bar whose own lines frame it: none of the three.
    WholeBar,
    /// On a bar beside other things: its edge alone, its words quieter.
    OnBar,
}

impl Field {
    pub(crate) fn new(state: Entity<FieldState>) -> Self {
        Self {
            state,
            height: tokens::CONTROL_H,
            place: Place::Page,
            locked: false,
            clear: false,
            lead: None,
            end: None,
        }
    }

    /// `height` high: its size role's.
    pub(crate) fn high(mut self, height: Rems) -> Self {
        self.height = height;
        self
    }

    /// `lead` before its words.
    pub(crate) fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }

    /// Its fill, edge and corner left off and as high as what holds it, for a
    /// box a bar's own lines frame (the Issues tab's filter bar).
    pub fn unframed(mut self) -> Self {
        self.place = Place::WholeBar;
        self
    }

    /// On a bar of the window's: its edge alone parts it from the bar, whose
    /// fill it stands on, and its words are the bar's quietest, a step under
    /// its controls at the regular weight.
    pub fn on_bar(mut self) -> Self {
        self.place = Place::OnBar;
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

impl crate::Locked for Field {
    fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

impl RenderOnce for Field {
    #[expect(
        clippy::disallowed_methods,
        reason = "a box letters its own words, and its clear mark is a press that acts"
    )]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        lock(&self.state, self.locked, cx);
        let p = cx.palette();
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
        let fill = match (self.place, self.locked) {
            (Place::OnBar | Place::WholeBar, _) => p.transparent,
            (Place::Page, true) => super::disabled_field_fill(cx).opacity(LOCKED),
            (Place::Page, false) => super::field_fill(&p),
        };
        div()
            .id(("field", self.state.entity_id()))
            .flex()
            .items_center()
            .w_full()
            .line_height(LINE)
            .px(PAD_X)
            .gap(GAP)
            .map(|frame| match self.place {
                Place::Page => frame.h(self.height).text_size(tokens::CHROME_TEXT),
                Place::WholeBar => frame.h_full().text_size(tokens::CHROME_TEXT),
                Place::OnBar => frame
                    .h(self.height)
                    .text_xs()
                    .font_weight(gpui::FontWeight::NORMAL),
            })
            .when(self.place != Place::WholeBar, |frame| {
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
                        .gap(GAP)
                        .cursor_default()
                        .when(self.locked, |row| row.opacity(LOCKED))
                        .children(clear)
                        .children(self.end),
                )
            })
            .on_mouse_down(MouseButton::Left, press(&self.state, self.locked))
            .context_menu(edit_menu(&self.state))
    }
}

/// A field of several lines drawn: what [`text_area`](super::text_area) makes.
/// As tall as the rows it was told to hold, unless a caller says how much is
/// expected in it.
#[derive(IntoElement)]
pub struct AreaField {
    state: Entity<FieldState>,
    locked: bool,
    framed: bool,
    room: Room,
    paste: Option<Paste>,
}

/// How tall an area stands.
#[derive(Clone, Copy)]
enum Room {
    /// Its rows' height.
    Rows,
    /// This many lines, whatever is in it; more scrolls.
    Lines(u8),
    /// Its container's height.
    Slot,
}

impl AreaField {
    pub(crate) fn new(state: Entity<FieldState>) -> Self {
        Self {
            state,
            locked: false,
            framed: true,
            room: Room::Rows,
            paste: None,
        }
    }

    /// As tall as `lines` of words, whatever is in it: how much is expected
    /// there. More scrolls.
    pub fn lines(mut self, lines: u8) -> Self {
        self.room = Room::Lines(lines);
        self
    }

    /// As tall as the box it stands in.
    pub fn fills(mut self) -> Self {
        self.room = Room::Slot;
        self
    }

    /// Its fill and edge left off, for an area whose container is the box a
    /// person sees (the composer).
    pub fn unframed(mut self) -> Self {
        self.framed = false;
        self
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

impl crate::Locked for AreaField {
    fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

impl RenderOnce for AreaField {
    #[expect(clippy::disallowed_methods, reason = "a box letters its own words")]
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        lock(&self.state, self.locked, cx);
        let p = cx.palette();
        let paste = self.paste.filter(|_| !self.locked);
        let fill = match self.locked {
            true => super::disabled_field_fill(cx).opacity(LOCKED),
            false => super::field_fill(&p),
        };
        div()
            .id(("area", self.state.entity_id()))
            .flex()
            .w_full()
            .map(|frame| match self.room {
                Room::Rows => frame,
                Room::Lines(lines) => {
                    let rem = window.rem_size();
                    frame.h(LINE.to_pixels(rem) * f32::from(lines) + AREA_PAD_Y * 2. + EDGES)
                }
                Room::Slot => frame.h_full(),
            })
            .when(self.framed, |frame| {
                frame.bg(fill).border_1().border_color(p.border_strong)
            })
            .rounded(p.radius)
            .line_height(LINE)
            .px(PAD_X)
            .py(AREA_PAD_Y)
            .map(|frame| match self.framed {
                true => frame.text_size(tokens::CHROME_TEXT),
                // Said in a conversation, so lettered as one.
                false => frame.text_sm(),
            })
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
            .on_mouse_down(MouseButton::Left, press(&self.state, self.locked))
            .context_menu(edit_menu(&self.state))
    }
}

#[cfg(test)]
mod tests;
