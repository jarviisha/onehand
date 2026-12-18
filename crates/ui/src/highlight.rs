//! Syntax highlighting: a text parsed by its language's tree-sitter grammar,
//! its nodes named by the language's queries, the names drawn by the
//! palette's [`Syntax`](crate::Syntax).
//!
//! A [`Highlighter`] keeps the tree of the text it last parsed and follows
//! each edit, so a parse after an edit reads only what changed. A parse can
//! be given a budget and stop past it, keeping the tree it had (a step
//! behind, its offsets snapped onto the text's characters) for a parse off
//! the window's thread ([`Highlighter::job`]) to replace. Only the range
//! asked for is matched, so a frame pays for the rows it shows.
//!
//! The grammars, and the queries the grammar crates ship, are their crates';
//! the queries under `highlight/queries` are taken as data from gpui-component
//! 0.8.0 (Apache-2.0), each with that said at its head.

mod languages;
mod layers;
mod runs;
mod source;

use crate::Syntax;
use gpui::HighlightStyle;
use layers::Layer;
use ropey::Rope;
use std::ops::{ControlFlow, Range};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tree_sitter::{InputEdit, ParseOptions, Parser, QueryCursor, StreamingIterator as _, Tree};

pub(crate) use source::{difference, edit};

/// A text's highlighting in one language, kept in step with its edits.
pub(crate) struct Highlighter {
    language: Option<&'static languages::Language>,
    parser: Parser,
    tree: Option<Tree>,
    /// The text the tree was last brought to, parsed or only edited.
    text: Rope,
    layers: Vec<Layer>,
    /// The tree or its layers are a step behind `text`, for a job to finish.
    behind: bool,
}

/// What a parse off the window's thread starts from.
pub(crate) struct Job {
    language: &'static languages::Language,
    text: Rope,
    tree: Option<Tree>,
    layers: Vec<Layer>,
}

/// What it ends with, for [`Highlighter::take`].
pub(crate) struct Parsed {
    text: Rope,
    tree: Tree,
    layers: Vec<Layer>,
}

/// Where a place in code stands: in code proper, a string or a comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Context {
    Code,
    String,
    Comment,
}

impl Highlighter {
    /// A highlighter for `language`, by its name or an alias. A name no
    /// grammar answers to highlights nothing: the text keeps its plain ink.
    pub(crate) fn new(language: &str) -> Self {
        let language = languages::find(language).filter(|l| l.compiled().is_some());
        let mut parser = Parser::new();
        if let Some(compiled) = language.and_then(|l| l.compiled()) {
            // The grammar set here compiled its queries, so it loads.
            _ = parser.set_language(&compiled.grammar);
        }
        Self {
            language,
            parser,
            tree: None,
            text: Rope::new(),
            layers: Vec::new(),
            behind: false,
        }
    }

