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

/// A table that scrolls sideways, as the chat's do.
fn sideways() -> gpui::StyleRefinement {
    let mut table = gpui::StyleRefinement::default();
    table.overflow.x = Some(gpui::Overflow::Scroll);
    table
}

/// Marks take the palette's inks and the faces gpui-component gave them: links in the ink round them with
/// an underline at 0.4 of it, a reference's target looked up, strong words at
/// the bold weight, code in the mono family on the accent fill unless the
/// style gives its own.
#[gpui::test]
fn marks_take_the_palettes_inks(cx: &mut TestAppContext) {
    use crate::Paint as _;
    cx.update(crate::init);
    cx.update(|cx| {
        for mode in [crate::Mode::Light, crate::Mode::Dark] {
            crate::set_mode(mode, None, cx);
            let palette = cx.palette();
            let doc = Doc::parse("**b** [r][x] `c` [u](https://u)\n\n[x]: https://x\n").unwrap();
            let super::Kind::Paragraph(words) = &doc.blocks[0].kind else {
                panic!("{doc:?}");
            };
            let inks = Inks {
                inline_code: gpui::HighlightStyle {
                    background_color: Some(palette.selected),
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
            for ink in [palette.said, palette.muted_foreground] {
                let round = gpui::TextStyle {
                    color: ink,
                    ..Default::default()
                };
                let runs = crate::prose::inline::runs(words.text.len(), &round, &highlights);
                let linked: Vec<_> = runs
                    .iter()
                    .filter_map(|run| Some((run.color, run.underline?)))
                    .collect();
                assert_eq!(linked.len(), 2);
                for (color, underline) in linked {
                    assert_eq!(color, ink);
                    assert_eq!(underline.color, Some(ink.opacity(0.4)));
                    assert_eq!(underline.thickness, px(1.));
                }
            }
            let code = style("c");
            assert_eq!(code.family, Some(palette.mono_font_family.clone()));
            assert_eq!(code.style.background_color, Some(palette.selected));
        }
    });
}

struct Linked {
    text: &'static str,
    style: MarkdownStyle,
    rem: Pixels,
    on_link: OnLink,
    landed: Landed,
}

impl Render for Linked {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.rem);
        let landed = self.landed.clone();
        let doc = Arc::new(Doc::parse(self.text).unwrap());
        div().w(px(360.)).child(
            div()
                .on_landed(move |bounds, _, _| landed.set(Some(bounds)))
                .child(
                    View::new(doc, None)
                        .style(self.style.clone())
                        .on_link(self.on_link.clone()),
                ),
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
                style: MarkdownStyle::default(),
                rem: px(16.),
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

/// The last column of a table wider than its box is reached by a sideways
/// wheel, at 100% and at 150%, and stays put under a plain one: read by where
/// a link in the last cell can be pressed.
#[gpui::test]
fn a_wide_tables_last_column_is_reached(cx: &mut TestAppContext) {
    use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, TouchPhase, point};
    use std::sync::Mutex;
    const WIDE: &str = "| a | b | c | d | e |\n|---|---|---|---|---|\n| a cell of many words in a row | another cell of many words | a third cell of many words | a fourth cell of many words | [go](https://go) |\n";
    cx.update(crate::init);
    for rem in [px(16.), px(24.)] {
        for style in [
            MarkdownStyle::document(rem),
            MarkdownStyle::unedged().wide_tables_scroll(),
        ] {
            let opened = Arc::new(Mutex::new(0));
            let landed = Landed::default();
            let (_, vcx) = cx.add_window_view({
                let (opened, landed) = (opened.clone(), landed.clone());
                move |_, _| Linked {
                    text: WIDE,
                    style,
                    rem,
                    on_link: Arc::new(move |_, _, _, _| *opened.lock().unwrap() += 1),
                    landed,
                }
            });
            vcx.run_until_parked();
            let table = landed.get().unwrap();
            // Whether a press anywhere on the table finds the link.
            let found = |vcx: &mut gpui::VisualTestContext| {
                *opened.lock().unwrap() = 0;
                // Clear of the bar under the last row, which a press moves.
                for y in (4..table.size.height.as_f32() as usize - 24).step_by(8) {
                    for x in (4..356).step_by(8) {
                        let at = table.origin + point(px(x as f32), px(y as f32));
                        vcx.simulate_click(at, Modifiers::none());
                    }
                }
                *opened.lock().unwrap() > 0
            };
            let wheel = |vcx: &mut gpui::VisualTestContext, x: f32, y: f32| {
                vcx.simulate_event(ScrollWheelEvent {
                    position: table.center(),
                    delta: ScrollDelta::Pixels(point(px(x), px(y))),
                    modifiers: Modifiers::none(),
                    touch_phase: TouchPhase::Moved,
                });
                vcx.run_until_parked();
            };
            assert!(!found(vcx), "the table fits, so this tests nothing");
            wheel(vcx, 0., -2000.);
            assert!(!found(vcx), "a plain wheel moved the table at {rem:?}");
            wheel(vcx, -2000., 0.);
            assert!(found(vcx), "the last column is out of reach at {rem:?}");
        }
    }
}

/// The bar under a table wider than its box, its thumb dragged to the end,
/// brings the last column in.
#[gpui::test]
fn a_wide_table_has_a_bar_to_drag(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, point};
    use std::sync::Mutex;
    cx.update(crate::init);
    let words = "a cell of many words in a row";
    let wide = format!(
        "| a | b | c | d |\n|---|---|---|---|\n| {words} | {words} | {words} | [go](https://go) |\n"
    );
    let opened = Arc::new(Mutex::new(0));
    let landed = Landed::default();
    let (_, vcx) = cx.add_window_view({
        let (opened, landed) = (opened.clone(), landed.clone());
        let text = &*Box::leak(wide.into_boxed_str());
        move |_, _| Linked {
            text,
            style: MarkdownStyle::document(px(16.)),
            rem: px(16.),
            on_link: Arc::new(move |_, _, _, _| *opened.lock().unwrap() += 1),
            landed,
        }
    });
    vcx.run_until_parked();
    let table = landed.get().unwrap();
    let none = Modifiers::none();
    let pressed = |vcx: &mut gpui::VisualTestContext| {
        *opened.lock().unwrap() = 0;
        for x in (4..356).step_by(8) {
            for y in (4..table.size.height.as_f32() as usize - 24).step_by(8) {
                vcx.simulate_click(table.origin + point(px(x as f32), px(y as f32)), none);
            }
        }
        *opened.lock().unwrap() > 0
    };
    assert!(!pressed(vcx), "the table fits, so this tests nothing");
    let on = |x: f32| table.bottom_left() + point(px(x), px(-7.));
    // The bar comes in under the pointer.
    vcx.simulate_mouse_move(on(20.), None, none);
    vcx.run_until_parked();
    vcx.simulate_mouse_down(on(20.), MouseButton::Left, none);
    vcx.simulate_mouse_move(on(200.), MouseButton::Left, none);
    vcx.simulate_mouse_move(on(358.), MouseButton::Left, none);
    vcx.simulate_mouse_up(on(358.), MouseButton::Left, none);
    vcx.run_until_parked();
    assert!(pressed(vcx), "the bar did not bring the last column in");
}

/// A table past its box whose last row is one line holding a link, twice.
struct Two {
    text: &'static str,
    opened: Arc<std::sync::Mutex<Vec<&'static str>>>,
    landed: [Landed; 2],
}

impl Render for Two {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.));
        div()
            .w(px(360.))
            .children(["first", "second"].into_iter().enumerate().map(|(ix, id)| {
                let (opened, landed) = (self.opened.clone(), self.landed[ix].clone());
                let mut view =
                    crate::markdown(id, self.text).style(MarkdownStyle::document(px(16.)));
                view.on_link = Some(Arc::new(move |_, _, _, _| opened.lock().unwrap().push(id)));
                div()
                    .on_landed(move |bounds, _, _| landed.set(Some(bounds)))
                    .child(view)
            }))
    }
}

