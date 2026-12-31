//! Guards on what a shared part keeps to itself, and on the scale of space.
//!
//! The compiler stops a style on a closed type. These hold what it cannot
//! see: that the type stays closed, that no style reaches a button through an
//! interaction method, and that a space is on the scale. They read tokens
//! rather than lines, so where a line breaks changes nothing, and production
//! code only.

use super::visual::production;

/// The types a caller may style whole, each a layout or its content.
const STYLED: [(&str, &str); 5] = [
    ("SplitPanel", "a layout: its caller sizes it"),
    ("PromptBubble", "content: its place in the transcript"),
    ("Markdown", "content: its text and room are its page's"),
    ("View", "the prose the two above draw"),
    ("Glyph", "an icon takes the ink of what it stands in"),
];

/// The steps of space, as gpui spells them after the last `_`.
const STEPS: [&str; 8] = ["0p5", "1", "1p5", "2", "3", "4", "6", "8"];

/// The same steps in pixels at the base rem.
const STEP_PX: [f32; 9] = [0., 2., 4., 6., 8., 12., 16., 24., 32.];

/// The methods that set a gap, a padding or a margin.
const SPACES: [&str; 19] = [
    "gap", "gap_x", "gap_y", "p", "px", "py", "pt", "pr", "pb", "pl", "m", "mx", "my", "mt", "mr",
    "mb", "ml", "space_x", "space_y",
];

/// Constants handed to a space that are off its scale: geometry, not a gap
/// somebody picked.
const GEOMETRY: [(&str, &str); 11] = [
    (
        "BAR_H",
        "the height of the bar a page's content starts under",
    ),
    (
        "BAR_INSET",
        "clear of macOS's window buttons, and a step elsewhere",
    ),
    (
        "FOLD_INDENT",
        "a fold's body starts under its words: its icon and gap",
    ),
    (
        "FOLD_ROW_INDENT",
        "the same under a fold row: inset, icon and gap",
    ),
    ("INDENT", "a level of the rail's tree, times its depth"),
    ("ITEM_GAP", "a share of the prose's own size"),
    ("MARK_GAP", "a share of a list's indent"),
    (
        "PEEK_INSET",
        "a share of a gutter for each card behind the first",
    ),
    ("QUOTE_INSET", "a share of the prose's own size"),
    (
        "SEGMENT_INSET",
        "what a segment's height leaves of its track's",
    ),
    (
        "TREE_ROW_ABOVE",
        "what a tree row's odd fill leaves of its pitch",
    ),
];

/// The methods that hand their caller a whole style to change on an event.
const EVENT_STYLES: [&str; 9] = [
    "hover",
    "active",
    "focus",
    "focus_visible",
    "in_focus",
    "group_hover",
    "group_active",
    "drag_over",
    "group_drag_over",
];

/// One token and the line it starts on.
pub(super) type Token = (usize, String);

