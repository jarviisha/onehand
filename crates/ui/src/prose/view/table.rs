//! A table in Markdown: its columns measured by their words, sharing the
//! width as gpui-component 0.8.0 shared it, cut down to a floor and then clipped, or
//! scrolled sideways when its style asks; its head filled, the caller's row
//! under it.

use super::{At, Block, Frame};
use crate::prose::{
    doc::{Align, Inline},
    inline::{CODE_SCALE, marks, runs},
};
use gpui::{
    AnyElement, App, DefiniteLength, Div, InteractiveElement as _, IntoElement, Overflow,
    ParentElement as _, Pixels, Refineable as _, RenderOnce, ScrollHandle,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, TextStyle, WhiteSpace, Window,
    div, px, rems,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{Hash as _, Hasher as _},
    rc::Rc,
    sync::Arc,
};

/// What stands under each table.
pub(crate) type TableActions =
    Arc<dyn Fn(&crate::prose::Table, &mut Window, &mut App) -> AnyElement>;

/// A table's words are set a step under the body's.
const TABLE_SCALE: f32 = 14. / 15.;
/// A cell's sides, as measured, unless its style pads them otherwise.
const CELL_PAD: Pixels = px(24.);
/// A cell's room above and below its words.
const CELL_PAD_Y: Pixels = px(7.);
/// No column is measured narrower.
const CELL_LEAST: Pixels = px(48.);
/// The line between two columns.
const COLUMN_LINE: Pixels = px(1.);
/// The frame's edge, left and right.
const FRAME_EDGES: Pixels = px(2.);
/// A column that does not scroll shrinks no further than this.
const CLIPPED_FLOOR: f32 = 4.;
/// A scrolling column shrinks to the width that wraps it on this many lines,
/// held between the two widths after.
const FLOOR_LINES: f32 = 2.;
const FLOOR_LEAST: Pixels = px(160.);
const FLOOR_MOST: Pixels = px(480.);
/// A cell's share of the row grows this much faster than the room beside
/// it, so cells reach their words' width before any room is handed out.
const CELL_GROW: f32 = 1e6;
/// The most tables whose columns are kept measured.
const KEPT_TABLES: usize = 64;

thread_local! {
    static MEASURED: RefCell<HashMap<u64, Rc<Vec<Pixels>>>> = RefCell::new(HashMap::new());
}

/// One column's widths for layout, the line after it apart.
struct Column {
    /// Its words on their widest line.
    most: Pixels,
    /// It shrinks no further.
    least: Pixels,
    line: Pixels,
}

/// The caller's row under one table, asked for as it is drawn.
#[derive(IntoElement)]
struct Under(TableActions, crate::prose::Table);

impl RenderOnce for Under {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        (self.0)(&self.1, window, cx)
    }
}

/// A table in a box that scrolls sideways, its bar over the box's foot while
/// the pointer is on it or the table has just scrolled.
#[derive(IntoElement)]
struct Sideways {
    key: usize,
    frame: StyleRefinement,
    /// The narrowest its columns go, its edges counted in.
    least: Pixels,
    rows: Vec<AnyElement>,
}

impl RenderOnce for Sideways {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = window
            .use_keyed_state(("table-scroll", self.key), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        // ponytail: the box's own sideways scroll, no mask: a trackpad
        // swipe's vertical half may also scroll what holds it.
        let mut viewport = div()
            .id(("table", self.key))
            .w_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&scroll);
        viewport.style().refine(&self.frame);
        div()
            .relative()
            .w_full()
            .child(
                viewport
                    .overflow_x_scroll()
                    .child(div().min_w_full().w(self.least).children(self.rows)),
            )
            .child(crate::scrollbar_horizontal(&scroll).id(("table-bar", self.key)))
    }
}

/// The table written back as Markdown: each cell as written, its alignment
/// in the line under the head.
fn written(aligns: &[Align], cells: &[Vec<String>]) -> String {
    let mut lines = Vec::with_capacity(cells.len() + 1);
    for (ix, row) in cells.iter().enumerate() {
        lines.push(format!("| {} |", row.join(" | ")));
        if ix == 0 {
            let marks: Vec<&str> = aligns
                .iter()
                .map(|align| match align {
                    Align::None | Align::Left => ":--",
                    Align::Center => ":-:",
                    Align::Right => "--:",
                })
                .collect();
            lines.push(format!("| {} |", marks.join(" | ")));
        }
    }
    lines.join("\n")
}

/// A cell's sides as its style pads them, else as measured.
fn cell_sides(style: &StyleRefinement, rem: Pixels) -> Pixels {
    let side = |length: Option<DefiniteLength>| match length {
        Some(DefiniteLength::Absolute(length)) => length.to_pixels(rem),
        _ => CELL_PAD / 2.,
    };
    side(style.padding.left) + side(style.padding.right)
}

