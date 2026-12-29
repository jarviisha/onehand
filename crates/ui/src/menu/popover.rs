//! A box opened from a button: the button marked open while it stands, the
//! box hung from the button's opposite edge by one of its corners, a quarter
//! rem off, held inside the window and never flipped.
//!
//! A left press on the button, or Enter or Space while it holds the keyboard,
//! opens it and a second closes it. Open, the box takes the keyboard; Escape
//! inside it, or a press outside where the caller lets one close it, closes
//! it, and the keyboard goes back to what held it if it was still inside.
//! Enter and Space inside it are its controls', never the button's or an
//! outer dialog's.

use crate::Layout as _;
use crate::parts::FloatingSurface as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Bounds, Context, DismissEvent, ElementId, EventEmitter, FocusHandle,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _, Pixels,
    Point, Rems, Render, RenderOnce, Role, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, canvas, deferred, div, point, px,
};
use std::cell::Cell;
use std::rc::Rc;

gpui::actions!(
    popover,
    [
        /// Open or close the box of the button holding the keyboard.
        Toggle,
        /// Close the box holding the keyboard.
        Close,
    ]
);

/// The key context a box's button holds.
const BUTTON: &str = "Popover";
/// The key context an open box holds.
const BOX: &str = "PopoverContent";

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", Toggle, Some(BUTTON)),
        KeyBinding::new("space", Toggle, Some(BUTTON)),
        KeyBinding::new("escape", Close, Some(BOX)),
        // The box is still inside the button's dispatch path: its keys are
        // its controls', not the button's or an outer dialog's.
        KeyBinding::new("enter", gpui::NoAction, Some(BOX)),
        KeyBinding::new("space", gpui::NoAction, Some(BOX)),
    ]);
}

/// How far inside the window a box is held.
const MARGIN: Pixels = px(8.);
/// How far a box stands off its button, in rems.
const OFFSET: f32 = 0.25;

/// What opening or closing runs, with whether it is now open.
type Changed = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// What draws a box's content while it is open.
pub(crate) type Content = Rc<dyn Fn(&mut Window, &mut Context<PopoverState>) -> AnyElement>;

/// Whether a box is open, and the keyboard it took.
pub(crate) struct PopoverState {
    focus: FocusHandle,
    /// What held the keyboard before it opened.
    before: Option<FocusHandle>,
    open: bool,
    changed: Option<Changed>,
    _dismissed: Option<Subscription>,
}

impl PopoverState {
    fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            before: None,
            open: false,
            changed: None,
            _dismissed: None,
        }
    }

    pub(crate) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.turn(false, true, window, cx);
        }
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.turn(!self.open, true, window, cx);
    }

    /// Opened or closed; `announce`d to the caller when a person did it.
    fn turn(&mut self, open: bool, announce: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.open == open {
            return;
        }
        if open {
            self.before = window.focused(cx);
        }
        self.open = open;
        if open {
            self.focus.focus(window, cx);
            // Weak: the subscription is held here.
            let state = cx.entity().downgrade();
            self._dismissed =
                Some(
                    window.subscribe(&cx.entity(), cx, move |_, _: &DismissEvent, window, cx| {
                        _ = state.update(cx, |state, cx| state.dismiss(window, cx));
                        window.refresh();
                    }),
                );
        } else {
            self._dismissed = None;
            if let Some(before) = self.before.take()
                && self.focus.contains_focused(window, cx)
            {
                before.focus(window, cx);
            }
        }
        if announce && let Some(changed) = &self.changed {
            changed(&open, window, cx);
        }
        cx.notify();
    }
}

impl Render for PopoverState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

impl EventEmitter<DismissEvent> for PopoverState {}

/// Where a button was last drawn, kept from frame to frame.
#[derive(Default)]
struct Measured {
    bounds: Bounds<Pixels>,
    measured: bool,
}

/// A button opening a box: what [`crate::menu_below`] and [`crate::popup`]
/// are drawn by.
#[derive(IntoElement)]
pub(crate) struct Popover {
    id: ElementId,
    button: crate::Action,
    content: Content,
    corner: Anchor,
    /// The surface a box draws round its content; a menu draws its own.
    surface: bool,
    /// Whether a press outside closes it; a menu hears its own.
    press_out_closes: bool,
    open: Option<bool>,
    changed: Option<Changed>,
    /// The box's width; its content's without one.
    width: Option<Rems>,
    /// Whether the content reaches the surface's edges.
    flush: bool,
}

impl Popover {
    pub(crate) fn new(id: impl Into<ElementId>, button: crate::Action, content: Content) -> Self {
        Self {
            id: id.into(),
            button,
            content,
            corner: Anchor::TopLeft,
            surface: true,
            press_out_closes: true,
            open: None,
            changed: None,
            width: None,
            flush: false,
        }
    }

