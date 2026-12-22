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
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

mod scroll;

pub(crate) use scroll::Aim;
use scroll::{Autoscroll, aim_scroll};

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
/// a box's, so a box's own Copy is tried first.
pub(crate) const WINDOW_CONTEXT: &str = "Selection";

/// A view's whole text as a selection of all of it copies it.
pub(crate) type Whole = Rc<dyn Fn() -> String>;

/// One view of text as last painted: where it stands, where its content
/// starts (its scroll taken off), the scope it was drawn in, the boxes its
/// words fill, and the words a selection covers in it, in paint order.
struct Registration {
    alive: AnyWeakEntity,
    /// The gpui view it was painted in: a cached panel draws again only
    /// when it is told itself, not when its text is.
    holder: EntityId,
    hitbox: Hitbox,
    bounds: Bounds<Pixels>,
    origin: Point<Pixels>,
    scope: SelectionScope,
    words: Vec<Bounds<Pixels>>,
    /// What its runs copied, each with the block it stands in.
    copied: Vec<(Option<usize>, String)>,
    /// The blocks it painted, each with its top and bottom in its content.
    blocks: Vec<(usize, Pixels, Pixels)>,
    /// What each block copied when last painted, while a selection lasts.
    kept: HashMap<usize, String>,
    /// A block's words, for a view that paints only the blocks it shows.
    block_text: Option<BlockText>,
    focus: gpui::FocusHandle,
    revision: u64,
    whole: Whole,
    /// It scrolls its own content, rather than a box round it.
    scrolls_itself: bool,
}

/// One end of a selection: the view it fell in, the point relative to that
/// view's content, and whether it fell on words.
#[derive(Clone, Copy, PartialEq)]
struct End {
    view: EntityId,
    at: Point<Pixels>,
    on_words: bool,
    /// The block it fell in, of those the view painted.
    block: Option<usize>,
}

impl Registration {
    /// The painted block at `y` in its content: the last whose top is
    /// above, else the first.
    fn block_at(&self, y: Pixels) -> Option<usize> {
        self.blocks
            .iter()
            .rev()
            .find(|(_, top, _)| *top <= y)
            .or(self.blocks.first())
            .map(|(ix, _, _)| *ix)
    }
}

/// A block's words, as a copy of the whole takes them.
pub(crate) type BlockText = Rc<dyn Fn(usize) -> Option<String>>;

/// The view painting now: its words so far, what they copied, the block
/// painting now, and the blocks painted.
struct Painting {
    view: EntityId,
    words: Vec<Bounds<Pixels>>,
    copied: Vec<(Option<usize>, String)>,
    block: Option<usize>,
    blocks: Vec<(usize, Pixels, Pixels)>,
}

