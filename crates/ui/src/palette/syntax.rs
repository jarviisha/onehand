//! How code is coloured: each name a highlight query captures, its ink and
//! its face. The inks are written with the palette's other values, in
//! `setup`; this holds which name reads which ink, and the faces, which are
//! the same in either mode but for a title's.

use gpui::{FontStyle, FontWeight, HighlightStyle, Hsla};

/// The ink of each captured name a query can give code, `None` where the
/// code keeps the plain ink. A name with no slot of its own falls back to
/// its first part (`function.method` reads `function`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Syntax {
    pub attribute: Option<Hsla>,
    pub boolean: Option<Hsla>,
    pub comment: Option<Hsla>,
    pub comment_doc: Option<Hsla>,
    pub constant: Option<Hsla>,
    pub constructor: Option<Hsla>,
    pub embedded: Option<Hsla>,
    pub function: Option<Hsla>,
    pub keyword: Option<Hsla>,
    pub link_text: Option<Hsla>,
    pub link_uri: Option<Hsla>,
    pub number: Option<Hsla>,
    pub property: Option<Hsla>,
    pub string: Option<Hsla>,
    pub string_escape: Option<Hsla>,
    pub string_regex: Option<Hsla>,
    pub string_special: Option<Hsla>,
    pub string_special_symbol: Option<Hsla>,
    pub tag: Option<Hsla>,
    pub text_code_span: Option<Hsla>,
    pub text_literal: Option<Hsla>,
    pub title: Option<Hsla>,
    pub type_: Option<Hsla>,
    pub variable: Option<Hsla>,
    pub variable_special: Option<Hsla>,
    /// A heading's weight in highlighted Markdown, where one is set.
    pub title_weight: Option<FontWeight>,
}

impl Syntax {
    /// How `name` is drawn, or `None` where the code keeps its plain look.
    pub fn style(&self, name: &str) -> Option<HighlightStyle> {
        let ink = |color: Option<Hsla>| {
            color.map(|color| HighlightStyle {
                color: Some(color),
                ..Default::default()
            })
        };
        let face = |color: Option<Hsla>, style: Option<FontStyle>, weight| {
            Some(HighlightStyle {
                color,
                font_style: style,
                font_weight: weight,
                ..Default::default()
            })
        };
        let style = match name {
            "attribute" => ink(self.attribute),
            "boolean" => ink(self.boolean),
            "comment" => ink(self.comment),
            "comment.doc" => ink(self.comment_doc),
            "constant" => ink(self.constant),
            "constructor" => ink(self.constructor),
            "embedded" => ink(self.embedded),
            "emphasis" => face(None, Some(FontStyle::Italic), None),
            // Strong words in highlighted Markdown take the heaviest weight
            // there is, the title's.
            "emphasis.strong" => face(None, None, Some(crate::tokens::TITLE_WEIGHT)),
            "function" => ink(self.function),
            "keyword" => ink(self.keyword),
            "link_text" => face(self.link_text, Some(FontStyle::Normal), None),
            "link_uri" => face(self.link_uri, Some(FontStyle::Italic), None),
            "number" => ink(self.number),
            "property" => ink(self.property),
            "string" => ink(self.string),
            "string.escape" => ink(self.string_escape),
            "string.regex" => ink(self.string_regex),
            "string.special" => ink(self.string_special),
            "string.special.symbol" => ink(self.string_special_symbol),
            "tag" => ink(self.tag),
            "text.code.span" => ink(self.text_code_span),
            "text.literal" => ink(self.text_literal),
            "title" => match self.title_weight {
                Some(weight) => face(self.title, None, Some(weight)),
                None => ink(self.title),
            },
            "type" => ink(self.type_),
            "variable" => ink(self.variable),
            "variable.special" => ink(self.variable_special),
            _ => None,
        };
        match (style, name.split_once('.')) {
            (Some(style), _) => Some(style),
            (None, Some((first, _))) => self.style(first),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
impl Syntax {
    /// The library's syntax colours read into our slots, to check they agree.
    pub(super) fn of(colors: &gpui_component::highlighter::SyntaxColors) -> Self {
        let ink = |name: &str| colors.style(name).and_then(|style| style.color);
        Self {
            attribute: ink("attribute"),
            boolean: ink("boolean"),
            comment: ink("comment"),
            comment_doc: ink("comment.doc"),
            constant: ink("constant"),
            constructor: ink("constructor"),
            embedded: ink("embedded"),
            function: ink("function"),
            keyword: ink("keyword"),
            link_text: ink("link_text"),
            link_uri: ink("link_uri"),
            number: ink("number"),
            property: ink("property"),
            string: ink("string"),
            string_escape: ink("string.escape"),
            string_regex: ink("string.regex"),
            string_special: ink("string.special"),
            string_special_symbol: ink("string.special.symbol"),
            tag: ink("tag"),
            text_code_span: ink("text.code.span"),
            text_literal: ink("text.literal"),
            title: ink("title"),
            type_: ink("type"),
            variable: ink("variable"),
            variable_special: ink("variable.special"),
            title_weight: colors.style("title").and_then(|style| style.font_weight),
        }
    }
}
