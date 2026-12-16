//! A Markdown document drawn: its blocks top to bottom, each block's gap
//! below it, a heading's room above it set by what stands before it.

use super::{
    doc::{Block, Doc, Inline, Kind},
    flow::Flow,
    inline::{Inks, OnLink, Words, marks},
    style::MarkdownStyle,
};
use crate::Paint as _;
use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, Pixels, Refineable as _, Rems,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, px, relative, rems,
};
use std::sync::Arc;

/// What a parse failure says above the reason.
const PARSE_FAILED: &str = "Failed to parse content";

/// A heading's size as a share of the body, its line height, and the room
/// above it as a share of its own size, by level.
fn heading_metrics(level: u8) -> (f32, f32, f32) {
    match level {
        1 => (1.8, 1.25, 1.1),
        2 => (4. / 3., 1.35, 1.6),
        3 => (17. / 15., 1.35, 1.4),
        4 => (1., 1.35, 1.4),
        5 => (14. / 15., 1.35, 1.4),
        _ => (13. / 15., 1.35, 1.4),
    }
}

/// The room under a heading, as a share of its size.
const HEADING_BELOW: f32 = 0.35;
/// The room above a heading right under another, as a share of its size.
const HEADING_AFTER_HEADING: f32 = 0.25;
/// The room around a rule, as a share of the body.
const RULE_SPACE: f32 = 1.6;
/// From this level down a heading takes the muted ink.
const MUTED_HEADING: u8 = 6;

/// What stands before a block, as far as a heading's room above cares.
#[derive(Clone, Copy, PartialEq)]
enum Before {
    Nothing,
    Heading,
    Rule,
    Other,
}

/// What stands before block `ix`: blocks that draw nothing are passed over.
fn before(blocks: &[Block], ix: usize) -> Before {
    let drawn = blocks[..ix]
        .iter()
        .rev()
        .find(|block| !matches!(block.kind, Kind::Definition | Kind::Unknown));
    match drawn.map(|block| &block.kind) {
        None => Before::Nothing,
        Some(Kind::Heading { .. }) => Before::Heading,
        Some(Kind::Rule) => Before::Rule,
        Some(_) => Before::Other,
    }
}

/// A document drawn from `doc`.
#[derive(IntoElement)]
pub(crate) struct View {
    doc: Arc<Doc>,
    error: Option<String>,
    style: MarkdownStyle,
    outer: StyleRefinement,
    on_link: Option<OnLink>,
    selectable: bool,
}

impl View {
    pub(crate) fn new(doc: Arc<Doc>, error: Option<String>) -> Self {
        Self {
            doc,
            error,
            style: MarkdownStyle::default(),
            outer: StyleRefinement::default(),
            on_link: None,
            selectable: true,
        }
    }

    pub(crate) fn style(mut self, style: MarkdownStyle) -> Self {
        self.style = style;
        self
    }

    pub(crate) fn on_link(mut self, on_link: OnLink) -> Self {
        self.on_link = Some(on_link);
        self
    }
}

impl Styled for View {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.outer
    }
}

/// What every block of one frame is drawn with.
struct Frame<'a> {
    doc: &'a Doc,
    style: &'a MarkdownStyle,
    inks: Inks,
    muted: gpui::Hsla,
    body: Pixels,
    rem: Pixels,
    on_link: Option<OnLink>,
    selectable: bool,
    /// Inline code's fill is rounded at half the palette's corner.
    code_radius: Pixels,
}

impl Frame<'_> {
    fn gap(&self, last: bool) -> Rems {
        if last {
            rems(0.)
        } else {
            self.style.paragraph_gap
        }
    }

    fn words(&self, words: &Inline) -> AnyElement {
        if words.text.is_empty() {
            return div().into_any_element();
        }
        let (highlights, links) = marks(words, &self.doc.links, &self.inks);
        if words.marks.iter().any(|(_, mark)| mark.code) {
            return Flow::new(
                SharedString::from(words.text.clone()),
                highlights,
                links,
                self.on_link.clone(),
                self.selectable,
                self.code_radius,
            )
            .into_any_element();
        }
        Words::new(
            SharedString::from(words.text.clone()),
            highlights,
            links,
            self.on_link.clone(),
            self.selectable,
        )
        .into_any_element()
    }

    fn block(&self, block: &Block, before: Before, last: bool) -> AnyElement {
        match &block.kind {
            Kind::Paragraph(words) => gapped(self.words(words), self.gap(last)),
            Kind::Heading { level, text } => self.heading(*level, text, before, last),
            // Drawn by the steps still to come.
            _ => div().into_any_element(),
        }
    }

    fn heading(&self, level: u8, text: &Inline, before: Before, last: bool) -> AnyElement {
        let (scale, line_height, room) = heading_metrics(level);
        let size = self.style.heading_size(level).unwrap_or(self.body * scale);
        // The block before leaves its own gap under it, so only the rest of
        // the room is added here; a heading under another stays close.
        let top = match before {
            Before::Nothing => px(0.),
            Before::Heading => size * HEADING_AFTER_HEADING,
            Before::Rule => (size * room - self.body * RULE_SPACE).max(px(0.)),
            Before::Other => {
                (size * room - self.style.paragraph_gap.to_pixels(self.rem)).max(px(0.))
            }
        };
        let bottom = if last { px(0.) } else { size * HEADING_BELOW };
        let mut heading = div()
            .pt(top)
            .pb(bottom)
            .whitespace_normal()
            .text_size(size)
            .line_height(relative(line_height))
            .font_weight(FontWeight::SEMIBOLD);
        if level >= MUTED_HEADING {
            heading = heading.text_color(self.muted);
        }
        heading.child(self.words(text)).into_any_element()
    }
}

/// `block` with `gap` under it; no box when there is no gap.
fn gapped(block: AnyElement, gap: Rems) -> AnyElement {
    if gap.0 == 0. {
        block
    } else {
        div().pb(gap).child(block).into_any_element()
    }
}

impl RenderOnce for View {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.palette();
        let rem = window.rem_size();
        let mut text = window.text_style();
        text.refine(&self.outer.text);
        let body = text.font_size.to_pixels(rem);
        let mut inline_code = self.style.inline_code;
        inline_code.background_color = inline_code.background_color.or(Some(palette.accent));
        let mut outer = div().relative().text_color(palette.foreground);
        outer.style().refine(&self.outer);
        let content = match &self.error {
            Some(error) => div()
                .flex()
                .flex_col()
                .gap_1()
                .child(PARSE_FAILED)
                .child(SharedString::from(error.clone()))
                .into_any_element(),
            None => {
                let frame = Frame {
                    doc: &self.doc,
                    style: &self.style,
                    inks: Inks {
                        link: palette.link,
                        inline_code,
                        mono: palette.mono_font_family.clone(),
                    },
                    muted: palette.muted_foreground,
                    body,
                    rem,
                    on_link: self.on_link.clone(),
                    selectable: self.selectable,
                    code_radius: palette.radius / 2.,
                };
                let blocks = &self.doc.blocks;
                div()
                    .children(blocks.iter().enumerate().map(|(ix, block)| {
                        frame.block(block, before(blocks, ix), ix + 1 == blocks.len())
                    }))
                    .into_any_element()
            }
        };
        outer.child(div().flex().flex_col().w_full().h_full().child(content))
    }
}

#[cfg(test)]
mod tests;