/// Two views holding the same table scroll apart: a wheel over one leaves
/// the other's last column out of sight. And a press the bar takes, on its
/// track or its thumb, opens no link under its release.
#[gpui::test]
fn a_tables_bar_is_its_own_and_opens_no_link(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, ScrollDelta, ScrollWheelEvent, point};
    cx.update(crate::init);
    let opened = Arc::new(std::sync::Mutex::new(Vec::new()));
    let landed = [Landed::default(), Landed::default()];
    let (_, vcx) = cx.add_window_view({
        let (opened, landed) = (opened.clone(), landed.clone());
        move |_, _| Two {
            text: "| a | b | c | d |\n|---|---|---|---|\n| a cell of many words in a row | a cell of many words in a row | a cell of many words in a row | d |\n| [a link of words](https://go) | b | c | [end](https://end) |\n",
            opened,
            landed,
        }
    });
    vcx.run_until_parked();
    let [first, second] = landed.map(|landed| landed.get().unwrap());
    let none = Modifiers::none();
    let taken = |opened: &std::sync::Mutex<Vec<_>>| std::mem::take(&mut *opened.lock().unwrap());
    // The last row's words, clear of the bar's strip and under it.
    let words = |at: Bounds<Pixels>, x: f32| at.bottom_left() + point(px(x), px(-22.));
    let strip = |at: Bounds<Pixels>, x: f32| at.bottom_left() + point(px(x), px(-12.));
    vcx.simulate_click(words(first, 30.), none);
    assert_eq!(
        taken(&opened),
        ["first"],
        "the link is not where it is pressed"
    );

    // On the track, past the thumb; then the thumb, let go over the link.
    vcx.simulate_mouse_move(strip(first, 340.), None, none);
    vcx.run_until_parked();
    vcx.simulate_click(strip(first, 340.), none);
    vcx.run_until_parked();
    vcx.simulate_mouse_down(strip(first, 320.), MouseButton::Left, none);
    vcx.simulate_mouse_move(strip(first, 30.), MouseButton::Left, none);
    vcx.run_until_parked();
    vcx.simulate_mouse_move(words(first, 30.), MouseButton::Left, none);
    vcx.run_until_parked();
    vcx.simulate_mouse_up(words(first, 30.), MouseButton::Left, none);
    vcx.run_until_parked();
    assert!(taken(&opened).is_empty(), "the bar's release opened a link");
    vcx.simulate_click(words(first, 30.), none);
    assert_eq!(
        taken(&opened),
        ["first"],
        "the bar kept a release not its own"
    );

    vcx.simulate_event(ScrollWheelEvent {
        position: first.center(),
        delta: ScrollDelta::Pixels(point(px(-2000.), px(0.))),
        ..Default::default()
    });
    vcx.run_until_parked();
    vcx.simulate_click(words(second, 30.), none);
    assert_eq!(
        taken(&opened),
        ["second"],
        "one view's wheel moved the other"
    );
}

