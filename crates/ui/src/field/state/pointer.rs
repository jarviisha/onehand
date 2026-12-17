//! What reads the box as it was last drawn: a press, a double and a triple
//! click, a drag, and the keys that move by a row or a page.

use super::{FieldState, Mode, Selection};
use gpui::{Context, MouseButton, MouseDownEvent, Pixels, Point, Window, point};

gpui::actions!(field, [Up, Down, SelectUp, SelectDown, PageUp, PageDown]);

impl FieldState {
    /// The offset under `at`, as last drawn; the start before any drawing.
    pub(super) fn offset_at(&self, at: Point<Pixels>) -> usize {
        let at = self.laid.as_ref().map_or(0, |laid| laid.index_for(at));
        self.landed(at)
    }

    /// An offset read off the last drawing, onto the text as it is now: the
    /// text may have changed since, and an offset may fall inside a
    /// character. An area draws a `\r` as a blank, which a point past it
    /// lands after.
    fn landed(&self, at: usize) -> usize {
        self.text.outside_crlf(self.text.clip(at))
    }

    pub(crate) fn press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        // A right press is the menu's: the caret goes under it, unless it
        // lands in the selection the menu then acts on.
        if event.button == MouseButton::Right {
            let at = self.offset_at(event.position);
            let range = &self.selection.range;
            if range.is_empty() || !(range.start..=range.end).contains(&at) {
                self.move_to(at, cx);
            }
            window.focus(&self.focus, cx);
            return;
        }
        if event.button != MouseButton::Left {
            return;
        }
        crate::selection::hold_off(window, cx);
        self.boundary();
        window.focus(&self.focus, cx);
        let at = self.offset_at(event.position);
        self.selecting = true;
        self.drag_word = None;
        match event.click_count {
            1 if event.modifiers.shift => self.select_to(at, cx),
            1 => self.move_to(at, cx),
            2 => {
                let word = match self.masked {
                    true => Some(0..self.text.len()),
                    false => self.text.word_at(at),
                };
                if let Some(word) = word {
                    self.move_selection(Selection::spanning(word.start, word.end), cx);
                    self.drag_word = Some(word);
                }
            }
            _ => {
                let line = match self.mode {
                    Mode::Line => 0..self.text.len(),
                    Mode::Area { .. } | Mode::Code => self.text.line_range(at),
                };
                self.move_selection(Selection::spanning(line.start, line.end), cx);
            }
        }
    }

    /// The pointer held and moved: the head follows it, a double-clicked word
    /// kept whole.
    pub(crate) fn drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.selecting {
            return;
        }
        let at = self.offset_at(at);
        let selection = match &self.drag_word {
            Some(word) if at < word.start => Selection::spanning(word.end, at),
            Some(word) => Selection::spanning(word.start, at.max(word.end)),
            None => Selection::spanning(self.selection.anchor(), at),
        };
        if selection != self.selection {
            self.move_selection(selection, cx);
        }
    }

    pub(crate) fn release(&mut self) {
        self.selecting = false;
        self.drag_word = None;
    }

    /// The offset `rows` rows down (up when negative) from the head, at the
    /// column the vertical moves keep; none past the first or last row.
    fn row_from_head(&mut self, rows: i32) -> Option<usize> {
        let laid = self.laid.as_ref()?;
        let head = laid.point_for(self.selection.head());
        let x = *self.column.get_or_insert(head.x);
        let line_height = laid.line_height();
        let target = point(x, head.y + line_height * (rows as f32 + 0.5));
        let at = self.landed(laid.index_for(target));
        let landed = laid.point_for(at);
        (landed.y != head.y).then_some(at)
    }

    /// The caret `rows` rows on, the column kept for the next.
    fn move_rows(&mut self, rows: i32, select: bool, cx: &mut Context<Self>) {
        if !select && !self.selection.range.is_empty() {
            let edge = match rows < 0 {
                true => self.selection.range.start,
                false => self.selection.range.end,
            };
            self.selection = Selection::caret(edge);
        }
        let column = self.column;
        let target = match self.row_from_head(rows) {
            Some(at) => Some(at),
            // Past the first or last row: a selection runs to the end.
            None if select => Some(if rows < 0 { 0 } else { self.text.len() }),
            None => None,
        };
        let column = self.column.or(column);
        if let Some(at) = target {
            match select {
                true => self.select_to(at, cx),
                false => self.move_to(at, cx),
            }
        }
        self.column = column;
    }

    /// The rows an area shows, for a page's step.
    fn page_rows(&self) -> i32 {
        let shown = self.scroll.bounds().size.height;
        let line = self
            .laid
            .as_ref()
            .map_or(Pixels::MAX, |laid| laid.line_height());
        (shown / line).floor().max(1.) as i32
    }

    /// `root` hearing the keys that move by row, in an area.
    pub(super) fn on_row_keys(&self, root: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        use gpui::InteractiveElement as _;
        if self.mode == Mode::Line {
            return root;
        }
        root.on_action(cx.listener(|this, _: &Up, _, cx| this.move_rows(-1, false, cx)))
            .on_action(cx.listener(|this, _: &Down, _, cx| this.move_rows(1, false, cx)))
            .on_action(cx.listener(|this, _: &SelectUp, _, cx| this.move_rows(-1, true, cx)))
            .on_action(cx.listener(|this, _: &SelectDown, _, cx| this.move_rows(1, true, cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| {
                let rows = this.page_rows();
                this.move_rows(-rows, false, cx)
            }))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| {
                let rows = this.page_rows();
                this.move_rows(rows, false, cx)
            }))
    }
}

/// The keys that move by row, in context `at`.
pub(super) fn bind_keys(at: Option<&str>, cx: &mut gpui::App) {
    use gpui::KeyBinding;
    cx.bind_keys([
        KeyBinding::new("up", Up, at),
        KeyBinding::new("down", Down, at),
        KeyBinding::new("shift-up", SelectUp, at),
        KeyBinding::new("shift-down", SelectDown, at),
        KeyBinding::new("pageup", PageUp, at),
        KeyBinding::new("pagedown", PageDown, at),
    ]);
}
