//! The window's dock: the conversation and the Workbench side by side as its
//! centre, the terminal under both, each in a box of its own.
//!
//! The shell decides what goes where; this keeps where things stand and draws
//! them. A panel the dock holds says so with [`dock_panel!`].
//!
//! The centre is one split of two slots. Each slot keeps the size last set or
//! dragged for it, or none, in which case flex lays it out; the last slot
//! drawn takes what the others leave. A slot whose panel says it is not
//! visible takes no room and keeps its size for when it comes back. The
//! terminal's dock is mounted under the centre at a height dragged by its top
//! edge, from 100 pixels to all but 100 of the area, and unmounted to take it
//! away. A zoom draws one panel's box over the whole area.
//!
//! The layout is said to have changed when the shell has something to save:
//! a mount or unmount, a size set or changed, a divider or the dock's edge let
//! go. A zoom or a panel hiding never says so; a window resizing does only
//! through a width the shell sets after it.

use crate::resize::PANEL_MIN;
use gpui::{
    AnyView, App, AppContext as _, Bounds, Context, Entity, EntityId, EventEmitter, FocusHandle,
    Pixels, Render, Subscription, Window, px,
};
use std::rc::Rc;

mod skin;

/// Where in the dock a panel stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The centre: the conversation and the Workbench.
    Center,
    /// Under the centre: the terminal.
    Bottom,
}

/// A panel the dock can hold: its name, and whether it is drawn.
pub trait DockPanel: Render + gpui::Focusable {
    /// The name the dock knows it by.
    fn panel_name(&self) -> &'static str;

    /// Whether it is drawn now.
    fn panel_visible(&self, _cx: &App) -> bool {
        true
    }
}

/// Make `$panel`, a [`DockPanel`], a panel the dock holds.
#[macro_export]
macro_rules! dock_panel {
    ($panel:ty) => {
        impl $crate::__private::Panel for $panel {}
    };
}

/// What [`dock_panel!`] expands to names; not for use by hand.
#[doc(hidden)]
pub mod __private {
    /// A [`crate::DockPanel`] the dock may hold.
    pub trait Panel {}
}

/// The terminal's dock as first mounted, before its height is set.
const FRESH_HEIGHT: Pixels = px(200.);

/// What the dock says to its shell.
enum DockEvent {
    /// Something worth saving moved.
    LayoutChanged,
}

/// One panel the dock holds, seen whatever its type.
trait Held {
    fn id(&self) -> EntityId;
    fn view(&self) -> AnyView;
    fn focus(&self, cx: &App) -> FocusHandle;
    fn shown(&self, cx: &App) -> bool;
}

impl<P: DockPanel> Held for Entity<P> {
    fn id(&self) -> EntityId {
        self.entity_id()
    }

    fn view(&self) -> AnyView {
        self.clone().into()
    }

    fn focus(&self, cx: &App) -> FocusHandle {
        self.read(cx).focus_handle(cx)
    }

    fn shown(&self, cx: &App) -> bool {
        self.read(cx).panel_visible(cx)
    }
}

/// A panel in its box, and the focus its box takes while the panel is hidden.
#[derive(Clone)]
struct Group {
    panel: Rc<dyn Held>,
    idle: FocusHandle,
}

impl Group {
    fn new(panel: Rc<dyn Held>, cx: &mut App) -> Self {
        Self {
            panel,
            idle: cx.focus_handle(),
        }
    }
}

/// The centre: two slots side by side.
struct Centre {
    groups: [Group; 2],
    /// Each slot's size, as last set or let go; none for a slot flex lays out.
    sizes: [Option<Pixels>; 2],
    split: crate::SplitState,
}

/// The terminal's dock.
struct Bottom {
    group: Group,
    height: Pixels,
}

struct Area {
    /// The conversation: the one panel drawn live, never from its last frame.
    chat: EntityId,
    centre: Option<Centre>,
    bottom: Option<Bottom>,
    /// The panel whose box fills the area.
    zoomed: Option<EntityId>,
    /// Where the area was last laid out, in the window.
    bounds: Bounds<Pixels>,
    focus: FocusHandle,
    /// The dock's edge is being dragged.
    resizing: Rc<std::cell::Cell<bool>>,
}

impl EventEmitter<DockEvent> for Area {}