#[derive(Default)]
struct Selection {
    views: HashMap<EntityId, Registration>,
    /// Every view in paint order, those not painted lately kept where they
    /// last stood among the rest: a row scrolled out of a list keeps its
    /// place before or after the rows painted now.
    sequence: Vec<EntityId>,
    /// Each view's place in `sequence`, read many times a frame.
    orders: HashMap<EntityId, usize>,
    /// The view painted last in this frame.
    last_painted: Option<EntityId>,
    /// The views drawn at the last press or move, or painted since: only
    /// these take an end. A view kept from an earlier frame (a cached
    /// panel) hears the event though it does not paint; one no longer drawn
    /// does neither.
    drawn: HashSet<EntityId>,
    /// The scopes being drawn, the innermost last.
    scopes: Vec<SelectionScope>,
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
    painting: Option<Painting>,
    /// A drag held past the edge of what shows scrolling it.
    scroll: Option<Autoscroll>,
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
        self.views.get(view).filter(|view| {
            view.scope == SelectionScope::default() && view.alive.upgrade().is_some()
        })
    }

    /// The end at `point`: in the view under it (the smallest, then the
    /// first painted), else the nearest view whose top is above it, else the
    /// topmost.
    fn end_at(&self, point: Point<Pixels>, window: &Window) -> Option<End> {
        let views = self
            .views
            .iter()
            .filter(|(id, _)| self.drawn.contains(id) && self.live(id).is_some());
        let hit = views
            .clone()
            .filter(|(_, view)| view.hitbox.is_hovered(window))
            .min_by(|(a_id, a), (b_id, b)| {
                let area = |bounds: &Bounds<Pixels>| {
                    f32::from(bounds.size.width) * f32::from(bounds.size.height)
                };
                area(&a.bounds)
                    .total_cmp(&area(&b.bounds))
                    .then(self.order_of(a_id).cmp(&self.order_of(b_id)))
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
        let at = point - view.origin;
        Some(End {
            view: *id,
            at,
            on_words: on && view.words.iter().any(|words| words.contains(&point)),
            block: view.block_at(at.y),
        })
    }

    /// `view`'s place in the paint order.
    fn order_of(&self, view: &EntityId) -> usize {
        self.orders.get(view).copied().unwrap_or(usize::MAX)
    }

    /// `orders` read again from `sequence`, after it changed.
    fn reorder(&mut self) {
        self.orders = (self.sequence.iter().enumerate())
            .map(|(at, id)| (*id, at))
            .collect();
    }

    /// `view` painted now: after the view painted before it this frame, else
    /// where it stood; a view never painted before goes after them all.
    // ponytail: a frame whose views were all never painted (a jump far up a
    // list) puts them after the rest; order by content place if that bites.
    fn place(&mut self, view: EntityId) {
        let at = self.orders.get(&view).copied();
        let after = self
            .last_painted
            .replace(view)
            .and_then(|last| self.orders.get(&last).copied());
        match (at, after) {
            (Some(at), Some(after)) if at < after => {
                self.sequence.remove(at);
                self.sequence.insert(after, view);
            }
            (Some(_), _) => return,
            (None, Some(after)) => self.sequence.insert(after + 1, view),
            (None, None) => self.sequence.push(view),
        }
        self.reorder();
    }

    /// Nothing selected.
    fn clear(&mut self) -> bool {
        self.selecting = false;
        self.scroll = None;
        // A view not painted again keeps none of what this selection covered.
        for view in self.views.values_mut() {
            view.kept.clear();
            view.copied.clear();
        }
        self.all.take().is_some() | self.anchor.take().is_some() | self.cursor.take().is_some()
    }

    /// The selection's two ends, the one first in paint order and down the
    /// window first, each with its view's order and its window point.
    fn ordered(&self) -> Option<[(End, usize, Point<Pixels>); 2]> {
        let (anchor, cursor) = self.spans()?;
        let place = |end: End| {
            let view = self.live(&end.view)?;
            Some((end, self.order_of(&end.view), view.origin + end.at))
        };
        let (a, c) = (place(anchor)?, place(cursor)?);
        Some(match (a.1, a.2.y, a.2.x) <= (c.1, c.2.y, c.2.x) {
            true => [a, c],
            false => [c, a],
        })
    }

    /// What `view` copies: its runs' words; for a view that paints only the
    /// blocks it shows, the blocks between its ends whole, those it painted
    /// or an end fell in as their runs copied them.
    fn copied_of(&self, id: EntityId, view: &Registration) -> String {
        let Some(text_of) = &view.block_text else {
            return view.copied.iter().map(|(_, text)| text.as_str()).collect();
        };
        let Some([(first, ..), (last, ..)]) = self.ordered() else {
            return String::new();
        };
        let start = match first.view == id {
            true => first.block.unwrap_or(0),
            false => 0,
        };
        let end = match last.view == id {
            true => last.block.unwrap_or(usize::MAX),
            false => usize::MAX,
        };
        let mut out = String::new();
        for ix in start..=end {
            let Some(whole) = text_of(ix) else {
                break;
            };
            let painted = view.blocks.iter().any(|(block, _, _)| *block == ix);
            let at_end = (ix == start && first.view == id) || (ix == end && last.view == id);
            match painted || at_end {
                true => out.push_str(view.kept.get(&ix).map_or("", String::as_str)),
                false => out.push_str(&whole),
            }
        }
        out
    }

    /// Whether either end, or a selection of all, is in `view`.
    fn holds(&self, view: EntityId) -> bool {
        self.all == Some(view)
            || [self.anchor, self.cursor]
                .iter()
                .flatten()
                .any(|end| end.view == view)
    }

    /// The views drawn now and what holds them, to be drawn again: one not
    /// drawn paints afresh when it is.
    fn views_to_draw(&self) -> HashSet<EntityId> {
        self.drawn
            .iter()
            .flat_map(|id| [Some(*id), self.views.get(id).map(|view| view.holder)])
            .flatten()
            .collect()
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
        let view = selection.painting.as_ref()?.view;
        if let Some(all) = selection.all {
            return (all == view).then_some((None, None));
        }
        let [(first, first_order, first_at), (last, last_order, last_at)] = selection.ordered()?;
        selection.live(&view)?;
        let order = selection.order_of(&view);
        (first_order..=last_order).contains(&order).then(|| {
            (
                (first.view == view).then_some(first_at),
                (last.view == view).then_some(last_at),
            )
        })
    })
    .flatten()
}

