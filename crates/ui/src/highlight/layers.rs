//! Languages standing inside another: a fenced block in Markdown, a script in
//! HTML, a macro's body in Rust. Each is parsed as a layer of its own over
//! the places its host's injection query marks, and its captures lay over
//! the host's.

use super::languages::{self, Injections};
use super::source::{Source, bytes_at, on_boundary};
use ropey::Rope;
use std::collections::HashMap;
use std::ops::{ControlFlow, Range};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tree_sitter::{
    InputEdit, ParseOptions, Parser, Query, QueryCursor, StreamingIterator as _, Tree,
};

/// How many places one layer may take, and how many bytes in all.
const MOST_PLACES: usize = 4096;
const MOST_BYTES: usize = 512 * 1024;
/// The longest name a fence can give its language.
const MOST_NAME_BYTES: usize = 64;
/// How many layers of their own (not joined into one) a text may parse,
/// counting those that fail; places past it keep the host's colours.
const MOST_LAYERS: usize = 512;
/// How long one layer may take to parse before it is given up.
const LAYER_BUDGET: Duration = Duration::from_millis(20);

/// One language parsed over its places in the text.
#[derive(Clone)]
pub(super) struct Layer {
    pub(super) language: &'static str,
    pub(super) query: Arc<Query>,
    pub(super) places: Vec<tree_sitter::Range>,
    /// From its first place's start to its last place's end.
    pub(super) span: Range<usize>,
    pub(super) tree: Tree,
    /// Whether it joins every match's places into one parse.
    pub(super) joined: bool,
}

impl Layer {
    /// Keep in step with `edit`, as a tree is, so an unchanged layer is not
    /// parsed again.
    pub(super) fn edit(&mut self, edit: &InputEdit) {
        self.tree.edit(edit);
        for place in &mut self.places {
            edit.edit_range(place);
        }
        if let Some(span) = span_of(&self.places) {
            self.span = span;
        }
    }
}

fn span_of(places: &[tree_sitter::Range]) -> Option<Range<usize>> {
    let start = places.iter().map(|p| p.start_byte).min()?;
    let end = places.iter().map(|p| p.end_byte).max()?;
    Some(start..end)
}

fn length(place: &tree_sitter::Range) -> usize {
    place.end_byte.saturating_sub(place.start_byte)
}

