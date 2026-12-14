//! A right-click menu: a press of the right button on its trigger, or a
//! long press of a finger, opens the menu's rows at the pointer, held inside
//! the window. Another right-click replaces it.
//!
//! The open state is kept under the trigger's id, else under where
//! [`ContextMenu::context_menu`] was called, so rows drawn from one place
//! share it; only the trigger the press landed in draws the menu, so an
//! open menu is drawn once, not once per row.

use super::{Build, Menu, MenuCx, MenuView};
use gpui::{
    AnyElement, App, Bounds, DismissEvent, Element, ElementId, Entity, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, InteractiveElement as _, IntoElement, LayoutId,
    LongPressEvent, MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point, Position,
    Style, Styled as _, Subscription, TouchPhase, Window, anchored, deferred, div, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How far inside the window a right-click menu is held.
const MARGIN: Pixels = px(8.);

/// A right-click opening a menu of `build`'s rows.
pub trait ContextMenu:
    gpui::ParentElement + gpui::InteractiveElement + gpui::Styled + IntoElement + Sized + 'static
{
    /// Its right-click opens `build`'s rows.
    #[track_caller]
    fn context_menu(
        mut self,
        build: impl Fn(Menu, &mut Window, &mut MenuCx) -> Menu + 'static,
    ) -> AnyElement {
        let caller = std::panic::Location::caller();
        let id = self
            .interactivity()
            .element_id
            .clone()
            .map(|id| ElementId::Name(format!("context-menu-{id:?}").into()))
            .unwrap_or(ElementId::CodeLocation(*caller));
        Trigger {
            id,
            element: Some(self),
            build: Rc::new(build),
        }
        .into_any_element()
    }
}

impl<T: gpui::ParentElement + gpui::InteractiveElement + gpui::Styled + IntoElement + 'static>
    ContextMenu for T
{
}

/// What the triggers sharing one id share.
#[derive(Default)]
struct Shared {
    menu: Option<Entity<MenuView>>,
    open: bool,
    at: Point<Pixels>,
    _dismissed: Option<Subscription>,
}

/// A trigger's state from frame to frame.
#[derive(Default)]
struct State {
    shared: Rc<RefCell<Shared>>,
}

/// The element [`ContextMenu::context_menu`] makes: the trigger, with the
/// open menu's place as its last child.
struct Trigger<E> {
    id: ElementId,
    element: Option<E>,
    build: Build,
}

/// What a trigger keeps between its layout and its paint.
struct Laid {
    element: AnyElement,
    /// Whether this trigger draws the open menu this frame.
    draws: Rc<Cell<bool>>,
    shared: Rc<RefCell<Shared>>,
}

impl<E: gpui::ParentElement + IntoElement + 'static> IntoElement for Trigger<E> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<E: gpui::ParentElement + IntoElement + 'static> Element for Trigger<E> {
    type RequestLayoutState = Laid;
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Laid) {
        window.with_optional_element_state::<State, _>(id, |state, window| {
            let state = state.flatten().unwrap_or_default();
            let draws = Rc::new(Cell::new(false));
            let (menu, open, at) = {
                let shared = state.shared.borrow();
                (shared.menu.clone(), shared.open, shared.at)
            };
            let menu = menu
                .filter(|menu| open && !menu.read(cx).is_empty())
                .map(|menu| Drawn {
                    draws: draws.clone(),
                    menu,
                    at,
                    drawn: None,
                });
            let mut element = self
                .element
                .take()
                .expect("a trigger is laid out once")
                .children(menu)
                .into_any_element();
            let layout = element.request_layout(window, cx);
            let laid = Laid {
                element,
                draws,
                shared: state.shared.clone(),
            };
            ((layout, laid), Some(state))
        })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid: &mut Laid,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        let at = laid.shared.borrow().at;
        laid.draws.set(bounds.contains(&at));
        laid.element.prepaint(window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        laid: &mut Laid,
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        // A finger has no right button. Heard before the trigger's own parts
        // paint, so a field inside it takes its long press first; selectable
        // text keeps its own.
        window.on_mouse_event({
            let (shared, build, hitbox) = (laid.shared.clone(), self.build.clone(), hitbox.clone());
            move |event: &LongPressEvent, phase, window, cx| {
                if phase.bubble()
                    && event.phase == TouchPhase::Started
                    && !window.default_prevented()
                    && hitbox.is_hovered(window)
                    && !gpui_base::TextSelection::is_selectable_at(event.start_position, window, cx)
                {
                    window.prevent_default();
                    open(&shared, &build, event.start_position, window, cx);
                }
            }
        });
        // Before the trigger's own parts, so the innermost trigger hears it
        // first, after a field inside it took the keyboard.
        window.on_mouse_event({
            let (shared, build, hitbox) = (laid.shared.clone(), self.build.clone(), hitbox.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase.bubble() && event.button == MouseButton::Right && hitbox.is_hovered(window)
                {
                    cx.stop_propagation();
                    open(&shared, &build, event.position, window, cx);
                }
            }
        });
        laid.element.paint(window, cx);
    }
}

/// `build`'s menu opened at `at`, built after the press is heard, and given
/// the keyboard before its first frame.
fn open(
    shared: &Rc<RefCell<Shared>>,
    build: &Build,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    // What to give the keyboard back to: what holds it, or, where that is
    // the menu this one replaces, what that menu would have.
    let before = window
        .focused(cx)
        .and_then(|focused| match shared.borrow().menu.as_ref() {
            Some(menu) if menu.read(cx).focus_handle() == &focused => menu.read(cx).before(),
            _ => Some(focused),
        });
    {
        let mut shared = shared.borrow_mut();
        shared.menu = None;
        shared._dismissed = None;
        shared.at = at;
        shared.open = true;
    }
    window.defer(cx, {
        let (shared, build) = (shared.clone(), build.clone());
        move |window, cx| {
            let menu = super::view::build(&build, window, cx);
            menu.update(cx, |menu, _| menu.give_back_to(before));
            menu.read(cx).focus_handle().clone().focus(window, cx);
            // Weak: the shared state holds the subscription.
            let dismissed = window.subscribe(&menu, cx, {
                let shared = Rc::downgrade(&shared);
                move |_, _: &DismissEvent, window, _| {
                    if let Some(shared) = shared.upgrade() {
                        shared.borrow_mut().open = false;
                        window.refresh();
                    }
                }
            });
            let mut state = shared.borrow_mut();
            state.menu = Some(menu);
            state._dismissed = Some(dismissed);
            window.refresh();
        }
    });
}

/// The open menu, drawn over the window by the trigger the press landed in;
/// nothing in the trigger's own layout.
struct Drawn {
    draws: Rc<Cell<bool>>,
    menu: Entity<MenuView>,
    at: Point<Pixels>,
    drawn: Option<AnyElement>,
}

impl IntoElement for Drawn {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Drawn {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.draws.get() {
            return;
        }
        let room = window.bounds().size;
        // A wheel while it is up scrolls nothing under it; a press goes
        // through, and closes it.
        let mut menu = deferred(
            anchored().child(
                div()
                    .w(room.width)
                    .h(room.height)
                    .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                    .child(
                        anchored()
                            .position(self.at)
                            .snap_to_window_with_margin(MARGIN)
                            .child(self.menu.clone()),
                    ),
            ),
        )
        .with_priority(super::view::PRIORITY)
        .into_any_element();
        menu.prepaint_as_root(bounds.origin, room.into(), window, cx);
        self.drawn = Some(menu);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(menu) = &mut self.drawn {
            menu.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests;
