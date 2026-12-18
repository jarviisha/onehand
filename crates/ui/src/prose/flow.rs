//! Words with inline code or images among them: each code span a step
//! smaller, in the mono family, padded on both sides over a rounded fill,
//! each image three quarters of a line high, so the words are laid out piece
//! by piece on lines of their own making rather than shaped as one text.

use super::inline::{Highlight, Highlights, OnLink, Targets, open_link, runs};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ClickEvent, CursorStyle, Element, ElementId,
    GlobalElementId, Hitbox, HitboxBehavior, Hsla, ImageSource, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, LineFragment, MouseClickEvent, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels, Point, ShapedLine, SharedString, Size,
    Styled as _, StyledImage as _, TextAlign, TextStyle, WhiteSpace, Window, img, point, px,
    relative, size,
};
use std::{cell::RefCell, ops::Range, rc::Rc};
use unicode_segmentation::UnicodeSegmentation as _;

/// The room on each side of a code span, inside its fill.
pub(crate) const CODE_PAD: Pixels = px(4.);
/// A line cut sooner gives up at least this much width each try.
const LEAST_STEP: Pixels = px(0.5);
/// The fill reaches past the capitals by this share of the code's size,
/// plus half its descent, above and below.
const CODE_FILL_REACH: f32 = 0.125;
/// An image among words stands this share of the line high, and no side of
/// it less than this.
const IMAGE_LINE_SHARE: f32 = 0.75;
const IMAGE_LEAST: Pixels = px(1.);
/// The settings whose layouts are kept from frame to frame.
const KEPT_FLOWS: usize = 256;
/// The widths one setting's layouts are kept at.
const KEPT_WIDTHS: usize = 4;

