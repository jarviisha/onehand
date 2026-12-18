//! Markdown read into the blocks a view draws: GitHub's flavour, with math
//! kept as the words written. Each block knows where it stands in the source,
//! so text streamed onto the end re-reads only the last block.

use markdown::{
    ParseOptions,
    mdast::{AlignKind, Node},
};
use std::{collections::HashMap, ops::Range};

/// A document: its source, its blocks in order, and the link targets its
/// definitions name.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Doc {
    pub(crate) source: String,
    pub(crate) blocks: Vec<Block>,
    pub(crate) links: HashMap<String, Link>,
}

/// A block and the bytes of the source it was read from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Block {
    pub(crate) span: Range<usize>,
    pub(crate) kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Paragraph(Inline),
    Heading {
        level: u8,
        text: Inline,
    },
    Quote(Vec<Block>),
    List {
        ordered: bool,
        start: Option<u32>,
        items: Vec<Item>,
    },
    /// A fenced or indented block, or `$$` math (no language).
    Code {
        code: String,
        lang: Option<String>,
    },
    /// Rows of cells, the head first, each row as many cells as the head;
    /// each cell's Markdown as written beside it.
    Table {
        aligns: Vec<Align>,
        rows: Vec<Vec<Inline>>,
        written: Vec<Vec<String>>,
    },
    Rule,
    /// A link definition: draws nothing, names a target.
    Definition,
    /// Anything else the parser makes: draws nothing.
    Unknown,
}

/// One entry of a list, `checked` set for a task.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub(crate) checked: Option<bool>,
    pub(crate) spread: bool,
    pub(crate) blocks: Vec<Block>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Align {
    #[default]
    None,
    Left,
    Center,
    Right,
}

/// Words with their marks: each mark covers a byte range of `text` and the
/// ranges never overlap. An image stands at a byte offset of `text`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Inline {
    pub(crate) text: String,
    pub(crate) marks: Vec<(Range<usize>, Mark)>,
    pub(crate) images: Vec<(usize, Image)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Mark {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) strike: bool,
    pub(crate) code: bool,
    pub(crate) link: Option<Link>,
}

/// Where a link goes. A reference names a definition, looked up when drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Link {
    pub(crate) url: String,
    pub(crate) title: Option<String>,
    pub(crate) reference: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Image {
    pub(crate) url: String,
    pub(crate) title: Option<String>,
    pub(crate) alt: String,
    /// The link the image stands in, if any.
    pub(crate) link: Option<Link>,
}

fn options(math: bool) -> ParseOptions {
    let mut options = ParseOptions::gfm();
    options.constructs.frontmatter = false;
    options.constructs.math_text = math;
    options.constructs.math_flow = math;
    options
}

impl Doc {
    /// `source`, read whole.
    pub(crate) fn parse(source: &str) -> Result<Self, String> {
        let mut doc = Self::default();
        doc.append(source)?;
        Ok(doc)
    }

    /// `more` added at the end: the last block is read again with it, every
    /// block before it kept as it was.
    pub(crate) fn append(&mut self, more: &str) -> Result<(), String> {
        let from = self.blocks.last().map_or(0, |block| block.span.start);
        let mut source = std::mem::take(&mut self.source);
        source.push_str(more);
        let read = read(&source[from..], from, &mut self.links);
        self.source = source;
        let blocks = read?;
        self.blocks.pop();
        self.blocks.extend(blocks);
        Ok(())
    }

    /// The words of every block, as a copy of the whole takes them.
    pub(crate) fn text(&self) -> String {
        let mut text = String::new();
        for block in &self.blocks {
            block.push_text(&mut text);
        }
        text
    }
}

impl Block {
    /// This block's words, each line ended: no list marks, no fences, a
    /// table's cells joined by a space and one more line after the table.
    pub(crate) fn push_text(&self, out: &mut String) {
        let line = |out: &mut String, text: &str| {
            if !text.is_empty() {
                out.push_str(text);
                out.push('\n');
            }
        };
        match &self.kind {
            Kind::Paragraph(text) | Kind::Heading { text, .. } => line(out, &text.text),
            Kind::Code { code, .. } => line(out, code),
            Kind::Quote(blocks) => {
                let mut inner = String::new();
                for block in blocks {
                    block.push_text(&mut inner);
                }
                line(out, &inner);
            }
            Kind::List { items, .. } => {
                for item in items {
                    for block in &item.blocks {
                        block.push_text(out);
                    }
                }
            }
            Kind::Table { rows, .. } => {
                let mut inner = String::new();
                for row in rows {
                    let cells: Vec<&str> = row.iter().map(|cell| cell.text.as_str()).collect();
                    line(&mut inner, &cells.join(" "));
                }
                line(out, &inner);
            }
            Kind::Rule | Kind::Definition | Kind::Unknown => {}
        }
    }
}