/// A column as wide as its words keeps them on one line at 150% as at 100%:
/// its cells' sides are measured at the rem they are drawn at.
#[gpui::test]
fn a_documents_table_keeps_its_words_whole_under_zoom(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for rem in [px(16.), px(24.)] {
        let mut at = |cell: &str| {
            let text = format!("| a |\n|---|\n| {cell} |\n");
            let style = Some(MarkdownStyle::document(rem));
            heights(&text, style, rem, None, px(360.), cx)
        };
        assert_eq!(at("8 of them"), at("x"), "the words broke at {rem:?}");
    }
}

/// An item's mark as gpui-component wrote it: numbers at the top level or a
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

const SCROLLED_BOX: Pixels = px(240.);

fn top(list: &gpui::ListState) -> (usize, Pixels) {
    let at = list.logical_scroll_top();
    (at.item_ix, at.offset_in_item)
}

/// A rem changed under a scrolling document measures every block again: it
/// scrolls as far as one drawn at that rem from the start.
#[gpui::test]
fn a_new_rem_measures_the_blocks_again(cx: &mut TestAppContext) {
    let text: String = SAMPLES.concat();
    let (_, vcx, prose) = scrolls(&text, px(20.), cx);
    let fresh = list(vcx, &prose).max_offset_for_scrollbar();
    let (view, vcx, prose) = scrolls(&text, px(16.), cx);
    list(vcx, &prose);
    view.update(vcx, |view, cx| {
        view.rem = px(20.);
        cx.notify();
    });
    assert_eq!(list(vcx, &prose).max_offset_for_scrollbar(), fresh);
}

/// A text replaced by one of as many blocks, read at once or behind,
/// measures every block again: it scrolls as far as that text drawn from
/// the start, though the list kept its count.
#[gpui::test]
fn a_replaced_text_measures_the_blocks_again(cx: &mut TestAppContext) {
    let short = "Short.\n\n".repeat(40);
    for words in [12, 40] {
        let long = format!("{}\n\n", "words ".repeat(words)).repeat(40);
        let (_, vcx, prose) = scrolls(&long, px(16.), cx);
        let fresh = list(vcx, &prose).max_offset_for_scrollbar();
        let (_, vcx, prose) = scrolls(&short, px(16.), cx);
        let count = list(vcx, &prose).item_count();
        vcx.update(|_, cx| prose.update(cx, |prose, cx| prose.set_text(&long, cx)));
        let ours = list(vcx, &prose);
        assert_eq!(ours.item_count(), count);
        assert_eq!(
            ours.max_offset_for_scrollbar(),
            fresh,
            "{words} words a block"
        );
    }
}

