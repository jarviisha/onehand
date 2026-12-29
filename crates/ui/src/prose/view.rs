//! A Markdown document drawn: its blocks top to bottom, each block's gap
//! below it, a heading's room above it set by what stands before it.

use super::{
    doc::{Block, Doc, Inline, Item, Kind},
    flow::Flow,
    inline::{Inks, OnLink, Words, marks},
    style::MarkdownStyle,
};
use crate::Paint as _;
pub(crate) use code::CodeActions;
use gpui::{
    AnyElement, App, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Refineable as _, Rems, RenderOnce, SharedString, StyleRefinement, Styled, Window, div,
    px, relative, rems,
};
use std::{
    hash::{Hash as _, Hasher as _},
    rc::Rc,
    sync::Arc,
};
pub(crate) use table::TableActions;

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
/// A rule's line.
const RULE_LINE: Pixels = px(1.);
/// A quote's text stands in from its edge by this share of the body.
const QUOTE_INSET: f32 = 0.9;
/// A list's marks hang in a column this share of the body wide.
const LIST_INDENT: f32 = 1.4;
/// A mark stands off its text by this share of the column.
const MARK_GAP: f32 = 0.3;
/// Items after the first stand this share of the body under the one before.
const ITEM_GAP: f32 = 0.25;
/// A task's box, its corner, its edge, and the check inside.
const TASK_BOX: Rems = rems(0.9375);
const TASK_CORNER: Pixels = px(4.);
const TASK_EDGE: Pixels = px(1.5);
const TASK_CHECK: Rems = rems(0.75);
/// Bullets by depth, the last kept for any deeper.
const BULLETS: [&str; 5] = ["•", "◦", "▪", "‣", "⁃"];

/// The mark of item `ix` of a list: a number at the top (or counting from
/// zero), a letter deeper down, a bullet by depth when unordered.
fn list_mark(ix: usize, start: Option<u32>, ordered: bool, depth: usize) -> String {
    if !ordered {
        return BULLETS[depth.min(BULLETS.len() - 1)].to_string();
    }
    let n = start
        .unwrap_or(1)
        .saturating_add(u32::try_from(ix).unwrap_or(u32::MAX));
    if depth == 0 || start == Some(0) {
        return format!("{n}.");
    }
    let letter = (n.saturating_sub(1) % 26) as u8;
    let base = if depth == 1 { b'A' } else { b'a' };
    format!("{}.", (base + letter) as char)
}
/// From this level down a heading takes the muted ink.
const MUTED_HEADING: u8 = 6;

/// What stands before a block, as far as the room above a heading or a
/// rule cares.
#[derive(Clone, Copy, PartialEq)]
enum Before {
    Nothing,
    Heading(u8),
    Rule,
    Other,
}

/// Where a block stands: what is before it, whether it ends its flow (and
/// so takes no gap under it), how deep in lists it is, and whether it sits
/// in a task, whose lists show no marks.
#[derive(Clone, Copy)]
struct At {
    before: Before,
    last: bool,
    depth: usize,
    task: bool,
}

impl At {
    /// Block `ix` of `blocks`, a flow of their own at `depth`.
    fn of(blocks: &[Block], ix: usize, depth: usize, task: bool) -> Self {
        Self {
            before: before(blocks, ix),
            last: ix + 1 == blocks.len(),
            depth,
            task,
        }
    }

    /// Opening its flow or nested in a list: no room above it.
    fn flush(&self) -> bool {
        self.before == Before::Nothing || self.depth > 0
    }
}

/// What stands before block `ix`: blocks that draw nothing are passed over.
fn before(blocks: &[Block], ix: usize) -> Before {
    let drawn = blocks[..ix]
        .iter()
        .rev()
        .find(|block| !matches!(block.kind, Kind::Definition | Kind::Unknown));
    match drawn.map(|block| &block.kind) {
        None => Before::Nothing,
        Some(Kind::Heading { level, .. }) => Before::Heading(*level),
        Some(Kind::Rule) => Before::Rule,
        Some(_) => Before::Other,
    }
}