/// `text`, which starts at `offset` of the whole source, read into blocks.
fn read(
    text: &str,
    offset: usize,
    links: &mut HashMap<String, Link>,
) -> Result<Vec<Block>, String> {
    let root = markdown::to_mdast(text, &options(true)).map_err(|e| e.to_string())?;
    let mut reader = Reader {
        text,
        offset,
        links,
    };
    Ok(root
        .children()
        .map(|children| children.iter().map(|node| reader.block(node)).collect())
        .unwrap_or_default())
}

struct Reader<'a> {
    text: &'a str,
    offset: usize,
    links: &'a mut HashMap<String, Link>,
}

impl Reader<'_> {
    fn span(&self, node: &Node) -> Range<usize> {
        node.position().map_or(0..0, |at| {
            self.offset + at.start.offset..self.offset + at.end.offset
        })
    }

    /// A table cell's Markdown as written: its pipes and the blanks around
    /// it dropped.
    fn written(&self, cell: &Node) -> String {
        let span = self.span(cell);
        let at = span.start - self.offset..span.end - self.offset;
        let text = self.text[at].trim();
        let text = text.strip_prefix('|').unwrap_or(text);
        let text = match text.strip_suffix('|') {
            Some(rest) if !rest.ends_with('\\') => rest,
            _ => text,
        };
        text.trim().to_string()
    }

    fn blocks(&mut self, nodes: &[Node]) -> Vec<Block> {
        nodes.iter().map(|node| self.block(node)).collect()
    }

    fn block(&mut self, node: &Node) -> Block {
        let span = self.span(node);
        let kind = match node {
            Node::Paragraph(p) => Kind::Paragraph(self.inline(&p.children)),
            Node::Heading(h) => Kind::Heading {
                level: h.depth,
                text: self.inline(&h.children),
            },
            Node::Blockquote(q) => Kind::Quote(self.blocks(&q.children)),
            Node::List(list) => Kind::List {
                ordered: list.ordered,
                start: list.start,
                items: list
                    .children
                    .iter()
                    .map(|item| match item {
                        Node::ListItem(item) => Item {
                            checked: item.checked,
                            spread: item.spread,
                            blocks: self.blocks(&item.children),
                        },
                        other => Item {
                            checked: None,
                            spread: false,
                            blocks: vec![self.block(other)],
                        },
                    })
                    .collect(),
            },
            Node::Code(code) => Kind::Code {
                code: code.value.clone(),
                lang: code.lang.clone(),
            },
            Node::Math(math) => Kind::Code {
                code: math.value.clone(),
                lang: None,
            },
            Node::Html(html) => {
                let mut words = Inline::default();
                html_words(&html.value, &Mark::default(), &mut words);
                let trimmed = words.text.trim_end_matches(['\n', ' ']).len();
                words.text.truncate(trimmed);
                if words.text.is_empty() && words.images.is_empty() {
                    Kind::Unknown
                } else {
                    Kind::Paragraph(words)
                }
            }
            Node::ThematicBreak(_) => Kind::Rule,
            Node::Table(table) => {
                let aligns: Vec<Align> = table
                    .align
                    .iter()
                    .map(|align| match align {
                        AlignKind::Left => Align::Left,
                        AlignKind::Center => Align::Center,
                        AlignKind::Right => Align::Right,
                        AlignKind::None => Align::None,
                    })
                    .collect();
                let mut written = Vec::new();
                let rows = table
                    .children
                    .iter()
                    .filter_map(|row| match row {
                        Node::TableRow(row) => {
                            let (mut cells, mut sources): (Vec<Inline>, Vec<String>) = row
                                .children
                                .iter()
                                .filter_map(|cell| match cell {
                                    Node::TableCell(inner) => {
                                        Some((self.inline(&inner.children), self.written(cell)))
                                    }
                                    _ => None,
                                })
                                .unzip();
                            cells.resize_with(aligns.len(), Inline::default);
                            sources.resize_with(aligns.len(), String::new);
                            written.push(sources);
                            Some(cells)
                        }
                        _ => None,
                    })
                    .collect();
                Kind::Table {
                    aligns,
                    rows,
                    written,
                }
            }
            Node::FootnoteDefinition(def) => {
                let mut text = Inline::default();
                let italic = Mark {
                    italic: true,
                    ..Mark::default()
                };
                text.push(&format!("[{}]: ", def.identifier), &italic);
                self.walk(&def.children, &Mark::default(), &mut text);
                Kind::Paragraph(text)
            }
            Node::Definition(def) => {
                self.links.insert(
                    def.identifier.clone(),
                    Link {
                        url: def.url.clone(),
                        title: def.title.clone(),
                        reference: Some(def.identifier.clone()),
                    },
                );
                Kind::Definition
            }
            _ => Kind::Unknown,
        };
        Block { span, kind }
    }

    fn inline(&mut self, nodes: &[Node]) -> Inline {
        let mut out = Inline::default();
        self.walk(nodes, &Mark::default(), &mut out);
        out
    }

    fn walk(&mut self, nodes: &[Node], mark: &Mark, out: &mut Inline) {
        for node in nodes {
            self.leaf(node, mark, out);
        }
    }

    fn leaf(&mut self, node: &Node, mark: &Mark, out: &mut Inline) {
        let with = |change: &dyn Fn(&mut Mark)| {
            let mut mark = mark.clone();
            change(&mut mark);
            mark
        };
        match node {
            // A soft break inside a paragraph reads as a space, the carriage
            // return of a CRLF line with it.
            Node::Text(text) => out.push(
                &text.value.replace("\r\n", " ").replace(['\n', '\r'], " "),
                mark,
            ),
            Node::Paragraph(p) => self.walk(&p.children, mark, out),
            Node::Emphasis(e) => self.walk(&e.children, &with(&|m| m.italic = true), out),
            Node::Strong(s) => self.walk(&s.children, &with(&|m| m.bold = true), out),
            Node::Delete(d) => self.walk(&d.children, &with(&|m| m.strike = true), out),
            Node::InlineCode(code) => out.push(&code.value, &with(&|m| m.code = true)),
            Node::Link(link) => {
                let target = Link {
                    url: link.url.clone(),
                    title: link.title.clone(),
                    reference: None,
                };
                self.walk(
                    &link.children,
                    &with(&|m| m.link = Some(target.clone())),
                    out,
                );
            }
            Node::LinkReference(link) => {
                let target = Link {
                    url: String::new(),
                    title: link.label.clone(),
                    reference: Some(link.identifier.clone()),
                };
                self.walk(
                    &link.children,
                    &with(&|m| m.link = Some(target.clone())),
                    out,
                );
            }
            Node::Image(image) => out.images.push((
                out.text.len(),
                Image {
                    url: image.url.clone(),
                    title: image.title.clone(),
                    alt: image.alt.clone(),
                    link: mark.link.clone(),
                },
            )),
            Node::Break(_) => out.push("\n", mark),
            Node::InlineMath(math) => {
                let literal = self
                    .text
                    .get(self.span(node).start - self.offset..self.span(node).end - self.offset)
                    .unwrap_or(&math.value)
                    .to_string();
                match prose(&literal) {
                    Some(children) => self.walk(&children, mark, out),
                    None => out.push(&literal, mark),
                }
            }
            Node::Html(html) => html_words(&html.value, mark, out),
            Node::FootnoteReference(note) => out.push(
                &format!("[{}]", note.identifier),
                &with(&|m| m.italic = true),
            ),
            _ => {}
        }
    }
}

