//! Guards on the words the app puts on screen.
//!
//! They read the same production lines the colour and size guards do, a line
//! that is a comment left out, and only what a line holds inside its quotes.

use super::visual::production;

/// The files whose strings go somewhere other than the window: what the
/// tools answer an agent or an outside program. The connector's and the
/// channel's crates are read, since what they say of an account or a token is
/// drawn in Settings.
const NOT_ON_SCREEN: [&str; 1] = ["crates/app/src/control.rs"];

/// The stretches of `line` inside double quotes, a `\"` kept inside, and a
/// string still open at the line's end read to the end.
///
/// A string continued from the line before is not seen, nor a raw string's
/// end; a `'"'` character literal opens a stretch, which is why no scan below
/// reads a quote character.
fn quoted(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut open = None;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        match (c, open, escaped) {
            (_, Some(_), true) => escaped = false,
            ('\\', Some(_), false) => escaped = true,
            ('"', None, _) => open = Some(at + 1),
            ('"', Some(from), false) => {
                out.push(&line[from..at]);
                open = None;
            }
            _ => {}
        }
    }
    if let Some(from) = open {
        out.push(&line[from..]);
    }
    out
}

/// Every production line drawn on screen, as `(path:line, line)`, comments
/// left out.
fn drawn() -> Vec<(String, String)> {
    production()
        .into_iter()
        .filter(|(path, _)| !NOT_ON_SCREEN.iter().any(|skip| path.contains(skip)))
        .flat_map(|(path, lines)| {
            lines
                .into_iter()
                .filter(|(_, line)| !line.trim_start().starts_with("//"))
                .map(move |(n, line)| (format!("{path}:{n}"), line))
        })
        .collect()
}