    /// The language's name, if one highlights the text.
    #[cfg(test)]
    pub(crate) fn language(&self) -> Option<&'static str> {
        self.language.map(|l| l.name)
    }

    /// Follow `edit`, made to the text since it was last brought in step;
    /// several edits are followed in the order they were made.
    pub(crate) fn edit(&mut self, edit: &InputEdit) {
        if let Some(tree) = &mut self.tree {
            tree.edit(edit);
        }
        for layer in &mut self.layers {
            layer.edit(edit);
        }
    }

    /// Forget the tree: the next parse reads the whole text afresh, as after
    /// a change no edit describes.
    pub(crate) fn forget(&mut self) {
        self.tree = None;
        self.layers.clear();
    }

    /// Bring the tree to `text`, the edits made since followed. With a
    /// `budget`, give up past it: the tree stays a step behind (it still
    /// draws) and the parse is `false`, for a [`job`](Self::job) to finish.
    pub(crate) fn parse(&mut self, text: &Rope, budget: Option<Duration>) -> bool {
        let Some(compiled) = self.language.and_then(|l| l.compiled()) else {
            self.text = text.clone();
            return true;
        };
        if self.tree.is_some() && !self.behind && self.text == *text {
            return true;
        }
        let began = Instant::now();
        let mut late = false;
        let mut progress = |_: &tree_sitter::ParseState| match budget {
            Some(budget) if began.elapsed() > budget => {
                late = true;
                ControlFlow::Break(())
            }
            _ => ControlFlow::Continue(()),
        };
        let options = ParseOptions::new().progress_callback(&mut progress);
        let tree = self.parser.parse_with_options(
            &mut |offset, _| source::bytes_at(text, offset),
            self.tree.as_ref(),
            Some(options),
        );
        self.text = text.clone();
        self.behind = true;
        let tree = match tree {
            Some(tree) if !late => tree,
            _ => {
                self.parser.reset();
                return false;
            }
        };
        // The embedded languages within what is left of the budget; past
        // it, the layers stay as edited for a job to finish.
        let deadline = budget.map(|budget| began + budget);
        let layers = match &compiled.injections {
            Some(injections) => layers::parse(injections, &tree, text, &self.layers, deadline),
            None => Some(Vec::new()),
        };
        self.tree = Some(tree);
        match layers {
            Some(layers) => {
                self.layers = layers;
                self.behind = false;
                true
            }
            None => false,
        }
    }

    /// Bring the text to `text` and stop there, parsing nothing: what a
    /// text too long to parse on the window's thread does after an edit.
    pub(crate) fn follow(&mut self, text: &Rope) {
        self.text = text.clone();
        self.behind = true;
    }

    /// A whole parse of the text as it stands, to run off the window's
    /// thread, or `None` when no grammar highlights it.
    pub(crate) fn job(&self) -> Option<Job> {
        Some(Job {
            language: self.language?,
            text: self.text.clone(),
            tree: self.tree.clone(),
            layers: self.layers.clone(),
        })
    }

    /// A parse finished off the thread, taken only if the text is still the
    /// one it read.
    pub(crate) fn take(&mut self, parsed: Parsed) {
        if self.text == parsed.text {
            self.tree = Some(parsed.tree);
            self.layers = parsed.layers;
            self.behind = false;
        }
    }

    /// How `range` of the text is drawn: runs side by side that cover it,
    /// each snapped onto the text's characters. A range with nothing named
    /// in it is one plain run.
    pub(crate) fn styles(
        &self,
        range: Range<usize>,
        syntax: &Syntax,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let text = &self.text;
        let mut styles = Vec::new();
        for (node, name) in self.names(range.clone()) {
            let start = node.start.max(range.start);
            let end = node.end.min(range.end).max(start);
            let node = source::floor(text, start)..source::ceil(text, end);
            if !node.is_empty() {
                styles.push((node, syntax.style(name).unwrap_or_default()));
            }
        }
        match styles.is_empty() {
            true => vec![(range, HighlightStyle::default())],
            false => runs::flatten(&range, &styles),
        }
    }

    /// Every name captured in `range`, the host's first, then each layer's
    /// over them; where two of the host's captures take the very same
    /// bytes, the first name holds both.
    fn names(&self, range: Range<usize>) -> Vec<(Range<usize>, &str)> {
        let (Some(tree), Some(compiled)) = (&self.tree, self.language.and_then(|l| l.compiled()))
        else {
            return Vec::new();
        };
        let text = &self.text;
        let mut host: Vec<(Range<usize>, &str)> = Vec::new();
        let query = &compiled.highlights;
        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(range.clone());
        let mut matches = cursor.matches(query, tree.root_node(), source::Source(text));
        while let Some(found) = matches.next() {
            for capture in found.captures {
                let Some(name) = query.capture_names().get(capture.index as usize) else {
                    continue;
                };
                let node = capture.node.byte_range();
                let name = match host.last() {
                    Some((last, last_name)) if *last == node => *last_name,
                    _ => *name,
                };
                host.push((node, name));
            }
        }

        let mut layered = Vec::new();
        for layer in &self.layers {
            if layer.span.end <= range.start {
                continue;
            }
            if layer.span.start >= range.end {
                break;
            }
            let query: &Arc<_> = &layer.query;
            let mut cursor = QueryCursor::new();
            cursor.set_byte_range(range.clone());
            let mut matches = cursor.matches(query, layer.tree.root_node(), source::Source(text));
            let mut last_end = 0;
            while let Some(found) = matches.next() {
                let overlaps = query
                    .property_settings(found.pattern_index)
                    .iter()
                    .any(|setting| setting.key.as_ref() == "highlight.allow-overlap");
                for capture in found.captures {
                    let node = capture.node.byte_range();
                    if !overlaps && node.start < last_end {
                        continue;
                    }
                    if let Some(name) = query.capture_names().get(capture.index as usize) {
                        if !overlaps {
                            last_end = node.end;
                        }
                        layered.push((node, *name));
                    }
                }
            }
        }
        host.extend(layered);
        host
    }

    /// Where `offset` stands: in a string, a comment, or code. A string's
    /// opening quote counts as code, and so does the end of a line comment's
    /// line only when the comment runs to it.
    pub(crate) fn context_at(&self, offset: usize) -> Context {
        let Some(tree) = &self.tree else {
            return Context::Code;
        };
        let text = &self.text;
        let offset = offset.min(text.len_bytes());
        let root = tree.root_node();
        let mut node = root.descendant_for_byte_range(offset, offset);
        if node.is_none() && offset > 0 {
            node = root.descendant_for_byte_range(offset - 1, offset - 1);
        }
        while let Some(n) = node {
            if n.is_named()
                && let Some(context) = classify(n.kind())
            {
                let opening = context == Context::String
                    && offset == n.start_byte()
                    && matches!(
                        n.kind(),
                        "string"
                            | "string_literal"
                            | "raw_string_literal"
                            | "template_string"
                            | "string_start"
                    );
                return if opening { Context::Code } else { context };
            }
            node = n.parent();
        }
        let before = (offset > 0).then(|| text.byte(offset - 1));
        if before.is_some_and(|b| b != b'\n' && b != b'\r') {
            let mut node = root.descendant_for_byte_range(offset - 1, offset);
            while let Some(n) = node {
                let line_comment = n.kind() == "line_comment"
                    || (n.kind() == "comment" && starts_line_comment(text, n.start_byte()));
                if n.end_byte() == offset
                    && classify(n.kind()) == Some(Context::Comment)
                    && line_comment
                {
                    return Context::Comment;
                }
                node = n.parent();
            }
        }
        Context::Code
    }
}

