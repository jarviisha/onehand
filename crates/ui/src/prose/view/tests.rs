use super::{Inks, OnLink, View, marks};
use crate::{
    OnLanded as _,
    prose::{MarkdownStyle, doc::Doc},
};
use gpui::{
    Bounds, Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _, TestAppContext,
    Window, div, px, rems,
};
use std::{cell::Cell, rc::Rc, sync::Arc};

type Landed = Rc<Cell<Option<Bounds<Pixels>>>>;

/// The library's view and ours of one text, side by side in one width.
struct Pair {
    text: String,
    style: Option<MarkdownStyle>,
    rem: Pixels,
    text_size: Option<Pixels>,
    width: Pixels,
    theirs: Landed,
    ours: Landed,
}

impl Render for Pair {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.rem);
        let mut theirs = gpui_component::text::TextView::markdown("theirs", self.text.clone())
            .code_block_actions(|_, _, _| gpui::Empty)
            .table_actions(|_, _, _| div().h(px(10.)));
        let mut ours = View::new(Arc::new(Doc::parse(&self.text).unwrap()), None)
            .code_actions(Arc::new(|_, _, _| gpui::Empty.into_any_element()))
            .table_actions(Arc::new(|_, _, _| div().h(px(10.)).into_any_element()));
        if let Some(style) = &self.style {
            theirs = theirs.style(style.library());
            ours = ours.style(style.clone());
        }
        if let Some(size) = self.text_size {
            theirs = theirs.text_size(size);
            ours = ours.text_size(size);
        }
        let (a, b) = (self.theirs.clone(), self.ours.clone());
        div()
            .w(self.width)
            .child(
                div()
                    .on_landed(move |bounds, _, _| a.set(Some(bounds)))
                    .child(theirs),
            )
            .child(
                div()
                    .on_landed(move |bounds, _, _| b.set(Some(bounds)))
                    .child(ours),
            )
    }
}

/// Each block's bottom in both views: the height of the text cut after it.
fn bottoms(
    text: &str,
    style: Option<MarkdownStyle>,
    rem: Pixels,
    text_size: Option<Pixels>,
    cx: &mut TestAppContext,
) -> Vec<(Pixels, Pixels)> {
    bottoms_at(text, style, rem, text_size, px(360.), cx)
}

fn bottoms_at(
    text: &str,
    style: Option<MarkdownStyle>,
    rem: Pixels,
    text_size: Option<Pixels>,
    width: Pixels,
    cx: &mut TestAppContext,
) -> Vec<(Pixels, Pixels)> {
    let doc = Doc::parse(text).unwrap();
    let mut out = Vec::new();
    for block in &doc.blocks {
        let cut = text[..block.span.end].to_string();
        let (theirs, ours) = (Landed::default(), Landed::default());
        let (_, vcx) = cx.add_window_view(|_, _| Pair {
            text: cut,
            style: style.clone(),
            rem,
            text_size,
            width,
            theirs: theirs.clone(),
            ours: ours.clone(),
        });
        vcx.run_until_parked();
        vcx.update(|window, cx| window.draw(cx).clear(cx));
        let (theirs, ours) = (theirs.get().unwrap(), ours.get().unwrap());
        out.push((theirs.size.height, ours.size.height));
        assert_eq!(theirs.size.width, ours.size.width);
    }
    out
}

