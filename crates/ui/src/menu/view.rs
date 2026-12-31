//! An open menu: its rows, the one the pointer or the keyboard is on, the
//! submenu that row opens, and its going away.
//!
//! Built once per open, so the row the keyboard is on survives every frame.
//! Up and Down move between the rows that act, wrapping; Enter runs the row
//! the keyboard is on; Escape, a press outside it or a row's press closes it
//! and every menu it hangs from. Closing gives the keyboard back to what held
//! it before, unless the press already handed it to something else.

use super::{Item, Menu, MenuCx, Row, row_box, worded};
use crate::Layout as _;
use crate::Paint as _;
use crate::parts::FloatingSurface as _;
use crate::tokens::ROW_H;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, AppContext as _, Bounds, ClickEvent, Context, DismissEvent, Edges, Entity,
    EventEmitter, FocusHandle, InteractiveElement as _, IntoElement, KeyBinding, MouseDownEvent,
    ParentElement as _, Pixels, Render, Role, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, WeakEntity, Window, anchored, canvas, deferred, div, px, rems,
};

gpui::actions!(
    menu,
    [
        /// The row that acts above the one the keyboard is on, wrapping.
        SelectUp,
        /// The row that acts below the one the keyboard is on, wrapping.
        SelectDown,
        /// Into the submenu opening on the left, or out of one on the right.
        SelectLeft,
        /// Into the submenu opening on the right, or out of one on the left.
        SelectRight,
        /// Run the row the keyboard is on.
        Confirm,
        /// Close the menu and every menu it hangs from.
        Cancel,
    ]
);

/// The key context an open menu holds.
pub(crate) const MENU: &str = "PopupMenu";

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", Confirm, Some(MENU)),
        KeyBinding::new("escape", Cancel, Some(MENU)),
        KeyBinding::new("up", SelectUp, Some(MENU)),
        KeyBinding::new("down", SelectDown, Some(MENU)),
        KeyBinding::new("left", SelectLeft, Some(MENU)),
        KeyBinding::new("right", SelectRight, Some(MENU)),
    ]);
}

/// How far over the rest a menu stands: over the window's own deferred
/// parts, each submenu one more over the menu it hangs from.
pub(crate) const PRIORITY: usize = 100;

/// The inset a row puts round its content, on each side.
const ROW_INSET: Pixels = px(8.);
/// The most a row's corner rounds.
const ROW_CORNER_MAX: Pixels = px(8.);
/// How thick the line parting a menu's rows is.
const SEPARATOR_W: Pixels = px(2.);
/// How narrow a menu gets.
const MENU_MIN: gpui::Rems = rems(8.);
/// The tallest a menu stands; past it, and past the room its window leaves,
/// its rows scroll.
const MENU_MAX: gpui::Rems = rems(28.);
/// The room a menu keeps from the window's top and its foot.
const WINDOW_MARGIN: Pixels = px(8.);
/// How far inside the window a submenu is held.
const SUBMENU_MARGIN: Pixels = px(4.);
/// How far a submenu opening on the right overlaps its row's end.
const SUBMENU_OVERLAP: Pixels = px(8.);
/// How far a submenu opening on the left stands from its menu.
const SUBMENU_LEFT: Pixels = px(16.);

/// An open menu.
pub(crate) struct MenuView {
    focus: FocusHandle,
    items: Vec<Item>,
    max_w: Pixels,
    /// The row the pointer or the keyboard is on.
    selected: Option<usize>,
    scroll: ScrollHandle,
    /// Where it was drawn last.
    bounds: Bounds<Pixels>,
    /// The menu it hangs from, for a submenu.
    parent: Option<WeakEntity<MenuView>>,
    /// What held the keyboard before it opened, given back on closing.
    before: Option<FocusHandle>,
    /// The corner a submenu hangs by, and how far across from this menu.
    submenu_side: (Anchor, Pixels),
    priority: usize,
}

/// `build`'s menu, open.
pub(crate) fn build(build: &super::Build, window: &mut Window, cx: &mut App) -> Entity<MenuView> {
    cx.new(|cx| {
        let menu = build(Menu::new(window), window, &mut MenuCx(cx));
        MenuView::new(menu, cx)
    })
}

/// `build`'s menu, opening beside a row of `parent`'s.
pub(super) fn submenu(
    build: &super::Build,
    window: &mut Window,
    parent: &mut Context<MenuView>,
) -> Entity<MenuView> {
    let weak = parent.weak_entity();
    let menu = self::build(build, window, parent);
    menu.update(parent, |menu, _| {
        menu.parent = Some(weak);
    });
    menu
}