    pub(crate) fn corner(mut self, corner: Anchor) -> Self {
        self.corner = corner;
        self
    }

    /// Drawing no surface of its own, nor closing on a press outside: a menu
    /// draws and hears both itself.
    pub(crate) fn for_menu(mut self) -> Self {
        self.surface = false;
        self.press_out_closes = false;
        self
    }

    pub(crate) fn width(mut self, width: Rems) -> Self {
        self.width = Some(width);
        self
    }

    pub(crate) fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    pub(crate) fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub(crate) fn on_open_change(
        mut self,
        changed: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.changed = Some(Rc::new(changed));
        self
    }
}

/// The point a box's `corner` hangs from: the button's opposite edge, `gap`
/// off it.
fn hung_from(corner: Anchor, button: Bounds<Pixels>, gap: Pixels) -> Point<Pixels> {
    match corner {
        Anchor::TopLeft => button.bottom_left() + point(px(0.), gap),
        Anchor::TopCenter => button.bottom_center() + point(px(0.), gap),
        Anchor::TopRight => button.bottom_right() + point(px(0.), gap),
        Anchor::BottomLeft => button.origin - point(px(0.), gap),
        Anchor::BottomCenter => button.top_center() - point(px(0.), gap),
        Anchor::BottomRight => button.top_right() - point(px(0.), gap),
        Anchor::LeftCenter => button.right_center() + point(gap, px(0.)),
        Anchor::RightCenter => button.left_center() - point(gap, px(0.)),
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| PopoverState::new(cx));
        state.update(cx, |state, cx| {
            state.changed = self.changed;
            if let Some(open) = self.open {
                state.turn(open, false, window, cx);
            }
        });
        let open = state.read(cx).open;
        let measured =
            window.use_keyed_state((self.id.clone(), "anchor"), cx, |_, _| Measured::default());
        let (corner, gap) = (self.corner, window.rem_size() * OFFSET);
        let at = Rc::new(Cell::new(hung_from(corner, measured.read(cx).bounds, gap)));
        let parent = window.current_view();
        // The box holding the button is what its parent lays out, so it takes
        // the button's own room: its width, less where the button gives way,
        // and the whole row where it fills one.
        let root = div()
            .id(self.id.clone())
            .when_some(self.button.least(), |root, least| {
                root.flex().flex_shrink(1.).min_w(least).max_w_full()
            })
            .when(self.button.fills_row(), |root| root.w_full())
            .key_context(BUTTON)
            .on_action({
                let state = state.clone();
                move |_: &Toggle, window, cx| {
                    state.update(cx, |state, cx| state.toggle(window, cx));
                    cx.notify(parent);
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let state = state.clone();
                move |_, window, cx| {
                    cx.stop_propagation();
                    // A press outside the open box already closed it.
                    state.update(cx, |state, cx| {
                        if state.open == open {
                            state.toggle(window, cx);
                        }
                    });
                    cx.notify(parent);
                }
            })
            .child(self.button.opened(open))
            .child(
                canvas(
                    {
                        let (measured, at) = (measured.clone(), at.clone());
                        move |bounds, window, cx| {
                            at.set(hung_from(corner, bounds, gap));
                            let first = measured.update(cx, |measured, _| {
                                let first = !measured.measured;
                                *measured = Measured {
                                    bounds,
                                    measured: true,
                                };
                                first
                            });
                            // Opened before the button was ever drawn: the
                            // box waits a frame for where to hang.
                            if first && open {
                                window.request_animation_frame();
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
                .top_0()
                .left_0(),
            );
        if !open || !measured.read(cx).measured {
            return root;
        }
        let focus = state.read(cx).focus.clone();
        let (content, surface, flush) = (self.content, self.surface, self.flush);
        let inner = div()
            .id("content")
            .v_flex()
            .occlude()
            .tab_group()
            .when(surface, |this| {
                this.floating_surface(cx).when(!flush, |this| this.p_3())
            })
            .when_some(self.width, |this, width| this.w(width))
            .child(state.update(cx, |_, cx| content(window, cx)));
        let held = div()
            .id("content")
            .role(Role::Dialog)
            .occlude()
            .tab_group()
            .track_focus(&focus)
            .key_context(BOX)
            .on_action({
                let state = state.clone();
                move |_: &Close, window, cx| state.update(cx, |state, cx| state.dismiss(window, cx))
            })
            .when(self.press_out_closes, |this| {
                let state = state.clone();
                this.on_mouse_down_out(move |_, window, cx| {
                    state.update(cx, |state, cx| state.dismiss(window, cx));
                    cx.notify(parent);
                })
            })
            .child(inner);
        root.child(
            deferred(
                crate::overlay::place::placed(at.get(), MARGIN)
                    .by(corner)
                    .following(at)
                    .blocks()
                    .child(held),
            )
            .with_priority(super::view::PRIORITY),
        )
    }
}

#[cfg(test)]
mod tests;
