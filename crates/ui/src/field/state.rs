//! A box's editing state: its text, selection, the word an input method is
//! composing, undo, the caret's blink and what it tells its view.
//!
//! The input handler and its UTF-16 seam start from GPUI's `examples/input.rs`
//! (Copyright 2022 - 2025 Zed Industries, Inc., Apache-2.0), grown to the
//! contracts gpui-component 0.8.0's boxes kept.

mod code;
pub(super) mod keys;
mod pointer;
mod search;

pub(crate) use code::Code;
pub(crate) use keys::bind_keys;
pub(crate) use search::Find;

use super::BoxEvent;
use super::element::{FieldElement, Laid};
use super::history::{History, Intent};
use super::text::{Text, one_line};
use gpui::{
    App, Context, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, UTF16Selection,
    Window, div, px,
};
use std::ops::Range;
use std::time::Duration;

/// How long the caret shows and hides, and how long it holds still after a key.
const BLINK: Duration = Duration::from_millis(500);
const HOLD: Duration = Duration::from_millis(300);

/// A selection: the anchor and the head, `reversed` when the head is first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Selection {
    pub(crate) range: Range<usize>,
    pub(crate) reversed: bool,
}

impl Selection {
    fn caret(at: usize) -> Self {
        Self {
            range: at..at,
            reversed: false,
        }
    }

    /// The end that moves.
    pub(crate) fn head(&self) -> usize {
        match self.reversed {
            true => self.range.start,
            false => self.range.end,
        }
    }

    fn anchor(&self) -> usize {
        match self.reversed {
            true => self.range.end,
            false => self.range.start,
        }
    }

    /// From `anchor` to `head`, whichever comes first.
    fn spanning(anchor: usize, head: usize) -> Self {
        Self {
            range: anchor.min(head)..anchor.max(head),
            reversed: head < anchor,
        }
    }
}

/// A box of one line, or a field of several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Line,
    Area {
        /// Rows it grows between, if it grows.
        grow: Option<(usize, usize)>,
        /// Enter sends, Shift-Enter starts a line.
        submit_on_enter: bool,
    },
    /// A file's code: Enter always breaks the line, carrying its indent.
    Code,
}

#[derive(Default)]
struct Blink {
    /// Whether the caret shows at this moment.
    shown: bool,
    /// Counts every restart, so a timer from before one does nothing.
    epoch: usize,
    running: bool,
}

pub(crate) struct FieldState {
    pub(super) text: Text,
    pub(super) selection: Selection,
    /// The word an input method is composing.
    pub(super) marked: Option<Range<usize>>,
    history: History<Selection>,
    pub(super) mode: Mode,
    pub(super) placeholder: SharedString,
    pub(super) masked: bool,
    pub(super) disabled: bool,
    /// Read, selected and copied, never edited by a person.
    pub(super) read_only: bool,
    /// A file's code's highlighting, in a field of code.
    pub(super) code: Option<Code>,
    /// Find and replace, in a field of code, once opened.
    pub(super) search: Option<Find>,
    focus: FocusHandle,
    blink: Blink,
    /// Asks the next layout to bring the caret into view, or the offset
    /// here in place of the caret.
    pub(super) reveal: bool,
    pub(super) reveal_at: Option<usize>,
    /// How far a line has slid sideways.
    pub(super) scroll_x: Pixels,
    /// Where an area has scrolled.
    pub(super) scroll: ScrollHandle,
    /// The words as last drawn.
    pub(super) laid: Option<Laid>,
    /// An area's lines as last shaped.
    pub(super) shaped: std::rc::Rc<std::cell::RefCell<Vec<super::element::Shaped>>>,
    /// A press the words took, so the frame around them leaves it.
    pub(super) took_press: bool,
    /// A press held, and the word a double-click took.
    pub(super) selecting: bool,
    drag_word: Option<Range<usize>>,
    /// The x the keys moving by row keep to.
    column: Option<Pixels>,
    _watch: [Subscription; 2],
}

impl EventEmitter<BoxEvent> for FieldState {}