#[cfg(test)]
thread_local! {
    /// How many times a setting was laid out.
    static LAID_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

thread_local! {
    static FLOWS: RefCell<std::collections::HashMap<u64, Vec<(TextStyle, Layouts)>>> =
        RefCell::default();
}

/// The layouts kept for `setting`, every width it was laid out at: kept by
/// its words, marks, images and size, then its style. All dropped when full.
fn kept_layouts(setting: &Setting) -> Layouts {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    setting.text.hash(&mut hasher);
    for (range, mark) in setting.highlights.iter() {
        range.hash(&mut hasher);
        mark.style.hash(&mut hasher);
        mark.family.hash(&mut hasher);
        mark.scale.map(f32::to_bits).hash(&mut hasher);
    }
    for (range, size) in setting.images.iter() {
        range.hash(&mut hasher);
        f32::from(size.width).to_bits().hash(&mut hasher);
        f32::from(size.height).to_bits().hash(&mut hasher);
    }
    f32::from(setting.rem).to_bits().hash(&mut hasher);
    let key = hasher.finish();
    FLOWS.with_borrow_mut(|kept| {
        if let Some((_, found)) = kept
            .get(&key)
            .and_then(|all| all.iter().find(|(style, _)| *style == setting.style))
        {
            return found.clone();
        }
        // ponytail: dropped whole when full, as the other caches.
        if kept.values().map(Vec::len).sum::<usize>() >= KEPT_FLOWS {
            kept.clear();
        }
        let fresh = Layouts::default();
        kept.entry(key)
            .or_default()
            .push((setting.style.clone(), fresh.clone()));
        fresh
    })
}
/// What an image takes the place of in the words' text.
pub(crate) const STAND_IN: &str = "\u{FFFC}";

/// An image among the words: the byte its stand-in starts at, what it
/// shows, and a key to keep its frames by.
#[derive(Clone)]
pub(crate) struct Picture {
    pub(crate) at: usize,
    pub(crate) source: ImageSource,
    pub(crate) key: u64,
}

/// A run of one kind: words at a share of the body's size, or an image.
#[derive(Clone, Copy, PartialEq)]
enum Span {
    Words(f32),
    Image(usize),
}

/// One piece of a laid line: its bytes of the whole text, its shaped words,
/// where it stands in the flow, and its fill if it is code.
pub(crate) struct Piece {
    range: Range<usize>,
    /// The line it stands on.
    row: usize,
    /// The image it is, if not words.
    image: Option<usize>,
    line: ShapedLine,
    origin: Point<Pixels>,
    width: Pixels,
    height: Pixels,
    pad: Pixels,
    fill: Option<(Bounds<Pixels>, Hsla)>,
}

/// The words laid out at one width.
#[derive(Default)]
pub(crate) struct Laid {
    pieces: Vec<Piece>,
    /// Each line's top and height.
    rows: Vec<(Pixels, Pixels)>,
    size: Size<Pixels>,
}

/// What laying the words out needs, taken while the element is asked for
/// its layout, under its block's text style.
#[derive(Clone)]
struct Setting {
    text: SharedString,
    highlights: Rc<Highlights>,
    /// Each image's stand-in and the size it is drawn at.
    images: Rc<Vec<(Range<usize>, Size<Pixels>)>>,
    style: TextStyle,
    rem: Pixels,
}

impl Setting {
    fn font_size(&self) -> Pixels {
        self.style.font_size.to_pixels(self.rem)
    }

    /// Spans of one size: code at its share, the rest at the body's.
    fn sizes(&self) -> Vec<(Range<usize>, f32)> {
        let mut out: Vec<(Range<usize>, f32)> = Vec::new();
        let mut push = |range: Range<usize>, scale: f32| {
            if range.is_empty() {
                return;
            }
            match out.last_mut() {
                Some((last, at)) if *at == scale && last.end == range.start => last.end = range.end,
                _ => out.push((range, scale)),
            }
        };
        let mut at = 0;
        for (range, highlight) in self.highlights.iter() {
            push(at..range.start, 1.);
            push(range.clone(), highlight.scale.unwrap_or(1.));
            at = range.end;
        }
        push(at..self.text.len(), 1.);
        out
    }

    /// Runs of one kind: the spans of one size with each image cut out.
    fn spans(&self) -> Vec<(Range<usize>, Span)> {
        let mut out = Vec::new();
        for (range, scale) in self.sizes() {
            let mut at = range.start;
            for (ix, (image, _)) in self.images.iter().enumerate() {
                if image.start >= range.start && image.end <= range.end {
                    if at < image.start {
                        out.push((at..image.start, Span::Words(scale)));
                    }
                    out.push((image.clone(), Span::Image(ix)));
                    at = image.end;
                }
            }
            if at < range.end {
                out.push((at..range.end, Span::Words(scale)));
            }
        }
        out
    }

    /// The highlights over `range`, moved to start at its start.
    fn slice(&self, range: &Range<usize>) -> Vec<(Range<usize>, Highlight)> {
        self.highlights
            .iter()
            .filter(|(r, _)| r.start < range.end && r.end > range.start)
            .map(|(r, h)| {
                (
                    r.start.max(range.start) - range.start..r.end.min(range.end) - range.start,
                    h.clone(),
                )
            })
            .collect()
    }

    /// `range` shaped as it is painted: at its size, its fill taken out of
    /// the runs so it is painted once, as the rounded box.
    fn shape(
        &self,
        range: &Range<usize>,
        scale: f32,
        window: &Window,
    ) -> (ShapedLine, Option<Hsla>) {
        let mut highlights = self.slice(range);
        let fill = (scale != 1.)
            .then(|| {
                highlights
                    .iter()
                    .find_map(|(_, h)| h.style.background_color)
            })
            .flatten();
        if scale != 1. {
            for (_, h) in &mut highlights {
                h.style.background_color = None;
            }
        }
        let runs = runs(range.len(), &self.style, &highlights);
        let line = window.text_system().shape_line(
            SharedString::from(self.text[range.clone()].to_string()),
            self.font_size() * scale,
            &runs,
            None,
        );
        (line, fill)
    }

    /// The words' lines at `wrap`: hard lines at each line feed, each cut
    /// where the wrapper breaks it, cut again sooner where the shaped words
    /// would run past the width.
    fn lines(&self, wrap: Option<Pixels>, window: &Window) -> Vec<Range<usize>> {
        let mut hard = Vec::new();
        let mut start = 0;
        for (at, _) in self.text.match_indices('\n') {
            hard.push(start..at);
            start = at + 1;
        }
        hard.push(start..self.text.len());
        let Some(wrap) = wrap else {
            return hard;
        };
        let mut wrapper = window
            .text_system()
            .line_wrapper(self.style.font(), self.font_size());
        let kinds = self.spans();
        let mut out = Vec::new();
        for line in hard {
            if line.is_empty() {
                out.push(line);
                continue;
            }
            let fragments = self.fragments(&line, wrap, window);
            let spans: Vec<(Range<usize>, Option<ShapedLine>, Pixels)> = kinds
                .iter()
                .filter_map(|(range, kind)| {
                    let range = range.start.max(line.start)..range.end.min(line.end);
                    (!range.is_empty()).then(|| match *kind {
                        Span::Image(ix) => (range, None, self.images[ix].1.width),
                        Span::Words(scale) => {
                            let pad = if scale != 1. { CODE_PAD * 2. } else { px(0.) };
                            let shaped = self.shape(&range, scale, window).0;
                            (range, Some(shaped), pad)
                        }
                    })
                })
                .collect();
            let width = |of: Range<usize>| -> Pixels {
                spans
                    .iter()
                    .map(|(range, shaped, pad)| {
                        let (a, b) = (of.start.max(range.start), of.end.min(range.end));
                        match shaped {
                            _ if a >= b => px(0.),
                            None => *pad,
                            Some(shaped) => {
                                shaped.x_for_index(b - range.start)
                                    - shaped.x_for_index(a - range.start)
                                    + *pad
                            }
                        }
                    })
                    .sum()
            };
            let mut start = line.start;
            while start < line.end {
                let rest = skip(&fragments, start - line.start);
                let mut next = |budget: Pixels| {
                    wrapper
                        .wrap_line(&rest, budget, gpui::IndentAdjustment::SameIndent)
                        .next()
                        .map_or(line.end, |b| (start + b.ix).min(line.end))
                };
                let mut end = next(wrap);
                // The wrapper sums characters, which can come out narrower
                // than the shaped words: a line running past the width is cut
                // sooner, the step doubling while the cut stays put.
                let mut over = width(start..end) - wrap;
                let (mut budget, mut step) = (wrap, over);
                while over > px(0.) {
                    budget -= step.max(LEAST_STEP);
                    if budget <= px(0.) {
                        break;
                    }
                    let sooner = next(budget);
                    if sooner < end {
                        end = sooner;
                        over = width(start..end) - wrap;
                        step = over;
                    } else {
                        step *= 2.;
                    }
                }
                // And kerning can make the rest fit where the sum did not.
                if end < line.end && width(start..line.end) <= wrap {
                    end = line.end;
                }
                out.push(start..end);
                start = end;
            }
        }
        out
    }

    /// The wrapper's pieces of `line`: words as text, each code span as one
    /// measured piece, split at words and then characters when wider than
    /// the line.
    fn fragments<'a>(
        &'a self,
        line: &Range<usize>,
        wrap: Pixels,
        window: &Window,
    ) -> Vec<LineFragment<'a>> {
        let mut out = Vec::new();
        let mut at = line.start;
        // Code spans and images, each a piece the wrapper does not read.
        let mut objects: Vec<(&Range<usize>, Result<&Highlight, Pixels>)> = self
            .highlights
            .iter()
            .filter(|(_, highlight)| highlight.family.is_some())
            .map(|(range, highlight)| (range, Ok(highlight)))
            .chain(
                self.images
                    .iter()
                    .map(|(range, size)| (range, Err(size.width))),
            )
            .collect();
        objects.sort_by_key(|(range, _)| range.start);
        for (range, object) in objects {
            let (a, b) = (range.start.max(at), range.end.min(line.end));
            if a >= b {
                continue;
            }
            if at < a {
                out.push(LineFragment::text(&self.text[at..a]));
            }
            let highlight = match object {
                Err(width) => {
                    out.push(LineFragment::element(width, b - a));
                    at = b;
                    continue;
                }
                Ok(highlight) => highlight,
            };
            let pad = if highlight.scale.is_some() {
                CODE_PAD * 2.
            } else {
                px(0.)
            };
            let measure = |words: &str| {
                let runs = runs(
                    words.len(),
                    &self.style,
                    &[(0..words.len(), highlight.clone())],
                );
                window
                    .text_system()
                    .layout_line(
                        words,
                        self.font_size() * highlight.scale.unwrap_or(1.),
                        &runs,
                        None,
                    )
                    .width
                    + pad
            };
            let span = &self.text[a..b];
            let whole = measure(span);
            if whole <= wrap {
                out.push(LineFragment::element(whole, span.len()));
            } else {
                for word in span.split_word_bounds() {
                    let width = measure(word);
                    if width <= wrap {
                        out.push(LineFragment::element(width, word.len()));
                    } else {
                        for grapheme in word.graphemes(true) {
                            out.push(LineFragment::element(measure(grapheme), grapheme.len()));
                        }
                    }
                }
            }
            at = b;
        }
        if at < line.end {
            out.push(LineFragment::text(&self.text[at..line.end]));
        }
        out
    }

    fn lay_out(&self, wrap: Option<Pixels>, window: &Window) -> Laid {
        #[cfg(test)]
        LAID_OUT.set(LAID_OUT.get() + 1);
        if self.text.is_empty() {
            return Laid::default();
        }
        let line_height = window.pixel_snap(
            self.style
                .line_height
                .to_pixels(self.style.font_size, self.rem),
        );
        let font_size = self.font_size();
        // The body's line box, as a plain line of these words would have it:
        // its glyphs centred in the line height, overflowing it as theirs do.
        let body = window.text_system().shape_line(
            " ".into(),
            font_size,
            &runs(1, &self.style, &[]),
            None,
        );
        let body_base = (line_height - body.ascent - body.descent) / 2. + body.ascent;
        let over_above = (body.ascent - body_base).max(px(0.));
        let over_below = (body.descent - (line_height - body_base)).max(px(0.));
        let spans = self.spans();
        let mut laid = Laid::default();
        let mut y = px(0.);
        for line in self.lines(wrap, window) {
            let (mut ascent, mut descent) = (body_base, line_height - body_base);
            let mut pieces = Vec::new();
            for (range, kind) in &spans {
                let range = range.start.max(line.start)..range.end.min(line.end);
                if range.is_empty() {
                    continue;
                }
                let scale = match *kind {
                    Span::Words(scale) => scale,
                    Span::Image(ix) => {
                        // Centred on the body's line, as far as it fits
                        // above the baseline.
                        let size = self.images[ix].1;
                        let base = (size.height / 2. + body_base - line_height / 2.)
                            .max(px(0.))
                            .min(size.height);
                        ascent = ascent.max(base);
                        descent = descent.max(size.height - base);
                        pieces.push((
                            range,
                            Some(ix),
                            ShapedLine::default(),
                            size.width,
                            size.height,
                            base,
                            px(0.),
                            None,
                        ));
                        continue;
                    }
                };
                let scale = &scale;
                let (shaped, fill) = self.shape(&range, *scale, window);
                let pad = if *scale != 1. { CODE_PAD } else { px(0.) };
                let width = shaped.width() + pad * 2.;
                let height = shaped.ascent + shaped.descent;
                let base = shaped.ascent;
                ascent = ascent.max(base - over_above);
                descent = descent.max(height - base - over_below);
                let fill = fill.map(|ink| {
                    let size_px = font_size * *scale;
                    let cap = runs(range.len(), &self.style, &self.slice(&range))
                        .iter()
                        .map(|run| {
                            let font = window.text_system().resolve_font(&run.font);
                            window.text_system().cap_height(font, size_px)
                        })
                        .fold(px(0.), Pixels::max);
                    let reach = size_px * CODE_FILL_REACH + shaped.descent / 2.;
                    (
                        Bounds::new(
                            point(px(0.), base - cap - reach),
                            size(width, cap + reach * 2.),
                        ),
                        ink,
                    )
                });
                pieces.push((range, None, shaped, width, height, base, pad, fill));
            }
            let mut x = px(0.);
            for (range, image, shaped, width, height, base, pad, fill) in pieces {
                // Equal leading on both sides, as far as the line allows, so
                // the glyphs painted centred in the piece sit on the line's
                // baseline; an image stands on it as it is.
                let leading = if image.is_some() {
                    px(0.)
                } else {
                    (ascent - base)
                        .min(descent - (height - base))
                        .max(-height / 2.)
                };
                let origin = point(x, y + ascent - base - leading);
                let fill = fill.map(|(bounds, ink)| {
                    (
                        Bounds::new(origin + point(px(0.), leading) + bounds.origin, bounds.size),
                        ink,
                    )
                });
                laid.pieces.push(Piece {
                    range,
                    row: laid.rows.len(),
                    image,
                    line: shaped,
                    origin,
                    width,
                    height: height + leading * 2.,
                    pad,
                    fill,
                });
                x += width;
            }
            laid.size.width = laid.size.width.max(x);
            laid.rows.push((y, ascent + descent));
            y += ascent + descent;
        }
        laid.size.height = y;
        laid
    }
}

