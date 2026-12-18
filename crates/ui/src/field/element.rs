//! A box drawn: its words shaped by GPUI's text system, the selection behind
//! them, the caret, the underline under a word being composed, and the words
//! a box says while empty.
//!
//! A line scrolls sideways itself, keeping the caret in view; an area is as
//! tall as its rows and scrolls in the container its state draws around it.

use super::state::FieldState;
use super::text::Text;
use crate::Paint as _;
use gpui::{
    App, Bounds, CursorStyle, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, SharedString, Style,
    TextAlign, TextRun, UnderlineStyle, Window, WrappedLine, fill, point, px, relative, size,
};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

/// How far the caret is kept from a line's right edge, and the room left
/// after its last word.
pub(super) const RIGHT_ROOM: Pixels = px(10.);
/// How much shorter than the area its words wrap.
const WRAP_SHORT: Pixels = px(10.);
/// The caret's width, and its height against the line's.
pub(super) const CARET_W: Pixels = px(1.);
pub(super) const CARET_TALL: f32 = 0.85;
/// The line under a word an input method is composing.
pub(super) const UNDERLINE: Pixels = px(1.);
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
    /// A field of code's rows, shaped as they are asked for, in place of
    /// `lines`.
    rows: Option<super::code::Rows>,
}

impl Laid {
    /// A field of code's rows laid out from `origin`, one `line_height` each.
    pub(super) fn rows(
        origin: Point<Pixels>,
        line_height: Pixels,
        rows: super::code::Rows,
    ) -> Self {
        Self {
            origin,
            line_height,
            lines: Vec::new(),
            masked: false,
            len: rows.len(),
            text: SharedString::default(),
            rows: Some(rows),
        }
    }

    pub(super) fn code_rows(&self) -> Option<&super::code::Rows> {
        self.rows.as_ref()
    }

    pub(crate) fn line_height(&self) -> Pixels {
        self.line_height
    }