impl Area {
    fn groups(&self) -> impl Iterator<Item = (Side, &Group)> {
        let centre = self.centre.iter().flat_map(|centre| &centre.groups);
        centre.map(|group| (Side::Center, group)).chain(
            self.bottom
                .iter()
                .map(|bottom| (Side::Bottom, &bottom.group)),
        )
    }

    fn zoomed_group(&self) -> Option<&Group> {
        let zoomed = self.zoomed?;
        self.groups()
            .map(|(_, group)| group)
            .find(|group| group.panel.id() == zoomed)
    }

    /// The dock's height from the pointer at `at`, while its edge is dragged.
    fn drag_bottom(&mut self, at: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let most = (self.bounds.size.height - PANEL_MIN).max(PANEL_MIN);
        let height = (self.bounds.bottom() - at.y).min(most);
        if let Some(bottom) = &mut self.bottom {
            bottom.height = height.max(PANEL_MIN);
        }
        cx.notify();
    }

    /// The centre's divider let go with the slots at `sizes`.
    fn split_let_go(&mut self, sizes: Vec<Pixels>, cx: &mut Context<Self>) {
        let Some(centre) = &mut self.centre else {
            return;
        };
        let sizes = [sizes.first().copied(), sizes.get(1).copied()];
        if centre.sizes != sizes {
            centre.sizes = sizes;
            cx.emit(DockEvent::LayoutChanged);
        }
    }
}

/// The window's dock area.
#[derive(Clone)]
pub struct Dock(Entity<Area>);

impl Dock {
    /// A dock drawn the app's way, the conversation `chat` its one panel not
    /// drawn cached.
    pub fn new(chat: EntityId, _: &mut Window, cx: &mut App) -> Self {
        Self(cx.new(|cx| Area {
            chat,
            centre: None,
            bottom: None,
            zoomed: None,
            bounds: Bounds::default(),
            focus: cx.focus_handle(),
            resizing: Rc::default(),
        }))
    }