/// The piece and byte under `position`, relative to the flow's origin.
fn byte_at(laid: &Laid, position: Point<Pixels>) -> Option<usize> {
    laid.pieces.iter().find_map(|piece| {
        let x = position.x - piece.origin.x - piece.pad;
        let inside = position.y >= piece.origin.y
            && position.y < piece.origin.y + piece.height
            && x >= px(0.);
        if piece.image.is_some() {
            return (inside && x < piece.width).then_some(piece.range.start);
        }
        inside
            .then(|| piece.line.index_for_x(x))
            .flatten()
            .map(|ix| piece.range.start + ix)
    })
}

/// The byte a selection's end at `position` falls on, relative to the
/// flow's origin, on the line it is level with: before a piece's middle
/// character its start, past the line's last piece the line's end.
fn byte_near(laid: &Laid, position: Point<Pixels>) -> usize {
    let row = laid
        .rows
        .iter()
        .position(|(top, height)| position.y < *top + *height)
        .unwrap_or(laid.rows.len().saturating_sub(1));
    let mut last = 0;
    for piece in laid.pieces.iter().filter(|piece| piece.row == row) {
        last = piece.range.end;
        if position.x >= piece.origin.x + piece.width {
            continue;
        }
        let x = position.x - piece.origin.x;
        return match piece.image {
            Some(_) if x < piece.width / 2. => piece.range.start,
            Some(_) => piece.range.end,
            None => {
                piece.range.start
                    + piece
                        .line
                        .closest_index_for_x(x - piece.pad)
                        .min(piece.range.len())
            }
        };
    }
    last
}