fn classify(kind: &str) -> Option<Context> {
    let kind = kind.to_lowercase();
    if kind == "interpolation" || kind == "template_substitution" {
        Some(Context::Code)
    } else if kind.contains("comment") {
        Some(Context::Comment)
    } else if kind.contains("string") {
        Some(Context::String)
    } else {
        None
    }
}

fn starts_line_comment(text: &Rope, start: usize) -> bool {
    let byte = |at: usize| (at < text.len_bytes()).then(|| text.byte(at));
    match byte(start) {
        Some(b'#') => true,
        Some(b'/') => byte(start + 1) == Some(b'/'),
        _ => false,
    }
}

impl Job {
    /// Parse the whole text, giving up as soon as `stop` is set; `None` if
    /// it was, or if the grammar failed.
    pub(crate) fn run(self, stop: &AtomicBool) -> Option<Parsed> {
        let compiled = self.language.compiled()?;
        let mut parser = Parser::new();
        parser.set_language(&compiled.grammar).ok()?;
        let mut progress = |_: &tree_sitter::ParseState| match stop.load(Ordering::Relaxed) {
            true => ControlFlow::Break(()),
            false => ControlFlow::Continue(()),
        };
        let options = ParseOptions::new().progress_callback(&mut progress);
        let text = self.text;
        let tree = parser.parse_with_options(
            &mut |offset, _| source::bytes_at(&text, offset),
            self.tree.as_ref(),
            Some(options),
        )?;
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let layers = match &compiled.injections {
            Some(injections) => layers::parse(injections, &tree, &text, &self.layers, None)?,
            None => Vec::new(),
        };
        Some(Parsed { text, tree, layers })
    }
}

/// `code` in `language` drawn by `syntax`, parsed whole at once: a block of
/// code shown and not edited.
pub(crate) fn highlight(
    language: &str,
    code: &str,
    syntax: &Syntax,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut highlighter = Highlighter::new(language);
    let text = Rope::from_str(code);
    highlighter.parse(&text, None);
    highlighter.styles(0..code.len(), syntax)
}

#[cfg(test)]
mod tests;
