//! A run of Markdown's words drawn: its marks as runs of one shaped text,
//! its links in the link ink, opened on a release over them.
//!
//! The classes a double press takes as one word are taken from
//! gpui-component 0.8.0 (Apache-2.0, Longbridge).

use super::doc::{Inline, Link, Mark};
use gpui::{
    App, Bounds, ClickEvent, CursorStyle, Element, ElementId, FontStyle, GlobalElementId,
    HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId,
    MouseButton, MouseClickEvent, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    SharedString, StrikethroughStyle, StyledText, TextLayout, TextRun, TextStyle, UnderlineStyle,
    Window, px,
};
use std::{collections::HashMap, ops::Range, rc::Rc, sync::Arc};

/// The rows a selection fills over a run of words: from `start` (its row
/// and x) to `end`, the first row to the run's right edge, the rows
/// between whole, the last from its left edge; square, each row its own
/// height, under the glyphs.
pub(crate) fn paint_band(
    rows: &[(Pixels, Pixels)],
    (from_row, from_x): (usize, Pixels),
    (to_row, to_x): (usize, Pixels),
    bounds: Bounds<Pixels>,
    ink: Hsla,
    window: &mut Window,
) {
    for (ix, (top, height)) in rows.iter().enumerate().take(to_row + 1).skip(from_row) {
        let left = if ix == from_row {
            from_x
        } else {
            bounds.left()
        };
        let right = if ix == to_row { to_x } else { bounds.right() };
        if right > left {
            window.paint_quad(gpui::fill(
                Bounds::from_corners(gpui::point(left, *top), gpui::point(right, *top + *height)),
                ink,
            ));
        }
    }
}

/// The byte of a run `len` long a selection's end at `point` falls on:
/// before the run its start, past it its end, else `within`'s answer.
pub(crate) fn byte_at(
    point: gpui::Point<Pixels>,
    bounds: Bounds<Pixels>,
    len: usize,
    within: impl FnOnce() -> usize,
) -> usize {
    if point.y < bounds.top() {
        0
    } else if point.y >= bounds.bottom() {
        len
    } else {
        within()
    }
}

/// Characters a double press takes together: a word's, or a run of spaces.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Word,
    Space,
    Break,
    Other,
}

fn kind(character: char) -> Kind {
    if character == '_'
        || character.is_ascii_alphanumeric()
        || matches!(character, '\u{00C0}'..='\u{024F}' | '\u{0400}'..='\u{04FF}' | '\u{1E00}'..='\u{1EFF}' | '\u{0300}'..='\u{036F}')
    {
        Kind::Word
    } else if matches!(character, '\n' | '\r') {
        Kind::Break
    } else if character.is_whitespace() {
        Kind::Space
    } else {
        Kind::Other
    }
}

/// A double press reaches this many characters each way at most.
const WORD_REACH: usize = 128;

/// The bytes of `text` a press of `count` clicks at byte `ix` selects: the
/// word or run of spaces there for two, its line for three.
pub(crate) fn pressed(text: &str, ix: usize, count: usize) -> Option<Range<usize>> {
    let mut ix = ix.min(text.len().saturating_sub(1));
    while !text.is_char_boundary(ix) {
        ix -= 1;
    }
    let character = text[ix..].chars().next()?;
    match count {
        2 => {
            let own = kind(character);
            let joins = |next: &char| own == kind(*next) && matches!(own, Kind::Word | Kind::Space);
            let start = text[..ix]
                .chars()
                .rev()
                .take(WORD_REACH)
                .take_while(joins)
                .fold(ix, |at, character| at - character.len_utf8());
            let end = text[ix + character.len_utf8()..]
                .chars()
                .take(WORD_REACH)
                .take_while(joins)
                .fold(ix + character.len_utf8(), |at, character| {
                    at + character.len_utf8()
                });
            Some(start..end)
        }
        3 => {
            let start = text[..ix].rfind('\n').map_or(0, |at| at + 1);
            let end = text[ix..].find('\n').map_or(text.len(), |at| ix + at);
            Some(start..end)
        }
        _ => None,
    }
}

/// A double or triple left press over `hitbox` selects the word or line
/// under it: `byte` finds the byte under a window point, `place` the
/// window point a selection's end stands at for a byte.
pub(crate) fn select_on_presses(
    hitbox: &Hitbox,
    text: SharedString,
    byte: impl Fn(gpui::Point<Pixels>) -> usize + 'static,
    place: impl Fn(usize) -> Option<gpui::Point<Pixels>> + 'static,
    window: &mut Window,
    cx: &App,
) {
    use crate::selection::window as selection;
    let Some(view) = selection::painting(window, cx) else {
        return;
    };
    let hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
            return;
        }
        let Some(range) = pressed(&text, byte(event.position), event.click_count) else {
            return;
        };
        if let (Some(from), Some(to)) = (place(range.start), place(range.end)) {
            selection::select_between(view, from, to, window, cx);
        }
    });
}