impl Focusable for FieldState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FieldState {
    pub(crate) fn new(mode: Mode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        let watch = [
            cx.on_focus(&focus, window, |this, _, cx| {
                this.blink_start(cx);
                cx.emit(BoxEvent::Focus);
                cx.notify();
            }),
            cx.on_blur(&focus, window, |this, _, cx| {
                this.history.boundary();
                this.blink = Blink {
                    epoch: this.blink.epoch + 1,
                    ..Blink::default()
                };
                cx.emit(BoxEvent::Blur);
                cx.notify();
            }),
        ];
        Self {
            text: Text::default(),
            selection: Selection::default(),
            marked: None,
            history: History::default(),
            mode,
            placeholder: SharedString::default(),
            masked: false,
            disabled: false,
            read_only: false,
            code: None,
            search: None,
            focus,
            blink: Blink::default(),
            reveal: false,
            reveal_at: None,
            scroll_x: px(0.),
            scroll: ScrollHandle::new(),
            laid: None,
            shaped: Default::default(),
            took_press: false,
            selecting: false,
            drag_word: None,
            column: None,
            _watch: watch,
        }
    }

    fn line(&self) -> bool {
        self.mode == Mode::Line
    }

    /// The fewest rows an area shows; none for a line.
    pub(crate) fn area_rows(&self) -> Option<usize> {
        match self.mode {
            Mode::Line => None,
            Mode::Area { grow, .. } => Some(grow.map_or(1, |(min, _)| min)),
            Mode::Code => Some(1),
        }
    }

    pub(crate) fn focus_handle_ref(&self) -> &FocusHandle {
        &self.focus
    }