/// Where byte `ix` stands: its line and its x, relative to the flow's
/// origin; a byte ending a line stands at that line's end.
fn place_of(laid: &Laid, ix: usize) -> Option<(usize, Pixels)> {
    let x = |piece: &Piece| match piece.image {
        Some(_) if ix > piece.range.start => piece.origin.x + piece.width,
        Some(_) => piece.origin.x,
        None => piece.origin.x + piece.pad + piece.line.x_for_index(ix - piece.range.start),
    };
    laid.pieces
        .iter()
        .find(|piece| piece.range.start <= ix && ix < piece.range.end)
        .or_else(|| laid.pieces.iter().rev().find(|piece| piece.range.end == ix))
        .map(|piece| (piece.row, x(piece)))
}

fn link_at(laid: &Laid, links: &Targets, position: Point<Pixels>) -> Option<usize> {
    let at = byte_at(laid, position)?;
    links.iter().position(|(range, _)| range.contains(&at))
}

/// Words with inline code, laid out in pieces.
pub(crate) struct Flow {
    text: SharedString,
    /// What follows its words when a selection copies them.
    after: &'static str,
    highlights: Rc<Highlights>,
    pictures: Rc<Vec<Picture>>,
    links: Rc<Targets>,
    on_link: Option<OnLink>,
    selectable: bool,
    radius: Pixels,
}