/// What two dollar signs held, read again as prose when it holds any markup:
/// "$5 and *ten* $" keeps its emphasis. None when it reads as plain words.
fn prose(literal: &str) -> Option<Vec<Node>> {
    let markup = literal.bytes().any(|byte| {
        matches!(
            byte,
            b'<' | b'*' | b'_' | b'[' | b'`' | b'~' | b'\\' | b'!' | b'&'
        )
    }) || literal.contains("://")
        || literal.contains("www.");
    if !markup {
        return None;
    }
    let Ok(Node::Root(mut root)) = markdown::to_mdast(literal, &options(false)) else {
        return None;
    };
    let [Node::Paragraph(paragraph)] = root.children.as_mut_slice() else {
        return None;
    };
    if paragraph
        .children
        .iter()
        .all(|child| matches!(child, Node::Text(_)))
    {
        return None;
    }
    Some(std::mem::take(&mut paragraph.children))
}

/// HTML as its words: tags dropped, a `<br>` or the end of a block tag a
/// line break, an `<img>` an image, runs of blank space one space, the common
/// entities read.
fn html_words(html: &str, mark: &Mark, out: &mut Inline) {
    const BLOCKS: [&str; 16] = [
        "p",
        "div",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "li",
        "tr",
        "ul",
        "ol",
        "table",
        "details",
        "summary",
        "blockquote",
    ];
    let mut rest = html;
    let mut words = String::new();
    let flush = |words: &mut String, out: &mut Inline| {
        let text = entities(words);
        let at_line_start = out.text.is_empty() || out.text.ends_with('\n');
        out.push(
            if at_line_start {
                text.trim_start()
            } else {
                &text
            },
            mark,
        );
        words.clear();
    };
    while !rest.is_empty() {
        let Some(open) = rest.find('<') else {
            words.push_str(rest);
            break;
        };
        words.push_str(&rest[..open]);
        rest = &rest[open..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(close) = rest.find('>') else {
            words.push_str(rest);
            break;
        };
        let tag = &rest[1..close];
        rest = &rest[close + 1..];
        let closing = tag.starts_with('/');
        let body = tag.trim_start_matches('/').trim_end_matches('/');
        let name_len = body
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(body.len());
        let name = body[..name_len].to_ascii_lowercase();
        if name.is_empty() {
            words.push('<');
            words.push_str(tag);
            words.push('>');
            continue;
        }
        let attrs = &body[name_len..];
        if name == "br" || (closing && BLOCKS.contains(&name.as_str())) {
            flush(&mut words, out);
            if !out.text.is_empty() && !out.text.ends_with('\n') {
                out.push("\n", mark);
            }
        } else if name == "img"
            && let Some(url) = attribute(attrs, "src")
        {
            flush(&mut words, out);
            out.images.push((
                out.text.len(),
                Image {
                    url: entities(url),
                    title: attribute(attrs, "title").map(entities),
                    alt: attribute(attrs, "alt").map(entities).unwrap_or_default(),
                    link: mark.link.clone(),
                },
            ));
        }
    }
    flush(&mut words, out);
}

/// The value of `name` among a tag's attributes, quoted or not.
fn attribute<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = attrs;
    while let Some(at) = rest.find(|c: char| c.is_ascii_alphabetic()) {
        rest = &rest[at..];
        let key_len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or(rest.len());
        let key = &rest[..key_len];
        rest = rest[key_len..].trim_start();
        let Some(after) = rest.strip_prefix('=') else {
            continue;
        };
        let after = after.trim_start();
        let (value, tail) = match after.chars().next() {
            Some(quote @ ('"' | '\'')) => {
                let inner = &after[1..];
                let end = inner.find(quote).unwrap_or(inner.len());
                (&inner[..end], inner.get(end + 1..).unwrap_or(""))
            }
            _ => {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                (&after[..end], &after[end..])
            }
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
        rest = tail;
    }
    None
}

/// Blank runs as one space and the common entities read.
fn entities(text: &str) -> String {
    let spaced = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let spaced = if text.starts_with(char::is_whitespace) && !spaced.is_empty() {
        format!(" {spaced}")
    } else {
        spaced
    };
    let spaced = if text.ends_with(char::is_whitespace) && !spaced.trim().is_empty() {
        format!("{spaced} ")
    } else {
        spaced
    };
    spaced
        .replace("&nbsp;", "\u{a0}")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

impl Inline {
    fn push(&mut self, text: &str, mark: &Mark) {
        if text.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(text);
        if *mark != Mark::default() {
            match self.marks.last_mut() {
                Some((range, last)) if range.end == start && last == mark => {
                    range.end = self.text.len();
                }
                _ => self.marks.push((start..self.text.len(), mark.clone())),
            }
        }
    }
}

#[cfg(test)]
mod tests;