/// `lines` as names, numbers and marks, with comments, strings and chars left
/// out: a string is the token `""`.
pub(super) fn tokens(lines: &[(usize, String)]) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let mut string = false;
    // Inside a raw string, how many `#` close it.
    let mut raw: Option<usize> = None;
    let mut comment = 0usize;
    for (n, line) in lines {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let (c, next) = (chars[i], chars.get(i + 1).copied());
            if let Some(hashes) = raw {
                let closes = c == '"'
                    && chars
                        .iter()
                        .skip(i + 1)
                        .take(hashes)
                        .filter(|c| **c == '#')
                        .count()
                        == hashes;
                i += if closes { 1 + hashes } else { 1 };
                if closes {
                    raw = None;
                }
                continue;
            }
            if string {
                string = c != '"';
                i += if c == '\\' { 2 } else { 1 };
                continue;
            }
            if comment > 0 || (c, next) == ('/', Some('*')) {
                match (c, next) {
                    ('/', Some('*')) => comment += 1,
                    ('*', Some('/')) => comment -= 1,
                    _ => {
                        i += 1;
                        continue;
                    }
                }
                i += 2;
                continue;
            }
            if (c, next) == ('/', Some('/')) {
                break;
            }
            if c == '"' {
                string = true;
                out.push((*n, "\"\"".into()));
                i += 1;
            } else if c == '\'' {
                // A char closes within a few places; a lifetime never does.
                i += match (next, chars.get(i + 2)) {
                    (Some('\\'), _) => {
                        3 + chars.iter().skip(i + 3).take_while(|c| **c != '\'').count() + 1
                    }
                    (_, Some('\'')) => 3,
                    _ => 1,
                };
            } else if c == 'r'
                && let hashes = chars.iter().skip(i + 1).take_while(|c| **c == '#').count()
                && chars.get(i + 1 + hashes) == Some(&'"')
            {
                raw = Some(hashes);
                out.push((*n, "\"\"".into()));
                i += 2 + hashes;
            } else if c.is_alphanumeric() || c == '_' {
                let number = c.is_ascii_digit();
                let mut end = i;
                while end < chars.len()
                    && (chars[end].is_alphanumeric()
                        || chars[end] == '_'
                        || (number
                            && chars[end] == '.'
                            // `0..n` is a range and `self.0.px_2()` a call.
                            && !chars.get(end + 1).is_some_and(|c| {
                                *c == '.' || *c == '_' || c.is_alphabetic()
                            })))
                {
                    end += 1;
                }
                out.push((*n, chars[i..end].iter().collect()));
                i = end;
            } else if (c, next) == ('-', Some('>')) || (c, next) == ('=', Some('>')) {
                out.push((*n, format!("{c}>")));
                i += 2;
            } else {
                if !c.is_whitespace() {
                    out.push((*n, c.to_string()));
                }
                i += 1;
            }
        }
    }
    out
}

fn is_name(token: &str) -> bool {
    token.starts_with(|c: char| c.is_alphabetic() || c == '_')
}

/// The token after the bracket that closes the one at `open`.
fn past(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0usize;
    for (i, (_, t)) in tokens.iter().enumerate().skip(open) {
        match t.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            return i + 1;
        }
    }
    tokens.len()
}

/// Every type `tokens` implements gpui's `Styled` for, by the trait's own
/// name or one it was imported under. An implementation written by a macro,
/// or a method that hands out a `Div` some other way, is not seen.
fn styled_types(tokens: &[Token]) -> Vec<(usize, String)> {
    let mut names = vec!["Styled".to_string()];
    for w in tokens.windows(3) {
        if w[0].1 == "Styled" && w[1].1 == "as" && w[2].1 != "_" {
            names.push(w[2].1.clone());
        }
    }
    let mut out = Vec::new();
    for (start, (line, _)) in tokens.iter().enumerate().filter(|(_, t)| t.1 == "impl") {
        let mut depth = 0usize;
        // The last name of the path being read, outside any `<..>`.
        let mut last = "";
        let mut of_styled = false;
        for (_, t) in &tokens[start + 1..] {
            match t.as_str() {
                "<" => depth += 1,
                ">" => depth = depth.saturating_sub(1),
                "{" | ";" | "where" | ")" | "," | "=" if depth == 0 => break,
                "for" if depth == 0 => {
                    of_styled = names.iter().any(|name| name == last);
                    last = "";
                }
                name if depth == 0 && is_name(name) => last = name,
                _ => {}
            }
        }
        if of_styled {
            out.push((*line, last.to_string()));
        }
    }
    out
}

/// A space written as a step off the scale. `0`, `auto`, `full` and a line's
/// own width (`px`) are not steps of it, and pass.
fn stray_steps(tokens: &[Token]) -> Vec<usize> {
    let stray = |name: &str| {
        SPACES.iter().any(|space| {
            let Some(step) = name.strip_prefix(space).and_then(|s| s.strip_prefix('_')) else {
                return false;
            };
            let step = step.strip_prefix("neg_").unwrap_or(step);
            step.starts_with(|c: char| c.is_ascii_digit()) && step != "0" && !STEPS.contains(&step)
        })
    };
    tokens
        .iter()
        .enumerate()
        .filter(|(i, (_, t))| stray(t) && (*i == 0 || tokens[i - 1].1 != "fn"))
        .map(|(_, (line, _))| *line)
        .collect()
}

