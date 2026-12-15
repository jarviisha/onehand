//! Rendered Markdown, in onehand's own types: the parsed text a view keeps,
//! the style it is set in, and the view drawing it.

use gpui::{
    AnyElement, App, AppContext as _, ElementId, Empty, Entity, HighlightStyle, IntoElement,
    Pixels, Rems, RenderOnce, SharedString, StyleRefinement, Styled, Window,
};
use gpui_component::text::{TextView, TextViewState, TextViewStyle};

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "drawn from once the view is ours")
)]
mod doc;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "drawn from once the view is ours")
)]
mod state;

/// Markdown parsed once and kept, for a view that draws the same text on
/// every frame.
#[derive(Clone)]
pub struct MarkdownState(Entity<TextViewState>);

impl MarkdownState {
    /// `text`, parsed.
    pub fn new(text: &str, cx: &mut App) -> Self {
        Self(cx.new(|cx| TextViewState::markdown(text, cx)))
    }

    /// `text` added at its end, as a streamed answer grows.
    pub fn push_str(&self, text: &str, cx: &mut App) {
        self.0.update(cx, |state, cx| state.push_str(text, cx));
    }

    /// `text` in place of what it held, parsed.
    pub fn set_text(&self, text: &str, cx: &mut App) {
        self.0.update(cx, |state, cx| state.set_text(text, cx));
    }
}

// A fenced block cannot carry a header row (path, language, copy) or fold on
// its own: the renderer offers one style for every block and one closure for a
// box it pins top-right, so the language goes in that box. Owning the block
// through `markdown_block_parser` and `markdown_block_renderer` would work but
// lose selection, since the element carrying it is private to the library. Nor
// can the comment colour be retinted: the highlight theme's colour is private,
// reachable only by deserializing a colour literal back in.

/// How Markdown is set: its headings' scale, its code, its tables.
#[derive(Clone)]
pub struct MarkdownStyle(TextViewStyle);

impl MarkdownStyle {
    /// The renderer's styling but for its code blocks' edge, headings stepped
    /// as a document's are from `rem`: a block is a well, and a well is a
    /// fill with no edge.
    pub fn document(rem: Pixels) -> Self {
        let mut style = TextViewStyle::default()
            .code_block(StyleRefinement::default().border_0())
            .heading_font_size(|level, rem| rem * crate::tokens::doc_heading(level).0);
        style.heading_base_font_size = rem;
        Self(style)
    }

    /// The renderer's own styling but for its code blocks' edge.
    pub fn unedged() -> Self {
        Self(TextViewStyle::default().code_block(StyleRefinement::default().border_0()))
    }

    /// Its code blocks in `style`.
    pub fn code_block(self, style: StyleRefinement) -> Self {
        Self(self.0.code_block(style))
    }

    /// Its inline code marked by `style`.
    pub fn inline_code(self, style: HighlightStyle) -> Self {
        Self(self.0.inline_code(style))
    }

    /// `gap` between its paragraphs.
    pub fn paragraph_gap(self, gap: Rems) -> Self {
        Self(self.0.paragraph_gap(gap))
    }

    /// Its tables in `style`.
    pub fn table(self, style: StyleRefinement) -> Self {
        Self(self.0.table(style))
    }

    /// Its tables' cells in `style`.
    pub fn table_cell(self, style: StyleRefinement) -> Self {
        Self(self.0.table_cell(style))
    }

    /// Its code blocks at their whole height, for a box that scrolls itself.
    pub fn uncapped(mut self) -> Self {
        self.0.code_block.max_size.height = None;
        self.0.code_block.overflow = Default::default();
        self
    }
}

/// A fenced block as Markdown holds it.
pub struct CodeBlock {
    /// Its code.
    pub code: SharedString,
    /// The language it names, if any.
    pub lang: Option<SharedString>,
}

/// A table as Markdown holds it.
#[derive(Clone)]
pub struct Table {
    /// The table written back as Markdown.
    pub markdown: SharedString,
    /// How many rows under its head.
    pub rows: usize,
}

/// Markdown drawn: what [`markdown_view`] and [`markdown`] make. Its code
/// blocks name no language unless the caller puts its own controls in their
/// corner: the renderer's word sat on the block's first line once a view set
/// its own padding.
#[derive(IntoElement)]
pub struct Markdown(TextView);

/// `state` drawn.
pub fn markdown_view(state: &MarkdownState) -> Markdown {
    Markdown(TextView::new(&state.0).code_block_actions(|_, _, _| Empty))
}

/// `text` parsed and drawn, keyed `id`.
pub fn markdown(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Markdown {
    Markdown(TextView::markdown(id, text).code_block_actions(|_, _, _| Empty))
}

impl Markdown {
    /// Set in `style`.
    pub fn style(self, style: MarkdownStyle) -> Self {
        Self(self.0.style(style.0))
    }

    /// Its words selectable.
    pub fn selectable(self, on: bool) -> Self {
        Self(self.0.selectable(on))
    }

    /// Scrolling inside its own box.
    pub fn scrollable(self, on: bool) -> Self {
        Self(self.0.scrollable(on))
    }

    /// What a press on a link in it runs, with the link's target.
    pub fn on_link_click(
        self,
        pressed: impl Fn(&SharedString, &gpui::ClickEvent, &mut Window, &mut App)
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self(self.0.on_link_click(pressed))
    }

    /// What stands in each code block's corner.
    pub fn code_block_actions<E: IntoElement>(
        self,
        actions: impl Fn(&CodeBlock, &mut Window, &mut App) -> E + Send + Sync + 'static,
    ) -> Self {
        Self(self.0.code_block_actions(move |block, window, cx| {
            let block = CodeBlock {
                code: block.code(),
                lang: block.lang(),
            };
            actions(&block, window, cx)
        }))
    }

    /// What stands under each table.
    pub fn table_actions<E: IntoElement>(
        self,
        actions: impl Fn(&Table, &mut Window, &mut App) -> E + Send + Sync + 'static,
    ) -> Self {
        Self(self.0.table_actions(move |table, window, cx| {
            let table = Table {
                markdown: table.markdown.clone().into(),
                rows: table.rows.len(),
            };
            actions(&table, window, cx)
        }))
    }
}

impl Styled for Markdown {
    fn style(&mut self) -> &mut StyleRefinement {
        Styled::style(&mut self.0)
    }
}

impl RenderOnce for Markdown {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

impl From<Markdown> for AnyElement {
    fn from(view: Markdown) -> Self {
        view.into_any_element()
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod timing;