const SAMPLES: &[&str] = &[
    "One paragraph of words.\n\nAnother, *with* **marks**, ~~struck~~ and a [link](https://a.b) that runs on long enough to wrap twice over in a box this narrow.\n",
    "# Title\n\nBody under it.\n\n## Section\n\n### Sub\n\nText.\n\n#### Four\n\n##### Five\n\n###### Six\n\nEnd.\n",
    "Before.\n\n# One\n## Two straight under\n\nA line\nwith a soft break and a hard  \nbreak.\n",
    "[ref]: https://example.com\n\n# After a definition\n\nUses [ref] and [named][ref].\n",
    "Run `cargo test` then `make fmt` before a commit, and read `docs/rules-and-gotchas.md` when a guard fails on a word it does not know.\n\n## The `View` type\n\nA `very_long_identifier_with_no_break_in_it_at_all_running_past_any_line` alone.\n",
    "Mixed `code` with **bold `code`** and a [`linked`](https://l) span\nover a soft break, a hard  \nbreak, and `mã tiếng Việt` too.\n",
    "> A quote that runs on long enough to wrap in this narrow box, twice over at least.\n>\n> ## A heading in it\n>\n> > Nested quote.\n\nAfter the quote.\n",
    "- one\n- two with words enough to wrap past the edge of this narrow box\n  - nested\n    - deeper\n      - deepest\n        - past the last bullet\n- three\n\n1. first\n2. second\n   1. lettered\n      1. small letter\n\n7. from seven\n8. eight\n\n0. from zero\n",
    "- [ ] open task\n- [x] done task with words enough to wrap past the edge of the box\n  - nested under a task\n- plain\n\n* spread item\n\n* another\n\n  A second paragraph in it.\n\n  > quoted in it\n\n  Then a paragraph after the quote.\n",
    "- # Heading item\n- > quote item\n- ---\n\nText.\n\n---\n\n---\n\n## After rules\n\n---\n\nEnd.\n",
    "```rust\nfn main() {\n    println!(\"a line long enough to wrap past the right edge of this box\");\n}\n```\n\n```\nno language\n```\n\n    indented code\n\n$$\nx^2\n$$\n\n```\n```\n\n- item\n\n  ```json\n  {\"in\": \"a list\"}\n  ```\n\nEnd.\n",
    "| Left | Centre | Right | None |\n|:--|:-:|--:|---|\n| a | **b** | `c` | words enough to wrap past the edge of a column in this box |\n| 1 | 2 |\n\nAfter the table.\n\n| One |\n|---|\n| [link](https://l) and `a_long_code_span_with_no_break` |\n",
    "| a | b | c | d | e | f | g | h |\n|---|---|---|---|---|---|---|---|\n| a cell of many words | another cell of many words | `code` | more words here | and here | and more | still | last cell of words |\n\n- | in | a list |\n  |---|---|\n  | x | y |\n\n> | quoted |\n> |---|\n> | z |\n",
    "Words ![icon](https://example.com/a.png) between words, and a [![linked](https://example.com/b.png)](https://l) image, then words enough to wrap past the edge of the box ![x](https://example.com/c.png) twice.\n\n![alone](https://example.com/d.png)\n\n![one](https://example.com/e.png) ![two](https://example.com/f.png)\n\n# A heading ![h](https://example.com/g.png)\n\nWith `code` and ![i](https://example.com/h.png) **bold ![j](https://example.com/i.png) image** <img src=\"https://example.com/j.png\"> html.\n\n| Cell ![k](https://example.com/k.png) |\n|---|\n| x |\n\nA data image ![d](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAEUlEQVR4nGP8z8DwnwEIGAEAHgcCAaJ5tUwAAAAASUVORK5CYII=) among words.\n",
    "![first](https://example.com/z.png)`code` straight after an image, **![b](https://example.com/y.png)bold** after one.\n",
    "Tiếng Việt có dấu: những đoạn văn dài được gói lại khi hộp hẹp hơn chữ, và tiêu đề cũng vậy.\n\n## Tiêu đề hai\n",
];