/// What a press on a link runs, with the link's target.
pub(crate) type OnLink =
    Arc<dyn Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + Send + Sync>;

/// Link underlines at this share of the link's ink.
const LINK_UNDERLINE_INK: f32 = 0.4;
/// Strike and link underlines are this thick.
const MARK_LINE: Pixels = px(1.);

/// Each mark's highlight over its bytes.
pub(crate) type Highlights = Vec<(Range<usize>, Highlight)>;
/// Each link's target over its bytes.
pub(crate) type Targets = Vec<(Range<usize>, SharedString)>;

/// The inks and faces marks are drawn in.
#[derive(Clone)]
pub(crate) struct Inks {
    pub(crate) inline_code: HighlightStyle,
    pub(crate) mono: SharedString,
}

/// Inline code is set at this share of the words around it.
pub(crate) const CODE_SCALE: f32 = 0.875;

/// A mark's highlight: its style, the family code is set in, and the share
/// of the body's size it takes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Highlight {
    pub(crate) style: HighlightStyle,
    pub(crate) family: Option<SharedString>,
    pub(crate) scale: Option<f32>,
}

/// `words`' highlights and links, a reference's target looked up in `links`.
pub(crate) fn marks(
    words: &Inline,
    links: &HashMap<String, Link>,
    inks: &Inks,
) -> (Highlights, Targets) {
    let mut highlights = Vec::new();
    let mut targets = Vec::new();
    for (range, mark) in &words.marks {
        let mut highlight = highlight(mark, inks);
        if let Some(link) = &mark.link {
            // The ink of the words round it, wherever it stands: a table, a
            // quote, a finished task. The underline's is taken from that.
            highlight.style.color = None;
            highlight.style.underline = Some(UnderlineStyle {
                thickness: MARK_LINE,
                color: None,
                wavy: false,
            });
            let url = link
                .reference
                .as_ref()
                .and_then(|id| links.get(id))
                .map_or(&link.url, |definition| &definition.url);
            targets.push((range.clone(), SharedString::from(url.clone())));
        }
        highlights.push((range.clone(), highlight));
    }
    (highlights, targets)
}

fn highlight(mark: &Mark, inks: &Inks) -> Highlight {
    let mut style = HighlightStyle::default();
    if mark.bold {
        // Strong words take the heaviest weight there is, the title's, as
        // gpui-component set them.
        style.font_weight = Some(crate::tokens::TITLE_WEIGHT);
    }
    if mark.italic {
        style.font_style = Some(FontStyle::Italic);
    }
    if mark.strike {
        style.strikethrough = Some(StrikethroughStyle {
            thickness: MARK_LINE,
            color: None,
        });
    }
    let (mut family, mut scale) = (None, None);
    if mark.code {
        style = style.highlight(inks.inline_code);
        family = Some(inks.mono.clone());
        scale = Some(CODE_SCALE);
    }
    Highlight {
        style,
        family,
        scale,
    }
}

/// The runs `len` bytes of text are shaped in: each highlight over `base`.
pub(crate) fn runs(
    len: usize,
    base: &TextStyle,
    highlights: &[(Range<usize>, Highlight)],
) -> Vec<TextRun> {
    let mut runs = Vec::with_capacity(highlights.len() * 2 + 1);
    let mut at = 0;
    for (range, highlight) in highlights {
        if at < range.start {
            runs.push(base.to_run(range.start - at));
        }
        let mut run = base.clone().highlight(highlight.style).to_run(range.len());
        if let Some(family) = &highlight.family {
            run.font.family = family.clone();
        }
        if let Some(line) = &mut run.underline {
            line.color
                .get_or_insert(run.color.opacity(LINK_UNDERLINE_INK));
        }
        runs.push(run);
        at = range.end;
    }
    if at < len {
        runs.push(base.to_run(len - at));
    }
    #[cfg(test)]
    INKED.with_borrow_mut(|inked| inked.extend(runs.iter().map(|run| (run.len, run.color))));
    runs
}

#[cfg(test)]
thread_local! {
    /// The bytes and the ink of each run made on this thread, in order: the
    /// colours a test reads words by.
    pub(crate) static INKED: std::cell::RefCell<Vec<(usize, Hsla)>> = const {
        std::cell::RefCell::new(Vec::new())
    };
}

/// Words drawn as one shaped text, wrapped to their box.
pub(crate) struct Words {
    text: SharedString,
    /// What follows its words when a selection copies them.
    after: &'static str,
    highlights: Vec<(Range<usize>, Highlight)>,
    links: Rc<Vec<(Range<usize>, SharedString)>>,
    on_link: Option<OnLink>,
    selectable: bool,
    styled: StyledText,
}

