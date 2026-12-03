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