#[test]
fn quoted_reads_inside_the_quotes_alone() {
    assert_eq!(
        quoted(r#"f("one \"two\"", x) // "not a string" yet"#),
        [r#"one \"two\""#, "not a string"]
    );
    assert!(quoted("let a = b; // a — b").is_empty());
    assert_eq!(quoted(r#"  "runs on \"#), [r"runs on \"]);
}

/// A button says what it does: never a word that only agrees.
///
/// Reads every string that is one of those words whole, wherever it stands,
/// so a label chosen in a `match` is seen too. *Done* is also the name of a
/// board's last column, which is no button.
#[test]
fn a_button_says_what_it_does() {
    let banned = ["OK", "Ok", "Yes", "No", "Submit", "Confirm", "Done"];
    let offenders: Vec<String> = drawn()
        .into_iter()
        .filter(|(at, line)| {
            quoted(line).iter().any(|text| {
                banned.contains(text) && !(*text == "Done" && at.contains("/board_page/"))
            })
        })
        .map(|(at, line)| format!("{at}: {}", line.trim()))
        .collect();
    assert!(
        offenders.is_empty(),
        "a button that only agrees at {offenders:#?}: its words are the verb of what it \
         does, with its object where the verb alone could mean two things."
    );
}

/// Words on screen join their clauses with a comma, a semicolon or a colon,
/// and part a line's pieces with ` · `: never a dash.
#[test]
fn on_screen_words_take_no_dash() {
    let offenders: Vec<String> = drawn()
        .into_iter()
        .filter(|(_, line)| quoted(line).iter().any(|text| text.contains('—')))
        .map(|(at, line)| format!("{at}: {}", line.trim()))
        .collect();
    assert!(
        offenders.is_empty(),
        "a dash in words on screen at {offenders:#?}: join the clauses with a comma, a \
         semicolon or a colon, and part a line's pieces with ` · `."
    );
}

/// A line standing where content would (nothing to show, content on its
/// way, a cap) is the UI crate's `meta_line` or `waiting_line`. Each copy a
/// page made of its own (`muted_line`, `said`) drifted in size or ink from
/// its neighbours'; the name most of them took is caught here. (`said` was
/// one too, but it also names a sentence held in a variable all over.)
#[test]
fn no_local_meta_line_helpers() {
    let offenders: Vec<String> = drawn()
        .into_iter()
        .filter(|(path, _)| !path.contains("crates/ui/"))
        .filter(|(_, line)| {
            let code = line.trim_start();
            code.starts_with("let muted_line =") || code.contains("fn muted_line(")
        })
        .map(|(at, _)| at)
        .collect();
    assert!(
        offenders.is_empty(),
        "draw a line standing for content with onehand_ui::meta_line: {offenders:?}"
    );
}

/// What a cap left out, or how much a filter shows, is said by the words
/// `onehand_core::cut` makes, so every list's line reads one way and its
/// count agrees with its noun. No other source, core's included, writes
/// them in a string of its own.
#[test]
fn cap_words_are_made_in_one_place() {
    const SAID: &[&str] = &["not shown", "Showing "];
    // Statements, not a list's cap: no count to agree with (a history kept
    // short, an index that stopped walking), content cut rather than a list
    // (a long file's lines), or words to an agent.
    const STATEMENTS: &[&str] = &[
        "Older messages in this conversation are not shown",
        "More documents not shown",
        "Showing the first ",
        "Showing the last ",
        "It is in the rail, not shown",
    ];
    let mut lines = drawn();
    for (path, text) in super::sources_under(&["crates/core/src"]) {
        if path.ends_with("tests.rs") || path.ends_with("core/src/cut.rs") {
            continue;
        }
        let production = text.split("#[cfg(test)]").next().unwrap_or_default();
        lines.extend(
            production
                .lines()
                .enumerate()
                .filter(|(_, line)| !line.trim_start().starts_with("//"))
                .map(|(n, line)| (format!("{path}:{}", n + 1), line.to_string())),
        );
    }
    let offenders: Vec<String> = lines
        .into_iter()
        .filter(|(_, line)| {
            quoted(line).iter().any(|words| {
                SAID.iter().any(|said| words.contains(said))
                    && !STATEMENTS.iter().any(|statement| words.contains(statement))
            })
        })
        .map(|(at, _)| at)
        .collect();
    assert!(
        offenders.is_empty(),
        "say a cap with onehand_ui::Cut (cut_line, Menu::cut, shown_of): {offenders:?}"
    );
}

/// The glossary's words to avoid that mean nothing else, so a scan of the
/// words on screen holds them without a false alarm. A common word on the
/// glossary's lists (task, job, chat, status) is left to review.
const AVOIDED: [&str; 14] = [
    "kanban",
    "swimlane",
    "wip limit",
    "hijack",
    "orchestrator",
    "sub-session",
    "icebox",
    "workflow run",
    "pipeline run",
    "precheck",
    "cron job",
    "official agent",
    "custom agent",
    "definition of done",
];

/// What is on screen speaks the glossary's words, never the ones it says to
/// avoid.
#[test]
fn on_screen_words_avoid_what_the_glossary_avoids() {
    let glossary = std::fs::read_to_string(super::workspace_root().join("GLOSSARY.md"))
        .expect("GLOSSARY.md")
        .to_lowercase();
    let avoid_lines: Vec<&str> = glossary
        .lines()
        .filter(|l| l.starts_with("_avoid_"))
        .collect();
    for word in AVOIDED {
        assert!(
            avoid_lines.iter().any(|l| l.contains(word)),
            "`{word}` is no longer on an _Avoid_ line of GLOSSARY.md: take it off AVOIDED"
        );
    }
    let offenders: Vec<String> = drawn()
        .into_iter()
        .filter(|(_, line)| {
            quoted(line).iter().any(|text| {
                let text = text.to_lowercase();
                AVOIDED.iter().any(|w| text.contains(w))
            })
        })
        .map(|(at, line)| format!("{at}: {}", line.trim()))
        .collect();
    assert!(
        offenders.is_empty(),
        "a word the glossary avoids is on screen at {offenders:#?}: use the glossary's term"
    );
}

/// A line standing in content's place says it plainly: no full stop at its
/// end, and a waiting line names its work on an ellipsis.
#[test]
fn a_line_in_contents_place_ends_as_its_kind_does() {
    let lines = [
        "meta_line(\"",
        "waiting_line(\"",
        "problem_line(\"",
        "hint(\"",
        "status_line(\"",
    ];
    let mut offenders = Vec::new();
    for (at, line) in drawn() {
        for opener in lines {
            for (i, _) in line.match_indices(opener) {
                let Some(text) = quoted(&line[i + opener.len() - 1..]).first().copied() else {
                    continue;
                };
                if text.ends_with('.') {
                    offenders.push(format!("{at}: ends on a full stop: {text}"));
                }
                if opener == "waiting_line(\"" && !text.ends_with('…') {
                    offenders.push(format!("{at}: a waiting line ends on `…`: {text}"));
                }
            }
        }
    }
    assert!(offenders.is_empty(), "{offenders:#?}");
}

/// A label says what a control does; its key is the tooltip's to give.
#[test]
fn a_label_never_spells_a_key() {
    let offenders: Vec<String> = drawn()
        .into_iter()
        .filter(|(_, line)| {
            [".label(\"", ".tall_label(\""].iter().any(|opener| {
                line.match_indices(opener).any(|(i, _)| {
                    quoted(&line[i + opener.len() - 1..])
                        .first()
                        .is_some_and(|text| {
                            ["Ctrl+", "Alt+", "Shift+", "Super+", "Cmd+"]
                                .iter()
                                .any(|k| text.contains(k))
                        })
                })
            })
        })
        .map(|(at, line)| format!("{at}: {}", line.trim()))
        .collect();
    assert!(
        offenders.is_empty(),
        "a label spells a key at {offenders:#?}: give the key in the tooltip"
    );
}

/// An icon is an SVG drawn with `onehand_ui::glyph`, never a pictograph in
/// words: a font may lack it, and it takes no ink from the palette.
#[test]
fn no_pictograph_stands_in_for_an_icon() {
    let pictograph = |c: char| matches!(c as u32, 0x2600..=0x27BF | 0x1F300..=0x1FAFF);
    let offenders: Vec<String> = drawn()
        .into_iter()
        .filter(|(_, line)| quoted(line).iter().any(|text| text.chars().any(pictograph)))
        .map(|(at, line)| format!("{at}: {}", line.trim()))
        .collect();
    assert!(
        offenders.is_empty(),
        "a pictograph on screen at {offenders:#?}: draw an `onehand_ui::Icon` with `glyph`"
    );
}