impl Frame {
    /// Each column's words on their widest line, with the cell's sides and
    /// the line after it; read once per table text and setting.
    fn measure(&self, block: &Block, rows: &[Vec<Inline>], text: &TextStyle) -> Rc<Vec<Pixels>> {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.doc.source[block.span.clone()].hash(&mut hasher);
        text.font_size
            .to_pixels(self.rem)
            .as_f32()
            .to_bits()
            .hash(&mut hasher);
        text.font_family.hash(&mut hasher);
        text.font_weight.0.to_bits().hash(&mut hasher);
        self.inks.mono.hash(&mut hasher);
        self.rem.as_f32().to_bits().hash(&mut hasher);
        let key = hasher.finish();
        if let Some(found) = MEASURED.with(|kept| kept.borrow().get(&key).cloned()) {
            return found;
        }
        let count = rows.first().map_or(0, Vec::len);
        let size = text.font_size.to_pixels(self.rem);
        let mut widths = vec![CELL_LEAST; count];
        for row in rows {
            for (ix, cell) in row.iter().enumerate() {
                let (highlights, _) = marks(cell, &self.doc.links, &self.inks);
                let mut widest = px(0.);
                let mut at = 0;
                for line in cell.text.split('\n') {
                    let start = at + (line.len() - line.trim_start().len());
                    at += line.len() + 1;
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    let end = start + line.len();
                    let mut width = px(0.);
                    let mut from = start;
                    // Pieces of one size: code a step smaller and padded.
                    let mut cuts: Vec<(usize, usize, bool)> = Vec::new();
                    for (range, highlight) in &highlights {
                        let (a, b) = (range.start.max(start), range.end.min(end));
                        if a >= b || highlight.scale.is_none() {
                            continue;
                        }
                        if from < a {
                            cuts.push((from, a, false));
                        }
                        cuts.push((a, b, true));
                        from = b;
                    }
                    if from < end {
                        cuts.push((from, end, false));
                    }
                    for (a, b, code) in cuts {
                        let local: Vec<_> = highlights
                            .iter()
                            .filter(|(r, _)| r.start < b && r.end > a)
                            .map(|(r, h)| (r.start.max(a) - a..r.end.min(b) - a, h.clone()))
                            .collect();
                        let piece = &cell.text[a..b];
                        let scale = if code { CODE_SCALE } else { 1. };
                        width += self
                            .measurer
                            .layout_line(
                                piece,
                                size * scale,
                                &runs(piece.len(), text, &local),
                                None,
                            )
                            .width;
                        if code {
                            width += crate::prose::flow::CODE_PAD * 2.;
                        }
                    }
                    widest = widest.max(width);
                }
                let line = if ix + 1 < count { COLUMN_LINE } else { px(0.) };
                widths[ix] = widths[ix].max(widest + CELL_PAD + line);
            }
        }
        let widths = Rc::new(widths);
        MEASURED.with(|kept| {
            let mut kept = kept.borrow_mut();
            // ponytail: dropped whole when full; keep the most recent if a
            // long answer stalls each time it empties.
            if kept.len() >= KEPT_TABLES {
                kept.clear();
            }
            kept.insert(key, widths.clone());
        });
        widths
    }

    /// The table of `rows`, `aligns` by column, its cells as `written`.
    pub(super) fn table(
        &self,
        block: &Block,
        aligns: &[Align],
        rows: &[Vec<Inline>],
        cells: &[Vec<String>],
        at: At,
    ) -> AnyElement {
        let size = self.body * TABLE_SCALE;
        let mut text = self.text.clone();
        text.font_size = size.into();
        text.refine(&self.style.table.text);
        text.refine(&self.style.table_cell.text);
        let measured = self.measure(block, rows, &text);
        let scroll = self.style.table.overflow.x == Some(Overflow::Scroll);
        let nowrap = self.style.table_cell.text.white_space == Some(WhiteSpace::Nowrap);
        let sides = cell_sides(&self.style.table_cell, self.rem) - CELL_PAD;
        let ceil = |width: Pixels| (width * self.scale_factor).ceil() / self.scale_factor;
        let count = measured.len();
        let columns: Vec<Column> = measured
            .iter()
            .enumerate()
            .map(|(ix, &width)| {
                let width = width + sides;
                let floor = if scroll && nowrap {
                    width
                } else if scroll {
                    (width / FLOOR_LINES)
                        .clamp(FLOOR_LEAST, FLOOR_MOST)
                        .min(width)
                } else {
                    width.min(rems(CLIPPED_FLOOR).to_pixels(self.rem))
                };
                let line = if ix + 1 < count { COLUMN_LINE } else { px(0.) };
                let most = ceil(width - line);
                Column {
                    least: ceil(floor - line).min(most),
                    most,
                    line,
                }
            })
            .collect();
        let rows = self.rows(aligns, rows, &columns);
        // The frame: the palette's corner unless the style rounds it.
        let mut frame = StyleRefinement::default()
            .text_size(size)
            .bg(self.table_fill)
            .border_1()
            .border_color(self.border)
            .rounded(self.corner);
        frame.refine(&self.style.table);
        let body = if scroll {
            let least: Pixels =
                columns.iter().map(|c| c.least + c.line).sum::<Pixels>() + FRAME_EDGES;
            Sideways {
                key: block.span.start,
                frame,
                least,
                rows,
            }
            .into_any_element()
        } else {
            let mut clipped = div().w_full();
            clipped.style().refine(&frame);
            clipped.overflow_hidden().children(rows).into_any_element()
        };
        let mut drawn = div().pb(self.gap(at.last)).w_full().child(body);
        if let Some(actions) = &self.table_actions {
            drawn = drawn.child(
                div()
                    .id(("table-actions", block.span.start))
                    .mt_1()
                    .child(Under(
                        actions.clone(),
                        crate::prose::Table {
                            markdown: written(aligns, cells).into(),
                            rows: cells.len().saturating_sub(1),
                        },
                    )),
            );
        }
        drawn.into_any_element()
    }

