//! Guards on the routes the repository's own Markdown gives: a path to the
//! code, a link to a section, a test named as what checks a rule, a rule's id.
//!
//! Every one of them goes stale with no signal. A module is split or renamed, a
//! heading is reworded while the documents are shortened, a test is renamed,
//! and the line pointing at it still reads as true. The documents are what an
//! agent is sent to first, so a dead route sends it to the wrong place, or
//! nowhere, at the very start of a change.
//!
//! History and archives are left out: their routes were true when written and
//! are never edited to follow a rename.

use super::{documents, sources_under};
use std::collections::{HashMap, HashSet};

/// The parts of a document's path whose files are history or archives, not
/// this repository's prose, or another checkout of it (an agent's worktree
/// holds every document again, each rule id defined a second time).
const NOT_ROUTES: [&str; 6] = [
    "/.claude/worktrees/",
    "/CHANGELOG.md",
    "/.superpowers/",
    "/assets/",
    "/vendor/",
    "/docs/superpowers/",
];

/// What a path to the repository's own files starts with.
const WORKSPACE_PATHS: [&str; 5] = ["crates/", "docs/", "vendor/", ".claude/", "scripts/"];

/// Places a document names that may hold nothing yet, and so are not in a
/// checkout: git keeps no empty folder.
const MAY_BE_EMPTY: [&str; 2] = ["docs/proposals/", "docs/superpowers/"];

/// Whether the document at `path` is held to its routes.
fn is_route(path: &str) -> bool {
    !NOT_ROUTES.iter().any(|skip| path.contains(skip))
}

#[test]
fn only_this_checkouts_own_documents_are_held() {
    assert!(is_route("/repo/docs/tasks.md"));
    assert!(is_route("/repo/.claude/skills/ui/SKILL.md"));
    assert!(!is_route("/repo/CHANGELOG.md"));
    assert!(!is_route("/repo/.claude/worktrees/agent-1/docs/tasks.md"));
}

/// The documents read here, as (path relative to the workspace, text).
fn scanned() -> Vec<(String, String)> {
    let root = super::workspace_root().display().to_string();
    documents()
        .into_iter()
        .filter(|(path, _)| is_route(path))
        .map(|(path, text)| {
            let rel = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .trim_start_matches('/')
                .to_string();
            (rel, text)
        })
        .collect()
}

/// Each line of `text` outside a fenced block, numbered from 1.
fn prose(text: &str) -> Vec<(usize, &str)> {
    let mut fenced = false;
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push((n + 1, line));
        }
    }
    out
}

/// The stretches of `line` between single backticks.
fn backticked(line: &str) -> Vec<&str> {
    line.split('`').skip(1).step_by(2).collect()
}

/// A heading's anchor as the forge writes it: lower case, letters, digits,
/// `-` and `_` kept, a space made `-`, everything else dropped.
fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// Every anchor `text` offers, a repeated heading suffixed `-1`, `-2`.
fn anchors(text: &str) -> HashSet<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = HashSet::new();
    for (_, line) in prose(text) {
        let Some(title) = line.strip_prefix('#') else {
            continue;
        };
        let title = title.trim_start_matches('#');
        if !title.starts_with(' ') {
            continue;
        }
        let base = slug(title);
        let count = seen.entry(base.clone()).or_insert(0);
        out.insert(if *count == 0 {
            base.clone()
        } else {
            format!("{base}-{count}")
        });
        *count += 1;
    }
    out
}

/// The targets of the relative links on `line`: no scheme, no mail.
fn links(line: &str) -> Vec<&str> {
    line.match_indices("](")
        .filter_map(|(at, _)| {
            let rest = &line[at + 2..];
            let end = rest.find(')')?;
            let target = rest[..end].split_whitespace().next()?;
            (!target.contains("://") && !target.starts_with("mailto:")).then_some(target)
        })
        .collect()
}

/// The rule ids on `line`: one of `TCKLSW`, a dash, two digits, standing alone.
fn rule_ids(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    for at in 0..bytes.len().saturating_sub(3) {
        let alone_before = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        let alone_after = bytes
            .get(at + 4)
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'-');
        if alone_before
            && b"TCKLSW".contains(&bytes[at])
            && bytes[at + 1] == b'-'
            && bytes[at + 2].is_ascii_digit()
            && bytes[at + 3].is_ascii_digit()
            && alone_after
        {
            out.push(line[at..at + 4].to_string());
        }
    }
    out
}

