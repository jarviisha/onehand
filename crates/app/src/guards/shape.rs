//! Guards on the workspace's shape: what each crate exposes, which crates the
//! lint run reaches, where tests live, how long a file grows, and what a drive
//! may touch. Each was a sentence an agent had to read and remember; a check
//! holds it instead.

use super::visual::{test_only_files, without_tests};
use super::{sources_under, workspace_root};

/// The first-party members, `vendor/` left out: upstream code keeps its own
/// shape.
fn ours() -> Vec<String> {
    super::seam::members()
        .into_iter()
        .filter(|m| !m.starts_with("vendor/"))
        .collect()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A library item no other crate names is private, so `dead_code` reaches it.
#[test]
fn every_library_but_the_app_warns_on_unreachable_pub() {
    let missing: Vec<String> = ours()
        .into_iter()
        .filter(|m| m != "crates/app")
        .filter(|m| workspace_root().join(m).join("src/lib.rs").exists())
        .filter(|m| !read(&format!("{m}/src/lib.rs")).contains("#![warn(unreachable_pub)]"))
        .collect();
    assert!(
        missing.is_empty(),
        "{missing:?} lack `#![warn(unreachable_pub)]` in src/lib.rs"
    );
}

/// The app's modules are private, so `dead_code` sees into them; the binary
/// and the tests reach the two it names.
#[test]
fn the_app_exposes_only_assets_and_shell() {
    let public: Vec<String> = read("crates/app/src/lib.rs")
        .lines()
        .filter_map(|l| l.trim().strip_prefix("pub mod "))
        .map(|l| l.trim_end_matches(';').to_string())
        .collect();
    assert_eq!(
        public,
        ["assets", "shell"],
        "a new app module stays private"
    );
}

/// `make fmt` and `make clippy` reach every first-party crate by name; a crate
/// left out of `OURS` would never be formatted or linted, and nothing said so.
#[test]
fn the_makefile_lints_every_first_party_crate() {
    let make = read("Makefile");
    let start = make.find("OURS :=").expect("Makefile defines OURS");
    let mut listed = Vec::new();
    for line in make[start..].lines() {
        listed.extend(
            line.split_whitespace()
                .skip_while(|w| *w != "-p")
                .collect::<Vec<_>>()
                .chunks(2)
                .filter_map(|c| c.get(1).map(|s| s.to_string())),
        );
        if !line.trim_end().ends_with('\\') {
            break;
        }
    }
    let mut want: Vec<String> = ours()
        .iter()
        .map(|m| {
            let manifest: toml::Value = read(&format!("{m}/Cargo.toml")).parse().expect("manifest");
            manifest["package"]["name"]
                .as_str()
                .expect("name")
                .to_string()
        })
        .collect();
    want.sort();
    listed.sort();
    assert_eq!(
        listed, want,
        "the Makefile's OURS and the first-party members differ"
    );
}

/// Tests sit beside their code in `#[cfg(test)]` modules; a crate-level
/// `tests/` builds a binary of its own per file and sees only the public API.
#[test]
fn no_crate_has_an_integration_tests_directory() {
    let found: Vec<String> = super::seam::members()
        .into_iter()
        .filter(|m| workspace_root().join(m).join("tests").is_dir())
        .collect();
    assert!(found.is_empty(), "{found:?} hold a tests/ directory");
}

/// The line no file passes. A file is split around a thousand code lines,
/// along a seam that stands alone, into a sibling module (tests move to
/// `foo/tests.rs` first); this ceiling sits above that, so a file a little
/// past the mark waits for its seam rather than being cut mid-thought.
const MOST_LINES: usize = 1200;

/// A file's code lines: production lines that are neither blank nor comments.
fn code_lines(path: &str, source: &str, test_only: &[String]) -> Option<usize> {
    without_tests(path, source, test_only).map(|lines| {
        lines
            .iter()
            .filter(|(_, l)| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with("//")
            })
            .count()
    })
}

#[test]
fn no_file_passes_its_line_limit() {
    let dirs: Vec<String> = ours().iter().map(|m| format!("{m}/src")).collect();
    let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
    let sources = sources_under(&dirs);
    let test_only = test_only_files(&sources);
    let long: Vec<String> = sources
        .iter()
        .filter_map(|(path, source)| {
            code_lines(path, source, &test_only)
                .filter(|n| *n > MOST_LINES)
                .map(|n| format!("{path}: {n}"))
        })
        .collect();
    assert!(
        long.is_empty(),
        "past {MOST_LINES} code lines: {long:#?}; split each along a seam that stands alone"
    );
}

/// The drives in core that still read the clock or touch the disk, each with
/// what it reads; a new one fails until it takes its time and its files from
/// its carrier.
const IMPURE_DRIVES: &[(&str, &str)] = &[(
    "crates/core/src/host/route/drive.rs",
    "reads Instant::now for a host's standing and writes its switch file",
)];

/// A drive decides; its carrier reads the clock and does the I/O, so a drive
/// is tested with no disk and no waiting.
#[test]
fn a_drive_reads_no_clock_and_touches_no_disk() {
    let sources = sources_under(&["crates/core/src"]);
    let test_only = test_only_files(&sources);
    let root = workspace_root().display().to_string();
    let mut offenders = Vec::new();
    for (path, source) in &sources {
        let rel = path.trim_start_matches(&root).trim_start_matches('/');
        if !rel.ends_with("/drive.rs") || IMPURE_DRIVES.iter().any(|(p, _)| *p == rel) {
            continue;
        }
        for (n, line) in without_tests(path, source, &test_only).unwrap_or_default() {
            let code = line.split("//").next().unwrap_or("");
            if [
                "Instant::now",
                "SystemTime::now",
                "std::fs::",
                "std::thread::",
                "Utc::now",
                "Local::now",
            ]
            .iter()
            .any(|bad| code.contains(bad))
            {
                offenders.push(format!("{rel}:{n}: {}", line.trim()));
            }
        }
    }
    for (path, _) in IMPURE_DRIVES {
        assert!(
            workspace_root().join(path).exists(),
            "{path} is gone: take it off IMPURE_DRIVES"
        );
    }
    assert!(
        offenders.is_empty(),
        "a drive reads the clock or the disk at {offenders:#?}: take the time or the file's \
         contents as an argument and leave the call to the carrier"
    );
}