impl MenuView {
    fn new(menu: Menu, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            items: menu.items,
            max_w: menu.max_w,
            selected: None,
            scroll: ScrollHandle::default(),
            bounds: Bounds::default(),
            parent: None,
            before: None,
            submenu_side: (Anchor::TopLeft, px(0.)),
            priority: PRIORITY,
        }
    }

    pub(crate) fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    /// Giving the keyboard back to `before` on closing.
    pub(crate) fn give_back_to(&mut self, before: Option<FocusHandle>) {
        self.before = before;
    }

    /// What it gives the keyboard back to.
    pub(crate) fn before(&self) -> Option<FocusHandle> {
        self.before.clone()
    }

    /// The row the pointer or the keyboard is on.
    #[cfg(test)]
    pub(crate) fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn acts(item: &Item) -> bool {
        match item {
            Item::Row(row) => row.refused.is_none(),
            Item::Submenu { .. } => true,
            Item::Separator | Item::Heading(_) => false,
        }
    }

    fn active_submenu(&self) -> Option<Entity<MenuView>> {
        match self.items.get(self.selected?) {
            Some(Item::Submenu { menu, .. }) => Some(menu.clone()),
            _ => None,
        }
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.selected != Some(ix) {
            self.selected = Some(ix);
            // The first row brings the heading over it into view too, and the
            // last the line under it that says the list is cut.
            let row = |item: &Item| matches!(item, Item::Row(_) | Item::Submenu { .. });
            let (before, after) = (&self.items[..ix], &self.items[ix + 1..]);
            self.scroll
                .scroll_to_item(match (before.iter().any(row), after.iter().any(row)) {
                    (false, _) => 0,
                    (true, false) => self.items.len() - 1,
                    (true, true) => ix,
                });
            cx.notify();
        }
    }

    fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.step(false, cx);
    }

    fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.step(true, cx);
    }

    /// To the next row that acts, `down` or up, past the end round to the
    /// other; from none, the first on that side. Nowhere where none acts.
    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.items.len();
        let from = self
            .selected
            .unwrap_or(if down { count.max(1) - 1 } else { 0 });
        let next = (1..=count)
            .map(|n| match down {
                true => (from + n) % count,
                false => (from + count - n) % count,
            })
            .find(|ix| Self::acts(&self.items[*ix]));
        if let Some(ix) = next {
            self.select(ix, cx);
        }
    }

    fn opens_left(&self) -> bool {
        self.submenu_side.0 == Anchor::TopRight
    }

    /// Whether the menu it hangs from has its submenus open on the right.
    fn hangs_on_right(&self, cx: &App) -> bool {
        self.parent
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .is_none_or(|parent| !parent.read(cx).opens_left())
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        if self.opens_left() {
            self.enter_submenu(window, cx);
        } else {
            self.leave_submenu(cx);
        }
        if self.hangs_on_right(cx) {
            self.focus_parent(window, cx);
        }
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        if self.opens_left() {
            self.leave_submenu(cx);
        } else {
            self.enter_submenu(window, cx);
        }
        if !self.hangs_on_right(cx) {
            self.focus_parent(window, cx);
        }
    }

    fn enter_submenu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(submenu) = self.active_submenu() {
            submenu.update(cx, |menu, cx| {
                menu.selected = None;
                menu.step(true, cx);
                menu.focus.focus(window, cx);
            });
            cx.notify();
        }
    }

    fn leave_submenu(&mut self, cx: &mut Context<Self>) {
        if let Some(submenu) = self.active_submenu() {
            submenu.update(cx, |menu, cx| {
                menu.selected = None;
                cx.notify();
            });
        }
    }

    fn focus_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(parent) = self.parent.as_ref().and_then(WeakEntity::upgrade) else {
            return;
        };
        self.selected = None;
        parent.update(cx, |menu, cx| {
            menu.focus.focus(window, cx);
            cx.notify();
        });
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(&ClickEvent::default(), window, cx);
    }

    fn pressed(
        &mut self,
        ix: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        window.prevent_default();
        self.selected = Some(ix);
        self.activate(event, window, cx);
    }

    /// The menu closes, then the selected row's press runs with the keyboard
    /// back where it was, so a dialog it opens gives it back there, not to
    /// a menu gone; nothing for a row that does not act.
    fn activate(&mut self, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.selected.and_then(|ix| self.items.get(ix));
        // The pointer selects a refused row too, as it rests on it.
        let Some(Item::Row(row)) = at.filter(|item| Self::acts(item)) else {
            return;
        };
        let press = row.press.clone();
        self.dismiss(&Cancel, window, cx);
        if let Some(press) = press {
            press(event, window, cx);
        }
    }

    /// Closed, with every menu it hangs from. The keyboard goes back to what
    /// held it, unless something outside the menu took it meanwhile.
    pub(crate) fn dismiss(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = None;
        cx.emit(DismissEvent);
        let moved = window.focused(cx).is_some() && !self.focus.contains_focused(window, cx);
        if !moved && let Some(before) = &self.before {
            window.focus(before, cx);
        }
        if let Some(parent) = self.parent.clone() {
            _ = parent.update(cx, |menu, cx| menu.dismiss(&Cancel, window, cx));
        }
    }

    /// Closing it once the keyboard goes to something else in the window: its
    /// button may have left the frame, and a menu nobody sees must not come
    /// back with it. Another window taking the keyboard closes nothing.
    pub(crate) fn close_once_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.focus.clone();
        cx.on_focus_out(&focus, window, |menu, _, window, cx| {
            if window.is_window_active() && window.focused(cx).is_some() {
                menu.dismiss(&Cancel, window, cx);
            }
        })
        .detach();
    }

    /// A press outside: inside the menu it hangs from, or with a submenu
    /// open (which hears it itself), nothing.
    fn pressed_out(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let in_parent = self
            .parent
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .is_some_and(|parent| parent.read(cx).bounds.contains(&event.position));
        if in_parent || self.active_submenu().is_some() {
            return;
        }
        self.dismiss(&Cancel, window, cx);
    }

    /// Which side a submenu opens on: the right, unless the menu at its
    /// widest would pass the window's edge and the left has more room.
    fn place_submenus(&mut self, window: &Window) {
        let room = window.bounds().size;
        let bounds = self.bounds;
        let past = self.max_w + bounds.origin.x > room.width;
        self.submenu_side = if past && bounds.left() > room.width - bounds.right() {
            (Anchor::TopRight, -SUBMENU_LEFT)
        } else {
            (Anchor::TopLeft, bounds.size.width - SUBMENU_OVERLAP)
        };
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "a menu row is a shared builder, and it gives the pointer"
    )]
    fn row(
        &self,
        ix: usize,
        item: &Item,
        slot: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = cx.palette();
        let selected = self.selected == Some(ix);
        let acts = Self::acts(item);
        let submenu = matches!(item, Item::Submenu { .. });
        let label = match item {
            Item::Heading(label) | Item::Submenu { label, .. } => Some(label.clone()),
            Item::Separator | Item::Row(_) => None,
        };
        let lit =
            |this: gpui::StyleRefinement| this.bg(p.selected).text_color(p.selected_foreground);
        let row = div()
            .id(ix)
            .role(Role::MenuItem)
            .when_some(label, |this, label| this.aria_label(label))
            .aria_selected(selected)
            .h_flex()
            .gap_x_1()
            .py_0()
            .px(ROW_INSET)
            .text_size(crate::tokens::CHROME_TEXT)
            .text_color(p.foreground)
            .relative()
            .items_center()
            .justify_between()
            .rounded(p.radius.min(ROW_CORNER_MAX))
            .on_hover(cx.listener(move |this, hovered, window, cx| {
                if *hovered {
                    // Pointing elsewhere closes the open submenu: take back
                    // the keyboard it may have moved into it.
                    if this.selected != Some(ix)
                        && this
                            .active_submenu()
                            .is_some_and(|menu| menu.read(cx).focus.contains_focused(window, cx))
                    {
                        this.focus.focus(window, cx);
                    }
                    this.selected = Some(ix);
                } else if !submenu
                    && this.selected == Some(ix)
                    // A key ends the hover under a still pointer: the next
                    // arrow moves on from this row.
                    && !window.last_input_was_keyboard()
                {
                    this.selected = None;
                }
                cx.notify();
            }))
            .when(acts, |this| {
                this.cursor_pointer().hover(lit).when(selected, |this| {
                    this.bg(p.selected).text_color(p.selected_foreground)
                })
            })
            .when(!acts, |this| this.text_color(p.muted_foreground));
        match item {
            Item::Separator => row
                .h_auto()
                .p_0()
                .my_1()
                .mx_neg_1()
                .border_b(SEPARATOR_W)
                .border_color(p.border),
            Item::Heading(label) => row.cursor_default().child(
                div()
                    .h_flex()
                    .flex_1()
                    .min_h(ROW_H)
                    .items_center()
                    .gap_x_1()
                    .children(slot.then(|| lead(None, false)))
                    .child(row_box(window).child(worded(label))),
            ),
            Item::Row(row_item) => {
                let Row {
                    render,
                    icon,
                    refused,
                    name,
                    checked,
                    ..
                } = row_item.as_ref();
                row.when_some(refused.clone(), |this, why| {
                    this.tooltip(crate::lines_tip(
                        name.clone().into_iter().chain([why]).collect(),
                    ))
                })
                .when(acts, |this| {
                    this.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, event, window, cx| {
                            this.pressed(ix, event, window, cx)
                        }))
                })
                .child(
                    div()
                        .h_flex()
                        .flex_1()
                        .min_h(ROW_H)
                        .items_center()
                        .gap_x_1()
                        .children(slot.then(|| lead(icon.clone(), *checked)))
                        .child(render(acts, window, cx)),
                )
            }
            Item::Submenu { label, menu } => row
                .items_start()
                .child(
                    div()
                        .h_flex()
                        .min_h(ROW_H)
                        .size_full()
                        .items_center()
                        .gap_x_1()
                        .children(slot.then(|| lead(None, false)))
                        .child(
                            div()
                                .h_flex()
                                .flex_1()
                                .gap_2()
                                .items_center()
                                .justify_between()
                                .child(label.clone())
                                .child(
                                    crate::glyph(crate::Icon::ChevronRight)
                                        .at(SLOT)
                                        .text_color(p.muted_foreground),
                                ),
                        ),
                )
                .when(selected, |this| {
                    let (anchor, left) = self.submenu_side;
                    this.child(
                        deferred(
                            anchored()
                                .anchor(anchor)
                                .child(
                                    div()
                                        .id("submenu")
                                        .occlude()
                                        .top_neg_1()
                                        .left(left)
                                        .child(menu.clone()),
                                )
                                .snap_to_window_with_margin(Edges::all(SUBMENU_MARGIN)),
                        )
                        .with_priority(self.priority + 1),
                    )
                }),
        }
    }
}

