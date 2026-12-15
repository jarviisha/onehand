//! The languages code is highlighted in: each name and its aliases, its
//! grammar, and the queries that say what its nodes are. A query is compiled
//! the first time its language is asked for, then kept for the run.

use std::sync::{Arc, OnceLock};
use tree_sitter::Query;

/// One language's grammar and queries.
pub(super) struct Language {
    /// Its name, as a highlighter reports it and an injection names it.
    pub(super) name: &'static str,
    grammar: fn() -> tree_sitter::Language,
    highlights: &'static str,
    injections: &'static str,
    locals: &'static str,
    compiled: OnceLock<Option<Compiled>>,
}

/// A language's queries, compiled.
pub(super) struct Compiled {
    pub(super) grammar: tree_sitter::Language,
    /// What the language's own text is drawn by: its locals and highlights,
    /// in that order, as one query (the injection patterns come first and
    /// are switched off, so a capture's pattern order is kept).
    pub(super) highlights: Query,
    /// Where other languages stand in it, if anywhere.
    pub(super) injections: Option<Injections>,
    /// The highlights alone, for this language standing inside another.
    pub(super) injected: Arc<Query>,
}

/// An injection query and the captures it marks its places with.
pub(super) struct Injections {
    pub(super) query: Query,
    pub(super) content: Option<u32>,
    pub(super) language: Option<u32>,
}

macro_rules! query {
    ($path:literal) => {
        include_str!(concat!("queries/", $path, ".scm"))
    };
}

const fn language(
    name: &'static str,
    grammar: fn() -> tree_sitter::Language,
    highlights: &'static str,
    injections: &'static str,
    locals: &'static str,
) -> Language {
    Language {
        name,
        grammar,
        highlights,
        injections,
        locals,
        compiled: OnceLock::new(),
    }
}

static LANGUAGES: [Language; 13] = [
    language(
        "json",
        || tree_sitter_json::LANGUAGE.into(),
        query!("json/highlights"),
        "",
        "",
    ),
    language(
        "markdown",
        || tree_sitter_md::LANGUAGE.into(),
        query!("markdown/highlights"),
        query!("markdown/injections"),
        "",
    ),
    language(
        "markdown_inline",
        || tree_sitter_md::INLINE_LANGUAGE.into(),
        query!("markdown_inline/highlights"),
        "",
        "",
    ),
    language(
        "toml",
        || tree_sitter_toml_ng::LANGUAGE.into(),
        tree_sitter_toml_ng::HIGHLIGHTS_QUERY,
        "",
        "",
    ),
    language(
        "yaml",
        || tree_sitter_yaml::LANGUAGE.into(),
        tree_sitter_yaml::HIGHLIGHTS_QUERY,
        "",
        "",
    ),
    language(
        "rust",
        || tree_sitter_rust::LANGUAGE.into(),
        query!("rust/highlights"),
        query!("rust/injections"),
        "",
    ),
    language(
        "go",
        || tree_sitter_go::LANGUAGE.into(),
        query!("go/highlights"),
        "",
        "",
    ),
    language(
        "javascript",
        || tree_sitter_javascript::LANGUAGE.into(),
        query!("javascript/highlights"),
        query!("javascript/injections"),
        tree_sitter_javascript::LOCALS_QUERY,
    ),
    language(
        "python",
        || tree_sitter_python::LANGUAGE.into(),
        tree_sitter_python::HIGHLIGHTS_QUERY,
        "",
        "",
    ),
    language(
        "bash",
        || tree_sitter_bash::LANGUAGE.into(),
        tree_sitter_bash::HIGHLIGHT_QUERY,
        "",
        "",
    ),
    language(
        "html",
        || tree_sitter_html::LANGUAGE.into(),
        query!("html/highlights"),
        query!("html/injections"),
        "",
    ),
    language(
        "css",
        || tree_sitter_css::LANGUAGE.into(),
        tree_sitter_css::HIGHLIGHTS_QUERY,
        "",
        "",
    ),
    language(
        "typescript",
        || tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        query!("typescript/highlights"),
        query!("javascript/injections"),
        tree_sitter_typescript::LOCALS_QUERY,
    ),
];

/// tsx takes TypeScript's grammar for JSX and the grammar crate's own
/// highlights alone, with no injections.
static TSX: Language = language(
    "tsx",
    || tree_sitter_typescript::LANGUAGE_TSX.into(),
    tree_sitter_typescript::HIGHLIGHTS_QUERY,
    "",
    tree_sitter_typescript::LOCALS_QUERY,
);

/// The language `name` names, by its own name or an alias, matched as
/// written: `Rust` names none. Plain text, and anything unknown, is `None`.
pub(super) fn find(name: &str) -> Option<&'static Language> {
    let name = match name {
        "json" | "jsonc" => "json",
        "bash" | "sh" => "bash",
        "css" | "scss" => "css",
        "javascript" | "js" => "javascript",
        "markdown" | "md" | "mdx" => "markdown",
        "markdown_inline" | "markdown-inline" => "markdown_inline",
        "python" | "py" => "python",
        "rust" | "rs" => "rust",
        "typescript" | "ts" => "typescript",
        "yaml" | "yml" => "yaml",
        "tsx" => return Some(&TSX),
        other => other,
    };
    LANGUAGES.iter().find(|language| language.name == name)
}

impl Language {
    /// Its queries, compiled once; `None` if one does not compile against
    /// its grammar, which a test holds never happens.
    pub(super) fn compiled(&self) -> Option<&Compiled> {
        self.compiled
            .get_or_init(|| {
                let grammar = (self.grammar)();
                let source = [self.injections, self.locals, self.highlights].concat();
                let mut highlights = Query::new(&grammar, &source).ok()?;
                let injection_start = self.injections.len();
                for pattern in 0..highlights.pattern_count() {
                    if highlights.start_byte_for_pattern(pattern) < injection_start {
                        highlights.disable_pattern(pattern);
                    }
                }
                let injections = (!self.injections.is_empty())
                    .then(|| Query::new(&grammar, self.injections).ok())
                    .flatten()
                    .map(|query| {
                        let index = |name: &str| {
                            query
                                .capture_names()
                                .iter()
                                .position(|capture| *capture == name)
                                .map(|i| i as u32)
                        };
                        Injections {
                            content: index("injection.content"),
                            language: index("injection.language"),
                            query,
                        }
                    });
                let injected = Arc::new(Query::new(&grammar, self.highlights).ok()?);
                Some(Compiled {
                    grammar,
                    highlights,
                    injections,
                    injected,
                })
            })
            .as_ref()
    }
}

/// Every language, for a test to compile.
#[cfg(test)]
pub(super) fn all() -> impl Iterator<Item = &'static Language> {
    LANGUAGES.iter().chain(std::iter::once(&TSX))
}
