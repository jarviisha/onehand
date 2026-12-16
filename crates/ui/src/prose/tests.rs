use super::markdown;
use gpui::{Context, IntoElement, ParentElement as _, Render, TestAppContext, Window, div};
use std::sync::{Arc, Mutex};

/// Each code block the corner was handed: its code and its language.
type Seen = Arc<Mutex<Vec<(String, Option<String>)>>>;

struct Doc(Seen);

impl Render for Doc {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.0.clone();
        div().child(
            markdown("doc", "```rust\nfn x() {}\n```\n").code_block_actions(move |block, _, _| {
                seen.lock().unwrap().push((
                    block.code.to_string(),
                    block.lang.as_ref().map(|l| l.to_string()),
                ));
                div()
            }),
        )
    }
}

/// A fenced block reaches the caller's corner as its code and the language
/// it names, so a view that puts its own controls there has what it needs.
#[gpui::test]
fn a_code_block_reaches_its_corner_with_its_code_and_language(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let seen = seen.clone();
        |_, _| Doc(seen)
    });
    cx.run_until_parked();
    let seen = seen.lock().unwrap();
    assert!(
        seen.iter()
            .any(|(code, lang)| code.trim() == "fn x() {}" && lang.as_deref() == Some("rust")),
        "{seen:?}"
    );
}

/// The uncapped style lifts a code block's height cap, for a dialog where the
/// block is read whole in a box that scrolls itself.
#[test]
fn the_uncapped_style_lifts_the_height_cap() {
    use gpui::{StyleRefinement, Styled as _, rems};
    let capped = super::MarkdownStyle::unedged().code_block(
        StyleRefinement::default()
            .max_h(rems(22.5))
            .overflow_hidden(),
    );
    assert!(capped.code_block.max_size.height.is_some());
    let style = capped.uncapped();
    assert_eq!(style.code_block.max_size.height, None);
    assert_eq!(style.code_block.overflow.y, None);
}

/// Our style reaches the library's view as the library's own builders made
/// it, while that view still draws.
#[test]
fn the_style_reaches_the_library_as_its_own_builders_made_it() {
    use gpui::{HighlightStyle, StyleRefinement, Styled as _, px, rems};
    use gpui_component::text::TextViewStyle;
    let block = StyleRefinement::default().p_3().border_0();
    let cell = StyleRefinement::default().px_3();
    let code = HighlightStyle {
        background_color: Some(gpui::transparent_black()),
        ..Default::default()
    };
    let ours = super::MarkdownStyle::document(px(15.))
        .paragraph_gap(rems(0.5))
        .code_block(block.clone())
        .inline_code(code)
        .table(cell.clone())
        .table_cell(cell.clone());
    let mut theirs = TextViewStyle::default()
        .code_block(StyleRefinement::default().border_0())
        .heading_font_size(|level, rem| rem * crate::tokens::doc_heading(level).0)
        .paragraph_gap(rems(0.5))
        .code_block(block)
        .inline_code(code)
        .table(cell.clone())
        .table_cell(cell);
    theirs.heading_base_font_size = px(15.);
    assert!(ours.library() == theirs);
    assert!(
        super::MarkdownStyle::unedged().library()
            == TextViewStyle::default().code_block(StyleRefinement::default().border_0())
    );
}