/// Our view of one text in one width.
struct One {
    text: String,
    style: Option<MarkdownStyle>,
    rem: Pixels,
    text_size: Option<Pixels>,
    width: Pixels,
    landed: Landed,
}

impl Render for One {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.rem);
        let mut view = View::new(Arc::new(Doc::parse(&self.text).unwrap()), None)
            .code_actions(Arc::new(|_, _, _| gpui::Empty.into_any_element()))
            .table_actions(Arc::new(|_, _, _| div().h(px(10.)).into_any_element()));
        if let Some(style) = &self.style {
            view = view.style(style.clone());
        }
        if let Some(size) = self.text_size {
            view = view.text_size(size);
        }
        let landed = self.landed.clone();
        div().w(self.width).child(
            div()
                .on_landed(move |bounds, _, _| landed.set(Some(bounds)))
                .child(view),
        )
    }
}

/// Each block's bottom: the height of the text cut after it, written as
/// the frozen table writes it.
fn heights(
    text: &str,
    style: Option<MarkdownStyle>,
    rem: Pixels,
    text_size: Option<Pixels>,
    width: Pixels,
    cx: &mut TestAppContext,
) -> String {
    let doc = Doc::parse(text).unwrap();
    let mut out = Vec::new();
    for block in &doc.blocks {
        let landed = Landed::default();
        let (_, vcx) = cx.add_window_view(|_, _| One {
            text: text[..block.span.end].to_string(),
            style: style.clone(),
            rem,
            text_size,
            width,
            landed: landed.clone(),
        });
        vcx.run_until_parked();
        vcx.update(|window, cx| window.draw(cx).clear(cx));
        out.push(format!("{:?}", landed.get().unwrap().size.height / px(1.)));
    }
    out.join(" ")
}

/// The lines of the frozen table under `[name]`. The table was taken from
/// our view while gpui-component's agreed with it exactly, and again when a
/// code block's and a table cell's room above and below came onto the scale.
fn frozen(name: &str) -> Vec<&'static str> {
    let head = format!("[{name}]");
    include_str!("frozen.txt")
        .lines()
        .skip_while(|line| *line != head)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .collect()
}

/// `drawn` is the frozen table's section `name`, line for line.
fn as_frozen(name: &str, drawn: &[String]) {
    let frozen = frozen(name);
    for (drawn, frozen) in drawn.iter().zip(&frozen) {
        assert_eq!(drawn, frozen, "[{name}]");
    }
    assert_eq!(drawn.len(), frozen.len(), "[{name}]");
}

/// The lines where `value` changes along `steps`, each written with its
/// step: the same facts as every step, a tenth the size.
fn breakpoints(head: &str, steps: impl IntoIterator<Item = (String, String)>) -> Vec<String> {
    let mut last = None;
    let mut lines = Vec::new();
    for (step, value) in steps {
        if last.as_ref() != Some(&value) {
            lines.push(format!("{head} {step}: {value}"));
            last = Some(value);
        }
    }
    lines
}

/// `style` with the renderer's own tables, which cut what does not fit: what
/// the frozen table was taken from.
fn cut(style: MarkdownStyle) -> MarkdownStyle {
    style
        .table(gpui::StyleRefinement::default())
        .table_cell(gpui::StyleRefinement::default())
}

/// The styles the blocks are measured in: none, the unedged, a document's,
/// the chat's code block, the chat's table and a tight sideways table; a
/// document's own blocks with the renderer's tables.
fn styles() -> [Option<MarkdownStyle>; 6] {
    [
        None,
        Some(MarkdownStyle::unedged()),
        Some(cut(
            MarkdownStyle::document(px(16.)).paragraph_gap(rems(0.5))
        )),
        Some(cut(MarkdownStyle::document(px(16.)).code_block(
            gpui::StyleRefinement::default()
                .max_h(rems(21.))
                .overflow_hidden()
                .p(rems(0.75))
                .rounded(px(8.))
                .border_0()
                .text_size(rems(0.75))
                .line_height(gpui::relative(1.6)),
        ))),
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
    ]
}