impl Flow {
    pub(crate) fn new(
        text: SharedString,
        highlights: Highlights,
        links: Targets,
        on_link: Option<OnLink>,
        selectable: bool,
        radius: Pixels,
    ) -> Self {
        Self {
            text,
            after: "\n",
            highlights: Rc::new(highlights),
            pictures: Rc::default(),
            links: Rc::new(links),
            on_link,
            selectable,
            radius,
        }
    }
}

impl Flow {
    /// `after` its words when a selection copies them, in place of a line
    /// break.
    pub(crate) fn copied_with(mut self, after: &'static str) -> Self {
        self.after = after;
        self
    }

    /// The part of its words a selection covers, filled under them and
    /// handed to the selection to copy, images left out.
    fn select(&self, laid: &Laid, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        use crate::selection::window as selection;
        selection::words_at(bounds, window, cx);
        let Some((from, to)) = selection::band(window, cx) else {
            return;
        };
        let len = self.text.len();
        let at = |point: Point<Pixels>| {
            super::inline::byte_at(point, bounds, len, || {
                byte_near(laid, point - bounds.origin)
            })
        };
        let (start, end) = (from.map_or(0, at), to.map_or(len, at));
        let (Some(words), Some(a), Some(b)) = (
            self.text.get(start..end).filter(|words| !words.is_empty()),
            place_of(laid, start),
            place_of(laid, end),
        ) else {
            return;
        };
        let rows: Vec<_> = laid
            .rows
            .iter()
            .map(|(top, height)| (bounds.top() + *top, *height))
            .collect();
        super::inline::paint_band(
            &rows,
            (a.0, bounds.left() + a.1),
            (b.0, bounds.left() + b.1),
            bounds,
            crate::Paint::palette(cx).selection,
            window,
        );
        let words = words.replace(STAND_IN, "");
        selection::covered(format!("{words}{}", self.after), cx, window);
    }

