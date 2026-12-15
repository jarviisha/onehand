//! A box drawn: its words shaped by GPUI's text system, the selection behind
//! them, the caret, the underline under a word being composed, and the words
//! a box says while empty.
//!
//! A line scrolls sideways itself, keeping the caret in view; an area is as
//! tall as its rows and scrolls in the container its state draws around it.

use super::state::FieldState;
use crate::Paint as _;
use gpui::{
    App, Bounds, CursorStyle, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, SharedString, Style,
    TextAlign, TextRun, UnderlineStyle, Window, WrappedLine, fill, point, px, relative, size,
};
use std::ops::Range;
use std::rc::Rc;

/// How far the caret is kept from a line's right edge, and the room left
/// after its last word.
const RIGHT_ROOM: Pixels = px(10.);
/// How much shorter than the area its words wrap.
const WRAP_SHORT: Pixels = px(10.);
/// The caret's width, and its height against the line's.
const CARET_W: Pixels = px(1.);
const CARET_TALL: f32 = 0.85;
/// The line under a word an input method is composing.
const UNDERLINE: Pixels = px(1.);
/// What a hidden box draws for each character.
const MASK: char = '\u{2022}';

/// A box's words as they were last laid out, for the pointer, the keys
/// that move by row and an input method's window to find their way.
pub(crate) struct Laid {
    /// Where the first row starts, in the window.
    origin: Point<Pixels>,
    line_height: Pixels,
    /// Each line's first byte in the text, its top below the first, and its
    /// shaping.
    lines: Vec<(usize, Pixels, Rc<WrappedLine>)>,
    masked: bool,
    len: usize,
    text: SharedString,
}

impl Laid {
    pub(crate) fn line_height(&self) -> Pixels {
        self.line_height
    }

    /// Bytes into a line's drawn words for `offset` bytes into its text.
    fn drawn(&self, start: usize, offset: usize) -> usize {
        match self.masked {
            true => self.text[start..offset].chars().count() * MASK.len_utf8(),
            false => offset - start,
        }
    }

    /// The text's byte for `drawn` bytes into a line's drawn words.
    fn undrawn(&self, start: usize, drawn: usize) -> usize {
        match self.masked {
            true => {
                let chars = drawn / MASK.len_utf8();
                self.text[start..]
                    .char_indices()
                    .nth(chars)
                    .map_or(self.len, |(at, _)| start + at)
            }
            false => start + drawn,
        }
    }

    fn line_of(&self, offset: usize) -> usize {
        self.lines
            .iter()
            .rposition(|(start, ..)| *start <= offset)
            .unwrap_or(0)
    }

    /// The top left of the caret's place at `offset`, in the window.
    pub(crate) fn point_for(&self, offset: usize) -> Point<Pixels> {
        let (start, top, line) = &self.lines[self.line_of(offset)];
        let at = line
            .position_for_index(self.drawn(*start, offset), self.line_height)
            .unwrap_or_default();
        self.origin + point(at.x, *top + at.y)
    }

    /// The offset nearest `at`, a point in the window: above the words, the
    /// start; below them, the end.
    pub(crate) fn index_for(&self, at: Point<Pixels>) -> usize {
        let at = at - self.origin;
        if at.y < px(0.) {
            return 0;
        }
        let ix = self
            .lines
            .iter()
            .rposition(|(_, top, _)| *top <= at.y)
            .unwrap_or(0);
        let (start, top, line) = &self.lines[ix];
        let local = point(at.x.max(px(0.)), at.y - *top);
        let drawn = match line.closest_index_for_position(local, self.line_height) {
            Ok(index) | Err(index) => index,
        };
        // GPUI takes any point on a line's last character for its end; the
        // nearer side of that character wins here.
        let last = line.text[..line.len()].char_indices().last();
        let drawn = match last {
            Some((before, _)) if drawn == line.len() => {
                let left = line.position_for_index(before, self.line_height);
                let right = line.position_for_index(drawn, self.line_height);
                match (left, right) {
                    (Some(left), Some(right))
                        if left.y == right.y && local.x - left.x < right.x - local.x =>
                    {
                        before
                    }
                    _ => drawn,
                }
            }
            _ => drawn,
        };
        self.undrawn(*start, drawn).min(self.len)
    }

    /// The box `range` is drawn in, on the row of its start.
    pub(crate) fn bounds_for(&self, range: Range<usize>) -> Bounds<Pixels> {
        let start = self.point_for(range.start);
        let end = self.point_for(range.end);
        let end_x = match end.y == start.y {
            true => end.x,
            false => start.x,
        };
        Bounds::from_corners(start, point(end_x, start.y + self.line_height))
    }
}