/// The constants named in the argument of a gap, a padding or a margin. One
/// that reaches it through a variable, a field or a function is not seen.
fn named_spaces(tokens: &[Token]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for i in 1..tokens.len().saturating_sub(1) {
        // `a..px(B)` is a range's end, a size and no method.
        let ranged = i > 1 && tokens[i - 2].1 == ".";
        let called = tokens[i - 1].1 == "." && !ranged && tokens[i + 1].1 == "(";
        if !called || !SPACES.contains(&tokens[i].1.as_str()) {
            continue;
        }
        for (line, t) in &tokens[i + 1..past(tokens, i + 1)] {
            let constant = t.len() > 1
                && is_name(t)
                && t.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            if constant {
                out.push((*line, t.clone()));
            }
        }
    }
    out
}

/// What a constant is worth to a space.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    /// So many pixels at the base rem.
    Px(f32),
    /// Another constant's, by its name.
    Of(String),
    /// Something this scan does not work out.
    Unread,
}

/// Each constant of `tokens`: a sum of numbers in `px(..)` or `rems(..)`, a
/// number alone, or another constant's name.
fn constants(tokens: &[Token]) -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = Vec::new();
    for i in 0..tokens.len().saturating_sub(2) {
        if tokens[i].1 != "const" || tokens[i + 2].1 != ":" {
            continue;
        }
        let value: Vec<&str> = tokens[i + 3..]
            .iter()
            .map(|(_, t)| t.as_str())
            .skip_while(|t| *t != "=")
            .skip(1)
            .take_while(|t| *t != ";")
            .filter(|t| !matches!(*t, "gpui" | ":"))
            .collect();
        let value = match value.as_slice() {
            [unit @ ("px" | "rems"), "(", sum @ .., ")"] => {
                let scale = if *unit == "rems" { 16. } else { 1. };
                let (sign, sum) = match sum {
                    ["-", rest @ ..] => (-1., rest),
                    sum => (1., sum),
                };
                sum.split(|t| *t == "+")
                    .map(|part| match part {
                        [number] => number.parse::<f32>().ok(),
                        _ => None,
                    })
                    .sum::<Option<f32>>()
                    .map_or(Value::Unread, |sum| Value::Px(sum * scale * sign))
            }
            [path @ .., name] if is_name(name) && path.iter().all(|t| is_name(t)) => {
                Value::Of(name.to_string())
            }
            [number] => number.parse().map_or(Value::Unread, Value::Px),
            _ => Value::Unread,
        };
        out.push((tokens[i + 1].1.clone(), value));
    }
    out
}

/// The event methods called along the chain that starts at `at`, and in the
/// closures `when`, `map` and their like run on it.
fn event_calls(tokens: &[Token], mut at: usize, out: &mut Vec<usize>) {
    while tokens.get(at).is_some_and(|t| t.1 == ".") {
        let Some((line, method)) = tokens.get(at + 1) else {
            return;
        };
        let Some(open) = (at + 2..tokens.len()).find(|j| tokens[*j].1 == "(") else {
            return;
        };
        let end = past(tokens, open);
        if EVENT_STYLES.contains(&method.as_str()) {
            out.push(*line);
        }
        if method.starts_with("when") || method == "map" {
            closures(&tokens[open + 1..end - 1], out);
        }
        at = end;
    }
}

/// [`event_calls`] on the subject of each closure in `args`: its first
/// parameter, wherever a chain starts at it.
fn closures(args: &[Token], out: &mut Vec<usize>) {
    let mut depth = 0usize;
    for (i, (_, t)) in args.iter().enumerate() {
        match t.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            _ => {}
        }
        // A closure of the call's own, not one deeper in its arguments.
        let opens =
            t == "|" && depth == 0 && (i == 0 || matches!(args[i - 1].1.as_str(), "," | "move"));
        if !opens {
            continue;
        }
        let Some((_, subject)) = args[i + 1..].iter().find(|(_, t)| t != "mut") else {
            continue;
        };
        for (k, (_, name)) in args.iter().enumerate().skip(i + 2) {
            if name == subject && args[k - 1].1 != "." {
                event_calls(args, k + 1, out);
            }
        }
    }
}

