//! How Markdown is set: the gap between its blocks, its headings' sizes, and
//! the refinements its code blocks, tables and inline code take.

use gpui::{HighlightStyle, Pixels, Rems, StyleRefinement, Styled as _, rems};

/// The gap between blocks unless a caller sets one: the library's.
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
    /// as a document's are from `rem`: a block is a well, and a well is a
    /// fill with no edge.
    pub fn document(rem: Pixels) -> Self {
        Self {
            heading_rem: Some(rem),
            ..Self::unedged()
        }
    }

    /// The renderer's own styling but for its code blocks' edge.
    pub fn unedged() -> Self {
        Self {
            code_block: StyleRefinement::default().border_0(),
            ..Self::default()
        }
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "drawn from once the view is ours")
    )]
    pub(crate) fn heading_size(&self, level: u8) -> Option<Pixels> {
        self.heading_rem
            .map(|rem| rem * crate::tokens::doc_heading(level).0)
    }

    /// The same style for the library's view, while it still draws.
    pub(crate) fn library(&self) -> gpui_component::text::TextViewStyle {
        let mut style = gpui_component::text::TextViewStyle::default()
            .paragraph_gap(self.paragraph_gap)
            .code_block(self.code_block.clone())
            .inline_code(self.inline_code)
            .table(self.table.clone())
            .table_cell(self.table_cell.clone());
        if let Some(rem) = self.heading_rem {
            style = style.heading_font_size(|level, rem| rem * crate::tokens::doc_heading(level).0);
            style.heading_base_font_size = rem;
        }
        style
    }
}
