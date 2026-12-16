//! One text selection per window, across every piece of selectable text in
//! it: each view of text registers as it is painted, a press starts a
//! selection on the text under it (or the text standing nearest above),
//! a drag moves its far end, a release ends it, and each run of words paints
//! and copies the part of it that falls between the two ends.

use super::SelectionScope;
use gpui::{
    AnyWeakEntity, App, Bounds, Element, ElementId, EntityId, Global, GlobalElementId, Hitbox,
    InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Style, Window, WindowId,
};
use std::{collections::HashMap, rc::Rc};

gpui::actions!(
    selection,
    [
        /// Copy the window's selected text.
        Copy,
        /// Select all of the focused view's text.
        SelectAll
    ]
);

/// The context a view of text takes, where its keys are bound.
pub(crate) const VIEW_CONTEXT: &str = "Prose";
/// The context round a window's root, where Copy is bound: shallower than
/// the library's own, so its Copy is tried first while it still draws text.
pub(crate) const WINDOW_CONTEXT: &str = "Selection";

/// A view's whole text as a selection of all of it copies it.
pub(crate) type Whole = Rc<dyn Fn() -> String>;

/// One view of text as last painted: where it stands, where its content
/// starts (its scroll taken off), the scope it was drawn in, its place in
/// the paint order, the boxes its words fill, and the words a selection
/// covers in it, in paint order.
struct Registration {
    alive: AnyWeakEntity,
    hitbox: Hitbox,
    bounds: Bounds<Pixels>,
    origin: Point<Pixels>,
    scope: SelectionScope,
    order: u64,
    words: Vec<Bounds<Pixels>>,
    copied: Vec<String>,
    focus: gpui::FocusHandle,
    revision: u64,
    whole: Whole,
}

/// One end of a selection: the view it fell in, the point relative to that
/// view's content, and whether it fell on words.
#[derive(Clone, Copy, PartialEq)]
struct End {
    view: EntityId,
    at: Point<Pixels>,
    on_words: bool,
}

#[derive(Default)]
struct Selection {
    views: HashMap<EntityId, Registration>,
    /// The next view's place in this frame's paint order.
    next_order: u64,
    /// The scopes being drawn, the innermost last.
    scopes: Vec<SelectionScope>,
    active: SelectionScope,
    anchor: Option<End>,
    cursor: Option<End>,
    selecting: bool,
    /// Whether either end ever fell on words: a drag across margins alone
    /// selects nothing.
    hit_words: bool,
    /// A press this frame belongs to a part that selects on its own.
    held_off: bool,
    /// The view selected whole by Select All.
    all: Option<EntityId>,
    /// The view painting now, and its words so far.
    painting: Option<(EntityId, Vec<Bounds<Pixels>>, Vec<String>)>,
}

#[derive(Default)]
struct Selections(HashMap<WindowId, Selection>);

impl Global for Selections {}

fn with<R>(window: &Window, cx: &mut App, f: impl FnOnce(&mut Selection) -> R) -> R {
    let id = window.window_handle().window_id();
    f(cx.default_global::<Selections>().0.entry(id).or_default())
}

fn read<R>(window: &Window, cx: &App, f: impl FnOnce(&Selection) -> R) -> Option<R> {
    let id = window.window_handle().window_id();
    cx.try_global::<Selections>()?.0.get(&id).map(f)
}

impl Selection {
    /// A selection with something in it: two different ends, one on words.
    fn spans(&self) -> Option<(End, End)> {
        if self.all.is_some() {
            return None;
        }
        let (anchor, cursor) = (self.anchor?, self.cursor?);
        (self.hit_words && anchor != cursor).then_some((anchor, cursor))
    }

    fn live(&self, view: &EntityId) -> Option<&Registration> {
        self.views
            .get(view)
            .filter(|view| view.scope == self.active && view.alive.upgrade().is_some())
    }

