use super::source::edit;
use super::{Context, Highlighter, highlight, languages, runs};
use crate::{Mode, Paint as _, Syntax, set_mode};
use gpui::{HighlightStyle, Hsla, TestAppContext};
use ropey::Rope;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// A sample of each language, touching what its queries name: keywords,
/// strings and escapes, numbers, comments, types, calls, and the places
/// another language stands inside it.
const SAMPLES: &[(&str, &str)] = &[
    (
        "rust",
        "//! A crate.\nuse std::fmt;\n\n#[derive(Debug)]\npub struct Point<'a> { x: i64, name: &'a str }\n\n/// Moves it.\nfn moved(p: Point, by: i64) -> Point {\n    let s = \"a\\tb\"; // why\n    println!(\"{} {}\", p.x + by, vec![1, 2]);\n    const MAX: u8 = 0xff;\n    if true { Some(p) } else { None }.unwrap()\n}\nmacro_rules! twice { ($e:expr) => { $e * 2 } }\n",
    ),
    (
        "go",
        "package main\n\nimport \"fmt\"\n\n// Point is a place.\ntype Point struct { X int }\n\nfunc (p *Point) Move(by int) error {\n\tp.X += by * 2.5\n\tfmt.Println(`raw`, \"s\\n\", nil, true)\n\treturn nil\n}\n",
    ),
    (
        "javascript",
        "// a note\nimport { a } from './a.js';\nconst re = /ab+c/g;\nclass Dog extends Animal {\n  #name = 'rex';\n  bark(n = 3) { return `${this.#name} ${n}`; }\n}\nconst css = css`color: red;`;\nlet x = null ?? undefined;\nfunction f() { console.log(42, true); }\n",
    ),
    (
        "typescript",
        "interface P { x: number; y?: string }\ntype U = P | null;\nenum E { A = 1 }\nexport async function go<T>(p: P): Promise<T> {\n  const html = html`<b>${p.x}</b>`;\n  return await fetch('/x') as T; // done\n}\n",
    ),
    (
        "tsx",
        "const App = ({ n }: { n: number }) => <div className=\"a\">{n}</div>;\nexport default App;\n",
    ),
    (
        "python",
        "\"\"\"Doc.\"\"\"\nimport os\n\n@dataclass\nclass P(Base):\n    def go(self, n: int = 3) -> str:\n        # comment\n        return f\"{n} {self!r}\" if n else None\n\nprint(True, 0x1f, os.path)\n",
    ),
    (
        "json",
        "{\n  \"name\": \"onehand\",\n  \"n\": 3.5,\n  \"ok\": true,\n  \"none\": null,\n  \"list\": [1, \"two\"]\n}\n",
    ),
    (
        "toml",
        "# a comment\n[package]\nname = \"onehand\"\nversion = 1\nok = true\ndate = 1979-05-27\n[[bin]]\npath = 'src/main.rs'\n",
    ),
    (
        "yaml",
        "# note\nname: onehand\nlist:\n  - one\n  - 2\nok: true\nanchor: &a { k: v }\nref: *a\ntext: |\n  block\n",
    ),
    (
        "bash",
        "#!/bin/bash\n# note\nfor f in *.rs; do\n  echo \"$f ${HOME}\" | grep -c x > /dev/null\ndone\nif [ -n \"$1\" ]; then exit 1; fi\nfunction go() { local x=$((1 + 2)); }\n",
    ),
    (
        "css",
        "/* note */\n@media (max-width: 600px) {\n  .a > #b:hover::before { color: #336699; margin: 0 4px !important; }\n}\n:root { --x: calc(1rem + 2px); }\n",
    ),
    (
        "html",
        "<!DOCTYPE html>\n<html lang=\"en\">\n<!-- note -->\n<head><style>body { color: red; }</style></head>\n<body><a href=\"/x\">link</a>\n<script>const n = 1; console.log(`x${n}`);</script>\n</body></html>\n",
    ),
    (
        "markdown",
        "---\ntitle: x\n---\n# Title\n\nSome *em* and **strong** and `code` and [a link](http://x.y).\n\n- item `one`\n- item `two`\n\n```rust\nfn main() { let s = \"x\"; }\n```\n\n```rs\nlet n = 1;\n```\n\n```nothing\nplain\n```\n\n> quote\n\n<div>html</div>\n",
    ),
];