/// The builders that draw their own states, by the name each is called by: a
/// button's, every row's, and every box's.
const SHARED: [&str; 26] = [
    "action",
    "picker_row",
    "path_link",
    "fold_toggle",
    "row_frame",
    "frame",
    "tree_row",
    "named_row",
    "lead_row",
    "pick_row",
    "fold_row",
    "nav_row",
    "reading_line",
    "card_box",
    "page_card",
    "form_box",
    "list_frame",
    "record_box",
    "input_surface",
    "waiting_box",
    "waiting_edge",
    "float_panel",
    "press_card",
    "plate",
    "card_title",
    "list_box",
];

/// A style handed to a shared part through an interaction method in its own
/// chain, or in a closure `when` or `map` runs on it. One reached through a
/// variable or a helper is not seen.
fn restyled_buttons(tokens: &[Token]) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 0..tokens.len().saturating_sub(1) {
        let made = SHARED.contains(&tokens[i].1.as_str())
            && tokens[i + 1].1 == "("
            && (i == 0 || !matches!(tokens[i - 1].1.as_str(), "fn" | "."));
        if made {
            event_calls(tokens, past(tokens, i + 1), &mut out);
        }
    }
    out
}

fn read(source: &str) -> Vec<Token> {
    let lines: Vec<(usize, String)> = source
        .lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line.to_string()))
        .collect();
    tokens(&lines)
}

#[test]
fn the_scan_finds_a_styled_type_however_it_is_written() {
    for (source, found) in [
        ("impl Styled for Action {", &["Action"][..]),
        ("impl gpui::Styled for Action {", &["Action"]),
        (
            "impl ::gpui::Styled for crate::button::Action {",
            &["Action"],
        ),
        ("impl<T: Fn() -> u8> Styled for Holder<T> {", &["Holder"]),
        (
            "impl<'a, T> gpui::Styled\n    for\n    Holder<'a, T>\nwhere T: X {",
            &["Holder"],
        ),
        (
            "use gpui::{Div, Styled as Dress};\nimpl Dress for Badge {",
            &["Badge"],
        ),
        ("use gpui::Styled as _;\nimpl Render for Badge {", &[]),
        ("impl /* the */ Styled for Badge {", &["Badge"]),
        // None of these opens a type.
        ("// impl Styled for Action {", &[]),
        ("let s = \"impl Styled for Action {\";", &[]),
        ("impl<S: Styled> Paint for S {", &[]),
        ("impl StyledText for Action {", &[]),
        (
            "fn dress(it: impl Styled + IntoElement) { for x in y {} }",
            &[],
        ),
        ("fn dress() -> impl Styled { for x in y {} }", &[]),
    ] {
        let types: Vec<String> = styled_types(&read(source))
            .into_iter()
            .map(|t| t.1)
            .collect();
        assert_eq!(types, found, "{source}");
    }
}

#[test]
fn the_scan_tells_a_stray_space_from_a_step() {
    for (source, stray) in [
        ("div().px_5()", true),
        ("self.0.gap_5()", true),
        ("let s = r#\"a \" b\"#; div().px_5()", true),
        ("let s = r\"C:\\\"; div().px_5()", true),
        ("let s = r#\".px_5()\"#; let c = '\\", false),
        ("div()\n    .gap_x_10()", true),
        ("div().mt_neg_5()", true),
        ("div().py_2p5()", true),
        ("Styled::pl_7(div())", true),
        ("div().map(Styled::gap_5)", true),
        ("div().px_1p5().gap_8().mx_neg_2()", false),
        ("div().p_0().mx_auto().p_px().ml_neg_px()", false),
        ("div().w_5().h_10().top_5()", false),
        ("fn p_5() {}", false),
        ("// .px_5()", false),
    ] {
        assert_eq!(!stray_steps(&read(source)).is_empty(), stray, "{source}");
    }
}

