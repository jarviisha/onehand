use super::{Align, Doc, Kind, Mark};

/// Every kind of block the documents here hold, written once.
const SAMPLE: &str = "# Title\n\nWords with **strong**, *slanted*, ~~struck~~, `code` and a \
[link](https://example.com \"tip\") and [a ref][r].\nA soft break, then a hard one  \nhere.\n\n\
> quoted *words*\n> on two lines\n\n- one\n- two\n  - nested\n\n3. three\n4. four\n\n\
- [ ] open task\n- [x] done task\n\n```rust\nfn x() {}\n```\n\n    indented code\n\n\
| a | b | c |\n| :- | :-: | -: |\n| 1 | **2** |\n| 4 | 5 | 6 | 7 |\n\n---\n\n\
$5 and $10, and $*a* b$ too.\n\n$$\nx^2\n$$\n\nA note[^n].\n\n[^n]: The note.\n\n\
[r]: https://example.org\n\n![alt words](https://example.com/i.png) after\n";

#[test]
fn every_block_kind_is_read() {
    let doc = Doc::parse(SAMPLE).unwrap();
    let kinds: Vec<&str> = doc
        .blocks
        .iter()
        .map(|block| match &block.kind {
            Kind::Paragraph(_) => "p",
            Kind::Heading { .. } => "h",
            Kind::Quote(_) => "quote",
            Kind::List { .. } => "list",
            Kind::Code { .. } => "code",
            Kind::Table { .. } => "table",
            Kind::Rule => "rule",
            Kind::Definition => "def",
            Kind::Unknown => "?",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "h", "p", "quote", "list", "list", "list", "code", "code", "table", "rule", "p",
            "code", "p", "p", "def", "p"
        ]
    );
    let Kind::Paragraph(words) = &doc.blocks[1].kind else {
        unreachable!()
    };
    assert!(
        words.text.contains("A soft break, then a hard one\nhere."),
        "{}",
        words.text
    );
    let marked = |what: &str| {
        let at = words.text.find(what).unwrap();
        words
            .marks
            .iter()
            .find(|(range, _)| range.start == at && range.end == at + what.len())
            .map(|(_, mark)| mark.clone())
            .unwrap_or_else(|| panic!("{what} unmarked: {:?}", words.marks))
    };
    assert!(marked("strong").bold);
    assert!(marked("slanted").italic);
    assert!(marked("struck").strike);
    assert!(marked("code").code);
    let link = marked("link").link.unwrap();
    assert_eq!(
        (link.url.as_str(), link.title.as_deref()),
        ("https://example.com", Some("tip"))
    );
    assert_eq!(
        marked("a ref").link.unwrap().reference.as_deref(),
        Some("r")
    );
    assert_eq!(doc.links["r"].url, "https://example.org");

    let Kind::List { items, .. } = &doc.blocks[5].kind else {
        unreachable!()
    };
    assert_eq!(
        items.iter().map(|item| item.checked).collect::<Vec<_>>(),
        [Some(false), Some(true)]
    );
    let Kind::List { ordered, start, .. } = &doc.blocks[4].kind else {
        unreachable!()
    };
    assert_eq!((*ordered, *start), (true, Some(3)));
    let Kind::Code { code, lang } = &doc.blocks[6].kind else {
        unreachable!()
    };
    assert_eq!(
        (code.as_str(), lang.as_deref()),
        ("fn x() {}", Some("rust"))
    );
    let Kind::Table {
        aligns,
        rows,
        written,
    } = &doc.blocks[8].kind
    else {
        unreachable!()
    };
    assert_eq!(written[1], ["1", "**2**", ""], "cells as written, padded");
    assert_eq!(written[2], ["4", "5", "6"], "cut to the head");
    assert_eq!(aligns, &[Align::Left, Align::Center, Align::Right]);
    assert!(rows.iter().all(|row| row.len() == 3), "rows padded and cut");
    assert_eq!(rows[1][2].text, "");
    assert!(rows[1][1].marks[0].1.bold);
    let Kind::Paragraph(money) = &doc.blocks[10].kind else {
        unreachable!()
    };
    assert!(money.text.starts_with("$5 and $10"), "{}", money.text);
    assert!(
        money.marks.iter().any(|(_, mark)| *mark
            == Mark {
                italic: true,
                ..Mark::default()
            }),
        "math holding markup reads as prose: {:?}",
        money
    );
    let Kind::Paragraph(image) = &doc.blocks[15].kind else {
        unreachable!()
    };
    assert_eq!(image.images[0].0, 0);
    assert_eq!(image.images[0].1.alt, "alt words");
    assert_eq!(image.text, " after");
}

/// Documents streamed in pieces, cut at every byte that splits no character:
/// read on as they grow, each equals the same text read whole.
#[test]
fn text_read_as_it_grows_equals_it_read_whole() {
    let streams = [
        // A reference or a note named before its definition streams in
        // is read as words, as gpui-component read it: not held here.
        SAMPLE
            .replace("[a ref][r]", "a ref")
            .replace("A note[^n].", "A note."),
        "Intro\n\n```python\ndef f():\n    return 1\n```\nAfter the fence.\n".to_string(),
        "| h1 | h2 |\n|---|---|\n| a | b |\n| c | d |\n\nNext *para*.\n".to_string(),
        "- a\n- b\n\n  more of b\n- c\n\n> q\nlazy\n\n1. x\n2. y\n".to_string(),
        "Setext\n===\n\nAnother\n---\n\nend".to_string(),
    ];
    for whole in &streams {
        let fresh = Doc::parse(whole).unwrap();
        for cut in (1..whole.len()).filter(|&cut| whole.is_char_boundary(cut)) {
            let mut doc = Doc::parse(&whole[..cut]).unwrap();
            doc.append(&whole[cut..]).unwrap();
            assert_eq!(doc, fresh, "cut at {cut} of {whole:?}");
        }
        let mut doc = Doc::default();
        for ch in whole.chars() {
            doc.append(&ch.to_string()).unwrap();
        }
        assert_eq!(doc, fresh, "char by char: {whole:?}");
    }
}