/// Whether `event` would scroll `list` up past its top or down past its
/// bottom, and no way else.
fn past_an_edge(list: &gpui::ListState, event: &gpui::ScrollWheelEvent, line: Pixels) -> bool {
    let delta = event.delta.pixel_delta(line);
    let (at, end) = (
        -list.scroll_px_offset_for_scrollbar().y,
        list.max_offset_for_scrollbar().y,
    );
    delta.x == px(0.) && ((delta.y > px(0.) && at <= px(0.)) || (delta.y < px(0.) && at >= end))
}

/// A document drawn from `doc`.
#[derive(IntoElement)]
pub(crate) struct View {
    /// What its tables' scrolls are kept under, apart from another view's.
    id: gpui::ElementId,
    doc: Arc<Doc>,
    error: Option<String>,
    style: MarkdownStyle,
    outer: StyleRefinement,
    on_link: Option<OnLink>,
    code_actions: Option<CodeActions>,
    table_actions: Option<TableActions>,
    selectable: bool,
    scroll: Option<super::state::Scroll>,
    /// Who it is in its window's selection, while it lives, the focus its
    /// keys take and how often its text was replaced.
    participant: Option<Taking>,
}

impl View {
    pub(crate) fn new(doc: Arc<Doc>, error: Option<String>) -> Self {
        Self {
            id: "prose".into(),
            doc,
            error,
            style: MarkdownStyle::default(),
            outer: StyleRefinement::default(),
            on_link: None,
            code_actions: None,
            table_actions: None,
            selectable: true,
            scroll: None,
            participant: None,
        }
    }

    /// Keyed as `prose`'s, so two views in one window keep their state apart.
    pub(crate) fn keyed(mut self, prose: &gpui::Entity<super::state::Prose>) -> Self {
        self.id = ("prose", prose.entity_id()).into();
        self
    }

    pub(crate) fn code_actions(mut self, actions: CodeActions) -> Self {
        self.code_actions = Some(actions);
        self
    }

    /// Scrolling in a box of its own through `scroll`, its blocks laid out
    /// only near the box.
    pub(crate) fn scrollable(mut self, scroll: super::state::Scroll) -> Self {
        self.scroll = Some(scroll);
        self
    }

    /// Taking part in its window's selection as `prose`'s.
    pub(crate) fn participant(
        mut self,
        prose: &gpui::Entity<super::state::Prose>,
        cx: &App,
    ) -> Self {
        let read = prose.read(cx);
        self.participant = Some(Taking {
            view: prose.entity_id(),
            alive: prose.downgrade().into(),
            focus: read.focus.clone(),
            revision: read.replaced,
        });
        self
    }

    pub(crate) fn table_actions(mut self, actions: TableActions) -> Self {
        self.table_actions = Some(actions);
        self
    }

    pub(crate) fn style(mut self, style: MarkdownStyle) -> Self {
        self.style = style;
        self
    }

