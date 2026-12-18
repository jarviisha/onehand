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

/// Each builder lands on its own part of the style, and a document's
/// headings step from its rem; the unedged style takes the edge off code
/// blocks alone.
#[test]
fn each_builder_sets_its_own_part() {
    use gpui::{HighlightStyle, StyleRefinement, Styled as _, px, rems};
    let block = StyleRefinement::default().p_3().border_0();
    let cell = StyleRefinement::default().px_3();
    let table = StyleRefinement::default().px_1();
    let code = HighlightStyle {
        background_color: Some(gpui::transparent_black()),
        ..Default::default()
    };
    let ours = super::MarkdownStyle::document(px(15.))
        .paragraph_gap(rems(0.5))
        .code_block(block.clone())
        .inline_code(code)
        .table(table.clone())
        .table_cell(cell.clone());
    assert_eq!(ours.paragraph_gap, rems(0.5));
    assert_eq!(ours.heading_rem, Some(px(15.)));
    assert!(ours.code_block == block);
    assert_eq!(ours.inline_code, code);
    assert!(ours.table == table);
    assert!(ours.table_cell == cell);
    let unedged = super::MarkdownStyle::unedged();
    let plain = super::MarkdownStyle::default();
    assert!(unedged.code_block == StyleRefinement::default().border_0());
    assert_eq!(unedged.heading_rem, plain.heading_rem);
    assert!(unedged.table == plain.table && unedged.table_cell == plain.table_cell);
}