/// The element drawing `state`.
pub(crate) struct FieldElement {
    state: Entity<FieldState>,
}

impl FieldElement {
    pub(crate) fn new(state: Entity<FieldState>) -> Self {
        Self { state }
    }
}

pub(crate) struct Prepaint {
    hitbox: Hitbox,
    lines: Vec<(Point<Pixels>, Rc<WrappedLine>)>,
    selection: Vec<PaintQuad>,
    caret: Option<PaintQuad>,
}

impl IntoElement for FieldElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

/// What a box shows: its words (masked), or the words it says while empty.
struct Shown {
    text: SharedString,
    placeholder: bool,
    runs: Vec<TextRun>,
}

fn shown(state: &FieldState, window: &Window, cx: &App) -> Shown {
    let style = window.text_style();
    let p = cx.palette();
    let placeholder = state.text.len() == 0 && state.marked.is_none();
    let text: SharedString = match (placeholder, state.masked) {
        (true, _) => state.placeholder.clone(),
        (false, true) => {
            let chars = state.text.to_string().chars().count();
            MASK.to_string().repeat(chars).into()
        }
        // A lone `\r` drawn as a blank, the same width in bytes.
        (false, false) => state.text.to_string().replace('\r', " ").into(),
    };
    let ink = match placeholder {
        true => p.muted_foreground,
        false => style.color,
    };
    let ink = match state.disabled {
        true => ink.opacity(0.5),
        false => ink,
    };
    let run = |len, underline: bool| TextRun {
        len,
        font: style.font(),
        color: ink,
        background_color: None,
        underline: underline.then_some(UnderlineStyle {
            color: Some(ink),
            thickness: UNDERLINE,
            wavy: false,
        }),
        strikethrough: None,
    };
    let runs = match (&state.marked, placeholder || state.masked) {
        (Some(marked), false) => [
            run(marked.start, false),
            run(marked.len(), true),
            run(text.len() - marked.end, false),
        ]
        .into_iter()
        .filter(|run| run.len > 0)
        .collect(),
        _ => vec![run(text.len(), false)],
    };
    Shown {
        text,
        placeholder,
        runs,
    }
}

fn shape(shown: &Shown, wrap: Option<Pixels>, window: &Window) -> Vec<WrappedLine> {
    let style = window.text_style();
    let font_size = style.font_size.to_pixels(window.rem_size());
    window
        .text_system()
        .shape_text(shown.text.clone(), font_size, &shown.runs, wrap, None)
        .map(|lines| lines.into_iter().collect())
        .unwrap_or_default()
}