#[test]
fn the_scan_reads_a_named_space_and_its_value() {
    let names = |source: &str| -> Vec<String> {
        named_spaces(&read(source))
            .into_iter()
            .map(|t| t.1)
            .collect()
    };
    assert_eq!(names("div().px(tokens::ROW_INSET)"), ["ROW_INSET"]);
    assert_eq!(names("div()\n.gap(\n rems(-A_GAP.0 * 2.))"), ["A_GAP"]);
    assert!(names("div().w(PLATE).px(pad).child(gpui::px(LINE_H))").is_empty());
    assert!(names("div().range(px(A_MIN)..px(A_MAX))").is_empty());
    let source = "const A: Rems = rems(0.5 + 0.25); const B: Pixels = gpui::px(-10.); \
                  const C: Rems = A; const D: f32 = 8.; const E: Rems = rems(A.0 * 2.);";
    let values: Vec<Value> = constants(&read(source)).into_iter().map(|c| c.1).collect();
    let (px, of) = (Value::Px, Value::Of("A".into()));
    assert_eq!(values, [px(12.), px(-10.), of, px(8.), Value::Unread]);
}

#[test]
fn the_scan_finds_a_button_restyled_on_an_event() {
    for (source, found) in [
        ("action(\"a\").short().hover(|s| s.bg(red))", true),
        (
            "crate::controls::action((\"a\", i))\n    .label(\"x\")\n    .active(f)",
            true,
        ),
        ("picker_row(id, on, cx).group_hover(\"g\", f)", true),
        ("action(\"a\").when(on, |b| b.focus_visible(f))", true),
        ("action(\"a\").iter().collect::<Vec<_>>().hover(f)", true),
        ("action(\"a\").when(on, |b| b.short().hover(f))", true),
        (
            "action(\"a\").when(on, |mut b: Action| { b.hover(f) })",
            true,
        ),
        (
            "action(\"a\").map(|b| match on { true => b.hover(f), _ => b })",
            true,
        ),
        ("action(\"a\").when_else(on, |b| b, |b| b.active(f))", true),
        (
            "action(\"a\").when(on, |b| b.child(div().when(x, |d| d.hover(f))))",
            false,
        ),
        ("nav_row(\"a\", i, w, k).hover(f)", true),
        ("frame(id, keys).when(on, |r| r.hover(f))", true),
        ("action(\"a\").on_click(|_, w, cx| w.focus(&f, cx))", false),
        ("div().child(action(\"a\").label(\"x\")).hover(f)", false),
        ("action(\"a\").child(div().hover(f))", false),
        ("fn action(id: Id) -> Action { x }.hover(f)", false),
        ("run.action(x).hover(f)", false),
    ] {
        assert_eq!(
            !restyled_buttons(&read(source)).is_empty(),
            found,
            "{source}"
        );
    }
}

/// A shared control, mark or surface takes no style from its caller: only the
/// listed types implement `Styled`.
#[test]
fn a_shared_part_stays_closed_to_a_style() {
    let mut open: Vec<String> = Vec::new();
    let mut offenders = Vec::new();
    for (path, lines) in production() {
        for (line, name) in styled_types(&tokens(&lines)) {
            match STYLED.iter().any(|(listed, _)| *listed == name) {
                true => open.push(name),
                false => offenders.push(format!("{path}:{line} ({name})")),
            }
        }
    }
    open.sort();
    let mut listed = STYLED.map(|(name, _)| name);
    listed.sort();
    assert_eq!(open, listed, "the list names a type that is no longer open");
    assert!(
        offenders.is_empty(),
        "a shared part opened to any style at {offenders:?}: give it a method named for \
         the role or the place it lacks, or list it here as a layout or its content."
    );
}