/// An unclosed fence is a code block to the end; a table's head without its
/// rule is words until the rule comes.
#[test]
fn a_stream_shows_what_it_has_so_far() {
    let mut doc = Doc::parse("```rust\nfn a() {}\nfn b").unwrap();
    assert!(
        matches!(&doc.blocks[0].kind, Kind::Code { code, .. } if code == "fn a() {}\nfn b"),
        "{doc:?}"
    );
    doc = Doc::parse("| a | b |\n").unwrap();
    assert!(matches!(doc.blocks[0].kind, Kind::Paragraph(_)), "{doc:?}");
    doc.append("|---|---|\n").unwrap();
    assert!(matches!(doc.blocks[0].kind, Kind::Table { .. }), "{doc:?}");
}

/// The whole document copies as the table says: a line per block, a
/// list's items and a table's rows on lines of their own, a table's cells
/// apart by a space. The table was gpui-component's view's copy, taken while
/// the two agreed exactly.
#[test]
fn the_whole_copies_as_the_table_says() {
    for (sample, copied) in [
        (
            SAMPLE,
            "Title\nWords with strong, slanted, struck, code and a link and a ref. A soft break, then a hard one\nhere.\nquoted words on two lines\n\none\ntwo\nnested\nthree\nfour\nopen task\ndone task\nfn x() {}\nindented code\na b c\n1 2 \n4 5 6\n\n$5 and $10, and $a b$ too.\nx^2\nA note[n].\n[n]: The note.\n after\n",
        ),
        ("Para one\n\nPara two\n", "Para one\nPara two\n"),
        ("- a\n  - b\n\n> c\n> d\n", "a\nb\nc d\n\n"),
        (
            "| x | y |\n|---|---|\n| 1 | 2 |\n\nafter\n",
            "x y\n1 2\n\nafter\n",
        ),
        ("```\ncode\n\nmore\n```\n", "code\n\nmore\n"),
        ("# H\n\n---\n\ntext  \nbroken\n", "H\ntext\nbroken\n"),
    ] {
        assert_eq!(Doc::parse(sample).unwrap().text(), copied, "{sample:?}");
    }
}

/// HTML reads as its words: tags dropped, `<br>` and a block's end a line
/// break, `<img>` an image, comments gone, the common entities read.
#[test]
fn html_reads_as_its_words() {
    let doc = Doc::parse(
        "<p align=\"center\">\n  <img src=\"logo.png\" alt='The logo'>\n</p>\n\n\
         <div>\nFirst &amp; second<br/>third\n</div>\n\n<!-- a note -->\n\n\
         Some <b>bold</b> and <a href=\"x\">linked</a> words<br>after.\n",
    )
    .unwrap();
    let Kind::Paragraph(logo) = &doc.blocks[0].kind else {
        panic!("{doc:?}")
    };
    assert_eq!(logo.text, "");
    assert_eq!(
        (logo.images[0].1.url.as_str(), logo.images[0].1.alt.as_str()),
        ("logo.png", "The logo")
    );
    let Kind::Paragraph(div) = &doc.blocks[1].kind else {
        panic!("{doc:?}")
    };
    assert_eq!(div.text, "First & second\nthird");
    assert!(matches!(doc.blocks[2].kind, Kind::Unknown), "{doc:?}");
    let Kind::Paragraph(words) = &doc.blocks[3].kind else {
        panic!("{doc:?}")
    };
    assert_eq!(words.text, "Some bold and linked words\nafter.");
}

/// A table cell keeps its Markdown as written, inside a quote too, an
/// escaped pipe kept.
#[test]
fn a_table_cell_keeps_its_markdown_as_written() {
    let doc = Doc::parse("> | a *b* | `c\\|d` |\n> |:--|--:|\n> | e | f |\n").unwrap();
    let Kind::Quote(blocks) = &doc.blocks[0].kind else {
        panic!("{doc:?}")
    };
    let Kind::Table { written, .. } = &blocks[0].kind else {
        panic!("{doc:?}")
    };
    assert_eq!(written, &[["a *b*", "`c\\|d`"], ["e", "f"]]);
}

/// An image standing in a link keeps the link's target, a reference's too;
/// one outside a link has none.
#[test]
fn an_image_in_a_link_keeps_its_target() {
    let doc =
        Doc::parse("[![a](a.png)](https://x) ![b](b.png) [![c](c.png)][r]\n\n[r]: https://r\n")
            .unwrap();
    let Kind::Paragraph(words) = &doc.blocks[0].kind else {
        panic!("{doc:?}");
    };
    let links: Vec<_> = words
        .images
        .iter()
        .map(|(_, image)| {
            image
                .link
                .as_ref()
                .map(|link| (link.url.as_str(), link.reference.as_deref()))
        })
        .collect();
    assert_eq!(
        links,
        [Some(("https://x", None)), None, Some(("", Some("r")))]
    );
}
