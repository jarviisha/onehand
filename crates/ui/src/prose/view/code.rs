//! A block of code in Markdown: on its fill, coloured by the language it
//! names, its lines wrapping, the caller's controls in its top right.

use super::{At, Block, Frame, gapped};
use crate::prose::inline::{Highlight, Words};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Refineable as _, RenderOnce, SharedString, Styled as _, Window, div, px, relative,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{Hash as _, Hasher as _},
    ops::Range,
    rc::Rc,
    sync::Arc,
};

/// What stands in each code block's corner.
pub(crate) type CodeActions =
    Arc<dyn Fn(&crate::prose::CodeBlock, &mut Window, &mut App) -> AnyElement>;

/// A code block's room above and below its code.
const CODE_BLOCK_PAD_Y: Pixels = px(14.);
/// A code block's text size unless its style sets one: gpui-component 0.8.0's.
const CODE_BLOCK_TEXT: Pixels = px(13.);
/// A code block's line height, as a share of its size.
const CODE_BLOCK_LINE: f32 = 1.6;
/// The most code blocks whose colours are kept.
const KEPT_HIGHLIGHTS: usize = 256;

type Coloured = Rc<Vec<(Range<usize>, gpui::HighlightStyle)>>;

thread_local! {
    static HIGHLIGHTS: RefCell<HashMap<u64, Coloured>> = RefCell::new(HashMap::new());
}

/// `code`'s colours in `lang`, kept by its text, language and whether the
/// palette is dark (each mode's code colours are fixed) so a block drawn
/// again each frame is read once; none without a language.
pub(super) fn coloured(
    lang: Option<&str>,
    code: &str,
    syntax: &crate::palette::Syntax,
    dark: bool,
) -> Coloured {
    let Some(lang) = lang else {
        return Rc::default();
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (lang, code, dark).hash(&mut hasher);
    let key = hasher.finish();
    HIGHLIGHTS.with(|kept| {
        let mut kept = kept.borrow_mut();
        if let Some(found) = kept.get(&key) {
            return found.clone();
        }
        // ponytail: dropped whole when full; keep the most recent if long
        // sessions show a stall each time it empties.
        if kept.len() >= KEPT_HIGHLIGHTS {
            kept.clear();
        }
        let found: Coloured = Rc::new(crate::highlight::highlight(lang, code, syntax));
        kept.insert(key, found.clone());
        found
    })
}

/// The caller's corner for one code block, asked for as it is drawn.
#[derive(IntoElement)]
struct Corner(CodeActions, crate::prose::CodeBlock);

impl RenderOnce for Corner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        (self.0)(&self.1, window, cx)
    }
}

impl Frame {
    /// A block of code on its fill, coloured by its language, its lines
    /// wrapping, the caller's corner in its top right.
    pub(super) fn code(&self, block: &Block, code: &str, lang: Option<&str>, at: At) -> AnyElement {
        let colours = coloured(lang, code, &self.syntax, self.dark);
        let highlights = colours
            .iter()
            .map(|(range, style)| {
                (
                    range.clone(),
                    Highlight {
                        style: *style,
                        family: None,
                        scale: None,
                    },
                )
            })
            .collect();
        let mut drawn = div()
            .w_full()
            .min_w_0()
            .px_4()
            .pt(CODE_BLOCK_PAD_Y)
            .pb(CODE_BLOCK_PAD_Y)
            .bg(self.code_fill)
            .border_1()
            .border_color(self.border)
            .font_family(self.inks.mono.clone())
            .text_size(CODE_BLOCK_TEXT)
            .line_height(relative(CODE_BLOCK_LINE))
            .relative()
            .rounded(self.corner);
        drawn.style().refine(&self.style.code_block);
        let drawn = drawn.child(Words::new(
            SharedString::from(code.to_string()),
            highlights,
            Vec::new(),
            None,
            self.selectable,
        ));
        let drawn = match &self.code_actions {
            Some(actions) => drawn
                .id(("codeblock", block.span.start))
                .child(
                    div()
                        .id("actions")
                        .absolute()
                        .top_2()
                        .right_2()
                        .bg(self.code_fill)
                        .rounded(self.corner)
                        .child(Corner(
                            actions.clone(),
                            crate::prose::CodeBlock {
                                code: code.to_string().into(),
                                lang: lang.map(|lang| lang.to_string().into()),
                            },
                        )),
                )
                .into_any_element(),
            None => drawn.into_any_element(),
        };
        gapped(drawn, self.gap(at.last))
    }
}