    /// Its words selectable, or not.
    pub(crate) fn selectable(mut self, on: bool) -> Self {
        self.selectable = on;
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

/// A view's part in its window's selection.
struct Taking {
    view: gpui::EntityId,
    alive: gpui::AnyWeakEntity,
    focus: gpui::FocusHandle,
    revision: u64,
}

/// What every block of one frame is drawn with.
struct Frame {
    doc: Arc<Doc>,
    style: Rc<MarkdownStyle>,
    inks: Inks,
    muted: gpui::Hsla,
    border: gpui::Hsla,
    /// A finished task's box, and the check's ink on it.
    done: gpui::Hsla,
    check: gpui::Hsla,
    body: Pixels,
    /// The body's line height, a task box's cell.
    line_height: Pixels,
    rem: Pixels,
    on_link: Option<OnLink>,
    selectable: bool,
    /// Inline code's fill is rounded at half the palette's corner.
    code_radius: Pixels,
    /// A code block's fill, its corner, its colours and the corner's caller.
    code_fill: gpui::Hsla,
    corner: Pixels,
    syntax: crate::palette::Syntax,
    dark: bool,
    code_actions: Option<CodeActions>,
    /// The frame's text, a table's words measured in it.
    text: gpui::TextStyle,
    measurer: Arc<gpui::WindowTextSystem>,
    scale_factor: f32,
    /// A table's fill, its head's, and the caller's row under it.
    table_fill: gpui::Hsla,
    table_head: gpui::Hsla,
    table_actions: Option<TableActions>,
}

impl Frame {
    fn gap(&self, last: bool) -> Rems {
        if last {
            rems(0.)
        } else {
            self.style.paragraph_gap
        }
    }

    fn words(&self, words: &Inline) -> AnyElement {
        self.words_with(words, "\n")
    }

    /// `words`, `after` them when a selection copies them.
    fn words_with(&self, words: &Inline, after: &'static str) -> AnyElement {
        if words.text.is_empty() {
            if words.images.is_empty() {
                return div().into_any_element();
            }
            return self.images(words);
        }
        if !words.images.is_empty() {
            return self.among(words, after);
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
            .copied_with(after)
            .into_any_element();
        }
        Words::new(
            SharedString::from(words.text.clone()),
            highlights,
            links,
            self.on_link.clone(),
            self.selectable,
        )
        .copied_with(after)
        .into_any_element()
    }

    fn block(&self, block: &Block, at: At) -> AnyElement {
        match &block.kind {
            Kind::Paragraph(words) => gapped(self.words(words), self.gap(at.last)),
            Kind::Heading { level, text } => self.heading(*level, text, at),
            Kind::Quote(blocks) => {
                gapped(
                    div()
                        .w_full()
                        .text_color(self.muted)
                        .border_l_2()
                        .border_color(self.border)
                        .pl(self.body * QUOTE_INSET)
                        .children((0..blocks.len()).map(|ix| {
                            self.block(&blocks[ix], At::of(blocks, ix, at.depth, at.task))
                        }))
                        .into_any_element(),
                    self.gap(at.last),
                )
            }
            Kind::List {
                ordered,
                start,
                items,
            } => div()
                .w_full()
                .min_w_0()
                .pb(self.gap(at.last))
                .children(
                    items
                        .iter()
                        .enumerate()
                        .map(|(ix, item)| self.item(ix, item, *ordered, *start, at)),
                )
                .into_any_element(),
            Kind::Rule => self.rule(at),
            Kind::Code { code, lang } => self.code(block, code, lang.as_deref(), at),
            Kind::Table {
                aligns,
                rows,
                written,
            } => self.table(block, aligns, rows, written, at),
            Kind::Definition | Kind::Unknown => div().into_any_element(),
        }
    }

    fn heading(&self, level: u8, text: &Inline, at: At) -> AnyElement {
        let (scale, line_height, room) = heading_metrics(level);
        let size = self.heading_size(level, scale);
        // The block before leaves its own gap under it, so only the rest of
        // the room is added here; a heading under another stays close.
        let top = match at.before {
            _ if at.flush() => px(0.),
            Before::Heading(_) => size * HEADING_AFTER_HEADING,
            Before::Rule => (size * room - self.body * RULE_SPACE).max(px(0.)),
            Before::Nothing | Before::Other => {
                (size * room - self.style.paragraph_gap.to_pixels(self.rem)).max(px(0.))
            }
        };
        let bottom = if at.last {
            px(0.)
        } else {
            size * HEADING_BELOW
        };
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

    fn heading_size(&self, level: u8, scale: f32) -> Pixels {
        self.style.heading_size(level).unwrap_or(self.body * scale)
    }

    /// A hairline with more room around it than a block gap; the block
    /// before counts its own gap toward the room above.
    fn rule(&self, at: At) -> AnyElement {
        let space = self.body * RULE_SPACE;
        let above = match at.before {
            Before::Rule => space,
            Before::Heading(level) => {
                self.heading_size(level, heading_metrics(level).0) * HEADING_BELOW
            }
            Before::Nothing | Before::Other => self.style.paragraph_gap.to_pixels(self.rem),
        };
        let top = if at.flush() {
            px(0.)
        } else {
            (space - above).max(px(0.))
        };
        let mut rule = div().pt(top);
        if !at.last {
            rule = rule.pb(space);
        }
        rule.child(div().bg(self.border).h(RULE_LINE))
            .into_any_element()
    }

    /// Item `ix` of a list standing at `at`: its first block beside its
    /// mark, a paragraph after a block other than a list under it at the
    /// text's edge, a nested list stepped in.
    fn item(
        &self,
        ix: usize,
        item: &Item,
        ordered: bool,
        start: Option<u32>,
        at: At,
    ) -> AnyElement {
        let indent = self.body * LIST_INDENT;
        let inner = At {
            depth: at.depth + 1,
            last: true,
            task: item.checked.is_some(),
            ..at
        };
        let mut rows: Vec<Div> = Vec::with_capacity(item.blocks.len());
        for (cx, child) in item.blocks.iter().enumerate() {
            match &child.kind {
                Kind::Definition | Kind::Unknown => {}
                Kind::List { .. } => rows.push(div().ml(indent).child(self.block(child, inner))),
                Kind::Paragraph(_) => {
                    let drawn = self.block(child, inner);
                    let after_block =
                        cx > 0 && !matches!(item.blocks[cx - 1].kind, Kind::List { .. });
                    match rows.pop() {
                        Some(row) if after_block => rows.push(
                            div()
                                .child(row)
                                .child(div().w_full().pl(indent).overflow_hidden().child(drawn)),
                        ),
                        popped => {
                            rows.extend(popped);
                            rows.push(self.row(drawn, ix, ordered, start, at, item.checked));
                        }
                    }
                }
                _ => {
                    let drawn = self.block(child, inner);
                    rows.push(if cx == 0 {
                        self.row(drawn, ix, ordered, start, at, item.checked)
                    } else {
                        div()
                            .w_full()
                            .min_w_0()
                            .pl(indent)
                            .overflow_hidden()
                            .child(drawn)
                    });
                }
            }
        }
        let mut drawn = div().w_full().min_w_0();
        if ix > 0 {
            drawn = drawn.pt(self.body * ITEM_GAP);
        }
        drawn.children(rows).into_any_element()
    }

    /// `content` beside its item's mark: a number, letter or bullet hung
    /// right in the mark column, or a task's box; none in a task's lists.
    fn row(
        &self,
        content: AnyElement,
        ix: usize,
        ordered: bool,
        start: Option<u32>,
        at: At,
        checked: Option<bool>,
    ) -> Div {
        let indent = self.body * LIST_INDENT;
        let mut row = div()
            .flex()
            .flex_row()
            .w_full()
            .min_w_0()
            .relative()
            .items_start()
            .content_start();
        match checked {
            None if !at.task => {
                row = row.child(
                    div()
                        .flex_none()
                        .min_w(indent)
                        .pr(indent * MARK_GAP)
                        .text_right()
                        .text_color(self.muted)
                        .child(list_mark(ix, start, ordered, at.depth)),
                );
            }
            None => {}
            Some(done) => {
                let mut tick = div()
                    .flex()
                    .size(TASK_BOX)
                    .items_center()
                    .justify_center()
                    .rounded(TASK_CORNER)
                    .border(TASK_EDGE)
                    .border_color(self.muted);
                if done {
                    tick = tick.bg(self.done).border_color(self.done).child(
                        crate::icon::glyph(crate::Icon::Check)
                            .at(TASK_CHECK)
                            .text_color(self.check),
                    );
                }
                row = row.child(
                    div()
                        .flex()
                        .mr_2()
                        .h(self.line_height)
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .child(tick),
                );
            }
        }
        let mut text = div().flex_1().min_w_0().overflow_hidden();
        // A done task steps back so the open ones stand out.
        if checked == Some(true) {
            text = text.text_color(self.muted);
        }
        row.child(text.child(content))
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
        inline_code.background_color = inline_code.background_color.or(Some(palette.selected));
        let mut outer = div().id(self.id).relative().text_color(palette.foreground);
        if self.scroll.is_some() {
            outer = outer.size_full();
        }
        outer.style().refine(&self.outer);
        let mut bar = None;
        let content =
            match &self.error {
                Some(error) => div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(PARSE_FAILED)
                    .child(SharedString::from(error.clone()))
                    .into_any_element(),
                None => {
                    let frame = Frame {
                        doc: self.doc.clone(),
                        style: Rc::new(self.style.clone()),
                        inks: Inks {
                            inline_code,
                            mono: palette.mono_font_family.clone(),
                        },
                        muted: palette.muted_foreground,
                        border: palette.border,
                        check: palette.background,
                        done: palette.foreground,
                        body,
                        line_height: text.line_height_in_pixels(rem),
                        rem,
                        on_link: self.on_link.clone(),
                        selectable: self.selectable,
                        code_radius: palette.radius / 2.,
                        code_fill: palette.well,
                        corner: palette.radius,
                        syntax: palette.syntax.clone(),
                        dark: palette.dark,
                        code_actions: self.code_actions.clone(),
                        text: text.clone(),
                        measurer: window.text_system().clone(),
                        scale_factor: window.scale_factor(),
                        table_fill: palette.popover,
                        table_head: palette.table_head,
                        table_actions: self.table_actions.clone(),
                    };
                    match &self.scroll {
                        Some(scroll) => {
                            let mut setting = std::collections::hash_map::DefaultHasher::new();
                            (
                                body.as_f32().to_bits(),
                                frame.line_height.as_f32().to_bits(),
                            )
                                .hash(&mut setting);
                            (
                                rem.as_f32().to_bits(),
                                &text.font_family,
                                text.font_weight.0.to_bits(),
                            )
                                .hash(&mut setting);
                            scroll.hold(self.doc.blocks.len(), setting.finish());
                            let list = scroll.list.clone();
                            bar = Some(
                                div()
                                    .absolute()
                                    .inset_0()
                                    // Heard before the list: a wheel past an
                                    // edge goes no further, as gpui-component's
                                    // did, so the list does not draw the
                                    // document again for a scroll that
                                    // moves nothing.
                                    .on_scroll_wheel(move |event, window, cx| {
                                        if past_an_edge(&list, event, window.line_height()) {
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child(crate::scrollbar(&scroll.list).over_its_box()),
                            );
                            let frame = Rc::new(frame);
                            div()
                                .size_full()
                                .child(
                                    gpui::list(scroll.list.clone(), move |ix, _, _| {
                                        let blocks = &frame.doc.blocks;
                                        crate::selection::window::Block {
                                            ix,
                                            child: frame
                                                .block(&blocks[ix], At::of(blocks, ix, 0, false)),
                                        }
                                        .into_any_element()
                                    })
                                    .size_full(),
                                )
                                .into_any_element()
                        }
                        None => {
                            let blocks = &self.doc.blocks;
                            div()
                                .children((0..blocks.len()).map(|ix| {
                                    frame.block(&blocks[ix], At::of(blocks, ix, 0, false))
                                }))
                                .into_any_element()
                        }
                    }
                }
            };
        // The bar paints after the blocks, so none covers it.
        let outer = outer
            .child(div().flex().flex_col().w_full().h_full().child(content))
            .children(bar);
        match self.participant {
            Some(taking) if self.selectable => crate::selection::window::Participant {
                view: taking.view,
                alive: taking.alive,
                focus: taking.focus.clone(),
                revision: taking.revision,
                whole: {
                    let doc = self.doc.clone();
                    Rc::new(move || doc.text())
                },
                scrolled: self
                    .scroll
                    .as_ref()
                    .map(|scroll| scroll.list.scroll_px_offset_for_scrollbar())
                    .unwrap_or_default(),
                scrolls_itself: self.scroll.is_some(),
                block_text: self.scroll.is_some().then(|| {
                    let doc = self.doc.clone();
                    let text: crate::selection::window::BlockText = Rc::new(move |ix| {
                        let block = doc.blocks.get(ix)?;
                        let mut text = String::new();
                        block.push_text(&mut text);
                        Some(text)
                    });
                    text
                }),
                child: {
                    let view = taking.view;
                    outer
                        .track_focus(&taking.focus)
                        .key_context(crate::selection::window::VIEW_CONTEXT)
                        .on_action(move |_: &crate::selection::window::SelectAll, window, cx| {
                            crate::selection::window::select_all(view, window, cx)
                        })
                },
            }
            .into_any_element(),
            _ => outer.into_any_element(),
        }
    }
}

mod code;
mod image;
#[cfg(test)]
mod selecting;
mod table;
#[cfg(test)]
mod tests;