/// Paragraphs and headings, inline code among their words or not, quotes,
/// lists, tasks, rules and code blocks stand where the frozen table stands
/// them, in every style, at two rems, at the body's text size and a
/// caller's: every block's bottom.
#[gpui::test]
fn blocks_land_where_the_table_says(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let mut drawn = Vec::new();
    for rem in [px(16.), px(20.)] {
        for (s, style) in styles().into_iter().enumerate() {
            for text_size in [None, Some(px(13.))] {
                for (t, text) in SAMPLES.iter().enumerate() {
                    let at = heights(text, style.clone(), rem, text_size, px(360.), cx);
                    let size = text_size.map_or("-".into(), |size| format!("{:?}", size / px(1.)));
                    drawn.push(format!(
                        "rem{:?} style{s} size{size} sample{t}: {at}",
                        rem / px(1.)
                    ));
                }
            }
        }
    }
    as_frozen("blocks", &drawn);
}

/// A block measures the same on either page: the palette moves no line.
#[gpui::test]
fn a_block_measures_the_same_on_either_page(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for text in SAMPLES {
        let light = heights(text, None, px(16.), None, px(360.), cx);
        cx.update(|cx| crate::set_mode(crate::Mode::Dark, None, cx));
        let dark = heights(text, None, px(16.), None, px(360.), cx);
        cx.update(|cx| crate::set_mode(crate::Mode::Light, None, cx));
        assert_eq!(light, dark, "{text:?}");
    }
}

/// A code span as long as a line, give or take, wraps where the table
/// says: set a step smaller and padded, it fits where words as long would
/// not, and a span wider than the line breaks within itself.
#[gpui::test]
fn code_near_the_line_width_wraps_where_the_table_says(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let mut drawn = Vec::new();
    for rem in [px(16.), px(20.)] {
        let steps: Vec<_> = (20..64)
            .map(|n| {
                let text = format!("Go `{}` and then the rest.\n", "c".repeat(n));
                (
                    format!("n{n}"),
                    heights(&text, None, rem, None, px(360.), cx),
                )
            })
            .collect();
        drawn.extend(breakpoints(&format!("rem{:?}", rem / px(1.)), steps));
    }
    as_frozen("code", &drawn);
}

/// Quotes, lists, code blocks, tables and images among words step their
/// words in as the table says: at widths a few pixels apart, every line
/// breaks where it says, so the inset, the mark column, its gap and a
/// task's box hold.
#[gpui::test]
fn nested_words_wrap_where_the_table_says(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let text = "> A quote of words that wrap, again and again, as the box narrows.\n\n\
        - An item of words that wrap, again and again, as the box narrows.\n  \
        - A nested item of words that wrap again as the box narrows.\n\n\
        1. A numbered item of words that wrap again as the box narrows.\n\n\
        - [x] A done task of words that wrap again as the box narrows.\n\n\
        ```\nA line of code that wraps, again and again, as the box narrows.\n```\n\n\
        Words with ![an](https://example.com/a.png) image that wrap, again and again, as the box narrows.\n\n\
        | A head | Another head of words |\n|:-:|--:|\n| Cells of words that wrap as the box narrows | `code` and words |\n";
    let mut drawn = Vec::new();
    for rem in [px(16.), px(20.)] {
        let steps: Vec<_> = (160..400)
            .step_by(3)
            .map(|width| {
                let at = heights(text, None, rem, None, px(width as f32), cx);
                (format!("w{width}"), at)
            })
            .collect();
        drawn.extend(breakpoints(&format!("rem{:?}", rem / px(1.)), steps));
    }
    as_frozen("nested", &drawn);
}

/// Our scrolling view of one text, in a box `SCROLLED_BOX` high.
struct Scrolls {
    prose: gpui::Entity<crate::prose::state::Prose>,
    rem: Pixels,
}

impl Render for Scrolls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(self.rem);
        let prose = self.prose.read(cx);
        let view =
            View::new(prose.doc.clone(), prose.error.clone()).scrollable(prose.scroll.clone());
        div().w(px(360.)).child(div().h(SCROLLED_BOX).child(view))
    }
}

/// Our view of `text` in a new window at `rem`.
fn scrolls<'a>(
    text: &str,
    rem: Pixels,
    cx: &'a mut TestAppContext,
) -> (
    gpui::Entity<Scrolls>,
    &'a mut gpui::VisualTestContext,
    gpui::Entity<crate::prose::state::Prose>,
) {
    use gpui::AppContext as _;
    cx.update(crate::init);
    let prose = cx.update(|cx| cx.new(|cx| crate::prose::state::Prose::new(text, cx)));
    let (view, vcx) = cx.add_window_view({
        let prose = prose.clone();
        move |_, _| Scrolls { prose, rem }
    });
    (view, vcx, prose)
}

