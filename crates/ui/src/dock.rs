//! The window's dock: the conversation and the Workbench side by side as its
//! centre, the terminal under both, each in a box of its own.
//!
//! The shell decides what goes where; this owns how the library's dock area
//! is driven and drawn. A panel the dock holds says so with [`dock_panel!`].

use gpui::{
    AnyView, App, AppContext as _, Context, Entity, EntityId, Pixels, Render, Subscription, Window,
    px,
};
use gpui_component::dock::{DockArea, DockEvent, DockLayout, DockPlacement, PaneRef, PanelId};
use std::sync::Arc;

mod skin;

/// Where in the dock a panel stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The centre: the conversation and the Workbench.
    Center,
    /// Under the centre: the terminal.
    Bottom,
}

impl From<Side> for DockPlacement {
    fn from(side: Side) -> Self {
        match side {
            Side::Center => DockPlacement::Center,
            Side::Bottom => DockPlacement::Bottom,
        }
    }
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

/// Make `$panel`, a [`DockPanel`], a panel the library's dock holds.
#[macro_export]
macro_rules! dock_panel {
    ($panel:ty) => {
        impl $crate::__private::Panel for $panel {
            fn panel_name(&self) -> &'static str {
                $crate::DockPanel::panel_name(self)
            }

            fn visible(&self, cx: &::gpui::App) -> bool {
                $crate::DockPanel::panel_visible(self, cx)
            }
        }

        impl ::gpui::EventEmitter<$crate::__private::PanelEvent> for $panel {}
    };
}

/// What [`dock_panel!`] expands to names; not for use by hand.
#[doc(hidden)]
pub mod __private {
    pub use gpui_base::dock::{Panel, PanelEvent};
}

/// The window's dock area.
#[derive(Clone)]
pub struct Dock(Entity<DockArea>);

impl Dock {
    /// A dock drawn the app's way, the conversation `chat` its one panel not
    /// drawn cached.
    pub fn new(chat: EntityId, window: &mut Window, cx: &mut App) -> Self {
        Self(cx.new(|cx| {
            let skin = skin::DockSkin::new(chat, cx);
            DockArea::new("onehand", Some(1), window, cx).with_renderer(skin)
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
        // The library's event grows variants on its own schedule, so only
        // the one heard is named.
        cx.subscribe(&self.0, move |this, _, event: &DockEvent, cx| {
            if matches!(event, DockEvent::LayoutChanged) {
                changed(this, cx)
            }
        })
    }

    /// Drawn again, after a panel it holds changed what it shows.
    pub fn refresh(&self, cx: &mut App) {
        self.0.update(cx, |_, cx| cx.notify());
    }

    /// Whether the dock at `side` is open.
    pub fn is_open(&self, side: Side, cx: &App) -> bool {
        self.0.read(cx).is_dock_open(side.into())
    }

    /// The size of the dock at `side`, along the way it is dragged.
    pub fn size(&self, side: Side, cx: &App) -> Option<Pixels> {
        self.0.read(cx).dock_size(side.into())
    }

    /// Set the dock at `side` to `size`.
    pub fn set_size(&self, side: Side, size: Pixels, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |dock, cx| {
            dock.set_dock_size(side.into(), size, window, cx)
        });
    }

    /// How large the dock area is, as last laid out.
    pub fn size_drawn(&self, cx: &App) -> gpui::Size<Pixels> {
        self.0.read(cx).bounds().size
    }

    /// Mount `chat` and `workbench` side by side as the centre, the
    /// Workbench's slot `workbench_w` wide. Each is a group of one panel, and
    /// the skin draws no tab bar over either; the conversation's slot is left
    /// to flex until the centre has been measured.
    pub fn mount_center<C: DockPanel + __private::Panel, W: DockPanel + __private::Panel>(
        &self,
        chat: &Entity<C>,
        workbench: &Entity<W>,
        workbench_w: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (chat, workbench) = (chat.clone(), workbench.clone());
        self.0.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel_view(Arc::new(chat), cx), None)
                    .child(
                        DockLayout::tabs().panel_view(Arc::new(workbench), cx),
                        Some(workbench_w),
                    ),
                window,
                cx,
            );
        });
    }

    /// Draw the Workbench's slot `width` wide, the conversation's taking the
    /// rest of the centre as last measured. Nothing is written when the split
    /// already says so, or before the centre has a width.
    pub fn set_workbench_width(&self, width: Pixels, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |area, cx| {
            let centre = area.bounds().size.width;
            if centre <= px(0.) {
                return;
            }
            let sizes = vec![(centre - width).max(px(0.)), width];
            let Some((node, now)) = center_split(area) else {
                return;
            };
            if now.iter().copied().eq(sizes.iter().copied().map(Some)) {
                return;
            }
            area.set_split_sizes(node, sizes, window, cx);
        });
    }

    /// The width the centre's split holds for the Workbench's slot: the last
    /// one set, or the one a drag on the divider left.
    pub fn workbench_width(&self, cx: &App) -> Option<Pixels> {
        center_split(self.0.read(cx)).and_then(|(_, sizes)| sizes.get(1).copied().flatten())
    }

    /// The width the centre's split holds for the conversation's slot.
    pub fn chat_width(&self, cx: &App) -> Option<Pixels> {
        center_split(self.0.read(cx)).and_then(|(_, sizes)| sizes.first().copied().flatten())
    }

    /// Put `panel` into the bottom dock at `height`: a fresh dock every time,
    /// since taking the dock away unmounts it. Taken off screen by the key and
    /// the header's button alone: a drag past the floor would close it into a
    /// strip with nothing to reopen it.
    pub fn mount_bottom<P: DockPanel + __private::Panel>(
        &self,
        panel: &Entity<P>,
        height: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        let panel = panel.clone();
        self.0.update(cx, |area, cx| {
            area.set_dock(
                DockPlacement::Bottom,
                DockLayout::tabs().panel(panel),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Bottom, height, window, cx);
            area.set_dock_collapsible(DockPlacement::Bottom, false, window, cx);
            cx.notify();
        });
    }

    /// Take the bottom dock away.
    pub fn remove_bottom(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |area, cx| {
            area.remove_dock(DockPlacement::Bottom, window, cx);
            cx.notify();
        });
    }

    /// Fill the area with the group holding panel `id` at `side`. A zoom
    /// names the group, never the panel, so the group is looked up first.
    pub fn zoom_in(&self, side: Side, id: EntityId, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |area, cx| {
            let node = area
                .layout(side.into())
                .and_then(|tree| tree.find_panel_node(PanelId::from(id)));
            if let Some(node) = node {
                area.set_zoomed_in(node, window, cx);
            }
        });
    }

    /// Put a panel filling the area back.
    pub fn zoom_out(&self, window: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |area, cx| area.set_zoomed_out(window, cx));
    }
}

/// The centre's split and its slot sizes.
fn center_split(area: &DockArea) -> Option<(gpui_component::dock::NodeId, Vec<Option<Pixels>>)> {
    let root = area.layout(DockPlacement::Center)?.root();
    match root.kind() {
        PaneRef::Split { sizes, .. } => Some((root.id(), sizes.to_vec())),
        PaneRef::Tabs { .. } => None,
    }
}