/// The language a match names in the text, read without copying more than a
/// name could be, and only where the range still falls on characters.
fn named_in(text: &Rope, range: Range<usize>) -> Option<String> {
    let fits = range.start < range.end
        && range.end <= text.len_bytes()
        && range.end - range.start <= MOST_NAME_BYTES
        && on_boundary(text, range.start)
        && on_boundary(text, range.end);
    let name = fits.then(|| text.byte_slice(range).to_string())?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Whether an inline Markdown place holds a byte that could open emphasis, a
/// code span, a link or the like: plain prose needs no inline parse.
fn may_hold_inline(text: &Rope, place: &tree_sitter::Range) -> bool {
    let start = super::source::floor(text, place.start_byte);
    let end = super::source::ceil(text, place.end_byte).max(start);
    text.byte_slice(start..end).bytes().any(|byte| {
        matches!(
            byte,
            b'*' | b'_' | b'`' | b'[' | b']' | b'(' | b')' | b'<' | b'>' | b'!' | b'~' | b'$'
        )
    })
}

/// Joined inline Markdown places with the bytes between them put back, so
/// the parser never reads a code span's close in one list item and its open
/// in the next as one span. The gaps count against the same caps.
fn with_gaps(places: Vec<tree_sitter::Range>) -> Vec<tree_sitter::Range> {
    let mut out: Vec<tree_sitter::Range> = Vec::new();
    let mut bytes = 0usize;
    let mut last: Option<tree_sitter::Range> = None;
    for place in places {
        let mut next = Vec::with_capacity(2);
        if let Some(last) = last
            && last.end_byte < place.start_byte
        {
            next.push(tree_sitter::Range {
                start_byte: last.end_byte,
                end_byte: place.start_byte,
                start_point: last.end_point,
                end_point: place.start_point,
            });
        }
        next.push(place);
        let more = next.iter().map(length).sum::<usize>();
        if out.len() + next.len() > MOST_PLACES || bytes + more > MOST_BYTES {
            break;
        }
        bytes += more;
        out.extend(next);
        last = Some(place);
    }
    out
}

/// One language's places, to be joined into one layer.
#[derive(Default)]
struct Joined {
    places: Vec<tree_sitter::Range>,
    bytes: usize,
}

impl Joined {
    fn take(&mut self, places: Vec<tree_sitter::Range>) {
        for place in places {
            if self.places.len() >= MOST_PLACES || self.bytes + length(&place) > MOST_BYTES {
                break;
            }
            self.bytes += length(&place);
            self.places.push(place);
        }
    }
}

fn sorted(places: &mut [tree_sitter::Range]) {
    places.sort_unstable_by_key(|p| (p.start_byte, p.end_byte));
}

/// A layer of its own, known again by its language and its places.
type Known = (&'static str, Vec<(usize, usize)>);

fn key(places: &[tree_sitter::Range]) -> Vec<(usize, usize)> {
    places.iter().map(|p| (p.start_byte, p.end_byte)).collect()
}

/// The layers `tree` marks in `text`, taking the trees of `old` (edited
/// into step with the text) where their places are unchanged; none if
/// `deadline` passes first.
pub(super) fn parse(
    injections: &Injections,
    tree: &Tree,
    text: &Rope,
    old: &[Layer],
    deadline: Option<Instant>,
) -> Option<Vec<Layer>> {
    let late = || deadline.is_some_and(|deadline| Instant::now() > deadline);
    let old_alone: HashMap<Known, Tree> = old
        .iter()
        .filter(|layer| !layer.joined)
        .map(|layer| ((layer.language, key(&layer.places)), layer.tree.clone()))
        .collect();
    let old_joined: HashMap<&'static str, Tree> = old
        .iter()
        .filter(|layer| layer.joined)
        .map(|layer| (layer.language, layer.tree.clone()))
        .collect();
    let mut queries: HashMap<&'static str, Arc<Query>> = HashMap::new();
    let mut joined: Vec<(&'static str, Joined)> = Vec::new();
    let mut layers = Vec::new();
    let mut alone = 0usize;

    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&injections.query, tree.root_node(), Source(text));
    while let Some(found) = matches.next() {
        let mut named = None;
        let mut joins = false;
        for setting in injections.query.property_settings(found.pattern_index) {
            match setting.key.as_ref() {
                "injection.language" => named = setting.value.as_deref().map(str::to_string),
                "injection.combined" => joins = true,
                _ => {}
            }
        }
        if !joins && alone >= MOST_LAYERS {
            continue;
        }
        let named = named.or_else(|| {
            found
                .captures
                .iter()
                .find(|capture| Some(capture.index) == injections.language)
                .and_then(|capture| named_in(text, capture.node.byte_range()))
        });
        let Some(language) = named.as_deref().and_then(languages::find) else {
            continue;
        };
        let Some(compiled) = language.compiled() else {
            continue;
        };
        queries
            .entry(language.name)
            .or_insert_with(|| compiled.injected.clone());
        let mut places: Vec<tree_sitter::Range> = found
            .captures
            .iter()
            .filter(|capture| Some(capture.index) == injections.content)
            .map(|capture| capture.node.range())
            .filter(|place| language.name != "markdown_inline" || may_hold_inline(text, place))
            .collect();
        if places.is_empty() {
            continue;
        }
        sorted(&mut places);
        if joins {
            match joined.iter_mut().find(|(name, _)| *name == language.name) {
                Some((_, joined)) => joined.take(places),
                None => {
                    let mut new = Joined::default();
                    new.take(places);
                    joined.push((language.name, new));
                }
            }
            continue;
        }
        if places.len() > MOST_PLACES || places.iter().map(length).sum::<usize>() > MOST_BYTES {
            continue;
        }
        alone += 1;
        if late() {
            return None;
        }
        let old = old_alone.get(&(language.name, key(&places)));
        if let Some(layer) = parse_layer(
            language.name,
            &compiled.injected,
            places,
            old,
            false,
            text,
            deadline,
        ) {
            layers.push(layer);
        }
    }

    for (name, joined) in joined {
        let mut places = joined.places;
        sorted(&mut places);
        if name == "markdown_inline" {
            places = with_gaps(places);
        }
        if places.is_empty() {
            continue;
        }
        let Some(query) = queries.get(name) else {
            continue;
        };
        if late() {
            return None;
        }
        let old = old_joined.get(name);
        if let Some(layer) = parse_layer(name, query, places, old, true, text, deadline) {
            layers.push(layer);
        }
    }
    if late() {
        return None;
    }
    layers.sort_by_key(|layer| layer.span.start);
    Some(layers)
}

fn parse_layer(
    name: &'static str,
    query: &Arc<Query>,
    places: Vec<tree_sitter::Range>,
    old: Option<&Tree>,
    joined: bool,
    text: &Rope,
    deadline: Option<Instant>,
) -> Option<Layer> {
    let grammar = &languages::find(name)?.compiled()?.grammar;
    let mut parser = Parser::new();
    parser.set_language(grammar).ok()?;
    parser.set_included_ranges(&places).ok()?;
    let began = Instant::now();
    let mut late = false;
    let past = || deadline.is_some_and(|deadline| Instant::now() > deadline);
    let mut progress = |_: &tree_sitter::ParseState| match began.elapsed() > LAYER_BUDGET || past()
    {
        true => {
            late = true;
            ControlFlow::Break(())
        }
        false => ControlFlow::Continue(()),
    };
    let options = ParseOptions::new().progress_callback(&mut progress);
    let tree =
        parser.parse_with_options(&mut |offset, _| bytes_at(text, offset), old, Some(options))?;
    if late {
        return None;
    }
    Some(Layer {
        language: name,
        query: query.clone(),
        span: span_of(&places)?,
        places,
        tree,
        joined,
    })
}