fn ours(
    language: &str,
    code: &str,
    syntax: &Syntax,
) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    highlight(language, code, syntax)
}

fn syntax(cx: &mut TestAppContext, mode: Mode) -> Syntax {
    cx.update(|cx| {
        crate::init(cx);
        set_mode(mode, None, cx);
        cx.palette().syntax
    })
}

/// Every language's queries compile against its grammar.
#[test]
fn every_language_compiles() {
    for language in languages::all() {
        assert!(language.compiled().is_some(), "{}", language.name);
    }
}

/// A language is found by its name or an alias, as written; anything else
/// is plain and highlights nothing.
#[test]
fn a_language_is_found_by_its_name_or_alias() {
    for (alias, name) in [
        ("rs", "rust"),
        ("rust", "rust"),
        ("js", "javascript"),
        ("ts", "typescript"),
        ("tsx", "tsx"),
        ("py", "python"),
        ("md", "markdown"),
        ("mdx", "markdown"),
        ("yml", "yaml"),
        ("sh", "bash"),
        ("scss", "css"),
        ("jsonc", "json"),
        ("markdown-inline", "markdown_inline"),
    ] {
        assert_eq!(Highlighter::new(alias).language(), Some(name), "{alias}");
    }
    for plain in ["text", "plain", "Rust", "JSON", "", "cobol"] {
        assert_eq!(Highlighter::new(plain).language(), None, "{plain}");
        let styles = highlight(plain, "fn x() {}", &Syntax::default());
        assert_eq!(styles, vec![(0..9, HighlightStyle::default())], "{plain}");
    }
}

/// Each language's sample as a frozen table writes it, run by run: the
/// language, the run's bytes and its face.
fn drawn(syntax: &Syntax) -> Vec<String> {
    let mut lines = Vec::new();
    for (language, code) in SAMPLES {
        let runs = ours(language, code, syntax);
        assert!(runs.len() > 3, "{language} names something");
        for (range, style) in runs {
            lines.push(format!(
                "{language} {range:?} {}",
                crate::palette::face(Some(style))
            ));
        }
    }
    lines
}

/// Each language's sample is drawn run for run as the frozen tables say, on
/// either page. The tables were the library's highlighter, taken while the
/// two agreed exactly. The pages differ in more than faces: neighbouring runs
/// of one look are joined, so where a run ends follows the palette.
#[gpui::test]
fn code_is_drawn_as_the_table_says(cx: &mut TestAppContext) {
    for (mode, table) in [
        (Mode::Dark, include_str!("frozen.txt")),
        (Mode::Light, include_str!("frozen_light.txt")),
    ] {
        let syntax = syntax(cx, mode);
        let drawn = drawn(&syntax);
        let frozen: Vec<&str> = table.lines().collect();
        for (at, (drawn, frozen)) in drawn.iter().zip(&frozen).enumerate() {
            assert_eq!(drawn, frozen, "{mode:?} line {}", at + 1);
        }
        assert_eq!(drawn.len(), frozen.len(), "{mode:?}");
    }
}

