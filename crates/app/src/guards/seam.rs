//! The component library is reached through the UI crate alone.
//!
//! The library moves under the app at every release, and is to be replaced by
//! one of the owner's own; both are cheap only while one crate names it. These
//! guards hold that door: no other member may depend on the library, and what
//! callers still take through the UI crate's temporary `kit` module is listed,
//! so the list shrinks as each family gets a type of the UI crate's own.

use super::{ui_sources, workspace_root};

/// The library's crates, as a manifest names them.
const LIBRARY: &[&str] = &["gpui-component", "gpui-base", "gpui-kit-assets"];

/// Every name a manifest's dependency tables declare, the `package` key read
/// over the table's own key, target-specific tables included.
fn declared_names(manifest: &toml::Value) -> Vec<String> {
    fn tables(value: &toml::Value) -> Vec<&toml::Value> {
        ["dependencies", "dev-dependencies", "build-dependencies"]
            .iter()
            .filter_map(|kind| value.get(kind))
            .collect()
    }
    let mut found = tables(manifest);
    if let Some(targets) = manifest.get("target").and_then(toml::Value::as_table) {
        for target in targets.values() {
            found.extend(tables(target));
        }
    }
    found
        .into_iter()
        .filter_map(toml::Value::as_table)
        .flat_map(|table| {
            table.iter().map(|(name, spec)| {
                spec.get("package")
                    .and_then(toml::Value::as_str)
                    .map_or_else(|| name.clone(), str::to_string)
            })
        })
        .collect()
}

/// The workspace members, as written in the root manifest.
fn members() -> Vec<String> {
    let text = std::fs::read_to_string(workspace_root().join("Cargo.toml")).expect("root manifest");
    let root: toml::Value = text.parse().expect("root manifest parses");
    root["workspace"]["members"]
        .as_array()
        .expect("members")
        .iter()
        .filter_map(toml::Value::as_str)
        .map(str::to_string)
        .collect()
}

/// The first-party members whose own manifest names one of `crates`.
/// `vendor/` is upstream code and holds its own dependencies.
fn members_naming(crates: &[&str]) -> Vec<String> {
    let root = workspace_root();
    let members = members();
    assert!(
        members.iter().any(|m| m == "crates/ui"),
        "the member list no longer names crates/ui, so this guard reads nothing"
    );
    members
        .into_iter()
        .filter(|member| !member.starts_with("vendor/"))
        .filter(|member| {
            let path = root.join(member).join("Cargo.toml");
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let manifest: toml::Value = text
                .parse()
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            declared_names(&manifest)
                .iter()
                .any(|name| crates.contains(&name.as_str()))
        })
        .collect()
}

/// Each path a source outside the UI crate takes through `onehand_ui::kit`,
/// braces expanded, sorted and without repeats.
fn kit_paths_taken() -> Vec<String> {
    const KIT: &str = "onehand_ui::kit::";
    let mut out = std::collections::BTreeSet::new();
    for (path, text) in ui_sources() {
        // This file names the module it watches.
        if path.contains("/crates/ui/src/") || path.ends_with("guards/seam.rs") {
            continue;
        }
        let mut rest = text.as_str();
        while let Some(at) = rest.find(KIT) {
            rest = &rest[at + KIT.len()..];
            let end = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':' || c == '{'))
                .unwrap_or(rest.len());
            let head = &rest[..end];
            if let Some(open) = head.find('{') {
                let prefix = &head[..open];
                let close = rest.find('}').expect("a brace closes");
                for item in rest[open + 1..close].split(',') {
                    let item = item.split_whitespace().next().unwrap_or("");
                    if !item.is_empty() && item != "self" {
                        out.insert(format!("{prefix}{item}"));
                    }
                }
            } else {
                out.insert(head.trim_end_matches(':').to_string());
            }
        }
    }
    out.into_iter().collect()
}

/// Only the UI crate depends on the component library. Any other member
/// naming it, dev and build tables included, reaches past the door the UI
/// crate keeps, and the next release or the library's replacement breaks it
/// where nobody looks.
#[test]
fn only_the_ui_crate_reaches_the_component_library() {
    assert_eq!(
        members_naming(LIBRARY),
        vec!["crates/ui".to_string()],
        "only crates/ui may depend on {LIBRARY:?}"
    );
}

/// What callers still take through `onehand_ui::kit` is the listed set. A
/// family given a type of the UI crate's own leaves the list in that change;
/// a new path on it is a caller reaching for the library again.
#[test]
fn kit_paths_taken_are_the_listed_ones() {
    let taken = kit_paths_taken();
    let listed: Vec<String> = include_str!("kit_open.txt")
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    assert_eq!(
        taken,
        listed,
        "update crates/app/src/guards/kit_open.txt to what callers take through onehand_ui::kit:\n{}",
        taken.join("\n")
    );
}

/// The files outside the UI crate that draw a row from its parts: each holds
/// a row builder of its own, for a row no shared builder fits.
const ROW_BUILDERS: &[&str] = &[
    "crates/app/src/chat/pane/project_page.rs",
    "crates/app/src/chat/pane/resume_picker.rs",
    "crates/app/src/dialogs/rows.rs",
    "crates/app/src/rail/row.rs",
    "crates/app/src/tasks_page/detail.rs",
    "crates/app/src/tasks_page/detail/visits.rs",
    "crates/app/src/terminal/shells.rs",
    "crates/app/src/workspace_page.rs",
    "crates/claude-plugins/src/view/rows.rs",
    "crates/issues/src/view/detail.rs",
    "crates/issues/src/view/list/row.rs",
    "crates/issues/src/view/page/row.rs",
];

/// A row is drawn by its builder: `named_row` or `lead_row` from the UI
/// crate, or the one builder of its own a listed file keeps. A row put
/// together from its surface and its slot anywhere else is one more place
/// for the keys, the ring and the menu to drift from every other row's.
#[test]
fn rows_are_drawn_by_their_builders() {
    const PARTS: &[&str] = &["onehand_ui::row(", "row_surface(", "hover_slot("];
    let root = workspace_root();
    let mut offenders = std::collections::BTreeSet::new();
    for (path, text) in ui_sources() {
        let rel = std::path::Path::new(&path)
            .strip_prefix(&root)
            .map(|p| p.display().to_string())
            .unwrap_or(path.clone());
        if rel.starts_with("crates/ui/")
            || rel.ends_with("tests.rs")
            || rel.contains("/tests/")
            || rel.ends_with("guards/seam.rs")
            || ROW_BUILDERS.contains(&rel.as_str())
        {
            continue;
        }
        if PARTS.iter().any(|part| text.contains(part)) {
            offenders.insert(rel);
        }
    }
    assert!(
        offenders.is_empty(),
        "these draw a row from its parts; draw it with named_row or lead_row: {offenders:?}"
    );
}
