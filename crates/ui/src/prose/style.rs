//! How Markdown is set: the gap between its blocks, its headings' sizes, and
//! the refinements its code blocks, tables and inline code take.

use gpui::{HighlightStyle, Pixels, Rems, StyleRefinement, Styled as _, rems};

/// The gap between blocks unless a caller sets one: gpui-component 0.8.0's.
const PARAGRAPH_GAP: Rems = rems(0.75);

/// How Markdown is set: its headings' scale, its code, its tables.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkdownStyle {
    pub(crate) paragraph_gap: Rems,
    /// The rem headings are stepped from as a document's, or none for headings
    /// sized by the body they sit in.
    pub(crate) heading_rem: Option<Pixels>,
    pub(crate) code_block: StyleRefinement,
    pub(crate) inline_code: HighlightStyle,
    pub(crate) table: StyleRefinement,
    pub(crate) table_cell: StyleRefinement,
}

impl Default for MarkdownStyle {
    fn default() -> Self {
        Self {
            paragraph_gap: PARAGRAPH_GAP,
            heading_rem: None,
            code_block: StyleRefinement::default(),
            inline_code: HighlightStyle::default(),
            table: StyleRefinement::default(),
            table_cell: StyleRefinement::default(),
        }
    }
}

impl MarkdownStyle {
    /// The renderer's styling but for its code blocks' edge, headings stepped
    /// as a document's are from `rem`, and its wide tables scrolling: a block
    /// is a well, and a well is a fill with no edge.
    pub fn document(rem: Pixels) -> Self {
        Self {
            heading_rem: Some(rem),
            ..Self::unedged().wide_tables_scroll()
        }
    }

    /// The renderer's own styling but for its code blocks' edge.
    pub fn unedged() -> Self {
        Self {
            code_block: StyleRefinement::default().border_0(),
            ..Self::default()
        }
    }

    /// A table wider than its box scrolls sideways in its own track, each
    /// column readable down to a floor, where it would otherwise cut its last
    /// columns off out of reach. Only the sideways axis is taken, so the
    /// wheel still scrolls what holds the table.
    pub fn wide_tables_scroll(mut self) -> Self {
        self.table.overflow.x = Some(gpui::Overflow::Scroll);
        // The sides a cell is drawn with anyway, written out so its column is
        // measured with them in rems too: unset, they are measured in fixed
        // pixels, and under zoom the widest words of a column break.
        self.table_cell = self.table_cell.px_3();
        self
    }

    /// Its code blocks in `style`.
    pub fn code_block(mut self, style: StyleRefinement) -> Self {
        self.code_block = style;
        self
    }

    /// Its inline code marked by `style`.
    pub fn inline_code(mut self, style: HighlightStyle) -> Self {
        self.inline_code = style;
        self
    }

    /// `gap` between its paragraphs.
    pub fn paragraph_gap(mut self, gap: Rems) -> Self {
        self.paragraph_gap = gap;
        self
    }

    /// Its tables in `style`.
    pub fn table(mut self, style: StyleRefinement) -> Self {
        self.table = style;
        self
    }

    /// Its tables' words in `ink`, whatever the prose round them takes.
    pub fn table_ink(mut self, ink: gpui::Hsla) -> Self {
        self.table = self.table.text_color(ink);
        self
    }

    /// Its tables' cells in `style`.
    pub fn table_cell(mut self, style: StyleRefinement) -> Self {
        self.table_cell = style;
        self
    }

    /// Its code blocks at their whole height, for a box that scrolls itself.
    pub fn uncapped(mut self) -> Self {
        self.code_block.max_size.height = None;
        self.code_block.overflow = Default::default();
        self
    }

    /// A heading of `level` pinned to a size, or none when it is sized by
    /// the body it sits in.
    pub(crate) fn heading_size(&self, level: u8) -> Option<Pixels> {
        self.heading_rem
            .map(|rem| rem * crate::tokens::doc_heading(level).0)
    }
}