/// Words a selection covers in the view painting now, `copied` as they copy,
/// standing in `bounds`.
pub(crate) fn covered(copied: String, cx: &mut App, window: &Window) {
    with(window, cx, |selection| {
        if let Some(painting) = selection.painting.as_mut() {
            painting.copied.push((painting.block, copied));
        }
    });
}

/// Words of the view painting now standing in `bounds`, where a press
/// counts as a press on words.
pub(crate) fn words_at(bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    with(window, cx, |selection| {
        if let Some(painting) = selection.painting.as_mut() {
            painting.words.push(bounds);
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
        selection.painting.as_ref().map(|painting| painting.view)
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
        selection.clear();
        let registration = selection.views.get(&view)?;
        let end = |at: Point<Pixels>| {
            let at = at - registration.origin;
            End {
                view,
                at,
                on_words: true,
                block: registration.block_at(at.y),
            }
        };
        let (anchor, cursor) = (end(from), end(to));
        selection.anchor = Some(anchor);
        selection.cursor = Some(cursor);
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

/// A closed window's selection goes with it.
pub(crate) fn forget_closed(cx: &mut App) {
    cx.on_window_closed(|cx, id| {
        if cx.has_global::<Selections>() {
            cx.global_mut::<Selections>().0.remove(&id);
        }
    })
    .detach();
}

/// The views the selection's two ends fell in.
#[cfg(test)]
pub(crate) fn ends_in(window: &Window, cx: &App) -> Vec<EntityId> {
    read(window, cx, |selection| {
        [selection.anchor, selection.cursor]
            .into_iter()
            .flatten()
            .map(|end| end.view)
            .collect()
    })
    .unwrap_or_default()
}

/// The windows holding a selection's state.
#[cfg(test)]
pub(crate) fn windows_held(cx: &App) -> usize {
    cx.try_global::<Selections>()
        .map_or(0, |selections| selections.0.len())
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

/// The text selected in `window`: the words of each view from one end to
/// the other in paint order, views with nothing but blanks left out, one
/// line between views. A view past the ends may still hold what it copied
/// when a drag last reached it, scrolled away before it painted again.
pub(crate) fn selected_text(window: &Window, cx: &App) -> String {
    read(window, cx, |selection| {
        if let Some(all) = selection.all {
            return selection
                .live(&all)
                .map(|view| (view.whole)())
                .unwrap_or_default();
        }
        let Some([(_, first, _), (_, last, _)]) = selection.ordered() else {
            return String::new();
        };
        let mut views: Vec<(EntityId, &Registration)> = selection
            .views
            .keys()
            .filter(|id| (first..=last).contains(&selection.order_of(id)))
            .filter_map(|id| Some((*id, selection.live(id)?)))
            .collect();
        views.sort_by_key(|(id, _)| selection.order_of(id));
        views
            .iter()
            .map(|(id, view)| selection.copied_of(*id, view))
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
            selection.last_painted = None;
            selection
                .views
                .retain(|_, view| view.alive.upgrade().is_some());
            let views = &selection.views;
            let had = selection.sequence.len();
            selection.sequence.retain(|id| views.contains_key(id));
            if selection.sequence.len() != had {
                selection.reorder();
            }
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
                // Any left press clears, even one a part holds off; the
                // views drawn till now are drawn again, before the views
                // drawn at this press mark themselves.
                let drawn = with(window, cx, |selection| {
                    selection.held_off = false;
                    let had = selection.clear();
                    let drawn = selection.views_to_draw();
                    selection.drawn.clear();
                    had.then_some(drawn)
                });
                for view in drawn.into_iter().flatten() {
                    cx.notify(view);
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
            if phase.capture() {
                // Painted first, heard first: the views drawn mark themselves after.
                with(window, cx, |selection| selection.drawn.clear());
                return;
            }
            if cx.has_active_drag() {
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
            if read(window, cx, |selection| selection.selecting) == Some(true) {
                aim_scroll(event.position, window, cx);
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
                selection.scroll = None;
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

/// Whether `point`, where the pointer is, is on words a selection in
/// `window` can begin on.
pub(crate) fn is_selectable_at(point: Point<Pixels>, window: &Window, cx: &App) -> bool {
    read(window, cx, |selection| {
        selection
            .end_at(point, window)
            .is_some_and(|end| end.on_words)
    })
    .unwrap_or(false)
}

/// Block `ix` of the view painting now: what its runs copy is kept as its.
pub(crate) struct Block<E> {
    pub(crate) ix: usize,
    pub(crate) child: E,
}

impl<E: Element> IntoElement for Block<E> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<E: Element> Element for Block<E> {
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
        self.child
            .prepaint(id, inspector, bounds, layout, window, cx)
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
        let ix = self.ix;
        with(window, cx, |selection| {
            let origin = selection
                .painting
                .as_ref()
                .and_then(|painting| selection.views.get(&painting.view))
                .map(|view| view.origin);
            if let (Some(painting), Some(origin)) = (selection.painting.as_mut(), origin) {
                painting.block = Some(ix);
                painting
                    .blocks
                    .push((ix, bounds.top() - origin.y, bounds.bottom() - origin.y));
            }
        });
        self.child
            .paint(id, inspector, bounds, layout, prepainted, window, cx);
        with(window, cx, |selection| {
            if let Some(painting) = selection.painting.as_mut() {
                painting.block = None;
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
    /// It scrolls its content itself, rather than a box round it.
    pub(crate) scrolls_itself: bool,
    /// A block's words, when it paints only the blocks it shows.
    pub(crate) block_text: Option<BlockText>,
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
        let holder = window.current_view();
        // Its place in the order is taken before its words paint, so they
        // read it.
        let ended = with(window, cx, |selection| {
            selection.drawn.insert(view);
            selection.place(view);
            let scope = selection.scopes.last().copied().unwrap_or_default();
            selection.painting = Some(Painting {
                view,
                words: Vec::new(),
                copied: Vec::new(),
                block: None,
                blocks: Vec::new(),
            });
            let selecting = selection.selecting;
            let (revision, whole) = (self.revision, self.whole.clone());
            let was = selection.views.remove(&view);
            // What its blocks copied lasts while they keep their places.
            let kept = was
                .as_ref()
                .filter(|was| was.revision == revision && was.bounds.size == bounds.size)
                .map(|was| was.kept.clone())
                .unwrap_or_default();
            selection.views.insert(
                view,
                Registration {
                    alive: self.alive.clone(),
                    holder,
                    hitbox: hitbox.clone(),
                    bounds,
                    origin: bounds.origin + scrolled,
                    scope,
                    words: Vec::new(),
                    copied: Vec::new(),
                    blocks: Vec::new(),
                    kept,
                    block_text: self.block_text.clone(),
                    focus: self.focus.clone(),
                    revision,
                    whole,
                    scrolls_itself: self.scrolls_itself,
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
        // Replayed with a view kept from an earlier frame, so it marks a
        // view drawn though it does not paint again.
        let mark = move |phase: gpui::DispatchPhase, window: &mut Window, cx: &mut App| {
            if phase.capture() {
                with(window, cx, |selection| selection.drawn.insert(view));
            }
        };
        window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| mark(phase, window, cx));
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| mark(phase, window, cx));
        self.child
            .paint(id, inspector, bounds, layout, prepainted, window, cx);
        with(window, cx, |selection| {
            if let Some(painting) = selection.painting.take()
                && let Some(registration) = selection.views.get_mut(&painting.view)
            {
                for (ix, _, _) in &painting.blocks {
                    let copied = painting
                        .copied
                        .iter()
                        .filter(|(block, _)| *block == Some(*ix))
                        .map(|(_, text)| text.as_str())
                        .collect();
                    registration.kept.insert(*ix, copied);
                }
                registration.words = painting.words;
                registration.copied = painting.copied;
                registration.blocks = painting.blocks;
            }
        });
    }
}

/// `child` drawn under `scope`: what registers in it takes part in a
/// selection only while `scope` is the window's own, the default.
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
