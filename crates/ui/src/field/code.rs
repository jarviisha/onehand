//! A field of code drawn: its rows numbered in a gutter that stays put while
//! the code slides sideways under it, the caret's row banded across both,
//! and only the rows in view shaped, coloured by the highlighter.
//!
//! It scrolls both ways in the box its state draws around it, as tall as its
//! rows with half a view to spare under the last, as wide as its longest row.

use super::element::{CARET_TALL, CARET_W, Laid, RIGHT_ROOM, UNDERLINE, listen};
use super::state::FieldState;
use super::text::Text;
use crate::Paint as _;
use gpui::{
    App, Bounds, CursorStyle, Element, ElementId, ElementInputHandler, Entity, Font,
    GlobalElementId, HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement,
    LayoutId, PaintQuad, Pixels, Point, ShapedLine, Style, TextAlign, TextRun, UnderlineStyle,
    Window, WindowTextSystem, WrappedLine, fill, point, px, relative, size,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// A row's height against the code's size.
const ROW_TALL: f32 = 1.5;
/// The room above the first row, and left of the gutter's numbers.
const PAD_TOP: Pixels = px(8.);
const PAD_LEFT: Pixels = px(6.);
/// The space between the line numbers and the code.
const NUMBER_GAP: Pixels = px(6.);
/// The digits the gutter holds room for, fewest and most; the highest
/// number it says.
const DIGITS: (usize, usize) = (3, 7);
const HIGHEST: usize = 9_999_999;
/// The rows kept clear above and below the caret, and under how many rows
/// in view only one is.
const MARGIN_ROWS: f32 = 3.;
const FEW_ROWS: f32 = 24.;
/// A row longer than this, in bytes, is drawn uncoloured.
const PLAIN_PAST: usize = 10_000;

/// How many digits the gutter holds room for, for `rows` rows.
pub(crate) fn digits(rows: usize) -> usize {
    (rows.max(1).ilog10() as usize + 1).clamp(DIGITS.0, DIGITS.1)
}

/// The number the gutter says for `row`, from zero.
fn number(row: usize) -> usize {
    (row + 1).min(HIGHEST)
}

/// A field of code's rows: each shaped when first asked for, uncoloured
/// unless the frame shaped it coloured.
pub(crate) struct Rows {
    text: Text,
    font: Font,
    size: Pixels,
    ink: Hsla,
    system: Arc<WindowTextSystem>,
    shaped: RefCell<HashMap<usize, (usize, Rc<WrappedLine>)>>,
}

impl Rows {
    pub(super) fn len(&self) -> usize {
        self.text.len()
    }

    pub(super) fn count(&self) -> usize {
        self.text.rows()
    }

    pub(super) fn row_of(&self, offset: usize) -> usize {
        self.text.row_of(offset)
    }

    /// How many rows have been shaped.
    #[cfg(test)]
    pub(super) fn shaped(&self) -> usize {
        self.shaped.borrow().len()
    }

    /// Row `row`'s first byte and its words, a `\r` drawn as a blank.
    fn words(&self, row: usize) -> (usize, String) {
        let start = self.text.row_start(row);
        let mut end = self.text.row_start(row + 1);
        if end > start && self.text.slice(end - 1..end) == "\n" {
            end -= 1;
        }
        (start, self.text.slice(start..end).replace('\r', " "))
    }

    fn run(&self, len: usize) -> TextRun {
        TextRun {
            len,
            font: self.font.clone(),
            color: self.ink,
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    fn shape(&self, words: String, runs: &[TextRun]) -> Rc<WrappedLine> {
        let line = self
            .system
            .shape_text(words.into(), self.size, runs, None, None)
            .ok()
            .and_then(|lines| lines.into_iter().next());
        Rc::new(line.unwrap_or_else(|| {
            let blank = self
                .system
                .shape_text("".into(), self.size, &[], None, None);
            blank
                .ok()
                .and_then(|lines| lines.into_iter().next())
                .unwrap_or_default()
        }))
    }

    /// Row `row`'s first byte and its shaping.
    pub(super) fn line(&self, row: usize) -> (usize, Rc<WrappedLine>) {
        if let Some(kept) = self.shaped.borrow().get(&row) {
            return kept.clone();
        }
        let (start, words) = self.words(row);
        let runs = [self.run(words.len())];
        let line = (start, self.shape(words, &runs));
        self.shaped.borrow_mut().insert(row, line.clone());
        line
    }

    /// Row `row` shaped in `styles` (bytes of the text, in order), the
    /// composed word `marked` underlined.
    fn colour(
        &self,
        row: usize,
        styles: &[(Range<usize>, HighlightStyle)],
        marked: Option<&Range<usize>>,
    ) -> Rc<WrappedLine> {
        let (start, words) = self.words(row);
        let runs = runs(&self.run(0), start..start + words.len(), styles, marked);
        let line = self.shape(words, &runs);
        self.shaped.borrow_mut().insert(row, (start, line.clone()));
        line
    }
}

/// The runs a row covering `row` (bytes of the text) is shaped in: `base`
/// where `styles` (in order) say nothing, the composed word `marked`
/// underlined. A row past [`PLAIN_PAST`] bytes takes no styles.
fn runs(
    base: &TextRun,
    row: Range<usize>,
    styles: &[(Range<usize>, HighlightStyle)],
    marked: Option<&Range<usize>>,
) -> Vec<TextRun> {
    let (start, len) = (row.start, row.len());
    let styles = match len > PLAIN_PAST {
        true => &[][..],
        false => styles,
    };
    let inside = |range: &Range<usize>| {
        range.start.clamp(start, row.end) - start..range.end.clamp(start, row.end) - start
    };
    let mut cuts = vec![0, len];
    for (range, _) in styles {
        let range = inside(range);
        cuts.extend([range.start, range.end]);
    }
    let marked = marked.map(inside);
    if let Some(marked) = &marked {
        cuts.extend([marked.start, marked.end]);
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|cut| {
            let at = start + cut[0];
            let ix = styles.partition_point(|(range, _)| range.end <= at);
            let style = styles
                .get(ix)
                .filter(|(range, _)| range.start <= at)
                .map(|(_, style)| *style)
                .unwrap_or_default();
            let mut run = base.clone();
            run.len = cut[1] - cut[0];
            run.color = style.color.unwrap_or(run.color);
            run.font.weight = style.font_weight.unwrap_or(run.font.weight);
            run.font.style = style.font_style.unwrap_or(run.font.style);
            if marked
                .as_ref()
                .is_some_and(|marked| marked.contains(&cut[0]))
            {
                run.underline = Some(UnderlineStyle {
                    color: Some(run.color),
                    thickness: UNDERLINE,
                    wavy: false,
                });
            }
            run
        })
        .collect()
}

/// The widest row, by bytes as gpui-component 0.8.0 measured it: the text and size
/// it was found for, the rows the text had, which row it is, its bytes and
/// its shaped width.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Widest {
    stamp: u64,
    size: Pixels,
    rows: usize,
    row: usize,
    bytes: usize,
    width: Pixels,
}

/// The widest row's width, from `kept` where it still holds: the same text;
/// one a run of typing with no line break made from it, which can only
/// widen the row it touched; or one with words taken off a row other than
/// the widest, no line break among them, which leaves the widest as it was.
/// Any other change looks at every row.
fn widest(kept: Option<Widest>, text: &Text, measure: &Measure, window: &Window) -> Widest {
    let rows = Rows {
        text: text.clone(),
        font: measure.font.clone(),
        size: measure.size,
        ink: measure.ink,
        system: window.text_system().clone(),
        shaped: RefCell::default(),
    };
    let bytes = |row: usize| text.rope().line(row).len_bytes();
    let found = |row: usize, bytes: usize| Widest {
        stamp: text.stamp(),
        size: measure.size,
        rows: text.rows(),
        row,
        bytes,
        width: rows.line(row).1.width(),
    };
    let typed = text.edit().and_then(|edit| {
        let kept = kept.filter(|kept| kept.stamp == edit.from && kept.size == measure.size)?;
        let inserted = edit.range.start..edit.range.start + edit.len;
        let row = text.row_of(inserted.start);
        let typed = edit.range.is_empty() && !text.slice(inserted).contains('\n');
        // A line break taken off would leave one row fewer.
        let taken = edit.len == 0 && kept.rows == text.rows() && row != kept.row;
        (typed || taken).then_some((kept, row))
    });
    match (kept, typed) {
        (Some(kept), _) if kept.stamp == text.stamp() && kept.size == measure.size => kept,
        (_, Some((kept, row))) => match bytes(row) {
            wider if wider > kept.bytes => found(row, wider),
            _ => Widest {
                stamp: text.stamp(),
                ..kept
            },
        },
        _ => {
            let (row, most) = text
                .rope()
                .lines()
                .map(|line| line.len_bytes())
                .enumerate()
                .max_by_key(|(_, bytes)| *bytes)
                .unwrap_or_default();
            found(row, most)
        }
    }
}

/// The element drawing a field of code.
pub(crate) struct CodeElement {
    state: Entity<FieldState>,
}

impl CodeElement {
    pub(crate) fn new(state: Entity<FieldState>) -> Self {
        Self { state }
    }
}

impl IntoElement for CodeElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

/// What a frame measured before laying out: the code's letters, its rows'
/// height, the gutter's width and how many digits it holds.
pub(crate) struct Measure {
    font: Font,
    size: Pixels,
    ink: Hsla,
    line_height: Pixels,
    gutter: Pixels,
    digits: usize,
}

fn measure(state: &FieldState, window: &Window) -> Measure {
    let style = window.text_style();
    let size = style.font_size.to_pixels(window.rem_size());
    let font = style.font();
    let digits = digits(state.text.rows());
    let run = TextRun {
        len: digits,
        font: font.clone(),
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let numbers = window
        .text_system()
        .shape_line("+".repeat(digits).into(), size, &[run], None);
    Measure {
        font,
        size,
        ink: style.color,
        line_height: size * ROW_TALL,
        gutter: numbers.width + NUMBER_GAP,
        digits,
    }
}

pub(crate) struct Prepaint {
    hitbox: Hitbox,
    view: Bounds<Pixels>,
    band: Option<PaintQuad>,
    selection: Vec<PaintQuad>,
    lines: Vec<(Point<Pixels>, Rc<WrappedLine>)>,
    caret: Option<PaintQuad>,
    gutter: PaintQuad,
    numbers: Vec<(Point<Pixels>, ShapedLine)>,
}

impl Element for CodeElement {
    type RequestLayoutState = Measure;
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
    ) -> (LayoutId, Measure) {
        let state = self.state.read(cx);
        let measure = measure(state, window);
        let width = match &state.code {
            Some(code) => {
                let found = widest(code.widest.get(), &state.text, &measure, window);
                code.widest.set(Some(found));
                found.width
            }
            None => px(0.),
        };
        let line_height = measure.line_height;
        // Half a view to spare under the last row, three rows at the least:
        // the view as the last frame drew it.
        let shown = state.scroll.bounds().size.height;
        let spare = (shown / 2.).max(line_height * MARGIN_ROWS);
        let mut style = Style::default();
        style.size.width = (PAD_LEFT + measure.gutter + width + RIGHT_ROOM).into();
        style.size.height = (PAD_TOP + line_height * state.text.rows() as f32 + spare).into();
        style.min_size.width = relative(1.).into();
        style.min_size.height = relative(1.).into();
        (window.request_layout(style, [], cx), measure)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        measure: &mut Measure,
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let state = self.state.read(cx);
        let line_height = measure.line_height;
        let view = state.scroll.bounds();
        let rows = Rows {
            text: state.text.clone(),
            font: measure.font.clone(),
            size: measure.size,
            ink: measure.ink,
            system: window.text_system().clone(),
            shaped: RefCell::default(),
        };
        let code_left = view.left() + PAD_LEFT + measure.gutter;
        let mut origin = bounds.origin + point(PAD_LEFT + measure.gutter, PAD_TOP);
        let head = state.cursor();
        let head_row = rows.row_of(head);
        let shown_at = state.reveal_at.unwrap_or(head);
        // The caret brought into view, rows kept clear above and below it and
        // room after it.
        let old = state.scroll.offset();
        let mut offset = old;
        if state.reveal && view.size.height > px(0.) {
            let shown_row = rows.row_of(shown_at);
            let (start, line) = rows.line(shown_row);
            let x = line
                .position_for_index(shown_at - start, line_height)
                .unwrap_or_default()
                .x;
            let shown = view.size.height;
            let margin = match shown / line_height < FEW_ROWS {
                true => line_height,
                false => line_height * MARGIN_ROWS,
            }
            .min(shown / 2.);
            let top = origin.y + line_height * shown_row as f32 - view.top();
            let bottom = top + line_height.min(shown);
            if top < margin {
                offset.y += margin - top;
            } else if bottom > shown - margin {
                offset.y -= bottom - (shown - margin);
            }
            let x = origin.x + x - code_left;
            let room = view.right() - code_left - RIGHT_ROOM;
            if x < px(0.) {
                offset.x -= x;
            } else if x > room {
                offset.x -= x - room;
            }
            let most = |content: Pixels, shown: Pixels| -(content - shown).max(px(0.));
            offset.x = offset
                .x
                .clamp(most(bounds.size.width, view.size.width), px(0.));
            offset.y = offset
                .y
                .clamp(most(bounds.size.height, view.size.height), px(0.));
        }
        // The div placed this element at the old offset: drawn at the new.
        let shift = offset - old;
        origin += shift;
        let rows_in_view = |y: Pixels| ((y - origin.y) / line_height).max(0.);
        let last = (rows_in_view(view.bottom()).ceil() as usize).min(rows.count() - 1);
        let first = (rows_in_view(view.top()).floor() as usize).min(last);
        let p = cx.palette();
        let shown = state.text.row_start(first)..state.text.row_start(last + 1);
        let styles = state
            .code_styles(shown.clone(), &p.syntax)
            .unwrap_or_default();
        let row_top = |row: usize| origin.y + line_height * row as f32;
        let lines = (first..=last)
            .map(|row| {
                let line = rows.colour(row, &styles, state.marked.as_ref());
                (point(origin.x, row_top(row)), line)
            })
            .collect();
        let number_x = view.left() + PAD_LEFT;
        let numbers = (first..=last)
            .map(|row| {
                let words = format!("{:>width$}", number(row), width = measure.digits);
                let ink = match row == head_row {
                    true => p.foreground,
                    false => p.muted_foreground,
                };
                let run = TextRun {
                    len: words.len(),
                    font: measure.font.clone(),
                    color: ink,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line =
                    window
                        .text_system()
                        .shape_line(words.into(), measure.size, &[run], None);
                (point(number_x, row_top(row)), line)
            })
            .collect();
        let band = (first..=last).contains(&head_row).then(|| {
            fill(
                Bounds::new(
                    point(view.left(), row_top(head_row)),
                    size(view.size.width, line_height),
                ),
                p.code_active_line,
            )
        });
        let gutter = fill(
            Bounds::new(
                view.origin,
                size(PAD_LEFT + measure.gutter, view.size.height),
            ),
            crate::dock_surface(cx),
        );
        let laid = Laid::rows(origin, line_height, rows);
        let selection = state.selection.range.clone();
        let focused = state.focus_handle_ref().is_focused(window) && window.is_window_active();
        let in_view = first..last + 1;
        let mut quads = match (&state.search, window.is_window_active()) {
            (Some(search), true) if search.open => match_quads(
                &laid,
                search,
                &shown,
                in_view.clone(),
                measure,
                (p.code_match, p.selection),
            ),
            _ => Vec::new(),
        };
        if focused && !selection.is_empty() && state.marked.is_none() {
            quads.extend(selection_quads(
                &laid,
                selection,
                in_view,
                measure,
                p.selection,
            ));
        }
        let selection = quads;
        let caret = state.caret_shown(window).then(|| {
            let at = laid.point_for(head);
            let tall = line_height * CARET_TALL;
            let top = at.y + (line_height - tall) / 2.;
            fill(
                Bounds::new(point(at.x, top), size(CARET_W, tall)).map(|v| window.pixel_snap(v)),
                p.caret,
            )
        });
        let hitbox = window.insert_hitbox(view, HitboxBehavior::Normal);
        self.state.update(cx, |state, _| {
            if offset != old {
                state.scroll.set_offset(offset);
            }
            state.reveal = false;
            state.reveal_at = None;
            state.laid = Some(laid);
        });
        Prepaint {
            hitbox,
            view,
            band,
            selection,
            lines,
            caret,
            gutter,
            numbers,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Measure,
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.state.read(cx).focus_handle_ref().clone();
        let view = prepaint.view;
        window.handle_input(
            &focus,
            ElementInputHandler::new(view, self.state.clone()),
            cx,
        );
        if !self.state.read(cx).disabled {
            window.set_cursor_style(CursorStyle::IBeam, &prepaint.hitbox);
        }
        let line_height = self.state.read(cx).laid.as_ref().map(Laid::line_height);
        let line_height = line_height.unwrap_or_default();
        window.with_content_mask(Some(gpui::ContentMask { bounds: view }), |window| {
            if let Some(band) = prepaint.band.clone() {
                window.paint_quad(band);
            }
            for quad in prepaint.selection.drain(..) {
                window.paint_quad(quad);
            }
            for (origin, line) in &prepaint.lines {
                _ = line.paint(*origin, line_height, TextAlign::Left, None, window, cx);
            }
            if let Some(caret) = prepaint.caret.take() {
                window.paint_quad(caret);
            }
            // The gutter over the code slid under it, the band across both.
            let gutter = prepaint.gutter.clone();
            let gutter_bounds = gutter.bounds;
            window.paint_quad(gutter);
            if let Some(mut band) = prepaint.band.take() {
                band.bounds = band.bounds.intersect(&gutter_bounds);
                window.paint_quad(band);
            }
            for (origin, line) in &prepaint.numbers {
                _ = line.paint(*origin, line_height, TextAlign::Left, None, window, cx);
            }
        });
        listen(&self.state, &prepaint.hitbox, window);
    }
}

/// The fill behind each match in `bytes` on rows `shown`: faint, and the
/// current one in the selection's own fill over it.
fn match_quads(
    laid: &Laid,
    search: &crate::field::state::Find,
    bytes: &Range<usize>,
    shown: Range<usize>,
    measure: &Measure,
    (faint, ink): (Hsla, Hsla),
) -> Vec<PaintQuad> {
    let from = search
        .matches
        .partition_point(|found| found.end < bytes.start);
    let mut quads = Vec::new();
    for (ix, found) in search.matches.iter().enumerate().skip(from) {
        if found.start > bytes.end {
            break;
        }
        let current = ix == search.current;
        for fill in std::iter::once(faint).chain(current.then_some(ink)) {
            quads.extend(selection_quads(
                laid,
                found.clone(),
                shown.clone(),
                measure,
                fill,
            ));
        }
    }
    quads
}

/// The fill behind `range` on rows `shown`: each row to its last
/// character, and a blank's width more where the selection runs on past it.
fn selection_quads(
    laid: &Laid,
    range: Range<usize>,
    shown: Range<usize>,
    measure: &Measure,
    ink: Hsla,
) -> Vec<PaintQuad> {
    let Some(rows) = laid.code_rows() else {
        return Vec::new();
    };
    let blank = (measure.gutter - NUMBER_GAP) / measure.digits as f32;
    let from = rows.row_of(range.start).max(shown.start);
    let to = rows.row_of(range.end).min(shown.end.saturating_sub(1));
    (from..=to)
        .map(|row| {
            let (start, line) = rows.line(row);
            let end = start + line.len();
            let left = laid.point_for(range.start.max(start));
            let right = laid.point_for(range.end.min(end));
            let more = match range.end > end {
                true => blank,
                false => px(0.),
            };
            let height = laid.line_height();
            fill(
                Bounds::from_corners(left, point(right.x + more, left.y + height)),
                ink,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
