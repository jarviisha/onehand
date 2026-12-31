//! The workspace's shape: its members, the gpui-kit toolkit kept out of it,
//! the icons' licence shipped with the binary they are built into, and the
//! files that draw a row from its parts.
//!
//! The app was ported off gpui-kit onto plain GPUI; these guards hold that the
//! toolkit does not come back, neither in the resolved graph nor in a source.

use super::{sources_under, ui_sources, workspace_root};

/// The toolkit's crates begin so, as the lock names them: `gpui-component`,
/// `gpui-component-macros`, `gpui-base`, `gpui-kit-assets` and their kin.
const TOOLKIT: &[&str] = &["gpui-component", "gpui-base", "gpui-kit"];

/// The workspace members, as written in the root manifest.
pub(super) fn members() -> Vec<String> {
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

/// The lines of code in `text` naming one of the toolkit's crates, comments
/// left out.
fn toolkit_lines(text: &str) -> Vec<String> {
    const CRATES: &[&str] = &["gpui_component", "gpui_base", "gpui_kit"];
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .filter(|line| {
            line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| CRATES.iter().any(|name| word.starts_with(name)))
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn the_toolkit_scan_reads_code_not_comments() {
    let text = "use gpui_component::{Icon, Sizable};\n\
        // gpui_component's own icon, said in a comment\n\
        let a = ::gpui_base::h_resizable(id);\n\
        let b = my_gpui_component_shim();\n\
        use gpui_component_macros::IntoPlot;\n";
    assert_eq!(
        toolkit_lines(text),
        vec![
            "use gpui_component::{Icon, Sizable};".to_string(),
            "let a = ::gpui_base::h_resizable(id);".to_string(),
            "use gpui_component_macros::IntoPlot;".to_string(),
        ]
    );
}

/// None of the toolkit's crates is in the resolved graph: normal, build and
/// dev edges, every target, the vendored terminal included. CI builds
/// `--locked`, so the lock is the graph CI builds.
#[test]
fn no_toolkit_crate_is_in_the_lock() {
    let text = std::fs::read_to_string(workspace_root().join("Cargo.lock")).expect("Cargo.lock");
    let lock: toml::Value = text.parse().expect("Cargo.lock parses");
    let found: Vec<&str> = lock["package"]
        .as_array()
        .expect("packages")
        .iter()
        .filter_map(|p| p["name"].as_str())
        .filter(|name| TOOLKIT.iter().any(|toolkit| name.starts_with(toolkit)))
        .collect();
    assert!(
        found.is_empty(),
        "the toolkit is back in Cargo.lock: {found:?}"
    );
}

/// The icons built into the binary are Lucide's, whose licence asks its
/// notice go with every copy: the release archive carries it.
#[test]
fn the_release_carries_the_icons_licence() {
    let release = std::fs::read_to_string(workspace_root().join(".github/workflows/release.yml"))
        .expect("release workflow");
    assert!(
        workspace_root()
            .join("assets/icons/licenses/LUCIDE.txt")
            .is_file()
    );
    assert!(
        release.contains("cp assets/icons/licenses/LUCIDE.txt"),
        "the release archive no longer carries Lucide's licence"
    );
}

/// No member's source names a toolkit crate in code; a comment may.
#[test]
fn no_source_names_the_toolkit() {
    let members = members();
    let dirs: Vec<&str> = members.iter().map(String::as_str).collect();
    let offenders: Vec<String> = sources_under(&dirs)
        .into_iter()
        .filter(|(path, _)| !path.ends_with("guards/seam.rs"))
        .flat_map(|(path, text)| {
            toolkit_lines(&text)
                .into_iter()
                .map(move |line| format!("{path}: {line}"))
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "these name the toolkit again:\n{}",
        offenders.join("\n")
    );
}

/// The files outside the UI crate that draw a row from its parts, each with
/// why no shared builder fits it.
const ROW_BUILDERS: &[(&str, &str)] = &[
    (
        "crates/app/src/rail/row.rs",
        "the rail's kit: the slot its rows' controls stand in",
    ),
    (
        "crates/app/src/rail/project.rs",
        "a project's row: its fold, its facts and its actions laid over them, dragged",
    ),
    (
        "crates/app/src/rail/session.rs",
        "a session's two lines, faded where they are cut, its actions over the second, dragged",
    ),
    (
        "crates/app/src/workflows_page/step.rs",
        "a step's line on its timeline, its facts and its problem in it",
    ),
    (
        "crates/claude-plugins/src/view/rows.rs",
        "a menu of sections, checks and submenus, and a split button for a control",
    ),
    (
        "crates/issues/src/view/page/row.rs",
        "a table's row, its columns lined up under a head",
    ),
];

/// Whether `text` draws a row from the UI crate's row parts: whether its code
/// names the module at all, since a path, a `use` of a part and an alias of
/// the module each must.
fn draws_from_parts(text: &str) -> bool {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .any(|line| {
            line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| word == "row_parts")
        })
}

#[test]
fn a_row_drawn_from_its_parts_is_seen_under_an_alias() {
    assert!(draws_from_parts("use onehand_ui::row_parts::frame as s;"));
    assert!(draws_from_parts(
        "use onehand_ui::row_parts as p;\np::frame(id)"
    ));
    assert!(draws_from_parts("use onehand_ui::{lead_row, row_parts};"));
    assert!(draws_from_parts(
        "onehand_ui::row_parts::hover_slot(g, false, c)"
    ));
    assert!(!draws_from_parts(
        "onehand_ui::lead_row(name, &focus, title)"
    ));
}

/// A row is drawn by its builder: `named_row`, `lead_row`, `fold_row`,
/// `pick_row` or `tree_row` from the UI crate, or the one builder of its own
/// a listed file keeps. A row put together from its surface and its slot
/// anywhere else is one more place for the keys, the ring and the menu to
/// drift from every other row's. A listed file that no longer draws one is
/// taken off the list.
#[test]
fn rows_are_drawn_by_their_builders() {
    let root = workspace_root();
    let mut offenders = std::collections::BTreeSet::new();
    let mut kept = std::collections::BTreeSet::new();
    for (path, text) in ui_sources() {
        let rel = std::path::Path::new(&path)
            .strip_prefix(&root)
            .map(|p| p.display().to_string())
            .unwrap_or(path.clone());
        if rel.starts_with("crates/ui/")
            || rel.ends_with("tests.rs")
            || rel.contains("/tests/")
            || rel.ends_with("guards/seam.rs")
            || !draws_from_parts(&text)
        {
            continue;
        }
        match ROW_BUILDERS.iter().any(|(listed, _)| *listed == rel) {
            true => _ = kept.insert(rel),
            false => _ = offenders.insert(rel),
        }
    }
    assert!(
        offenders.is_empty(),
        "these draw a row from its parts; draw it with a row builder: {offenders:?}"
    );
    let stale: Vec<_> = ROW_BUILDERS
        .iter()
        .map(|(listed, _)| *listed)
        .filter(|listed| !kept.contains(*listed))
        .collect();
    assert!(
        stale.is_empty(),
        "these no longer draw a row from its parts: {stale:?}"
    );
}