    /// The end at `point`: in the view under it (the smallest, then the
    /// first painted), else the nearest view whose top is above it, else the
    /// topmost.
    fn end_at(&self, point: Point<Pixels>, window: &Window) -> Option<End> {
        let views = self.views.iter().filter(|(id, _)| self.live(id).is_some());
        let hit = views
            .clone()
            .filter(|(_, view)| view.hitbox.is_hovered(window))
            .min_by(|(_, a), (_, b)| {
                let area = |bounds: &Bounds<Pixels>| {
                    f32::from(bounds.size.width) * f32::from(bounds.size.height)
                };
                area(&a.bounds)
                    .total_cmp(&area(&b.bounds))
                    .then(a.order.cmp(&b.order))
            });
        let (id, view, on) = match hit {
            Some((id, view)) => (id, view, true),
            None => {
                let (id, view) = views
                    .clone()
                    .filter(|(_, view)| view.bounds.top() <= point.y)
                    .max_by(|(_, a), (_, b)| {
                        f32::from(a.bounds.top()).total_cmp(&f32::from(b.bounds.top()))
                    })
                    .or_else(|| {
                        views.min_by(|(_, a), (_, b)| {
                            f32::from(a.bounds.top()).total_cmp(&f32::from(b.bounds.top()))
                        })
                    })?;
                (id, view, false)
            }
        };
        Some(End {
            view: *id,
            at: point - view.origin,
            on_words: on && view.words.iter().any(|words| words.contains(&point)),
        })
    }

    /// Nothing selected.
    fn clear(&mut self) -> bool {
        self.selecting = false;
        self.all.take().is_some() | self.anchor.take().is_some() | self.cursor.take().is_some()
    }

    /// Whether either end, or a selection of all, is in `view`.
    fn holds(&self, view: EntityId) -> bool {
        self.all == Some(view)
            || [self.anchor, self.cursor]
                .iter()
                .flatten()
                .any(|end| end.view == view)
    }

    /// Every view a selection reaches, to be drawn again.
    fn views_to_draw(&self) -> Vec<EntityId> {
        self.views.keys().copied().collect()
    }
}

/// Draw again every view of text in `window`.
fn redraw(window: &Window, cx: &mut App) {
    let views = with(window, cx, |selection| selection.views_to_draw());
    for view in views {
        cx.notify(view);
    }
}

/// The part of `view`'s content a selection covers in `window`, as two
/// window points: none at a side the selection runs past.
pub(crate) type Band = (Option<Point<Pixels>>, Option<Point<Pixels>>);

/// The band of the view painting now, if a selection reaches it.
pub(crate) fn band(window: &Window, cx: &App) -> Option<Band> {
    read(window, cx, |selection| {
        let (view, _, _) = selection.painting.as_ref()?;
        if let Some(all) = selection.all {
            return (all == *view).then_some((None, None));
        }
        let (anchor, cursor) = selection.spans()?;
        let place = |end: &End| -> Option<(u64, Point<Pixels>)> {
            let view = selection.live(&end.view)?;
            Some((view.order, view.origin + end.at))
        };
        let (a, c) = (place(&anchor)?, place(&cursor)?);
        let before = |a: (u64, Point<Pixels>), c: (u64, Point<Pixels>)| {
            (a.0, a.1.y, a.1.x) <= (c.0, c.1.y, c.1.x)
        };
        let (first, last, first_end, last_end) = match before(a, c) {
            true => (a, c, anchor, cursor),
            false => (c, a, cursor, anchor),
        };
        let order = selection.live(view)?.order;
        (first.0..=last.0).contains(&order).then(|| {
            (
                (first_end.view == *view).then_some(first.1),
                (last_end.view == *view).then_some(last.1),
            )
        })
    })
    .flatten()
}

/// Words a selection covers in the view painting now, `copied` as they copy,
/// standing in `bounds`.
pub(crate) fn covered(copied: String, cx: &mut App, window: &Window) {
    with(window, cx, |selection| {
        if let Some((_, _, pieces)) = selection.painting.as_mut() {
            pieces.push(copied);
        }
    });
}

/// Words of the view painting now standing in `bounds`, where a press
/// counts as a press on words.
pub(crate) fn words_at(bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    with(window, cx, |selection| {
        if let Some((_, words, _)) = selection.painting.as_mut() {
            words.push(bounds);
        }
    });
}

/// Whether a press let go now ends a drag that selected something, rather
/// than a press on what lies under it; the selection ends either way.
pub(crate) fn end(window: &Window, cx: &mut App) -> bool {
    with(window, cx, |selection| {
        selection.selecting = false;
        selection.spans().is_some()
    })
}

/// The view painting now, for a run that selects on a press of its own.
pub(crate) fn painting(window: &Window, cx: &App) -> Option<EntityId> {
    read(window, cx, |selection| {
        selection.painting.as_ref().map(|(view, _, _)| *view)
    })
    .flatten()
}