    /// `text` as this box holds text: one line keeps no line ends.
    fn fit<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        match self.line() {
            true => one_line(text),
            false => text.into(),
        }
    }

    pub(crate) fn value(&self) -> SharedString {
        self.text.to_string().into()
    }

    /// The caret: the head, or the end of a word being composed.
    pub(crate) fn cursor(&self) -> usize {
        match &self.marked {
            Some(marked) => marked.end,
            None => self.selection.head(),
        }
    }

    /// The text to begin with: nothing kept, nothing told, the caret at the
    /// start.
    pub(crate) fn set_default(&mut self, text: &str) {
        self.text = Text::new(&self.fit(text));
    }

    /// Hold code in `language`, highlighted as it is edited, from the text
    /// it holds now.
    pub(crate) fn hold_code(&mut self, language: &str, cx: &mut Context<Self>) {
        self.mode = Mode::Code;
        self.code = Some(Code::new(language));
        self.reread_code(cx);
    }

    /// Hold `text` from outside: undo forgotten, no change told, the view
    /// redrawn; a line's caret at its end, an area's at its start.
    pub(crate) fn set_value(&mut self, text: &str, cx: &mut Context<Self>) {
        self.text = Text::new(&self.fit(text));
        self.marked = None;
        self.history.clear();
        let at = match self.line() {
            true => self.text.len(),
            false => 0,
        };
        self.selection = Selection::caret(at);
        self.reveal = true;
        self.reread_code(cx);
        cx.notify();
    }

    /// Put `text` in at the caret as one step, leaving any selection's
    /// words in place.
    pub(crate) fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        let at = self.cursor();
        self.edit(at..at, text, Intent::Alone, cx);
    }

    /// Select `range` in bytes, held on boundaries; `start > end` puts the
    /// head first.
    pub(crate) fn select(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let (anchor, head) = match range.start <= range.end {
            true => (self.text.clip(range.start), self.ceil(range.end)),
            false => (self.ceil(range.start), self.text.clip(range.end)),
        };
        self.move_selection(Selection::spanning(anchor, head), cx);
    }

    /// `offset` moved forward onto a boundary.
    fn ceil(&self, offset: usize) -> usize {
        match self.text.clip(offset) {
            at if at < offset.min(self.text.len()) => self.text.next_boundary(at),
            at => at,
        }
    }

    /// The caret `chars` characters into `line`, and the keyboard here.
    pub(crate) fn set_cursor(
        &mut self,
        line: usize,
        chars: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.text.offset_of(line, chars);
        self.move_selection(Selection::caret(at), cx);
        window.focus(&self.focus, cx);
    }

    /// A new selection from a move: the run of typing ends there.
    pub(super) fn move_selection(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.history.boundary();
        self.selection = selection;
        self.column = None;
        self.reveal = true;
        self.blink_hold(cx);
        cx.notify();
    }

    /// The caret to `at`.
    pub(super) fn move_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.move_selection(Selection::caret(at), cx);
    }

    /// The head to `at`, the anchor kept.
    pub(super) fn select_to(&mut self, at: usize, cx: &mut Context<Self>) {
        let anchor = self.selection.anchor();
        self.move_selection(Selection::spanning(anchor, at), cx);
    }

    /// Replace `range` with `text` as an edit a person made: kept for undo,
    /// told as a change.
    pub(super) fn edit(
        &mut self,
        range: Range<usize>,
        text: &str,
        intent: Intent,
        cx: &mut Context<Self>,
    ) {
        self.edit_to(range, text, None, intent, cx);
    }

    /// [`edit`](Self::edit), the caret left `caret` bytes into what was put
    /// in, or after it all.
    pub(super) fn edit_to(
        &mut self,
        range: Range<usize>,
        text: &str,
        caret: Option<usize>,
        intent: Intent,
        cx: &mut Context<Self>,
    ) {
        let text = self.fit(text).into_owned();
        // An edit ends a word being composed: the next one is a step of its own.
        if self.marked.is_some() {
            self.history.end_composition();
        }
        let before = (self.text.clone(), self.selection.clone());
        let removed = self.text.slice(range.clone());
        let start = self.text.clip(range.start);
        self.text.replace(range.clone(), &text);
        self.follow_text(&before.0, cx);
        self.marked = None;
        let caret = caret.map_or(text.len(), |caret| caret.min(text.len()));
        self.selection = Selection::caret(start + caret);
        let after = (self.text.clone(), self.selection.clone());
        self.history
            .record(intent, range, &removed, &text, before, after);
        self.reveal = true;
        self.blink_hold(cx);
        if removed != text {
            cx.emit(BoxEvent::Change);
        }
        cx.notify();
    }

    /// Put back a text and selection undo or redo kept.
    fn restore(&mut self, (text, selection): (Text, Selection), cx: &mut Context<Self>) {
        let changed = !self.text.same_as(&text);
        let was = std::mem::replace(&mut self.text, text);
        if changed {
            self.follow_text(&was, cx);
        }
        self.marked = None;
        let len = self.text.len();
        self.selection = Selection {
            range: self.text.clip(selection.range.start.min(len))
                ..self.text.clip(selection.range.end.min(len)),
            reversed: selection.reversed,
        };
        self.reveal = true;
        self.blink_hold(cx);
        if changed {
            cx.emit(BoxEvent::Change);
        }
        cx.notify();
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(kept) = self.history.undo() {
            self.restore(kept, cx);
        }
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(kept) = self.history.redo() {
            self.restore(kept, cx);
        }
    }

    pub(super) fn boundary(&mut self) {
        self.history.boundary();
    }

    /// Empty it as one step a person took, the caret at the start and the
    /// keyboard here: what the clear mark does.
    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(0..self.text.len(), "", Intent::Alone, cx);
        window.focus(&self.focus, cx);
    }

    /// The selected words, unless there are none or the box hides them.
    pub(super) fn copyable(&self) -> Option<String> {
        (!self.masked && !self.selection.range.is_empty())
            .then(|| self.text.slice(self.selection.range.clone()))
    }

    /// Whether the caret is drawn now.
    pub(crate) fn caret_shown(&self, window: &Window) -> bool {
        self.blink.shown
            && !self.disabled
            && window.is_window_active()
            && self.focus.is_focused(window)
    }

    fn blink_start(&mut self, cx: &mut Context<Self>) {
        self.blink.running = true;
        self.blink.shown = true;
        self.blink_after(BLINK, cx);
    }

    /// Show the caret now and hold it still a moment, as after a key.
    fn blink_hold(&mut self, cx: &mut Context<Self>) {
        if !self.blink.running {
            return;
        }
        self.blink.shown = true;
        self.blink_after(HOLD, cx);
    }

    fn blink_after(&mut self, wait: Duration, cx: &mut Context<Self>) {
        self.blink.epoch += 1;
        let epoch = self.blink.epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            _ = this.update(cx, |this, cx| {
                if this.blink.epoch == epoch {
                    this.blink.shown = !this.blink.shown;
                    this.blink_after(BLINK, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The range an input method names, in bytes; else the word being
    /// composed; else the selection.
    fn target(&self, units: Option<Range<usize>>) -> Range<usize> {
        units
            .map(|units| {
                self.text.utf16_to_offset(units.start)..self.text.utf16_to_offset(units.end)
            })
            .or(self.marked.clone())
            .unwrap_or(self.selection.range.clone())
    }

    fn to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.text.offset_to_utf16(range.start)..self.text.offset_to_utf16(range.end)
    }
}

impl EntityInputHandler for FieldState {
    fn text_for_range(
        &mut self,
        units: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.target(Some(units));
        actual.replace(self.to_utf16(&range));
        let text = self.text.slice(range);
        // A masked box tells the input method no secret: a dot in place of
        // each unit, so its ranges still count the same.
        Some(match self.masked {
            true => "•".repeat(text.encode_utf16().count()),
            false => text,
        })
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.to_utf16(&self.selection.range),
            reversed: self.selection.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        self.history.end_composition();
        // Drawn again, without the composed word's underline.
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        units: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || self.read_only {
            return;
        }
        let range = self.target(units);
        if self.marked.is_some() {
            // The composition ends in what it committed: one step with it.
            self.compose(range, text, None, cx);
            self.marked = None;
            self.history.end_composition();
            cx.emit(BoxEvent::Change);
            cx.notify();
            return;
        }
        self.edit(range, text, Intent::Typing, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        units: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || self.read_only {
            return;
        }
        let range = self.target(units);
        self.compose(range, text, selected, cx);
        if self.marked.is_none() {
            // Given up: nothing composed is kept.
            self.history.end_composition();
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        units: Range<usize>,
        bounds: gpui::Bounds<gpui::Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<gpui::Bounds<gpui::Pixels>> {
        let range = self.target(Some(units));
        self.range_bounds(range, bounds, window)
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<gpui::Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let at = self.index_for_point(point)?;
        Some(self.text.offset_to_utf16(at))
    }
}

impl FieldState {
    /// Hold `text` in place of `range` as an input method's mark, its own
    /// selection inside it in UTF-16 (else the caret at its end).
    fn compose(
        &mut self,
        range: Range<usize>,
        text: &str,
        selected: Option<Range<usize>>,
        cx: &mut Context<Self>,
    ) {
        let text = self.fit(text).into_owned();
        let before = (self.text.clone(), self.selection.clone());
        let start = self.text.clip(range.start);
        self.text.replace(range, &text);
        self.follow_text(&before.0, cx);
        self.marked = (!text.is_empty()).then(|| start..start + text.len());
        let base = self.text.offset_to_utf16(start);
        self.selection = match selected {
            Some(units) => Selection {
                range: self.text.utf16_to_offset(base + units.start)
                    ..self.text.utf16_to_offset(base + units.end),
                reversed: false,
            },
            None => Selection::caret(start + text.len()),
        };
        let after = (self.text.clone(), self.selection.clone());
        self.history.compose(before, after);
        self.reveal = true;
        self.blink_hold(cx);
    }

    /// Where `range` is drawn, for an input method's window; until the box
    /// is laid out, nowhere.
    fn range_bounds(
        &self,
        range: Range<usize>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut Window,
    ) -> Option<gpui::Bounds<gpui::Pixels>> {
        Some(self.laid.as_ref()?.bounds_for(range))
    }

    /// The offset under `point`; until the box is laid out, none.
    fn index_for_point(&self, point: gpui::Point<gpui::Pixels>) -> Option<usize> {
        self.laid.as_ref()?;
        Some(self.offset_at(point))
    }
}

impl Render for FieldState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .key_context(super::INPUT_CONTEXT)
            .track_focus(&self.focus);
        let root = self.on_row_keys(self.on_keys(root, cx), cx);
        let grow = match self.mode {
            Mode::Line => return root.child(FieldElement::new(cx.entity())),
            Mode::Area { grow, .. } => grow,
            // Code scrolls both ways in a box of its own, filling its holder.
            Mode::Code => {
                self.find_again(false, cx);
                let band = self.search_band(cx);
                let code = div()
                    .id("code")
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&self.scroll)
                    .child(super::code::CodeElement::new(cx.entity()));
                // The band stands outside the code's keys: a key its boxes
                // let pass never reaches the code.
                let code = root
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .relative()
                    .child(code)
                    .child(crate::scrollbar(&self.scroll).both_ways());
                return div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .on_action(cx.listener(|this, _: &search::Search, window, cx| {
                        this.open_search(false, window, cx)
                    }))
                    .on_action(cx.listener(|this, _: &search::Replace, window, cx| {
                        this.open_search(true, window, cx)
                    }))
                    .children(band)
                    .child(code);
            }
        };
        let element = FieldElement::new(cx.entity());
        // An area scrolls in a box of its own, at most its rows tall.
        let rows = div()
            .id("rows")
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(element);
        // A growing area is as tall as its rows up to its most; another
        // fills what its holder gives it.
        let (root, rows) = match grow {
            Some((_, most)) => (root, rows.max_h(window.line_height() * most as f32)),
            None => (root.size_full(), rows.h_full()),
        };
        root.w_full()
            .relative()
            .child(rows)
            .child(crate::scrollbar(&self.scroll))
    }
}

#[cfg(test)]
mod tests;