/// The rule id a heading line defines, if it is one: `#### X-NN Title`.
fn defined_id(line: &str) -> Option<String> {
    let title = line.strip_prefix("####")?.trim_start_matches('#').trim();
    let id = rule_ids(title).into_iter().next()?;
    title.starts_with(&id).then_some(id)
}

#[test]
fn slug_keeps_letters_digits_and_dashes() {
    assert_eq!(slug("Retry and Resume"), "retry-and-resume");
    assert_eq!(
        slug("S-04 A change, `taken` back"),
        "s-04-a-change-taken-back"
    );
    assert_eq!(slug("A, b: c"), "a-b-c");
}

#[test]
fn a_repeated_heading_is_suffixed() {
    let found = anchors("# Top\n## Rows\n```\n## Fenced\n```\n## Rows\n");
    assert!(found.contains("rows") && found.contains("rows-1") && found.contains("top"));
    assert!(!found.contains("fenced"));
}

#[test]
fn links_are_the_relative_ones() {
    assert_eq!(
        links("see [x](tasks.md#retry-and-resume), [y](https://a.b) and [z](#rows \"t\")"),
        vec!["tasks.md#retry-and-resume", "#rows"]
    );
}

#[test]
fn rule_ids_stand_alone() {
    assert_eq!(
        rule_ids("`S-04` and K-09, not XS-04 or S-045 or T-01a"),
        vec!["S-04", "K-09"]
    );
    assert_eq!(defined_id("#### S-14 Waiting"), Some("S-14".into()));
    assert_eq!(defined_id("#### Waiting, as S-14 says"), None);
}

#[test]
fn every_workspace_path_in_a_document_exists() {
    let root = super::workspace_root();
    let mut dead = Vec::new();
    for (path, text) in scanned() {
        for (n, line) in prose(&text) {
            for token in backticked(line) {
                if !WORKSPACE_PATHS.iter().any(|p| token.starts_with(p))
                    || token.contains(['*', '<', '{', '…', ' ', '$'])
                {
                    continue;
                }
                // A line or an item named after the file is not the file. A
                // skill names its own files from its folder.
                let file = token.split([':', '#']).next().unwrap_or(token);
                let beside = std::path::Path::new(&path)
                    .parent()
                    .map(|d| root.join(d).join(file));
                if !MAY_BE_EMPTY.contains(&file)
                    && !root.join(file).exists()
                    && !beside.is_some_and(|b| b.exists())
                {
                    dead.push(format!("{path}:{n}: `{token}`"));
                }
            }
        }
    }
    assert!(
        dead.is_empty(),
        "paths that name nothing:\n{}",
        dead.join("\n")
    );
}

#[test]
fn every_relative_link_and_anchor_resolves() {
    let root = super::workspace_root();
    let docs = scanned();
    let offered: HashMap<&str, HashSet<String>> =
        docs.iter().map(|(p, t)| (p.as_str(), anchors(t))).collect();
    let mut dead = Vec::new();
    for (path, text) in &docs {
        let dir = std::path::Path::new(path)
            .parent()
            .unwrap_or(std::path::Path::new(""));
        for (n, line) in prose(text) {
            for target in links(line) {
                let (file, anchor) = target.split_once('#').unwrap_or((target, ""));
                let file = if file.is_empty() {
                    path.clone()
                } else {
                    normalize(&dir.join(file))
                };
                if !root.join(&file).exists() {
                    dead.push(format!("{path}:{n}: {target} (no file)"));
                } else if !anchor.is_empty()
                    && file.ends_with(".md")
                    && offered
                        .get(file.as_str())
                        .is_some_and(|found| !found.contains(anchor))
                {
                    dead.push(format!("{path}:{n}: {target} (no heading)"));
                }
            }
        }
    }
    assert!(
        dead.is_empty(),
        "links that lead nowhere:\n{}",
        dead.join("\n")
    );
}