/// How tall the mark before a row stands.
const SLOT: gpui::Rems = rems(0.75);

/// The mark before a row, where any row of its menu has one: its icon, else
/// a check where it is the choice in force, else room.
fn lead(icon: Option<crate::Glyph>, checked: bool) -> crate::Glyph {
    icon.unwrap_or_else(|| match checked {
        true => crate::glyph(crate::Icon::Check),
        false => crate::glyph_at(""),
    })
    .at(SLOT)
}

impl EventEmitter<DismissEvent> for MenuView {}

impl Render for MenuView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.place_submenus(window);
        let p = cx.palette();
        let frame = crate::overlay::window_frame(window);
        #[expect(
            clippy::disallowed_methods,
            reason = "a menu floats over the window and fits the room the window leaves it"
        )]
        let room = window.viewport_size().height - frame.top - frame.bottom - WINDOW_MARGIN * 2.;
        let max_h = MENU_MAX.to_pixels(window.rem_size()).min(room);
        let slot = self.items.iter().any(|item| match item {
            Item::Row(row) => row.icon.is_some() || row.checked,
            Item::Separator | Item::Heading(_) | Item::Submenu { .. } => false,
        });
        let count = self.items.len();
        let rows = self
            .items
            .iter()
            .enumerate()
            // A separator closing the menu parts nothing.
            .filter(|(ix, item)| !(*ix + 1 == count && matches!(item, Item::Separator)))
            .map(|(ix, item)| self.row(ix, item, slot, window, cx))
            .collect::<Vec<_>>();
        let view = cx.entity().downgrade();
        div()
            .id("popup-menu")
            .v_flex()
            .role(Role::Menu)
            .key_context(MENU)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::dismiss))
            .on_mouse_down_out(cx.listener(Self::pressed_out))
            .floating_surface(cx)
            .text_color(p.popover_foreground)
            .relative()
            .occlude()
            .child(
                div()
                    .id("items")
                    // The rows are its own children, which it scrolls to.
                    .p_1()
                    .min_w(MENU_MIN)
                    .max_w(self.max_w)
                    .max_h(max_h)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
            // Where it lands, for a submenu's side and a press in it heard
            // by a submenu.
            .child(
                canvas(
                    move |bounds, _, cx| {
                        _ = view.update(cx, |menu, _| menu.bounds = bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(crate::surface::overlaid_bar("menu-scrollbar", &self.scroll))
    }
}

#[cfg(test)]
mod tests;