/// `view`'s words from window point `from` to `to` selected, as a double
/// or triple press selects a word or a run.
pub(crate) fn select_between(
    view: EntityId,
    from: Point<Pixels>,
    to: Point<Pixels>,
    window: &Window,
    cx: &mut App,
) {
    let chosen = with(window, cx, |selection| {
        let origin = selection.views.get(&view)?.origin;
        selection.clear();
        let end = |at: Point<Pixels>| End {
            view,
            at: at - origin,
            on_words: true,
        };
        selection.anchor = Some(end(from));
        selection.cursor = Some(end(to));
        selection.hit_words = true;
        Some(())
    });
    if chosen.is_some() {
        redraw(window, cx);
    }
}

/// All of `view`'s words selected, as Select All in it does.
pub(crate) fn select_all(view: EntityId, window: &Window, cx: &mut App) {
    with(window, cx, |selection| {
        selection.clear();
        selection.all = Some(view);
    });
    redraw(window, cx);
}

/// The selected text, trimmed, to the clipboard; with none, the key goes on.
pub(crate) fn copy(window: &mut Window, cx: &mut App) {
    let text = selected_text(window, cx);
    match text.trim() {
        "" => cx.propagate(),
        text => cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string())),
    }
}

/// The keys a selection answers to.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        gpui::KeyBinding::new("secondary-c", Copy, Some(WINDOW_CONTEXT)),
        gpui::KeyBinding::new("secondary-a", SelectAll, Some(VIEW_CONTEXT)),
    ]);
}

/// A press this frame starts no selection.
pub(crate) fn hold_off(window: &Window, cx: &mut App) {
    with(window, cx, |selection| selection.held_off = true);
}