/// The list once drawn.
fn list(
    vcx: &mut gpui::VisualTestContext,
    prose: &gpui::Entity<crate::prose::state::Prose>,
) -> gpui::ListState {
    vcx.run_until_parked();
    vcx.update(|window, cx| window.draw(cx).clear(cx));
    vcx.update(|_, cx| prose.read(cx).scroll.list.clone())
}

/// Scrolling in its own box, the document's blocks measure as the table
/// says: the height to scroll through, each block where it stands once
/// scrolled, at either rem; an addition keeps the place scrolled to.
#[gpui::test]
fn a_scrolling_document_scrolls_as_the_table_says(cx: &mut TestAppContext) {
    let text: String = SAMPLES.concat();
    let px_of = |p: Pixels| format!("{:?}", p / px(1.));
    let mut drawn = Vec::new();
    for rem in [px(16.), px(20.)] {
        let head = format!("rem{}", px_of(rem));
        let (_, vcx, prose) = scrolls(&text, rem, cx);
        let list_now = list(vcx, &prose);
        let max = list_now.max_offset_for_scrollbar();
        drawn.push(format!(
            "{head} blocks {} max {} {}",
            list_now.item_count(),
            px_of(max.x),
            px_of(max.y)
        ));
        for step in [px(500.), px(700.)] {
            list_now.scroll_by(step);
            let list_now = list(vcx, &prose);
            let (at, offset) = top(&list_now);
            let block = list_now.bounds_for_item(at).unwrap();
            drawn.push(format!(
                "{head} by {}: top {at} {} size {} {} y {}",
                px_of(step),
                px_of(offset),
                px_of(block.size.width),
                px_of(block.size.height),
                px_of(block.origin.y - list_now.viewport_bounds().origin.y),
            ));
        }
        let (count, place) = (list_now.item_count(), top(&list_now));
        let more = "\n\nAn addition.\n\n- with\n- a list\n";
        vcx.update(|_, cx| prose.update(cx, |prose, cx| prose.push_str(more, cx)));
        let list_now = list(vcx, &prose);
        assert!(list_now.item_count() > count);
        assert_eq!(top(&list_now), place, "rem {rem:?}");
        let max = list_now.max_offset_for_scrollbar();
        drawn.push(format!(
            "{head} added: blocks {} max {} {}",
            list_now.item_count(),
            px_of(max.x),
            px_of(max.y)
        ));
    }
    as_frozen("scrolling", &drawn);
}

struct Inked;

impl Render for Inked {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::Paint as _;
        let content = cx.palette().foreground;
        let style = MarkdownStyle::default()
            .code_block(gpui::StyleRefinement::default().text_color(content))
            .table_ink(content);
        let text = "1 [22](u)\n\n> 333 [4444](u)\n\n| h |\n|-|\n| 666666 [7777777](u) |\n\n```\n99999999\n```\n";
        View::new(Arc::new(Doc::parse(text).unwrap()), None)
            .style(style)
            .text_color(cx.palette().said)
    }
}

/// Words take the ink the view is given, over the palette's content ink; code
/// and tables take their own, a quote the muted one, and a link the ink of
/// whichever of them it stands in. Each run is known by its length.
#[gpui::test]
fn each_part_reaches_the_screen_in_its_ink(cx: &mut TestAppContext) {
    use crate::Paint as _;
    cx.update(crate::init);
    let inked = &crate::prose::inline::INKED;
    let (_, vcx) = cx.add_window_view(|_, _| Inked);
    vcx.run_until_parked();
    inked.take();
    let palette = vcx.update(|window, cx| {
        window.draw(cx).clear(cx);
        cx.palette().clone()
    });
    let inked = inked.take();
    let (said, content, muted) = (palette.said, palette.foreground, palette.muted_foreground);
    for (len, what, ink) in [
        (2, "a link in the prose", said),
        (4, "a link in a quote", muted),
        (7, "a link in a table", content),
        (8, "code", content),
    ] {
        let mut drawn = inked.iter().filter(|(run, _)| *run == len).peekable();
        assert!(drawn.peek().is_some(), "{what} was not drawn: {inked:?}");
        assert!(drawn.all(|(_, took)| *took == ink), "{what}: {inked:?}");
    }
}