/// Paragraphs and headings, inline code among their words or not, quotes,
/// lists, tasks, rules and code blocks stand where the library's view
/// stands them, the chat's code block style among the styles:
/// every block's bottom, at two rems, both palettes, a document's headings
/// and the body's, a caller's text size.
#[gpui::test]
fn blocks_land_where_the_librarys_land(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(crate::init);
    let styles = [
        None,
        Some(MarkdownStyle::unedged()),
        Some(MarkdownStyle::document(px(16.)).paragraph_gap(rems(0.5))),
        Some(
            MarkdownStyle::document(px(16.)).code_block(
                gpui::StyleRefinement::default()
                    .max_h(rems(21.))
                    .overflow_hidden()
                    .p(rems(0.75))
                    .rounded(px(8.))
                    .border_0()
                    .text_size(rems(0.75))
                    .line_height(gpui::relative(1.6)),
            ),
        ),
        Some(
            MarkdownStyle::document(px(16.))
                .table_cell(gpui::StyleRefinement::default().py_1p5().px_3())
                .table(sideways()),
        ),
        Some(
            MarkdownStyle::default()
                .table_cell(gpui::StyleRefinement::default().px_1().whitespace_nowrap())
                .table(sideways()),
        ),
    ];
    for mode in [crate::Mode::Light, crate::Mode::Dark] {
        cx.update(|cx| crate::set_mode(mode, None, cx));
        for rem in [px(16.), px(20.)] {
            for style in &styles {
                for text_size in [None, Some(px(13.))] {
                    for text in SAMPLES {
                        let pairs = bottoms(text, style.clone(), rem, text_size, cx);
                        for (ix, (theirs, ours)) in pairs.iter().enumerate() {
                            assert_eq!(
                                theirs, ours,
                                "block {ix} of {text:?}, {mode:?}, rem {rem:?}, size {text_size:?}, style {style:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// A table that scrolls sideways, as the chat's do.
fn sideways() -> gpui::StyleRefinement {
    let mut table = gpui::StyleRefinement::default();
    table.overflow.x = Some(gpui::Overflow::Scroll);
    table
}

/// Marks take the library's inks and faces: links in the link ink with an
/// underline at 0.4 of it, a reference's target looked up, strong words at
/// the bold weight, code in the mono family on the accent fill unless the
/// style gives its own.
#[gpui::test]
fn marks_take_the_librarys_inks(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    use crate::Paint as _;
    use gpui_component::ActiveTheme as _;
    cx.update(crate::init);
    cx.update(|cx| {
        for mode in [crate::Mode::Light, crate::Mode::Dark] {
            crate::set_mode(mode, None, cx);
            let palette = cx.palette();
            assert_eq!(palette.link, cx.theme().link, "{mode:?}");
            let doc = Doc::parse("**b** [r][x] `c` [u](https://u)\n\n[x]: https://x\n").unwrap();
            let super::Kind::Paragraph(words) = &doc.blocks[0].kind else {
                panic!("{doc:?}");
            };
            let inks = Inks {
                link: palette.link,
                inline_code: gpui::HighlightStyle {
                    background_color: Some(palette.accent),
                    ..Default::default()
                },
                mono: palette.mono_font_family.clone(),
            };
            let (highlights, links) = marks(words, &doc.links, &inks);
            let urls: Vec<&str> = links.iter().map(|(_, url)| url.as_ref()).collect();
            assert_eq!(urls, ["https://x", "https://u"]);
            let style = |text: &str| {
                let at = words.text.find(text).unwrap();
                highlights
                    .iter()
                    .find(|(range, _)| range.start == at)
                    .unwrap()
                    .1
                    .clone()
            };
            assert_eq!(style("b").style.font_weight, Some(gpui::FontWeight::BOLD));
            let link = style("r").style;
            assert_eq!(link.color, Some(palette.link));
            let underline = link.underline.unwrap();
            assert_eq!(underline.color, Some(palette.link.opacity(0.4)));
            assert_eq!(underline.thickness, px(1.));
            let code = style("c");
            assert_eq!(code.family, Some(palette.mono_font_family.clone()));
            assert_eq!(code.style.background_color, Some(palette.accent));
        }
    });
}

struct Linked {
    text: &'static str,
    on_link: OnLink,
    landed: Landed,
}

impl Render for Linked {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let landed = self.landed.clone();
        let doc = Arc::new(Doc::parse(self.text).unwrap());
        div().w(px(360.)).child(
            div()
                .on_landed(move |bounds, _, _| landed.set(Some(bounds)))
                .child(View::new(doc, None).on_link(self.on_link.clone())),
        )
    }
}

/// A release over a link runs the caller's handler with the link's target;
/// a release over plain words runs nothing. Words with inline code or
/// images among them, laid out in pieces, hear it as plain words do, an
/// image standing in a link too.
#[gpui::test]
fn a_release_over_a_link_opens_it(cx: &mut TestAppContext) {
    use std::sync::Mutex;
    cx.update(crate::init);
    for text in [
        "[go](https://go) and plain words after it\n",
        "[go](https://go) and `code` words after it\n",
        "[![go](https://example.com/a.png)](https://go) and words after it\n",
        "[go ![an](https://example.com/a.png)](https://go) and words after it\n",
    ] {
        let opened = Arc::new(Mutex::new(Vec::<String>::new()));
        let landed = Landed::default();
        let (_, vcx) = cx.add_window_view({
            let (opened, landed) = (opened.clone(), landed.clone());
            move |_, _| Linked {
                text,
                on_link: Arc::new(move |url, _, _, _| opened.lock().unwrap().push(url.to_string())),
                landed,
            }
        });
        vcx.run_until_parked();
        let at = landed.get().unwrap().origin;
        vcx.simulate_click(at + gpui::point(px(3.), px(10.)), gpui::Modifiers::none());
        assert_eq!(*opened.lock().unwrap(), ["https://go"], "{text:?}");
        vcx.simulate_click(at + gpui::point(px(300.), px(10.)), gpui::Modifiers::none());
        assert_eq!(opened.lock().unwrap().len(), 1, "{text:?}");
    }
}

/// A code span as long as a line, give or take, wraps where the library's
/// does: set a step smaller and padded, it fits where words as long would
/// not, and a span wider than the line breaks within itself.
#[gpui::test]
fn code_near_the_line_width_wraps_where_the_librarys_does(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(crate::init);
    for rem in [px(16.), px(20.)] {
        for n in 20..64 {
            let text = format!("Go `{}` and then the rest.\n", "c".repeat(n));
            for (ix, (theirs, ours)) in bottoms(&text, None, rem, None, cx).iter().enumerate() {
                assert_eq!(theirs, ours, "block {ix} of {text:?} at rem {rem:?}");
            }
        }
    }
}

/// Quotes, lists, code blocks, tables and images among words step their words in as the library's do: at widths a
/// pixel or so apart, every line breaks where the library's breaks, so the
/// inset, the mark column, its gap and a task's box are the library's.
#[gpui::test]
fn nested_words_wrap_where_the_librarys_do(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(crate::init);
    let text = "> A quote of words that wrap, again and again, as the box narrows.\n\n\
        - An item of words that wrap, again and again, as the box narrows.\n  \
        - A nested item of words that wrap again as the box narrows.\n\n\
        1. A numbered item of words that wrap again as the box narrows.\n\n\
        - [x] A done task of words that wrap again as the box narrows.\n\n\
        ```\nA line of code that wraps, again and again, as the box narrows.\n```\n\n\
        Words with ![an](https://example.com/a.png) image that wrap, again and again, as the box narrows.\n\n\
        | A head | Another head of words |\n|:-:|--:|\n| Cells of words that wrap as the box narrows | `code` and words |\n";
    for rem in [px(16.), px(20.)] {
        for width in (160..400).step_by(3) {
            let width = px(width as f32);
            for (ix, (theirs, ours)) in bottoms_at(text, None, rem, None, width, cx)
                .iter()
                .enumerate()
            {
                assert_eq!(theirs, ours, "block {ix} at {width:?}, rem {rem:?}");
            }
        }
    }
}

/// An item's mark as the library writes it: numbers at the top level or a
/// list counting from zero, capitals one level down, small letters deeper,
/// bullets stepping by depth and holding at the last.
#[test]
fn list_marks_are_the_librarys() {
    use super::list_mark;
    assert_eq!(list_mark(0, None, true, 0), "1.");
    assert_eq!(list_mark(2, Some(7), true, 0), "9.");
    assert_eq!(list_mark(1, Some(0), true, 3), "1.");
    assert_eq!(list_mark(0, None, true, 1), "A.");
    assert_eq!(list_mark(26, None, true, 1), "A.");
    assert_eq!(list_mark(1, Some(3), true, 2), "d.");
    let bullets: Vec<String> = (0..7).map(|d| list_mark(0, None, false, d)).collect();
    assert_eq!(bullets, ["•", "◦", "▪", "‣", "⁃", "⁃", "⁃"]);
}

/// Each code block the corner was asked for: its code and its language.
type Asked = Arc<std::sync::Mutex<Vec<(String, Option<String>)>>>;

struct Cornered(Asked);

impl Render for Cornered {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.0.clone();
        let doc = Arc::new(Doc::parse("```rust\nfn x() {}\n```\n\n```\nplain\n```\n").unwrap());
        div().child(
            View::new(doc, None).code_actions(Arc::new(move |block, _, _| {
                seen.lock().unwrap().push((
                    block.code.to_string(),
                    block.lang.as_ref().map(|lang| lang.to_string()),
                ));
                div().into_any_element()
            })),
        )
    }
}

/// Each code block's corner is asked for with its code and the language it
/// names, so a caller can put its own controls there.
#[gpui::test]
fn a_code_block_hands_its_corner_its_code_and_language(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (_, vcx) = cx.add_window_view({
        let seen = seen.clone();
        |_, _| Cornered(seen)
    });
    vcx.run_until_parked();
    let seen = seen.lock().unwrap();
    assert!(
        seen.contains(&("fn x() {}".to_string(), Some("rust".to_string()))),
        "{seen:?}"
    );
    assert!(seen.contains(&("plain".to_string(), None)), "{seen:?}");
}

/// A block's colours are the highlighter's for its language, read once and
/// kept while its text, language and palette stay; a block naming no
/// language is plain.
#[gpui::test]
fn a_code_blocks_colours_are_read_once(cx: &mut TestAppContext) {
    use crate::Paint as _;
    cx.update(crate::init);
    cx.update(|cx| {
        let syntax = cx.palette().syntax;
        let code = "fn x() { let y = 1; }";
        let first = super::code::coloured(Some("rust"), code, &syntax, false);
        assert_eq!(*first, crate::highlight::highlight("rust", code, &syntax));
        assert!(!first.is_empty());
        assert!(std::rc::Rc::ptr_eq(
            &first,
            &super::code::coloured(Some("rust"), code, &syntax, false)
        ));
        assert!(!std::rc::Rc::ptr_eq(
            &first,
            &super::code::coloured(Some("rust"), code, &syntax, true)
        ));
        assert!(super::code::coloured(None, code, &syntax, false).is_empty());
    });
}

/// Each table the row under it was asked for: its Markdown and its rows.
type Tabled = Arc<std::sync::Mutex<Vec<(String, usize)>>>;

struct Under(Tabled);

impl Render for Under {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.0.clone();
        let doc =
            Arc::new(Doc::parse("| A | _b_ |\n|:-:|--:|\n| x \\| y | `z` |\n| 1 |\n").unwrap());
        div().child(
            View::new(doc, None).table_actions(Arc::new(move |table, _, _| {
                seen.lock()
                    .unwrap()
                    .push((table.markdown.to_string(), table.rows));
                div().into_any_element()
            })),
        )
    }
}

/// The row under each table is asked for with the table written back: each
/// cell as written, the alignments in the line under the head, a short row
/// filled out; and the count of rows under the head.
#[gpui::test]
fn a_table_hands_its_row_its_markdown(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (_, vcx) = cx.add_window_view({
        let seen = seen.clone();
        |_, _| Under(seen)
    });
    vcx.run_until_parked();
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen.first(),
        Some(&(
            "| A | _b_ |\n| :-: | --: |\n| x \\| y | `z` |\n| 1 |  |".to_string(),
            2
        )),
        "{seen:?}"
    );
}

/// An image written as a `data:` URL is read once and kept; one that names
/// no image type, or any other URL, is loaded from where it points, and a
/// `data:` URL that reads as none is not read again.
#[test]
fn a_data_image_is_read_once() {
    use super::image::{source, was_read};
    let url = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAEUlEQVR4nGP8z8DwnwEIGAEAHgcCAaJ5tUwAAAAASUVORK5CYII=";
    let (gpui::ImageSource::Image(first), gpui::ImageSource::Image(again)) =
        (source(url), source(url))
    else {
        panic!("a data URL read as an image");
    };
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(first.format(), gpui::ImageFormat::Png);
    for other in ["data:text/plain;base64,aGk=", "https://example.com/a.png"] {
        assert!(
            matches!(source(other), gpui::ImageSource::Resource(_)),
            "{other}"
        );
    }
    assert!(was_read("data:text/plain;base64,aGk="));
    assert!(!was_read("https://example.com/a.png"));
}

/// A mark's bytes move past the images before it: one starting where an
/// image stands starts after its stand-in, one ending there ends before it,
/// one around it takes it in.
#[test]
fn marks_move_past_the_images_before_them() {
    use super::image::moved;
    let image = |at: usize| {
        (
            at,
            crate::prose::doc::Image {
                url: String::new(),
                title: None,
                alt: String::new(),
                link: None,
            },
        )
    };
    let images = [image(2), image(5)];
    let n = super::super::flow::STAND_IN.len();
    assert_eq!(moved(&images, 0..2), 0..2);
    assert_eq!(moved(&images, 2..4), 2 + n..4 + n);
    assert_eq!(moved(&images, 3..5), 3 + n..5 + n);
    assert_eq!(moved(&images, 1..6), 1..6 + 2 * n);
}

/// The library's scrolling view and ours of one text, side by side, each in
/// a box `height` high.
struct Scrolled {
    theirs: gpui::Entity<gpui_component::text::TextViewState>,
    ours: gpui::Entity<crate::prose::state::Prose>,
    rem: Pixels,
}

const SCROLLED_BOX: Pixels = px(240.);

impl Render for Scrolled {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.rem);
        let ours = self.ours.read(cx);
        let view = View::new(ours.doc.clone(), ours.error.clone()).scrollable(ours.scroll.clone());
        div()
            .w(px(360.))
            .child(
                div().h(SCROLLED_BOX).child(
                    gpui_component::text::TextView::new(&self.theirs)
                        .code_block_actions(|_, _, _| gpui::Empty)
                        .scrollable(true),
                ),
            )
            .child(div().h(SCROLLED_BOX).child(view))
    }
}

type Lists = (gpui::ListState, gpui::ListState);
type Views = (
    gpui::Entity<gpui_component::text::TextViewState>,
    gpui::Entity<crate::prose::state::Prose>,
);

/// Both views of `text` in a new window at `rem`.
fn scrolled<'a>(
    text: &str,
    rem: Pixels,
    cx: &'a mut TestAppContext,
) -> (
    gpui::Entity<Scrolled>,
    &'a mut gpui::VisualTestContext,
    Views,
) {
    use gpui::AppContext as _;
    cx.update(crate::init);
    let views = cx.update(|cx| {
        (
            cx.new(|cx| gpui_component::text::TextViewState::markdown(text, cx)),
            cx.new(|cx| crate::prose::state::Prose::new(text, cx)),
        )
    });
    let (view, vcx) = cx.add_window_view({
        let (theirs, ours) = views.clone();
        move |_, _| Scrolled { theirs, ours, rem }
    });
    (view, vcx, views)
}

/// Both lists once drawn.
fn lists(vcx: &mut gpui::VisualTestContext, (theirs, ours): &Views) -> Lists {
    vcx.run_until_parked();
    vcx.update(|window, cx| window.draw(cx).clear(cx));
    vcx.update(|_, cx| {
        (
            theirs.read(cx).list_state().clone(),
            ours.read(cx).scroll.list.clone(),
        )
    })
}

fn top(list: &gpui::ListState) -> (usize, Pixels) {
    let at = list.logical_scroll_top();
    (at.item_ix, at.offset_in_item)
}

/// Scrolling in its own box, the document's blocks measure as the library's:
/// the same height to scroll through, each block where the library's stands
/// once both scroll the same way, at either rem; an addition keeps the place
/// scrolled to and measures as the library's.
#[gpui::test]
fn a_scrolling_document_scrolls_as_the_librarys(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let text: String = SAMPLES.concat();
    for rem in [px(16.), px(20.)] {
        let (_, vcx, views) = scrolled(&text, rem, cx);
        let (a, b) = lists(vcx, &views);
        assert_eq!(a.item_count(), b.item_count());
        assert_eq!(
            a.max_offset_for_scrollbar(),
            b.max_offset_for_scrollbar(),
            "rem {rem:?}"
        );
        for step in [px(500.), px(700.)] {
            a.scroll_by(step);
            b.scroll_by(step);
            let (a, b) = lists(vcx, &views);
            assert_eq!(top(&a), top(&b), "rem {rem:?}");
            let at = top(&a).0;
            let (theirs, ours) = (
                a.bounds_for_item(at).unwrap(),
                b.bounds_for_item(at).unwrap(),
            );
            assert_eq!(theirs.size, ours.size, "block {at} at rem {rem:?}");
            assert_eq!(
                theirs.origin.y - a.viewport_bounds().origin.y,
                ours.origin.y - b.viewport_bounds().origin.y,
                "block {at} at rem {rem:?}"
            );
        }
        let (count, place) = (b.item_count(), top(&b));
        let more = "\n\nAn addition.\n\n- with\n- a list\n";
        vcx.update(|_, cx| {
            views.0.update(cx, |state, cx| state.push_str(more, cx));
            views.1.update(cx, |prose, cx| prose.push_str(more, cx));
        });
        let (a, b) = lists(vcx, &views);
        assert!(b.item_count() > count);
        assert_eq!(top(&b), place, "rem {rem:?}");
        assert_eq!(a.max_offset_for_scrollbar(), b.max_offset_for_scrollbar());
    }
}

/// A rem changed under a scrolling document measures every block again: it
/// scrolls as far as one drawn at that rem from the start.
#[gpui::test]
fn a_new_rem_measures_the_blocks_again(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let text: String = SAMPLES.concat();
    let (_, vcx, views) = scrolled(&text, px(20.), cx);
    let fresh = lists(vcx, &views);
    let (view, vcx, views) = scrolled(&text, px(16.), cx);
    lists(vcx, &views);
    view.update(vcx, |view, cx| {
        view.rem = px(20.);
        cx.notify();
    });
    let (_, ours) = lists(vcx, &views);
    assert_eq!(
        ours.max_offset_for_scrollbar(),
        fresh.1.max_offset_for_scrollbar()
    );
}

/// A text replaced by one of as many blocks, read at once or behind,
/// measures every block again: it scrolls as far as that text drawn from
/// the start, though the list kept its count.
#[gpui::test]
fn a_replaced_text_measures_the_blocks_again(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let short = "Short.\n\n".repeat(40);
    for words in [12, 40] {
        let long = format!("{}\n\n", "words ".repeat(words)).repeat(40);
        let (_, vcx, views) = scrolled(&long, px(16.), cx);
        let fresh = lists(vcx, &views).1.max_offset_for_scrollbar();
        let (_, vcx, views) = scrolled(&short, px(16.), cx);
        let count = lists(vcx, &views).1.item_count();
        vcx.update(|_, cx| views.1.update(cx, |prose, cx| prose.set_text(&long, cx)));
        let (_, ours) = lists(vcx, &views);
        assert_eq!(ours.item_count(), count);
        assert_eq!(
            ours.max_offset_for_scrollbar(),
            fresh,
            "{words} words a block"
        );
    }
}
