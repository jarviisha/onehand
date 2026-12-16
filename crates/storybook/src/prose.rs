//! Markdown drawn twice, the library's view beside onehand's own, so the
//! two can be told apart block by block until onehand's draws all Markdown.

use crate::layout::{page_at_least, state, titled};
use gpui::{AnyElement, App, IntoElement, ParentElement as _, Rems, Styled as _, div, rems};
use onehand_ui::{Layout as _, MarkdownStyle, markdown, markdown_ours, meta_line};

/// Each view's column.
const COLUMN_W: Rems = rems(26.);

/// What each sample shows, and its Markdown.
const SAMPLES: &[(&str, &str)] = &[
    (
        "Paragraphs and marks",
        "One paragraph of words.\n\nAnother, *with* **marks**, ~~struck~~ and a [link](https://example.com) that runs on long enough to wrap.\n\nRun `cargo test` then `make fmt`, and a `very_long_identifier_with_no_break_in_it_at_all` alone.\n\nTiếng Việt có dấu: những đoạn văn dài được gói lại khi hộp hẹp hơn chữ.\n",
    ),
    (
        "Headings",
        "# Title\n\nBody under it.\n\n## Section with `code`\n\n### Sub\n\nText.\n\n#### Four\n\n##### Five\n\n###### Six\n\nEnd.\n",
    ),
    (
        "Quotes, lists and tasks",
        "> A quote that runs on long enough to wrap.\n>\n> > Nested quote.\n\n- one\n- two with words enough to wrap past the edge\n  - nested\n    - deeper\n\n1. first\n2. second\n   1. lettered\n\n- [ ] open task\n- [x] done task with words enough to wrap\n",
    ),
    (
        "Rules and code blocks",
        "Above.\n\n---\n\n```rust\nfn main() {\n    println!(\"a line long enough to wrap past the right edge of this box\");\n}\n```\n\n```\nno language\n```\n",
    ),
    (
        "Images",
        "An image alone, at its own size:\n\n![wide](data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='96'%20height='48'%3E%3Crect%20width='96'%20height='48'%20rx='6'%20fill='%23e06c75'/%3E%3C/svg%3E)\n\nWords with ![dot](data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='32'%20height='32'%3E%3Ccircle%20cx='16'%20cy='16'%20r='16'%20fill='%2361afef'/%3E%3C/svg%3E) an image among them, a wide ![wide](data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='96'%20height='48'%3E%3Crect%20width='96'%20height='48'%20rx='6'%20fill='%23e06c75'/%3E%3C/svg%3E) one, and a [![linked](data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='32'%20height='32'%3E%3Ccircle%20cx='16'%20cy='16'%20r='16'%20fill='%2361afef'/%3E%3C/svg%3E)](https://example.com) linked one, then words enough to wrap past the edge of the box.\n\n## A heading ![dot](data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='32'%20height='32'%3E%3Ccircle%20cx='16'%20cy='16'%20r='16'%20fill='%2361afef'/%3E%3C/svg%3E)\n\n| Cell ![dot](data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='32'%20height='32'%3E%3Ccircle%20cx='16'%20cy='16'%20r='16'%20fill='%2361afef'/%3E%3C/svg%3E) | `code` ![dot](data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='32'%20height='32'%3E%3Ccircle%20cx='16'%20cy='16'%20r='16'%20fill='%2361afef'/%3E%3C/svg%3E) |\n|---|---|\n| x | y |\n",
    ),
    (
        "Tables",
        "| Left | Centre | Right | None |\n|:--|:-:|--:|---|\n| a | **b** | `c` | words enough to wrap past the edge of a column |\n| 1 | 2 |\n\n| a | b | c | d | e | f | g | h |\n|---|---|---|---|---|---|---|---|\n| a cell of many words | another cell of many words | `code` | more words here | and here | and more | still | last cell |\n",
    ),
];

/// The chat's setting: tables that scroll sideways, cells a step tighter.
fn chat() -> MarkdownStyle {
    let mut table = gpui::StyleRefinement::default();
    table.overflow.x = Some(gpui::Overflow::Scroll);
    MarkdownStyle::default()
        .table_cell(gpui::StyleRefinement::default().py_1p5().px_3())
        .table(table)
}

/// What stands under a table in both views: how many rows it hands on.
fn under(rows: usize, cx: &App) -> AnyElement {
    meta_line(format!("{rows} rows under the head"), cx)
}

fn pair(id: usize, text: &str, style: MarkdownStyle, cx: &App) -> AnyElement {
    let theirs = markdown(("prose-theirs", id), text.to_string())
        .style(style.clone())
        .table_actions(|table, _, cx| under(table.rows, cx));
    let ours = markdown_ours(text, style, |table, _, cx| under(table.rows, cx));
    div()
        .h_flex()
        .items_start()
        .gap_6()
        .child(state("library", div().w(COLUMN_W).child(theirs), cx))
        .child(state("ours", div().w(COLUMN_W).child(ours), cx))
        .into_any_element()
}

/// Each sample in the default setting, then the tables in the chat's.
pub(crate) fn prose(cx: &App) -> AnyElement {
    let mut sections: Vec<AnyElement> = SAMPLES
        .iter()
        .enumerate()
        .map(|(id, (title, text))| {
            titled(
                title,
                "The library's view on the left, onehand's on the right",
                pair(id, text, MarkdownStyle::default(), cx),
                cx,
            )
        })
        .collect();
    let (_, tables) = SAMPLES[SAMPLES.len() - 1];
    sections.push(titled(
        "Tables, as the chat sets them",
        "Scrolled sideways, cells a step tighter",
        pair(SAMPLES.len(), tables, chat(), cx),
        cx,
    ));
    page_at_least(
        "Markdown, library and ours",
        "Each sample drawn by the library's view and by onehand's own, side by side, until onehand's draws all Markdown",
        rems(COLUMN_W.0 * 2. + 4.),
        Some(rems(COLUMN_W.0 * 2. + 4. + crate::layout::AROUND.0)),
        div().v_flex().gap_6().children(sections),
        cx,
    )
}
