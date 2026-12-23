//! Git kept in one place: who may start `git`, and what the core's git
//! modules may name.

use super::visual::{test_only_files, without_tests};
use super::{sources_under, workspace_root};
use std::collections::BTreeSet;

/// The files that start `git` themselves, each with why.
const STARTS_GIT: &[(&str, &str)] = &[
    ("crates/core/src/git/run.rs", "the two ways core makes one"),
    (
        "crates/host/src/files.rs",
        "a clone, which has no checkout yet",
    ),
    (
        "crates/host/src/hub/branch.rs",
        "a branch mirror, a repository of onehand's own",
    ),
];

/// The modules of core its git modules may name: what lies below them.
const BELOW_GIT: &[&str] = &["diff", "fnv1a", "git", "label_for", "process"];

/// Every production line of the sources under `dirs`, comments left out, as
/// (workspace-relative path, line).
fn code_lines(dirs: &[&str]) -> Vec<(String, String)> {
    let root = workspace_root();
    let sources = sources_under(dirs);
    let test_only = test_only_files(&sources);
    sources
        .iter()
        .filter_map(|(path, text)| Some((path, without_tests(path, text, &test_only)?)))
        .flat_map(|(path, lines)| {
            let rel = std::path::Path::new(path)
                .strip_prefix(&root)
                .map_or_else(|_| path.clone(), |p| p.display().to_string());
            lines
                .into_iter()
                .filter(|(_, line)| !line.trim_start().starts_with("//"))
                .map(move |(_, line)| (rel.clone(), line))
        })
        .collect()
}

/// `git` is started in the listed files alone, so how it is started (what it
/// may ask, lock and take of time) is decided in few places. A listed file
/// that starts none any more is taken off the list.
#[test]
fn git_is_started_in_the_listed_files_alone() {
    let members = super::seam::members();
    let dirs: Vec<&str> = members
        .iter()
        .map(String::as_str)
        .filter(|dir| dir.starts_with("crates/"))
        .collect();
    let starts: BTreeSet<String> = code_lines(&dirs)
        .into_iter()
        .filter(|(_, line)| line.contains("Command::new(\"git\")"))
        .map(|(path, _)| path)
        .collect();
    let listed: BTreeSet<String> = STARTS_GIT.iter().map(|(p, _)| p.to_string()).collect();
    let new: Vec<_> = starts.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&starts).collect();
    assert!(
        new.is_empty(),
        "these start `git` themselves; ask `onehand_core::git`: {new:?}"
    );
    assert!(stale.is_empty(), "these start no `git` any more: {stale:?}");
}

/// A git nobody watches never holds its caller for good: core's git modules
/// and the files that start `git` run every command under a limit
/// (`output_within`), never through a plain `output()` or `status()`.
#[test]
fn every_git_command_has_a_limit() {
    let offenders: Vec<String> = code_lines(&["crates/core/src", "crates/host/src"])
        .into_iter()
        .filter(|(path, _)| {
            path.starts_with("crates/core/src/git/") || STARTS_GIT.iter().any(|(p, _)| p == path)
        })
        .filter(|(_, line)| line.contains(".output()") || line.contains(".status()"))
        .map(|(path, line)| format!("{path}: {}", line.trim()))
        .collect();
    assert!(
        offenders.is_empty(),
        "these wait on a command with no limit:\n{}",
        offenders.join("\n")
    );
}

/// The modules of the crate `line` names by path: `crate::NAME`, or each of
/// `crate::{NAME, ..}` written on one line.
fn crate_modules(line: &str) -> Vec<String> {
    let word = |s: &str| -> String {
        s.trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect()
    };
    line.split("crate::")
        .skip(1)
        .flat_map(|rest| match rest.strip_prefix('{') {
            Some(group) => {
                let mut depth = 0usize;
                group
                    .split(|c: char| {
                        match c {
                            '{' => depth += 1,
                            '}' => depth = depth.saturating_sub(1),
                            _ => {}
                        }
                        c == ',' && depth == 0
                    })
                    .map(word)
                    .collect()
            }
            None => vec![word(rest)],
        })
        .collect()
}

#[test]
fn a_crate_path_is_read_alone_and_in_a_group() {
    assert_eq!(crate_modules("use crate::task::Task;"), ["task"]);
    assert_eq!(
        crate_modules("use crate::{git::{run, repo}, issues};"),
        ["git", "issues"]
    );
    assert_eq!(crate_modules("let a = crate::fnv1a(b);"), ["fnv1a"]);
    assert!(crate_modules("use super::run::git;").is_empty());
}

/// Core's git modules know none of the layers above them: a project, a task,
/// an issue, a workspace, a forge or a conversation asks git, never the
/// other way.
#[test]
fn git_names_no_layer_above_it() {
    let offenders: Vec<String> = code_lines(&["crates/core/src"])
        .into_iter()
        .filter(|(path, _)| {
            path == "crates/core/src/git.rs" || path.starts_with("crates/core/src/git/")
        })
        .filter(|(_, line)| {
            crate_modules(line)
                .iter()
                .any(|name| !BELOW_GIT.contains(&name.as_str()))
        })
        .map(|(path, line)| format!("{path}: {}", line.trim()))
        .collect();
    assert!(
        offenders.is_empty(),
        "git names a layer above it; let the caller pass what it needs:\n{}",
        offenders.join("\n")
    );
}