/// A part of the text is drawn as the whole is, cut to that part: the rows
/// a frame shows stand for the whole.
#[gpui::test]
fn a_range_is_drawn_as_the_whole_cut_to_it(cx: &mut TestAppContext) {
    let syntax = syntax(cx, Mode::Dark);
    for (language, code) in SAMPLES {
        let rope = Rope::from_str(code);
        let mut mine = Highlighter::new(language);
        mine.parse(&rope, None);
        let whole = mine.styles(0..code.len(), &syntax);
        let lines: Vec<usize> = std::iter::once(0)
            .chain(code.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        for pair in lines.windows(3).step_by(2) {
            let range = pair[0]..pair[2];
            let cut: Vec<_> = whole
                .iter()
                .filter_map(|(run, style)| {
                    let start = run.start.max(range.start);
                    let end = run.end.min(range.end);
                    (start < end).then_some((start..end, *style))
                })
                .collect();
            assert_eq!(
                mine.styles(range.clone(), &syntax),
                cut,
                "{language} {range:?}"
            );
        }
    }
}

/// Parsing after edits, the tree following each, gives what parsing the
/// edited text afresh gives: in the host, in a fenced block, in inline
/// Markdown, across a new fence and after a deletion.
#[gpui::test]
fn an_edited_text_is_drawn_as_a_fresh_one(cx: &mut TestAppContext) {
    let syntax = syntax(cx, Mode::Dark);
    /// A language, its text, and the edits made to it: a range and what
    /// takes its place.
    type Case<'a> = (&'a str, &'a str, &'a [(usize, usize, &'a str)]);
    let cases: &[Case] = &[
        (
            "rust",
            SAMPLES[0].1,
            &[
                (0, 0, "// new\n"),
                (40, 45, "x"),
                (90, 90, "\"open"),
                (90, 95, ""),
            ],
        ),
        (
            "markdown",
            SAMPLES[12].1,
            &[
                (0, 0, "intro *x*\n\n"),
                (120, 120, "let y = 2;\n"),
                (60, 60, " `span` "),
                (10, 10, "\n```py\nx = 1\n```\n"),
                (30, 80, ""),
            ],
        ),
    ];
    for (language, code, edits) in cases {
        let mut text = Rope::from_str(code);
        let mut highlighter = Highlighter::new(language);
        highlighter.parse(&text, None);
        for &(start, end, inserted) in *edits {
            let end = end.min(text.len_bytes());
            let start = start.min(end);
            let input = edit(&text, start..end, inserted);
            let (from, to) = (text.byte_to_char(start), text.byte_to_char(end));
            text.remove(from..to);
            text.insert(from, inserted);
            highlighter.edit(&input);
            assert!(highlighter.parse(&text, None));
            let fresh = highlight(language, &text.to_string(), &syntax);
            assert_eq!(
                highlighter.styles(0..text.len_bytes(), &syntax),
                fresh,
                "{language} after {inserted:?}"
            );
        }
    }
}

/// A parse given no time keeps its tree a step behind, and what it draws
/// still lands on the text's characters; a parse off the thread then brings
/// it in step, unless the text moved on meanwhile.
#[gpui::test]
fn a_tree_a_step_behind_draws_on_characters(cx: &mut TestAppContext) {
    let syntax = syntax(cx, Mode::Light);
    let code = "fn main() { let s = \"x\"; }\n".repeat(200);
    let mut text = Rope::from_str(&code);
    let mut highlighter = Highlighter::new("rust");
    assert!(highlighter.parse(&text, None));

    let input = edit(&text, 0..0, "日本語の");
    text.insert(0, "日本語の");
    highlighter.edit(&input);
    assert!(!highlighter.parse(&text, Some(Duration::ZERO)), "no time");
    for (range, _) in highlighter.styles(0..text.len_bytes(), &syntax) {
        for offset in [range.start, range.end] {
            assert!(super::source::on_boundary(&text, offset), "{offset}");
        }
    }

    let parsed = highlighter
        .job()
        .unwrap()
        .run(&AtomicBool::new(false))
        .unwrap();
    let stale = highlighter
        .job()
        .unwrap()
        .run(&AtomicBool::new(false))
        .unwrap();
    highlighter.take(parsed);
    assert_eq!(
        highlighter.styles(0..text.len_bytes(), &syntax),
        highlight("rust", &text.to_string(), &syntax)
    );

    let input = edit(&text, 0..0, "x");
    text.insert(0, "x");
    highlighter.edit(&input);
    highlighter.follow(&text);
    let before = highlighter.styles(0..text.len_bytes(), &syntax);
    highlighter.take(stale);
    assert_eq!(
        highlighter.styles(0..text.len_bytes(), &syntax),
        before,
        "a stale parse is left"
    );

    assert!(
        highlighter
            .job()
            .unwrap()
            .run(&AtomicBool::new(true))
            .is_none(),
        "a stopped parse gives nothing"
    );

    highlighter.forget();
    assert!(
        highlighter.parse(&text, None),
        "a forgotten tree reads afresh"
    );
    assert_eq!(
        highlighter.styles(0..text.len_bytes(), &syntax),
        highlight("rust", &text.to_string(), &syntax)
    );
}

/// A fence names its language by name or alias; a name nothing answers to
/// leaves its block plain.
#[gpui::test]
fn a_fence_names_its_language(cx: &mut TestAppContext) {
    let syntax = syntax(cx, Mode::Dark);
    let keyword = syntax.keyword;
    for fence in ["rust", "rs"] {
        let code = format!("```{fence}\nfn x() {{}}\n```\n");
        let at = code.find("fn").unwrap();
        let styles = highlight("markdown", &code, &syntax);
        let style = styles.iter().find(|(r, _)| r.contains(&at)).unwrap();
        assert_eq!(style.1.color, keyword, "{fence}");
    }
    let code = "```nothing\nfn x() {}\n```\n";
    let mut highlighter = Highlighter::new("markdown");
    highlighter.parse(&Rope::from_str(code), None);
    assert!(highlighter.layers.iter().all(|l| l.language != "nothing"));
    assert!(highlighter.layers.iter().all(|l| l.language != "rust"));
}

/// Where a place stands: in a string, a comment or code; a string's
/// opening quote is code, and the end of a line comment is the comment.
#[test]
fn a_place_is_in_code_a_string_or_a_comment() {
    let code = "let s = \"a{\"; // note {\nlet t = 1; /* b */\n";
    let mut highlighter = Highlighter::new("rust");
    highlighter.parse(&Rope::from_str(code), None);
    let at = |needle: &str, past: usize| code.find(needle).unwrap() + past;
    assert_eq!(highlighter.context_at(at("let s", 0)), Context::Code);
    assert_eq!(
        highlighter.context_at(at("\"a", 0)),
        Context::Code,
        "opening quote"
    );
    assert_eq!(highlighter.context_at(at("a{", 1)), Context::String);
    assert_eq!(highlighter.context_at(at("note", 2)), Context::Comment);
    assert_eq!(
        highlighter.context_at(at("{\nlet t", 1)),
        Context::Comment,
        "line's end"
    );
    assert_eq!(highlighter.context_at(at("b */", 0)), Context::Comment);
    assert_eq!(highlighter.context_at(at("1;", 0)), Context::Code);
    assert_eq!(Highlighter::new("text").context_at(3), Context::Code);
}

/// Overlapping styles lie flat: a later start lays over an earlier one,
/// pieces of one look join unless a range ended between them.
#[test]
fn overlapping_styles_lie_flat() {
    let ink = |h: f32| HighlightStyle {
        color: Some(Hsla {
            h,
            s: 0.5,
            l: 0.5,
            a: 1.,
        }),
        ..Default::default()
    };
    let bold = HighlightStyle {
        font_weight: Some(gpui::FontWeight::BOLD),
        ..Default::default()
    };
    let (a, b, c) = (ink(0.1), ink(0.2), ink(0.3));
    let both = HighlightStyle {
        font_weight: bold.font_weight,
        ..b
    };
    let runs = runs::flatten(
        &(0..12),
        &[(0..2, a), (2..5, b), (3..8, c), (5..7, bold), (8..12, a)],
    );
    assert_eq!(
        runs,
        vec![
            (0..2, a),
            (2..3, b),
            (3..5, c),
            (
                5..7,
                HighlightStyle {
                    font_weight: bold.font_weight,
                    ..c
                }
            ),
            (7..8, c),
            (8..12, a),
        ]
    );
    // Starting together, the later one lays over.
    assert_eq!(
        runs::flatten(&(0..4), &[(0..4, b), (0..4, bold)]),
        vec![(0..4, both)]
    );
    // Gaps are plain; one look on either side of an end stays two runs.
    assert_eq!(
        runs::flatten(&(0..6), &[(1..2, a), (2..3, a)]),
        vec![
            (0..1, HighlightStyle::default()),
            (1..2, a),
            (2..3, a),
            (3..6, HighlightStyle::default()),
        ]
    );
    assert!(runs::flatten(&(0..3), &[(1..1, a)]).is_empty());
}

/// The one edit between two texts takes only what differs, on characters
/// of both, and describes the second when laid on the first.
#[test]
fn the_difference_of_two_texts_is_one_edit() {
    for (before, after, start, old_end, new_end) in [
        ("abc", "abc", 3, 3, 3),
        ("abc", "abXc", 2, 2, 3),
        ("abXc", "abc", 2, 3, 2),
        ("", "new", 0, 0, 3),
        ("old", "", 0, 3, 0),
        ("aaa", "aaaa", 3, 3, 4),
        ("ấé", "ấè", 3, 5, 5),
        ("x\ny\nz", "x\nY\nz", 2, 3, 3),
    ] {
        let edit = super::source::difference(&Rope::from_str(before), &Rope::from_str(after));
        assert_eq!(
            (edit.start_byte, edit.old_end_byte, edit.new_end_byte),
            (start, old_end, new_end),
            "{before:?} -> {after:?}"
        );
        let rebuilt = [&before[..start], &after[start..new_end], &before[old_end..]].concat();
        assert_eq!(rebuilt, after);
    }
    let edit = super::source::difference(&Rope::from_str("x\ny\nz"), &Rope::from_str("x\nY\nz"));
    assert_eq!(edit.start_position, tree_sitter::Point::new(1, 0));
    assert_eq!(edit.new_end_position, tree_sitter::Point::new(1, 1));
}

/// In a large text edited from an earlier copy, the pieces both share are
/// passed and the edit found is the one made.
#[test]
fn the_difference_of_a_large_text_and_its_edit_is_the_edit() {
    let line = "let value = compute(input, other) + 1;\n";
    let before = Rope::from_str(&line.repeat(4000));
    for (at, removed, inserted) in [
        (80_000, 0, "x"),
        (80_000, 5, ""),
        (0, 1, "Y"),
        (before.len_bytes() - 1, 1, ""),
        (75_000, 3, "ấé"),
    ] {
        let mut after = before.clone();
        let chars = |rope: &Rope, at: usize| rope.byte_to_char(at);
        after.remove(chars(&before, at)..chars(&before, at + removed));
        after.insert(chars(&after, at), inserted);
        let edit = super::source::difference(&before, &after);
        let expected = after.to_string();
        let rebuilt = [
            &before.to_string()[..edit.start_byte],
            &expected[edit.start_byte..edit.new_end_byte],
            &before.to_string()[edit.old_end_byte..],
        ]
        .concat();
        assert_eq!(rebuilt, expected, "at {at}");
        assert!(
            edit.start_byte <= at && edit.old_end_byte >= at + removed.min(1),
            "at {at}"
        );
        assert!(
            edit.old_end_byte - edit.start_byte <= removed + 3,
            "at {at}: {edit:?}"
        );
    }
}

#[test]
fn the_embedded_languages_keep_to_the_budget_and_a_job_ends_them() {
    let code = format!(
        "fn t() {{\n{}}}\n",
        "    assert_eq!(foo(1, 2), vec![1, 2, 3]);\n".repeat(300)
    );
    let before = Rope::from_str(&code);
    let mut highlighter = Highlighter::new("rust");
    assert!(highlighter.parse(&before, None));
    let whole = highlighter.layers.len();
    assert!(whole >= 300, "a layer for each macro: {whole}");
    let at = before.len_bytes() / 2;
    let mut after = before.clone();
    after.insert(after.byte_to_char(at), "x");
    highlighter.edit(&edit(&before, at..at, "x"));
    let began = std::time::Instant::now();
    let done = highlighter.parse(&after, Some(Duration::from_millis(2)));
    let took = began.elapsed();
    assert!(!done, "the layers did not fit in the budget");
    assert!(
        took < Duration::from_millis(10),
        "the parse kept to its budget: {took:?}"
    );
    let parsed = highlighter
        .job()
        .unwrap()
        .run(&AtomicBool::new(false))
        .unwrap();
    highlighter.take(parsed);
    assert_eq!(highlighter.layers.len(), whole);
}

/// A parse that ran out of time leaves the tree behind: asked again for the
/// same text, it is not done until it has parsed, so a job still finishes it.
#[gpui::test]
fn a_parse_left_behind_is_not_done_when_asked_again(cx: &mut TestAppContext) {
    let syntax = syntax(cx, Mode::Dark);
    let code = "Some *em* and **strong** and [a link](http://x.y).\n".repeat(400);
    let mut text = Rope::from_str(&code);
    let mut highlighter = Highlighter::new("markdown");
    highlighter.parse(&text, None);
    let input = edit(&text, 10..10, " more");
    text.insert(text.byte_to_char(10), " more");
    highlighter.edit(&input);
    assert!(
        !highlighter.parse(&text, Some(Duration::ZERO)),
        "out of time"
    );
    assert!(
        !highlighter.parse(&text, Some(Duration::ZERO)),
        "the same text again, still behind"
    );
    assert!(highlighter.job().is_some());
    assert!(highlighter.parse(&text, None));
    let fresh = highlight("markdown", &text.to_string(), &syntax);
    assert_eq!(highlighter.styles(0..text.len_bytes(), &syntax), fresh);
}