    /// Bytes into a line's drawn words for `offset` bytes into its text.
    fn drawn(&self, start: usize, offset: usize) -> usize {
        match self.masked {
            // Laid out before the text last changed, an input method may ask
            // past it: the dots drawn are counted, and no more.
            true => {
                let words = self.text.get(start..offset).or(self.text.get(start..));
                words.map_or(0, |words| words.chars().count()) * MASK.len_utf8()
            }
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

    /// The line holding `offset`: its first byte, its top and its shaping.
    fn line_at(&self, offset: usize) -> (usize, Pixels, Rc<WrappedLine>) {
        if let Some(rows) = &self.rows {
            let row = rows.row_of(offset);
            let (start, line) = rows.line(row);
            return (start, self.line_height * row as f32, line);
        }
        let ix = self
            .lines
            .iter()
            .rposition(|(start, ..)| *start <= offset)
            .unwrap_or(0);
        self.lines[ix].clone()
    }

    /// The line at `y` below the first row's top, the last below them all.
    fn line_under(&self, y: Pixels) -> (usize, Pixels, Rc<WrappedLine>) {
        if let Some(rows) = &self.rows {
            let row = ((y / self.line_height).floor().max(0.) as usize).min(rows.count() - 1);
            let (start, line) = rows.line(row);
            return (start, self.line_height * row as f32, line);
        }
        let ix = self
            .lines
            .iter()
            .rposition(|(_, top, _)| *top <= y)
            .unwrap_or(0);
        self.lines[ix].clone()
    }

    /// The top left of the caret's place at `offset`, in the window.
    pub(crate) fn point_for(&self, offset: usize) -> Point<Pixels> {
        let (start, top, line) = &self.line_at(offset);
        let drawn = self.drawn(*start, offset).min(line.len());
        let at = line
            .position_for_index(drawn, self.line_height)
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
        let (start, top, line) = &self.line_under(at.y);
        // Below the last row, on it.
        let bottom = (line.size(self.line_height).height - self.line_height / 2.).max(px(0.));
        let local = point(at.x.max(px(0.)), (at.y - *top).min(bottom));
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

/// How a box letters its words: what an area's kept lines were shaped at.
#[derive(Clone, PartialEq)]
struct Look {
    size: Pixels,
    font: gpui::Font,
    ink: Hsla,
    wrap: Option<Pixels>,
}

impl Look {
    fn run(&self, len: usize, underline: bool) -> TextRun {
        TextRun {
            len,
            font: self.font.clone(),
            color: self.ink,
            background_color: None,
            underline: underline.then_some(UnderlineStyle {
                color: Some(self.ink),
                thickness: UNDERLINE,
                wavy: false,
            }),
            strikethrough: None,
        }
    }

    /// `text` shaped in this look, `marked` underlined.
    fn shape(
        &self,
        text: SharedString,
        marked: Option<Range<usize>>,
        window: &Window,
    ) -> Vec<WrappedLine> {
        let runs: Vec<TextRun> = match marked {
            Some(marked) => vec![
                self.run(marked.start, false),
                self.run(marked.len(), true),
                self.run(text.len() - marked.end, false),
            ],
            None => vec![self.run(text.len(), false)],
        };
        window
            .text_system()
            .shape_text(text, self.size, &runs, self.wrap, None)
            .map(|lines| lines.into_iter().collect())
            .unwrap_or_default()
    }
}

/// An area's lines as last shaped, so a frame shapes again only the lines
/// an edit touched: in a long prompt, shaping every line on every key was
/// most of a key's time.
pub(crate) struct Shaped {
    look: Look,
    /// The stamp of the text shaped, and the word it underlined.
    stamp: u64,
    marked: Option<Range<usize>>,
    /// Each line's first byte, and its shaping.
    lines: Vec<(usize, Rc<WrappedLine>)>,
}

/// How many looks an area keeps lines for: layout measures it at more than
/// one width.
const LOOKS: usize = 2;

/// What a frame shapes: what a box shows in place of its words (one line,
/// a hidden one, the words it says while empty), or an area's own words.
struct Words {
    look: Look,
    shown: Option<SharedString>,
    text: Text,
    marked: Option<Range<usize>>,
    masked: bool,
    kept: Rc<RefCell<Vec<Shaped>>>,
}

fn words(state: &FieldState, window: &Window, cx: &App) -> Words {
    let style = window.text_style();
    let p = cx.palette();
    let placeholder = state.text.len() == 0 && state.marked.is_none();
    let ink = match placeholder {
        true => p.muted_foreground,
        false => style.color,
    };
    let look = Look {
        size: style.font_size.to_pixels(window.rem_size()),
        font: style.font(),
        ink: match state.disabled {
            true => ink.opacity(0.5),
            false => ink,
        },
        wrap: None,
    };
    let shown = match (placeholder, state.masked) {
        (true, _) => Some(state.placeholder.clone()),
        (false, true) => Some(
            MASK.to_string()
                .repeat(state.text.to_string().chars().count())
                .into(),
        ),
        // A lone `\r` drawn as a blank, the same width in bytes.
        (false, false) if state.area_rows().is_none() => {
            Some(state.text.to_string().replace('\r', " ").into())
        }
        (false, false) => None,
    };
    Words {
        look,
        shown,
        text: state.text.clone(),
        marked: state.marked.clone(),
        masked: state.masked,
        kept: state.shaped.clone(),
    }
}

impl Words {
    fn placeholder(&self) -> bool {
        self.text.len() == 0 && self.marked.is_none()
    }

    /// Each line's first byte, and its shaping, wrapped at `wrap`.
    fn lines(&self, wrap: Option<Pixels>, window: &Window) -> Vec<(usize, Rc<WrappedLine>)> {
        let look = Look {
            wrap,
            ..self.look.clone()
        };
        if let Some(shown) = &self.shown {
            let marked = self
                .marked
                .clone()
                .filter(|_| !self.placeholder() && !self.masked);
            return look
                .shape(shown.clone(), marked, window)
                .into_iter()
                .map(|line| (0, Rc::new(line)))
                .collect();
        }
        let mut kept = self.kept.borrow_mut();
        let slot = kept.iter().position(|shaped| shaped.look == look);
        let shaped = match slot.map(|slot| kept.remove(slot)) {
            Some(shaped) if shaped.stamp == self.text.stamp() && shaped.marked == self.marked => {
                shaped
            }
            Some(shaped) => self.patch(shaped, window),
            None => self.shape(look, window),
        };
        let laid = shaped.lines.clone();
        kept.insert(0, shaped);
        kept.truncate(LOOKS);
        laid
    }

    /// Every line shaped.
    fn shape(&self, look: Look, window: &Window) -> Shaped {
        let text = self.text.to_string();
        let starts = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1));
        let lines = look
            .shape(text.replace('\r', " ").into(), self.marked.clone(), window)
            .into_iter()
            .zip(starts)
            .map(|(line, start)| (start, Rc::new(line)))
            .collect();
        Shaped {
            look,
            stamp: self.text.stamp(),
            marked: self.marked.clone(),
            lines,
        }
    }

    /// `shaped` brought up to the text: the lines its last edit and the
    /// words underlined then and now touch shaped again, the rest moved.
    /// Shaped from the start when more than one edit came between.
    fn patch(&self, shaped: Shaped, window: &Window) -> Shaped {
        // What changed, in the shaped text's bytes, and by how much.
        let (changed, len) = match self.text.edit() {
            Some(edit) if edit.from == shaped.stamp => (Some(edit.range.clone()), edit.len),
            // The same words, only the underline moved.
            _ if self.text.stamp() == shaped.stamp => (None, 0),
            _ => return self.shape(shaped.look, window),
        };
        let edit = changed.clone().unwrap_or(0..0);
        let removed = edit.len();
        // A byte of the text now, in the shaped text's.
        let back = |at: usize| match at {
            at if at <= edit.start => at,
            at if at >= edit.start + len => at - len + removed,
            _ => edit.end,
        };
        // A byte of the shaped text after the edit, in the text now's.
        let grew = |at: usize| at + len - removed;
        let marks = [
            shaped.marked.clone(),
            self.marked
                .clone()
                .map(|marked| back(marked.start)..back(marked.end)),
        ];
        let old = marks
            .into_iter()
            .flatten()
            .fold(changed, |old, marked| match old {
                Some(old) => Some(old.start.min(marked.start)..old.end.max(marked.end)),
                None => Some(marked),
            })
            .unwrap_or(0..0);
        let lines = &shaped.lines;
        let first = lines.partition_point(|(start, _)| *start <= old.start) - 1;
        let last = lines.partition_point(|(start, _)| *start <= old.end) - 1;
        let start = lines[first].0;
        let end = lines
            .get(last + 1)
            .map_or(self.text.len(), |(next, _)| grew(*next) - 1);
        let words = self.text.slice(start..end);
        let starts =
            std::iter::once(start).chain(words.match_indices('\n').map(|(at, _)| start + at + 1));
        let marked = self.marked.clone().and_then(|marked| {
            let inside = marked.start.max(start)..marked.end.min(end);
            (inside.start <= inside.end).then(|| inside.start - start..inside.end - start)
        });
        let fresh = shaped
            .look
            .shape(words.replace('\r', " ").into(), marked, window)
            .into_iter()
            .zip(starts)
            .map(|(line, start)| (start, Rc::new(line)));
        let moved = lines[last + 1..]
            .iter()
            .map(|(start, line)| (grew(*start), line.clone()));
        let lines = lines[..first]
            .iter()
            .cloned()
            .chain(fresh)
            .chain(moved)
            .collect();
        Shaped {
            stamp: self.text.stamp(),
            marked: self.marked.clone(),
            lines,
            ..shaped
        }
    }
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
        let words = words(state, window, cx);
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.or(match available.width {
                gpui::AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let wrap = width.map(|width| (width - WRAP_SHORT).max(px(0.)));
            let rows: usize = words
                .lines(wrap, window)
                .iter()
                .map(|(_, line)| line.wrap_boundaries().len() + 1)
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
        let wrap = area.then(|| (bounds.size.width - WRAP_SHORT).max(px(0.)));
        let words = words(state, window, cx);
        let placeholder = words.placeholder();
        let masked = state.masked && !placeholder;
        let mut laid = Laid {
            origin: bounds.origin,
            line_height,
            lines: Vec::new(),
            masked,
            len: state.text.len(),
            // A hidden box's words, to count the dots it draws for them.
            text: match masked {
                true => state.text.to_string().into(),
                false => SharedString::default(),
            },
            rows: None,
        };
        let mut top = px(0.);
        for (start, line) in words.lines(wrap, window) {
            let height = line.size(line_height).height;
            laid.lines.push((start, top, line));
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
            let to = match () {
                _ if top < scrolled => Some(-top),
                _ if top + line_height > scrolled + shown && shown > px(0.) => {
                    Some(-(top + line_height - shown))
                }
                _ => None,
            };
            // The container placed its rows before this, so the move shows
            // in the frame asked for here.
            if let Some(to) = to {
                state.scroll.set_offset(point(px(0.), to));
                window.request_animation_frame();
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
            // Only the lines in view: a long area's others are scrolled away.
            let view = window.content_mask().bounds;
            for (origin, line) in &prepaint.lines {
                let bottom = origin.y + line.size(line_height).height;
                if bottom < view.top() || origin.y > view.bottom() {
                    continue;
                }
                _ = line.paint(*origin, line_height, TextAlign::Left, None, window, cx);
            }
            if let Some(caret) = prepaint.caret.take() {
                window.paint_quad(caret);
            }
        });
        listen(&self.state, &prepaint.hitbox, window);
    }
}

/// The pointer: a press in the box, a drag anywhere while it is held.
pub(super) fn listen(state: &Entity<FieldState>, hitbox: &Hitbox, window: &mut Window) {
    let pressed = state.clone();
    let hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        // A mark no frame took off (a box drawn without one) is the last
        // press's: every press starts without it.
        if phase.capture() {
            if pressed.read(cx).took_press {
                pressed.update(cx, |state, _| state.took_press = false);
            }
            return;
        }
        if hitbox.is_hovered(window) {
            pressed.update(cx, |state, cx| {
                state.took_press = true;
                state.press(event, window, cx)
            });
        }
    });
    let dragged = state.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if !phase.bubble() {
            return;
        }
        if event.pressed_button == Some(MouseButton::Left) {
            dragged.update(cx, |state, cx| state.drag(event.position, cx));
        } else if dragged.read(cx).selecting {
            // Let go outside the window, the release was never heard.
            dragged.update(cx, |state, _| state.release());
        }
    });
    let released = state.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.bubble() && event.button == MouseButton::Left {
            released.update(cx, |state, _| state.release());
        }
    });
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
