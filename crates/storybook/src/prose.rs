//! Markdown samples, one of each kind of block, as onehand draws them.

use crate::layout::{AROUND, SECTION_SIDES, page_at_least, titled};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Rems,
    Styled as _, div, rems,
};
use onehand_ui::{Layout as _, MarkdownStyle, markdown, meta_line};

/// The samples' column.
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

/// The chat's setting: a document's, a table's cells a step tighter.
fn chat(rem: Pixels) -> MarkdownStyle {
    MarkdownStyle::document(rem).table_cell(gpui::StyleRefinement::default().py_1p5().px_3())
}

/// What stands under a table: how many rows it hands on.
fn under(rows: usize, cx: &App) -> AnyElement {
    meta_line(format!("{rows} rows under the head"), cx)
}

fn sample(id: usize, text: &str, style: MarkdownStyle) -> AnyElement {
    let drawn = markdown(("prose", id), text.to_string())
        .style(style)
        .table_actions(|table, _, cx| under(table.rows, cx));
    div()
        .debug_selector(move || format!("prose-{id}"))
        .w(COLUMN_W)
        .child(drawn)
        .into_any_element()
}

/// The titles of the page's sections, in order: a sample's index is its own.
#[cfg(test)]
pub(crate) fn titles() -> impl Iterator<Item = &'static str> {
    SAMPLES
        .iter()
        .map(|(title, _)| *title)
        .chain(["Tables, as the chat sets them"])
}

/// Each sample as a document is set, an issue's text and a Markdown file's,
/// then the tables in the chat's setting. `rem` is the one the page is drawn
/// at, its zoom counted in, which the headings are stepped from.
pub(crate) fn prose(rem: Pixels, cx: &App) -> AnyElement {
    let mut sections: Vec<AnyElement> = SAMPLES
        .iter()
        .enumerate()
        .map(|(id, (title, text))| {
            titled(
                title,
                "As an issue and a Markdown file are set",
                sample(id, text, MarkdownStyle::document(rem)),
                cx,
            )
        })
        .collect();
    let (_, tables) = SAMPLES[SAMPLES.len() - 1];
    sections.push(titled(
        "Tables, as the chat sets them",
        "Cells a step tighter",
        sample(SAMPLES.len(), tables, chat(rem)),
        cx,
    ));
    page_at_least(
        "Markdown",
        "One sample of each kind of block, as the chat and the Workbench draw it",
        // The samples keep their column, so the page holds it and the
        // section around it.
        rems(COLUMN_W.0 + SECTION_SIDES.0),
        Some(rems(COLUMN_W.0 + AROUND.0)),
        div().v_flex().gap_6().children(sections),
        cx,
    )
}
