//! Rendered Markdown, in onehand's own types: the parsed text a view keeps,
//! the style it is set in, and the view drawing it.

use gpui::{
    AnyElement, App, AppContext as _, ElementId, Entity, IntoElement, RenderOnce, SharedString,
    StyleRefinement, Styled, Window,
};
use std::sync::Arc;

mod doc;
mod flow;
mod inline;
mod state;
mod style;
mod view;

pub use style::MarkdownStyle;

/// Markdown parsed once and kept, for a view that draws the same text on
/// every frame.
#[derive(Clone)]
pub struct MarkdownState(Entity<state::Prose>);

impl MarkdownState {
    /// `text`, parsed.
    pub fn new(text: &str, cx: &mut App) -> Self {
        Self(cx.new(|cx| state::Prose::new(text, cx)))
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

/// Markdown drawn: what [`markdown_view`] and [`markdown`] make.
#[derive(IntoElement)]
pub struct Markdown {
    source: Source,
    style: MarkdownStyle,
    outer: StyleRefinement,
    selectable: bool,
    scrollable: bool,
    on_link: Option<inline::OnLink>,
    code_actions: Option<view::CodeActions>,
    table_actions: Option<view::TableActions>,
}

/// Where a view's parsed text comes from.
enum Source {
    Kept(Entity<state::Prose>),
    /// Text parsed into state the view keeps under `id` across frames.
    Keyed(ElementId, SharedString),
}

impl Markdown {
    fn of(source: Source) -> Self {
        Self {
            source,
            style: MarkdownStyle::default(),
            outer: StyleRefinement::default(),
            selectable: true,
            scrollable: false,
            on_link: None,
            code_actions: None,
            table_actions: None,
        }
    }
}

/// `state` drawn.
pub fn markdown_view(state: &MarkdownState) -> Markdown {
    Markdown::of(Source::Kept(state.0.clone()))
}

/// `text` parsed and drawn, keyed `id`.
pub fn markdown(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Markdown {
    Markdown::of(Source::Keyed(id.into(), text.into()))
}

impl Markdown {
    /// Set in `style`.
    pub fn style(mut self, style: MarkdownStyle) -> Self {
        self.style = style;
        self
    }

    /// Its words selectable.
    pub fn selectable(mut self, on: bool) -> Self {
        self.selectable = on;
        self
    }

    /// Scrolling inside its own box.
    pub fn scrollable(mut self, on: bool) -> Self {
        self.scrollable = on;
        self
    }

    /// What a press on a link in it runs, with the link's target.
    pub fn on_link_click(
        mut self,
        pressed: impl Fn(&SharedString, &gpui::ClickEvent, &mut Window, &mut App)
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.on_link = Some(Arc::new(pressed));
        self
    }

    /// What stands in each code block's corner.
    pub fn code_block_actions<E: IntoElement>(
        mut self,
        actions: impl Fn(&CodeBlock, &mut Window, &mut App) -> E + Send + Sync + 'static,
    ) -> Self {
        self.code_actions = Some(Arc::new(move |block, window, cx| {
            actions(block, window, cx).into_any_element()
        }));
        self
    }

    /// What stands under each table.
    pub fn table_actions<E: IntoElement>(
        mut self,
        actions: impl Fn(&Table, &mut Window, &mut App) -> E + Send + Sync + 'static,
    ) -> Self {
        self.table_actions = Some(Arc::new(move |table, window, cx| {
            actions(table, window, cx).into_any_element()
        }));
        self
    }
}

impl Styled for Markdown {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.outer
    }
}

impl RenderOnce for Markdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let prose = match self.source {
            Source::Kept(prose) => prose,
            Source::Keyed(id, text) => {
                let prose = window.use_keyed_state(id, cx, |_, cx| state::Prose::new(&text, cx));
                // Equal text is left as it is.
                prose.update(cx, |prose, cx| prose.set_text(&text, cx));
                prose
            }
        };
        let read = prose.read(cx);
        let mut drawn = view::View::new(read.doc.clone(), read.error.clone())
            .keyed(&prose)
            .style(self.style)
            .selectable(self.selectable);
        if self.scrollable {
            drawn = drawn.scrollable(read.scroll.clone());
        }
        if self.selectable {
            drawn = drawn.participant(&prose, cx);
        }
        if let Some(on_link) = self.on_link {
            drawn = drawn.on_link(on_link);
        }
        if let Some(actions) = self.code_actions {
            drawn = drawn.code_actions(actions);
        }
        if let Some(actions) = self.table_actions {
            drawn = drawn.table_actions(actions);
        }
        *Styled::style(&mut drawn) = self.outer;
        drawn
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
