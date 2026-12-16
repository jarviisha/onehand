//! Rendered Markdown, in onehand's own types: the parsed text a view keeps,
//! the style it is set in, and the view drawing it.

use gpui::{
    AnyElement, App, AppContext as _, ElementId, Empty, Entity, IntoElement, RenderOnce,
    SharedString, StyleRefinement, Styled, Window,
};
use gpui_component::text::{TextView, TextViewState};

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "drawn from once the view is ours")
)]
mod doc;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "drawn from once the view is ours")
)]
mod flow;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "drawn from once the view is ours")
)]
mod inline;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "drawn from once the view is ours")
)]
mod state;
mod style;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "drawn from once the view is ours")
)]
mod view;

pub use style::MarkdownStyle;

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

/// `text` drawn by onehand's own view rather than the library's, `actions`
/// under each table, for the storybook to set beside [`markdown`] until that
/// view draws every Markdown.
#[doc(hidden)]
pub fn markdown_ours(
    text: &str,
    style: MarkdownStyle,
    actions: impl Fn(&Table, &mut Window, &mut App) -> AnyElement + 'static,
) -> AnyElement {
    let (doc, error) = match doc::Doc::parse(text) {
        Ok(doc) => (doc, None),
        Err(error) => (doc::Doc::default(), Some(error)),
    };
    view::View::new(std::sync::Arc::new(doc), error)
        .style(style)
        .table_actions(std::sync::Arc::new(actions))
        .into_any_element()
}

impl Markdown {
    /// Set in `style`.
    pub fn style(self, style: MarkdownStyle) -> Self {
        Self(self.0.style(style.library()))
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