impl Element for FieldElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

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
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let line_height = window.line_height();
        let state = self.state.read(cx);
        let Some(min_rows) = state.area_rows() else {
            style.size.height = line_height.into();
            return (window.request_layout(style, [], cx), ());
        };
        // An area is as tall as its rows, which its width wraps.
        let shown = shown(state, window, cx);
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.or(match available.width {
                gpui::AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let wrap = width.map(|width| (width - WRAP_SHORT).max(px(0.)));
            let rows: usize = shape(&shown, wrap, window)
                .iter()
                .map(|line| line.wrap_boundaries().len() + 1)
                .sum();
            size(
                width.unwrap_or_default(),
                line_height * rows.max(min_rows) as f32,
            )
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let line_height = window.line_height();
        let state = self.state.read(cx);
        let area = state.area_rows().is_some();
        let shown = shown(state, window, cx);
        let wrap = area.then(|| (bounds.size.width - WRAP_SHORT).max(px(0.)));
        let shaped = shape(&shown, wrap, window);
        let text = state.text.to_string();
        let mut laid = Laid {
            origin: bounds.origin,
            line_height,
            lines: Vec::new(),
            masked: state.masked && !shown.placeholder,
            len: state.text.len(),
            text: text.clone().into(),
        };
        let mut starts = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1));
        let mut top = px(0.);
        for line in shaped {
            let height = line.size(line_height).height;
            let start = match shown.placeholder {
                true => 0,
                false => starts.next().unwrap_or(text.len()),
            };
            laid.lines.push((start, top, Rc::new(line)));
            top += height;
        }
        // A line slides sideways to keep the caret in view.
        let state = self.state.read(cx);
        let head = state.cursor();
        let mut scroll_x = state.scroll_x;
        if !area && !laid.lines.is_empty() {
            let caret_x = laid.point_for(head).x - bounds.origin.x;
            let room = bounds.size.width - RIGHT_ROOM;
            if state.reveal {
                if caret_x - scroll_x > room {
                    scroll_x = caret_x - room;
                } else if caret_x < scroll_x {
                    scroll_x = caret_x;
                }
            }
            let width = laid.lines[0].2.width();
            let most = (width + RIGHT_ROOM - bounds.size.width).max(px(0.));
            scroll_x = scroll_x.clamp(px(0.), most);
            laid.origin.x -= scroll_x;
        }
        // An area scrolls its container to keep the caret's row in view.
        if area && state.reveal && !laid.lines.is_empty() {
            let top = laid.point_for(head).y - bounds.origin.y;
            let shown = state.scroll.bounds().size.height;
            let scrolled = -state.scroll.offset().y;
            if top < scrolled {
                state.scroll.set_offset(point(px(0.), -top));
            } else if top + line_height > scrolled + shown && shown > px(0.) {
                state
                    .scroll
                    .set_offset(point(px(0.), -(top + line_height - shown)));
            }
        }
        let selection = state.selection.range.clone();
        let focused = state.focus_handle_ref().is_focused(window) && window.is_window_active();
        let caret_shown = state.caret_shown(window);
        let p = cx.palette();
        let selection_quads = match focused && !selection.is_empty() && state.marked.is_none() {
            true => selection_quads(&laid, selection, bounds, p.selection),
            false => Vec::new(),
        };
        let caret = caret_shown.then(|| {
            let at = laid.point_for(head);
            let tall = line_height * CARET_TALL;
            let top = at.y + (line_height - tall) / 2.;
            fill(
                Bounds::new(point(at.x, top), size(CARET_W, tall)).map(|v| window.pixel_snap(v)),
                p.caret,
            )
        });
        let lines = laid
            .lines
            .iter()
            .map(|(_, top, line)| (laid.origin + point(px(0.), *top), line.clone()))
            .collect();
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        self.state.update(cx, |state, _| {
            state.scroll_x = scroll_x;
            state.reveal = false;
            state.laid = Some(laid);
        });
        Prepaint {
            hitbox,
            lines,
            selection: selection_quads,
            caret,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.state.read(cx).focus_handle_ref().clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.state.clone()),
            cx,
        );
        let disabled = self.state.read(cx).disabled;
        if !disabled {
            window.set_cursor_style(CursorStyle::IBeam, &prepaint.hitbox);
        }
        let line_height = window.line_height();
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            for quad in prepaint.selection.drain(..) {
                window.paint_quad(quad);
            }
            for (origin, line) in &prepaint.lines {
                _ = line.paint(*origin, line_height, TextAlign::Left, None, window, cx);
            }
            if let Some(caret) = prepaint.caret.take() {
                window.paint_quad(caret);
            }
        });
        self.listen(&prepaint.hitbox, window);
    }
}

impl FieldElement {
    /// The pointer: a press in the box, a drag anywhere while it is held.
    fn listen(&self, hitbox: &Hitbox, window: &mut Window) {
        let state = self.state.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase.bubble() && hitbox.is_hovered(window) {
                state.update(cx, |state, cx| state.press(event, window, cx));
            }
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                state.update(cx, |state, cx| state.drag(event.position, cx));
            }
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && event.button == MouseButton::Left {
                state.update(cx, |state, _| state.release());
            }
        });
    }
}

/// The fill behind `range`, row by row: a row the selection runs on past
/// fills to the box's edge.
fn selection_quads(
    laid: &Laid,
    range: Range<usize>,
    bounds: Bounds<Pixels>,
    ink: Hsla,
) -> Vec<PaintQuad> {
    let line_height = laid.line_height;
    let start = laid.point_for(range.start);
    let end = laid.point_for(range.end);
    let right = (bounds.right() - WRAP_SHORT).max(start.x);
    let row = |from: Pixels, to: Pixels, top: Pixels| {
        fill(
            Bounds::from_corners(point(from, top), point(to, top + line_height)),
            ink,
        )
    };
    if start.y == end.y {
        return vec![row(start.x, end.x, start.y)];
    }
    let mut quads = vec![row(start.x, right, start.y)];
    let mut top = start.y + line_height;
    while top < end.y {
        quads.push(row(laid.origin.x, right, top));
        top += line_height;
    }
    quads.push(row(laid.origin.x, end.x, end.y));
    quads
}

#[cfg(test)]
mod tests;