    /// With `pictures` among the words, each at its stand-in.
    pub(crate) fn pictures(mut self, pictures: Vec<Picture>) -> Self {
        self.pictures = Rc::new(pictures);
        self
    }
}

/// `source` drawn as gpui-component 0.8.0 drew an image: fitted whole, no wider
/// than its box.
pub(crate) fn picture(source: ImageSource, key: u64) -> gpui::Stateful<gpui::Img> {
    img(source)
        .object_fit(ObjectFit::Contain)
        .max_w(relative(1.))
        .id(ElementId::NamedInteger("prose-image".into(), key))
}

impl IntoElement for Flow {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// The layouts of one frame, by the width each was laid at: the layout
/// engine asks at more than one width.
pub(crate) type Layouts = Rc<RefCell<Vec<(Option<Pixels>, Rc<Laid>)>>>;

impl Element for Flow {
    type RequestLayoutState = (Layouts, Rc<RefCell<Option<Rc<Laid>>>>);
    type PrepaintState = (Hitbox, Vec<AnyElement>);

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
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style = window.text_style();
        let rem = window.rem_size();
        // Each image three quarters of a line high, as wide as its own
        // shape makes it, or square until it has loaded.
        let line_height = window.pixel_snap(style.line_height.to_pixels(style.font_size, rem));
        let height = (line_height * IMAGE_LINE_SHARE).max(IMAGE_LEAST);
        let images = self
            .pictures
            .iter()
            .map(|found| {
                let own = picture(found.source.clone(), found.key)
                    .into_any_element()
                    .layout_as_root(AvailableSpace::min_size(), window, cx);
                let ratio = if own.width > px(0.) && own.height > px(0.) {
                    own.width / own.height
                } else {
                    1.
                };
                (
                    found.at..found.at + STAND_IN.len(),
                    size((height * ratio).max(IMAGE_LEAST), height),
                )
            })
            .collect();
        let setting = Setting {
            text: self.text.clone(),
            highlights: self.highlights.clone(),
            images: Rc::new(images),
            style,
            rem,
        };
        let layouts = kept_layouts(&setting);
        let current = Rc::new(RefCell::new(None));
        let id = window.request_measured_layout(Default::default(), {
            let (layouts, current) = (layouts.clone(), current.clone());
            move |known, available, window, _| {
                let wrap = (setting.style.white_space == WhiteSpace::Normal)
                    .then(|| {
                        known.width.or(match available.width {
                            AvailableSpace::Definite(width) => Some(width),
                            _ => None,
                        })
                    })
                    .flatten();
                let found = layouts
                    .borrow()
                    .iter()
                    .find(|(at, _)| *at == wrap)
                    .map(|(_, laid)| laid.clone());
                let laid = found.unwrap_or_else(|| {
                    let laid = Rc::new(setting.lay_out(wrap, window));
                    let mut kept = layouts.borrow_mut();
                    // A window dragged wider lays out at every width it
                    // passes: the last few are enough.
                    if kept.len() >= KEPT_WIDTHS {
                        kept.remove(0);
                    }
                    kept.push((wrap, laid.clone()));
                    laid
                });
                let size = laid.size;
                *current.borrow_mut() = Some(laid);
                size
            }
        });
        (id, (layouts, current))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (_, current): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let mut images = Vec::new();
        if let Some(laid) = current.borrow().clone() {
            for piece in &laid.pieces {
                let Some(ix) = piece.image else {
                    continue;
                };
                let Some(found) = self.pictures.get(ix) else {
                    continue;
                };
                let mut image = picture(found.source.clone(), found.key)
                    .w(piece.width)
                    .h(piece.height)
                    .into_any_element();
                image.prepaint_as_root(
                    bounds.origin + piece.origin,
                    size(
                        AvailableSpace::Definite(piece.width),
                        AvailableSpace::Definite(piece.height),
                    ),
                    window,
                    cx,
                );
                images.push(image);
            }
        }
        (window.insert_hitbox(bounds, HitboxBehavior::Normal), images)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (_, current): &mut Self::RequestLayoutState,
        (hitbox, images): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(laid) = current.borrow().clone() else {
            return;
        };
        for image in images {
            image.paint(window, cx);
        }
        if self.selectable {
            window.set_cursor_style(CursorStyle::IBeam, hitbox);
        }
        let hovered = hitbox
            .is_hovered(window)
            .then(|| link_at(&laid, &self.links, window.mouse_position() - bounds.origin))
            .flatten();
        if hovered.is_some() {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        for piece in &laid.pieces {
            if let Some((fill, ink)) = piece.fill {
                window.paint_quad(
                    gpui::fill(Bounds::new(bounds.origin + fill.origin, fill.size), ink)
                        .corner_radii(self.radius),
                );
            }
        }
        if self.selectable {
            self.select(&laid, bounds, window, cx);
            let (under, placed, origin) = (laid.clone(), laid.clone(), bounds.origin);
            super::inline::select_on_presses(
                hitbox,
                self.text.clone(),
                move |at| byte_near(&under, at - origin),
                move |ix| {
                    let (row, x) = place_of(&placed, ix)?;
                    let (top, height) = placed.rows.get(row)?;
                    Some(origin + point(x, *top + *height / 2.))
                },
                window,
                cx,
            );
        }
        for piece in laid.pieces.iter().filter(|piece| piece.image.is_none()) {
            piece
                .line
                .paint(
                    bounds.origin + piece.origin + point(piece.pad, px(0.)),
                    piece.height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                )
                .ok();
        }
        if self.links.is_empty() {
            return;
        }
        let view = window.current_view();
        let origin = bounds.origin;
        window.on_mouse_event({
            let (hitbox, laid, links) = (hitbox.clone(), laid.clone(), self.links.clone());
            let mut hovered = hovered;
            move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() || !hitbox.is_hovered(window) {
                    return;
                }
                let now = link_at(&laid, &links, event.position - origin);
                if now != hovered {
                    hovered = now;
                    cx.notify(view);
                }
            }
        });
        window.on_mouse_event({
            let (hitbox, links, on_link) =
                (hitbox.clone(), self.links.clone(), self.on_link.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if !phase.bubble() || !hitbox.is_hovered(window) {
                    return;
                }
                let Some(ix) = link_at(&laid, &links, event.position - origin) else {
                    return;
                };
                // A drag that selected words over a link opens nothing.
                if crate::selection::window::end(window, cx) {
                    return;
                }
                cx.stop_propagation();
                let click = ClickEvent::Mouse(MouseClickEvent {
                    down: MouseDownEvent {
                        button: event.button,
                        position: event.position,
                        modifiers: event.modifiers,
                        click_count: event.click_count,
                        first_mouse: false,
                    },
                    up: event.clone(),
                });
                open_link(&on_link, &links[ix].1, &click, window, cx);
            }
        });
    }
}

/// `fragments` with their first `skip` bytes dropped.
fn skip<'a>(fragments: &[LineFragment<'a>], skip: usize) -> Vec<LineFragment<'a>> {
    let mut at = 0;
    let mut out = Vec::with_capacity(fragments.len());
    for fragment in fragments {
        let len = match fragment {
            LineFragment::Text { text } => text.len(),
            LineFragment::Element { len_utf8, .. } => *len_utf8,
        };
        if at + len <= skip {
            at += len;
            continue;
        }
        out.push(match fragment {
            LineFragment::Text { text } => LineFragment::text(&text[skip.saturating_sub(at)..]),
            LineFragment::Element { width, len_utf8 } => LineFragment::element(*width, *len_utf8),
        });
        at += len;
    }
    out
}

#[cfg(test)]
mod tests;