    /// The dock drawn, for the frame to hold.
    pub fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    /// Hear the dock's layout change, which a drag of a divider or a dock's
    /// edge does.
    pub fn on_layout_changed<T: 'static>(
        &self,
        cx: &mut Context<T>,
        changed: impl Fn(&mut T, &mut Context<T>) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.0, move |this, _, event: &DockEvent, cx| match event {
            DockEvent::LayoutChanged => changed(this, cx),
        })
    }

    /// Drawn again, after a panel it holds changed what it shows.
    pub fn refresh(&self, cx: &mut App) {
        self.0.update(cx, |_, cx| cx.notify());
    }

    /// Whether the dock at `side` is open.
    pub fn is_open(&self, side: Side, cx: &App) -> bool {
        side == Side::Bottom && self.0.read(cx).bottom.is_some()
    }

    /// The size of the dock at `side`, along the way it is dragged.
    pub fn size(&self, side: Side, cx: &App) -> Option<Pixels> {
        let bottom = self.0.read(cx).bottom.as_ref()?;
        (side == Side::Bottom).then_some(bottom.height)
    }

    /// Set the dock at `side` to `size`.
    pub fn set_size(&self, side: Side, size: Pixels, _: &mut Window, cx: &mut App) {
        if side != Side::Bottom {
            return;
        }
        self.0.update(cx, |area, cx| {
            let Some(bottom) = &mut area.bottom else {
                return;
            };
            let size = size.max(PANEL_MIN);
            if bottom.height != size {
                bottom.height = size;
                cx.notify();
                cx.emit(DockEvent::LayoutChanged);
            }
        });
    }

    /// How large the dock area is, as last laid out.
    pub fn size_drawn(&self, cx: &App) -> gpui::Size<Pixels> {
        self.0.read(cx).bounds.size
    }

    /// Mount `chat` and `workbench` side by side as the centre, the
    /// Workbench's slot `workbench_w` wide; the conversation's slot is left
    /// to flex until the centre has been measured.
    pub fn mount_center<C: DockPanel + __private::Panel, W: DockPanel + __private::Panel>(
        &self,
        chat: &Entity<C>,
        workbench: &Entity<W>,
        workbench_w: Pixels,
        _: &mut Window,
        cx: &mut App,
    ) {
        let groups = [
            Group::new(Rc::new(chat.clone()), cx),
            Group::new(Rc::new(workbench.clone()), cx),
        ];
        let sizes = [None, Some(workbench_w)];
        let split = crate::SplitState::new(cx);
        split.adopt(&sizes, cx);
        self.0.update(cx, |area, cx| {
            area.centre = Some(Centre {
                groups,
                sizes,
                split,
            });
            if area.zoomed_group().is_none() {
                area.zoomed = None;
            }
            cx.notify();
            cx.emit(DockEvent::LayoutChanged);
        });
    }

    /// Draw the Workbench's slot `width` wide, the conversation's taking the
    /// rest of the centre as last measured. Nothing is written when the split
    /// already says so, or before the centre has a width.
    pub fn set_workbench_width(&self, width: Pixels, _: &mut Window, cx: &mut App) {
        let (centre_w, split) = {
            let area = self.0.read(cx);
            let Some(centre) = &area.centre else {
                return;
            };
            (area.bounds.size.width, centre.split.clone())
        };
        if centre_w <= px(0.) {
            return;
        }
        let sizes = [Some((centre_w - width).max(px(0.))), Some(width)];
        let changed = self.0.update(cx, |area, cx| {
            let Some(centre) = &mut area.centre else {
                return false;
            };
            if centre.sizes == sizes {
                return false;
            }
            centre.sizes = sizes;
            cx.notify();
            cx.emit(DockEvent::LayoutChanged);
            true
        });
        if changed {
            split.adopt(&sizes, cx);
        }
    }

    /// The width the centre's split holds for the Workbench's slot: the last
    /// one set, or the one a drag on the divider left.
    pub fn workbench_width(&self, cx: &App) -> Option<Pixels> {
        self.0.read(cx).centre.as_ref()?.sizes[1]
    }

    /// The width the centre's split holds for the conversation's slot.
    pub fn chat_width(&self, cx: &App) -> Option<Pixels> {
        self.0.read(cx).centre.as_ref()?.sizes[0]
    }

    /// Put `panel` into the bottom dock at `height`. Taken off screen by the
    /// key and the header's button alone: a drag stops at the floor rather
    /// than closing it into a strip with nothing to reopen it.
    pub fn mount_bottom<P: DockPanel + __private::Panel>(
        &self,
        panel: &Entity<P>,
        height: Pixels,
        _: &mut Window,
        cx: &mut App,
    ) {
        let group = Group::new(Rc::new(panel.clone()), cx);
        self.0.update(cx, |area, cx| {
            let old = area.bottom.as_ref();
            let kept = old.map(|bottom| bottom.height);
            // A fresh box: a zoom on the old one goes with it.
            if area.zoomed.is_some() && area.zoomed == old.map(|bottom| bottom.group.panel.id()) {
                area.zoomed = None;
            }
            area.bottom = Some(Bottom {
                group,
                height: kept.unwrap_or(FRESH_HEIGHT),
            });
            cx.emit(DockEvent::LayoutChanged);
            let Some(bottom) = &mut area.bottom else {
                return;
            };
            let height = height.max(PANEL_MIN);
            if bottom.height != height {
                bottom.height = height;
                cx.emit(DockEvent::LayoutChanged);
            }
            cx.notify();
        });
    }

    /// Take the bottom dock away. Its panel is the caller's to keep, and the
    /// caret in it the caller's to move first.
    pub fn remove_bottom(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |area, cx| {
            let Some(bottom) = area.bottom.take() else {
                return;
            };
            if area.zoomed == Some(bottom.group.panel.id()) {
                area.zoomed = None;
            }
            cx.notify();
            cx.emit(DockEvent::LayoutChanged);
        });
    }

    /// Fill the area with the box of panel `id` at `side`. Nothing happens
    /// for a panel not there; one not visible is refused, leaving nothing
    /// zoomed.
    pub fn zoom_in(&self, side: Side, id: EntityId, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |area, cx| {
            if area.zoomed == Some(id) {
                return;
            }
            let Some(shown) = area
                .groups()
                .find(|(at, group)| *at == side && group.panel.id() == id)
                .map(|(_, group)| group.panel.shown(cx))
            else {
                return;
            };
            area.zoomed = shown.then_some(id);
            cx.notify();
        });
    }

    /// Put a panel filling the area back.
    pub fn zoom_out(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |area, cx| {
            if area.zoomed.take().is_some() {
                cx.notify();
            }
        });
    }
}

#[cfg(test)]
mod oracle;
#[cfg(test)]
mod tests;