/// The text selected in `window`: each view's words in paint order, views
/// with nothing but blanks left out, one line between views.
pub(crate) fn selected_text(window: &Window, cx: &App) -> String {
    read(window, cx, |selection| {
        if let Some(all) = selection.all {
            return selection
                .live(&all)
                .map(|view| (view.whole)())
                .unwrap_or_default();
        }
        if selection.spans().is_none() {
            return String::new();
        }
        let mut views: Vec<&Registration> = selection
            .views
            .keys()
            .filter_map(|id| selection.live(id))
            .collect();
        views.sort_by_key(|view| view.order);
        views
            .iter()
            .map(|view| view.copied.concat())
            .filter(|text| !text.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    })
    .unwrap_or_default()
}

/// The element that hears every press, drag and release in a window for
/// its selection. It stands first in the root, so of the listeners that
/// hear a press as it bubbles, it hears it last: a part that holds the
/// press off has already said so.
pub(crate) struct Layer;

impl IntoElement for Layer {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Layer {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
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
            position: gpui::Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        with(window, cx, |selection| {
            selection.next_order = 0;
            selection
                .views
                .retain(|_, view| view.alive.upgrade().is_some());
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        window.on_mouse_event(|event: &MouseDownEvent, phase, window, cx| {
            if event.button != MouseButton::Left {
                return;
            }
            if phase.capture() {
                // Any left press clears, even one a part holds off.
                let had = with(window, cx, |selection| {
                    selection.held_off = false;
                    selection.clear()
                });
                if had {
                    redraw(window, cx);
                }
                return;
            }
            if event.click_count != 1 {
                return;
            }
            let began = with(window, cx, |selection| {
                if selection.held_off {
                    return None;
                }
                let end = selection.end_at(event.position, window)?;
                selection.anchor = Some(end);
                selection.cursor = Some(end);
                selection.hit_words = end.on_words;
                selection.selecting = true;
                // The view a selection begins in on words takes the keys.
                Some(
                    end.on_words
                        .then(|| {
                            selection
                                .views
                                .get(&end.view)
                                .map(|view| view.focus.clone())
                        })
                        .flatten(),
                )
            });
            if let Some(focus) = began {
                if let Some(focus) = focus {
                    window.focus(&focus, cx);
                }
                redraw(window, cx);
            }
        });
        window.on_mouse_event(|event: &MouseMoveEvent, phase, window, cx| {
            if !phase.bubble() || cx.has_active_drag() {
                return;
            }
            let moved = with(window, cx, |selection| {
                if !selection.selecting {
                    return false;
                }
                let Some(end) = selection.end_at(event.position, window) else {
                    return false;
                };
                selection.hit_words |= end.on_words;
                selection.cursor.replace(end) != Some(end)
            });
            if moved {
                redraw(window, cx);
            }
        });
        window.on_mouse_event(|_: &MouseUpEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            let dropped = with(window, cx, |selection| {
                if !selection.selecting {
                    return false;
                }
                selection.selecting = false;
                if selection.hit_words {
                    return false;
                }
                selection.anchor = None;
                selection.cursor = None;
                true
            });
            if dropped {
                redraw(window, cx);
            }
        });
    }
}

/// A view of text taking part in its window's selection: `child` painted
/// as `view`, alive while `alive` is, its content starting `scrolled` off
/// its top.
pub(crate) struct Participant<E> {
    pub(crate) view: EntityId,
    pub(crate) alive: AnyWeakEntity,
    /// Its keys' focus.
    pub(crate) focus: gpui::FocusHandle,
    /// Bumped when its text is replaced: a selection in it ends.
    pub(crate) revision: u64,
    pub(crate) whole: Whole,
    pub(crate) scrolled: Point<Pixels>,
    pub(crate) child: E,
}

impl<E: Element> IntoElement for Participant<E> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<E: Element> Element for Participant<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = (E::PrepaintState, Hitbox);

    fn id(&self) -> Option<ElementId> {
        self.child.id()
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        self.child.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.child.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hitbox = window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);
        let child = self
            .child
            .prepaint(id, inspector, bounds, layout, window, cx);
        (child, hitbox)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        (prepainted, hitbox): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (view, scrolled) = (self.view, self.scrolled);
        // Its place in the order is taken before its words paint, so they
        // read it.
        let ended = with(window, cx, |selection| {
            let order = selection.next_order;
            selection.next_order += 1;
            let scope = selection.scopes.last().copied().unwrap_or_default();
            selection.painting = Some((view, Vec::new(), Vec::new()));
            let selecting = selection.selecting;
            let (revision, whole) = (self.revision, self.whole.clone());
            let was = selection.views.insert(
                view,
                Registration {
                    alive: self.alive.clone(),
                    hitbox: hitbox.clone(),
                    bounds,
                    origin: bounds.origin + scrolled,
                    scope,
                    order,
                    words: Vec::new(),
                    copied: Vec::new(),
                    focus: self.focus.clone(),
                    revision,
                    whole,
                },
            );
            // A replaced text, or a view grown or shrunk while no drag
            // holds it, ends a selection with an end in it.
            let moved = was.is_some_and(|was| {
                was.revision != revision
                    || (!selecting && was.bounds.size.height != bounds.size.height)
            });
            moved && selection.holds(view) && selection.clear()
        });
        if ended {
            redraw(window, cx);
        }
        self.child
            .paint(id, inspector, bounds, layout, prepainted, window, cx);
        with(window, cx, |selection| {
            if let Some((view, words, copied)) = selection.painting.take()
                && let Some(registration) = selection.views.get_mut(&view)
            {
                registration.words = words;
                registration.copied = copied;
            }
        });
    }
}

/// `child` drawn under `scope`: what registers in it takes part in a
/// selection only while `scope` is the window's active one.
pub(crate) struct Scoped<E> {
    pub(crate) scope: SelectionScope,
    pub(crate) child: E,
}

impl<E> Scoped<E> {
    fn under<R>(
        &mut self,
        window: &mut Window,
        cx: &mut App,
        f: impl FnOnce(&mut E, &mut Window, &mut App) -> R,
    ) -> R {
        with(window, cx, |selection| selection.scopes.push(self.scope));
        let out = f(&mut self.child, window, cx);
        with(window, cx, |selection| selection.scopes.pop());
        out
    }
}

impl<E: Element> IntoElement for Scoped<E> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<E: Element> Element for Scoped<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.child.id()
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        self.child.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.under(window, cx, |child, window, cx| {
            child.request_layout(id, inspector, window, cx)
        })
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.under(window, cx, |child, window, cx| {
            child.prepaint(id, inspector, bounds, layout, window, cx)
        })
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepainted: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.under(window, cx, |child, window, cx| {
            child.paint(id, inspector, bounds, layout, prepainted, window, cx)
        });
    }
}