    /// The rows on one grid: each column a cell growing to its words' width
    /// and room beside it, placed by the column's alignment, taking what the
    /// cells leave.
    fn rows(&self, aligns: &[Align], rows: &[Vec<Inline>], columns: &[Column]) -> Vec<AnyElement> {
        let total = f32::from(columns.iter().map(|c| c.most).sum::<Pixels>()).max(1.);
        let slack_style = StyleRefinement {
            background: self.style.table_cell.background.clone(),
            border_color: self.style.table_cell.border_color,
            ..Default::default()
        };
        let slack = |grow: f32| -> Div {
            let mut slack = div()
                .flex_basis(px(0.))
                .flex_grow(grow)
                .flex_shrink(0.)
                .border_color(self.border);
            slack.style().refine(&slack_style);
            slack
        };
        // A row's fill stays inside the frame's rounded corners, past its
        // edge.
        let corners = &self.table_corners();
        let inset = |radius: Option<gpui::AbsoluteLength>| {
            radius.map(|radius| (radius.to_pixels(self.rem) - COLUMN_LINE).max(px(0.)))
        };
        let count = rows.len();
        rows.iter()
            .enumerate()
            .map(|(row_ix, row)| {
                let mut cells = Vec::with_capacity(columns.len() * 2);
                for (ix, column) in columns.iter().enumerate() {
                    let last_column = ix + 1 == columns.len();
                    let align = aligns.get(ix).copied().unwrap_or_default();
                    let grow = f32::from(column.most) / total;
                    let (lead, trail) = match align {
                        Align::None | Align::Left => (0., grow),
                        Align::Center => (grow / 2., grow / 2.),
                        Align::Right => (grow, 0.),
                    };
                    if lead > 0. {
                        cells.push(slack(lead).into_any_element());
                    }
                    let mut cell = div()
                        .flex_basis(px(0.))
                        .flex_grow(CELL_GROW)
                        .min_w(column.least)
                        .max_w(column.most)
                        .overflow_hidden();
                    cell = match align {
                        Align::Center => cell.text_center(),
                        Align::Right => cell.text_right(),
                        Align::None | Align::Left => cell,
                    };
                    let mut cell = cell.px_3().py(CELL_PAD_Y);
                    cell.style().refine(&self.style.table_cell);
                    cells.push(
                        cell.children(row.get(ix).map(|words| {
                            // Cells copy a space apart, a row to a line, a
                            // blank line after the table.
                            let after = match (last_column, row_ix + 1 == count) {
                                (false, _) => " ",
                                (true, false) => "\n",
                                (true, true) => "\n\n",
                            };
                            self.words_with(words, after)
                        }))
                        .into_any_element(),
                    );
                    if trail > 0. || !last_column {
                        let mut after = slack(trail);
                        if !last_column {
                            after = after.border_r_1();
                        }
                        cells.push(after.into_any_element());
                    }
                }
                let mut drawn = div().w_full();
                if row_ix + 1 < count {
                    drawn = drawn.border_b_1();
                }
                drawn = drawn.border_color(self.border).flex().flex_row();
                if row_ix == 0 {
                    // The head as gpui-component 0.8.0's theme set it: its own fill
                    // and the muted ink.
                    drawn = drawn.bg(self.table_head).text_color(self.muted);
                    if let Some(radius) = inset(corners.top_left) {
                        drawn = drawn.rounded_tl(radius);
                    }
                    if let Some(radius) = inset(corners.top_right) {
                        drawn = drawn.rounded_tr(radius);
                    }
                }
                if row_ix + 1 == count {
                    if let Some(radius) = inset(corners.bottom_left) {
                        drawn = drawn.rounded_bl(radius);
                    }
                    if let Some(radius) = inset(corners.bottom_right) {
                        drawn = drawn.rounded_br(radius);
                    }
                }
                drawn.children(cells).into_any_element()
            })
            .collect()
    }

    /// The frame's corners: the palette's, unless the style rounds them.
    fn table_corners(&self) -> gpui::CornersRefinement<gpui::AbsoluteLength> {
        let mut style = StyleRefinement::default().rounded(self.corner);
        style.refine(&self.style.table);
        style.corner_radii
    }
}