/// `path` with its `.` and `..` parts resolved, as a workspace-relative string.
fn normalize(path: &std::path::Path) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.iter().filter_map(|p| p.to_str()) {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

#[test]
fn every_test_named_as_a_checker_exists() {
    let sources = sources_under(&["crates", "vendor"]);
    // A lint's banned call is named beside its checker too, and a crate or
    // module as what a rule's checks sit in; neither is a test.
    let lints = std::fs::read_to_string(super::workspace_root().join("clippy.toml"))
        .expect("the lint configuration");
    let crates = crate_names();
    let mut missing = Vec::new();
    for (path, text) in scanned() {
        let mut within = false;
        for (n, line) in prose(&text) {
            let trimmed = line.trim_start();
            if trimmed.contains("Checked by") {
                within = true;
            } else if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("- **")
            {
                within = false;
            }
            if !within {
                continue;
            }
            for name in backticked(line) {
                let is_fn_name = name.contains('_')
                    && name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                if is_fn_name && !lints.contains(name) && !names_code(name, &sources, &crates) {
                    missing.push(format!("{path}:{n}: `{name}`"));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "checkers that do not exist:\n{}",
        missing.join("\n")
    );
}

/// The workspace's crates as code names them: `onehand-ui` is `onehand_ui`.
fn crate_names() -> Vec<String> {
    let root = super::workspace_root();
    let mut names = Vec::new();
    for dir in ["crates", "vendor"] {
        let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(manifest) = std::fs::read_to_string(entry.path().join("Cargo.toml")) else {
                continue;
            };
            let name = manifest
                .lines()
                .find_map(|line| line.trim().strip_prefix("name = \""))
                .and_then(|rest| rest.strip_suffix('"'));
            names.extend(name.map(|name| name.replace('-', "_")));
        }
    }
    names
}

/// Whether `name` is a function, a module or a crate in `sources` and
/// `crates`: a path that merely starts with it names none of them.
fn names_code(name: &str, sources: &[(String, String)], crates: &[String]) -> bool {
    let (function, module) = (format!("fn {name}("), format!("mod {name}"));
    crates.iter().any(|c| c == name)
        || sources.iter().any(|(_, s)| {
            s.contains(&function)
                || s.match_indices(&module).any(|(at, _)| {
                    s[at + module.len()..].starts_with([';', ' ', '{'])
                        && !s[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
                })
        })
}

#[test]
fn a_name_used_only_as_a_paths_head_is_no_checker() {
    let sources = [(
        "lib.rs".to_string(),
        "mod rows;\nfn a_row_wraps() {}\nlet _ = gone_test::thing;".to_string(),
    )];
    let crates = ["onehand_ui".to_string()];
    assert!(names_code("a_row_wraps", &sources, &crates));
    assert!(names_code("rows", &sources, &crates));
    assert!(names_code("onehand_ui", &sources, &crates));
    assert!(!names_code("gone_test", &sources, &crates));
    assert!(!names_code("row", &sources, &crates), "a module's start");
}

#[test]
fn every_rule_id_is_defined_once_and_cited_ids_exist() {
    let docs = scanned();
    let mut defined: HashMap<String, Vec<String>> = HashMap::new();
    for (path, text) in &docs {
        for (n, line) in prose(text) {
            if let Some(id) = defined_id(line) {
                defined.entry(id).or_default().push(format!("{path}:{n}"));
            }
        }
    }
    let mut wrong: Vec<String> = defined
        .iter()
        .filter(|(_, at)| at.len() > 1)
        .map(|(id, at)| format!("{id} defined at {}", at.join(", ")))
        .collect();
    for (path, text) in &docs {
        for (n, line) in text.lines().enumerate() {
            for id in rule_ids(line) {
                if !defined.contains_key(&id) {
                    wrong.push(format!(
                        "{path}:{}: {id} is cited and defined nowhere",
                        n + 1
                    ));
                }
            }
        }
    }
    wrong.sort();
    assert!(
        wrong.is_empty(),
        "rule ids out of order:\n{}",
        wrong.join("\n")
    );
}

/// A code fence closes on a bare fence. An opener written inside a block (a
/// fence line repeated by mistake) is content, so every heading after it
/// renders as code and the document reads as one block.
#[test]
fn every_code_fence_closes() {
    let mut problems = Vec::new();
    for (path, text) in scanned() {
        let mut open: Option<usize> = None;
        for (n, line) in text.lines().enumerate() {
            let t = line.trim_start();
            if !t.starts_with("```") {
                continue;
            }
            match open {
                None => open = Some(n + 1),
                Some(_) if t.trim_end() == "```" => open = None,
                Some(at) => problems.push(format!(
                    "{path}:{}: a fence with an info string inside the block opened at {at}",
                    n + 1
                )),
            }
        }
        if let Some(at) = open {
            problems.push(format!("{path}:{at}: a block never closes"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A skill is found by its folder's name and chosen by its description.
#[test]
fn every_skill_names_its_folder_and_says_when_to_use_it() {
    let mut problems = Vec::new();
    for (path, text) in scanned() {
        let Some(dir) = path
            .strip_prefix(".claude/skills/")
            .and_then(|rest| rest.strip_suffix("/SKILL.md"))
        else {
            continue;
        };
        let head: Vec<&str> = text.lines().take(3).collect();
        let named =
            head.first() == Some(&"---") && head.get(1) == Some(&format!("name: {dir}").as_str());
        let described = head
            .get(2)
            .is_some_and(|l| l.len() > "description: ".len() && l.starts_with("description: "));
        if !named || !described {
            problems.push(format!(
                "{path}: opens `---`, `name: {dir}`, `description: …`"
            ));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A rule's id is the contract's index, never something code carries: code
/// says the rule in its own words, so renumbering the contract touches no code.
#[test]
fn code_carries_no_rule_id() {
    let mut sources = sources_under(&["crates"]);
    sources.push((
        "clippy.toml".to_string(),
        std::fs::read_to_string(super::workspace_root().join("clippy.toml")).expect("clippy.toml"),
    ));
    let offenders: Vec<String> = sources
        .iter()
        .filter(|(path, _)| !path.ends_with("guards/docs.rs"))
        .flat_map(|(path, text)| {
            text.lines().enumerate().filter_map(move |(n, line)| {
                let ids = rule_ids(line);
                (!ids.is_empty()).then(|| format!("{path}:{}: {ids:?}", n + 1))
            })
        })
        .collect();
    assert!(offenders.is_empty(), "rule ids in code at {offenders:#?}");
}

/// Every document an agent may be sent to, with the most it may hold, in KiB.
///
/// Prose grows one helpful paragraph at a time, and each copy of what code or
/// a check already says is read on every task. A new document, or one past its
/// budget, fails here, so growing the set is an edit to this list that review
/// sees and the owner agrees to. A plan, spec or mock-up goes in `localDocs/`,
/// which is never tracked. The release history and vendored or asset
/// prose are not read as instructions and are left out.
const DOCUMENT_BUDGETS: [(&str, usize); 23] = [
    ("AGENTS.md", 11),
    ("CLAUDE.md", 2),
    ("GLOSSARY.md", 25),
    ("DESIGN.md", 43),
    ("README.md", 9),
    (".claude/rules/terminal.md", 3),
    (".claude/skills/drive/SKILL.md", 4),
    (".claude/skills/ui/SKILL.md", 14),
    (".claude/skills/ui/catalog.md", 6),
    (".claude/skills/ui-ship/SKILL.md", 2),
    (".claude/skills/ui-try/SKILL.md", 3),
    ("docs/agents.md", 11),
    ("docs/board.md", 19),
    ("docs/control.md", 24),
    ("docs/drives.md", 13),
    ("docs/hosts.md", 50),
    ("docs/known-gaps.md", 23),
    ("docs/rules-and-gotchas.md", 9),
    ("docs/schedules.md", 7),
    ("docs/screens.md", 25),
    ("docs/tasks.md", 24),
    ("docs/ui-patterns.md", 47),
    ("docs/workflows.md", 43),
];

#[test]
fn the_documents_are_a_closed_set_within_their_budgets() {
    let budgets: HashMap<&str, usize> = DOCUMENT_BUDGETS.into_iter().collect();
    let mut problems = Vec::new();
    let root = super::workspace_root().display().to_string();
    for (path, text) in documents() {
        // Unlike the route checks, `docs/superpowers/` and `docs/proposals/`
        // are held: they are where a skill's plan would otherwise land.
        const NOT_READ: [&str; 5] = [
            "/.claude/worktrees/",
            "/CHANGELOG.md",
            "/.superpowers/",
            "/assets/",
            "/vendor/",
        ];
        if NOT_READ.iter().any(|skip| path.contains(skip)) {
            continue;
        }
        let path = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .trim_start_matches('/');
        match budgets.get(path) {
            None => problems.push(format!(
                "{path}: not a known document; hold the rule with a test, lint or type, \
                 put a plan in localDocs/, or add it to DOCUMENT_BUDGETS with the owner's ask"
            )),
            Some(&kib) if text.len() > kib * 1024 => problems.push(format!(
                "{path}: {} bytes, past its {kib} KiB budget; cut what code or a check \
                 already says, or raise the budget with the owner's ask",
                text.len()
            )),
            Some(_) => {}
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