/// Whether the constant `name`, read in `path`, is a step: the file's own, else
/// every one of the name, and through a constant that only names another.
fn on_scale(path: &str, name: &str, known: &[(&str, String, Value)], hops: usize) -> bool {
    let of_name = || known.iter().filter(|(_, n, _)| n == name);
    let own = of_name().any(|(p, ..)| *p == path);
    let mut values = of_name().filter(|(p, ..)| !own || *p == path).peekable();
    values.peek().is_some()
        && values.all(|(at, _, value)| match value {
            Value::Px(px) => STEP_PX.contains(&px.abs()),
            // The one it names is elsewhere where it has this one's name.
            Value::Of(other) if other == name => {
                let others: Vec<_> = known.iter().filter(|(p, ..)| p != at).cloned().collect();
                hops < 4 && on_scale("", other, &others, hops + 1)
            }
            Value::Of(other) => hops < 4 && on_scale(at, other, known, hops + 1),
            Value::Unread => false,
        })
}

#[test]
fn a_constant_that_names_another_is_read_through_it() {
    let known = [
        ("a.rs", "GAP".to_string(), Value::Px(12.)),
        ("b.rs", "GAP".to_string(), Value::Of("GAP".into())),
        ("b.rs", "PAD".to_string(), Value::Of("ODD".into())),
        ("c.rs", "ODD".to_string(), Value::Px(10.)),
    ];
    assert!(on_scale("b.rs", "GAP", &known, 0));
    assert!(on_scale("d.rs", "GAP", &known, 0));
    assert!(!on_scale("b.rs", "PAD", &known, 0));
    assert!(!on_scale("b.rs", "NONE", &known, 0));
}

/// A space is one of the scale's steps, spelled as a step or held in a
/// constant; geometry that is no step is listed with what it lines up with.
#[test]
fn a_space_is_on_the_scale() {
    let files: Vec<(String, Vec<Token>)> = production()
        .into_iter()
        .map(|(path, lines)| (path, tokens(&lines)))
        .collect();
    let known: Vec<(&str, String, Value)> = files
        .iter()
        .flat_map(|(path, tokens)| {
            constants(tokens)
                .into_iter()
                .map(move |(name, value)| (path.as_str(), name, value))
        })
        .collect();
    let (mut seen, mut used) = (0, Vec::new());
    let mut offenders = Vec::new();
    for (path, tokens) in &files {
        offenders.extend(stray_steps(tokens).iter().map(|n| format!("{path}:{n}")));
        for (line, name) in named_spaces(tokens) {
            seen += 1;
            if let Some((listed, _)) = GEOMETRY.iter().find(|(listed, _)| *listed == name) {
                used.push(*listed);
                continue;
            }
            if !on_scale(path, &name, &known, 0) {
                offenders.push(format!("{path}:{line} ({name})"));
            }
        }
    }
    assert!(
        seen > 50,
        "read {seen} named spaces -- this scan has stopped scanning"
    );
    let unused: Vec<&str> = GEOMETRY
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !used.contains(name))
        .collect();
    assert!(
        unused.is_empty(),
        "listed as geometry and no longer a space: {unused:?}"
    );
    assert!(
        offenders.is_empty(),
        "a space off the scale at:\n{}\ntake the step its relationship asks for; where it \
         lines up with something, list the constant as geometry and say with what.",
        offenders.join("\n")
    );
}

/// A shared button shows an event in its own colours, never in a style its
/// caller hands it.
#[test]
fn a_button_is_not_restyled_on_an_event() {
    let mut buttons = 0;
    let mut offenders = Vec::new();
    for (path, lines) in production() {
        if path.contains("crates/ui/src/") {
            continue;
        }
        let tokens = tokens(&lines);
        buttons += tokens.iter().filter(|(_, t)| t == "action").count();
        offenders.extend(
            restyled_buttons(&tokens)
                .iter()
                .map(|n| format!("{path}:{n}")),
        );
    }
    assert!(
        buttons > 200,
        "read {buttons} buttons -- this scan has stopped scanning"
    );
    assert!(
        offenders.is_empty(),
        "a button restyled on an event at {offenders:?}: its role draws its own states."
    );
}