impl Words {
    pub(crate) fn new(
        text: SharedString,
        highlights: Vec<(Range<usize>, Highlight)>,
        links: Vec<(Range<usize>, SharedString)>,
        on_link: Option<OnLink>,
        selectable: bool,
    ) -> Self {
        Self {
            styled: StyledText::new(text.clone()),
            after: "\n",
            text,
            highlights,
            links: Rc::new(links),
            on_link,
            selectable,
        }
    }
}

impl Words {
    /// `after` its words when a selection copies them, in place of a line
    /// break.
    pub(crate) fn copied_with(mut self, after: &'static str) -> Self {
        self.after = after;
        self
    }

    /// The part of its words a selection covers, filled under them and
    /// handed to the selection to copy.
    fn select(
        &self,
        layout: &TextLayout,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        use crate::selection::window as selection;
        selection::words_at(bounds, window, cx);
        let Some((from, to)) = selection::band(window, cx) else {
            return;
        };
        let len = self.text.len();
        let at = |point: gpui::Point<Pixels>| {
            byte_at(point, bounds, len, || {
                layout.index_for_position(point).unwrap_or_else(|ix| ix)
            })
        };
        let (start, end) = (from.map_or(0, at), to.map_or(len, at));
        let (Some(words), Some(a), Some(b)) = (
            self.text.get(start..end).filter(|words| !words.is_empty()),
            layout.position_for_index(start),
            layout.position_for_index(end),
        ) else {
            return;
        };
        let height = layout.line_height();
        let lines = (bounds.size.height / height).round().max(1.) as usize;
        let rows: Vec<_> = (0..lines)
            .map(|ix| (bounds.top() + height * ix as f32, height))
            .collect();
        let row = |y: Pixels| ((y - bounds.top()) / height).round().max(0.) as usize;
        paint_band(
            &rows,
            (row(a.y), a.x),
            (row(b.y), b.x),
            bounds,
            crate::Paint::palette(cx).selection,
            window,
        );
        selection::covered(format!("{words}{}", self.after), cx, window);
    }
}

/// The link at `position` over `layout`, if any.
fn link_at(
    layout: &TextLayout,
    links: &[(Range<usize>, SharedString)],
    position: gpui::Point<Pixels>,
) -> Option<usize> {
    let index = layout.index_for_position(position).ok()?;
    links.iter().position(|(range, _)| range.contains(&index))
}

/// `url` opened as a press on a link opens it: by the caller's handler, else
/// in the browser for a left or middle press.
pub(crate) fn open_link(
    on_link: &Option<OnLink>,
    url: &SharedString,
    click: &ClickEvent,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(on_link) = on_link {
        on_link(url, click, window, cx);
        return;
    }
    let opens = match click {
        ClickEvent::Mouse(mouse) => {
            matches!(mouse.up.button, MouseButton::Left | MouseButton::Middle)
        }
        ClickEvent::Keyboard(_) => true,
        ClickEvent::Touch(tap) => !tap.long_press,
    };
    if opens {
        cx.open_url(url);
    }
}

impl IntoElement for Words {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Words {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let runs = runs(self.text.len(), &window.text_style(), &self.highlights);
        self.styled = StyledText::new(self.text.clone()).with_runs(runs);
        self.styled.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.styled
            .prepaint(id, inspector_id, bounds, &mut (), window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.styled.layout().clone();
        if self.selectable {
            window.set_cursor_style(CursorStyle::IBeam, hitbox);
        }
        // Only words under the pointer read where it is, so a view of many
        // answers is not drawn again on every move of the pointer.
        let hovered = hitbox
            .is_hovered(window)
            .then(|| link_at(&layout, &self.links, window.mouse_position()))
            .flatten();
        if hovered.is_some() {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        if self.selectable {
            self.select(&layout, bounds, window, cx);
            let (under, placed) = (layout.clone(), layout.clone());
            let middle = gpui::point(px(0.), layout.line_height() / 2.);
            select_on_presses(
                hitbox,
                self.text.clone(),
                move |at| under.index_for_position(at).unwrap_or_else(|ix| ix),
                move |ix| placed.position_for_index(ix).map(|at| at + middle),
                window,
                cx,
            );
        }
        self.styled
            .paint(id, inspector_id, bounds, &mut (), &mut (), window, cx);
        if self.links.is_empty() {
            return;
        }
        let view = window.current_view();
        window.on_mouse_event({
            let (hitbox, layout, links) = (hitbox.clone(), layout.clone(), self.links.clone());
            let mut hovered = hovered;
            move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() || !hitbox.is_hovered(window) {
                    return;
                }
                let now = link_at(&layout, &links, event.position);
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
                let Some(ix) = link_at(&layout, &links, event.position) else {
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
