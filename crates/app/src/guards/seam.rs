//! The component library is reached through the UI crate alone.
//!
//! The library moves under the app at every release, and is to be replaced by
//! one of the owner's own; both are cheap only while one crate names it. These
//! guards hold that door: no other member may depend on the library, and the
//! UI crate's own surface names none of the library's items, so a caller
//! never reaches one through it.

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

/// The library's items a public signature of the UI crate names: a `pub use`
/// of a library path, or a public function, trait or type alias naming a
/// library path or a library item its file imports, or a public field naming
/// one, a tuple struct's included. A tuple struct's private field, a sealed
/// trait in a private module and the hidden `__private` module the dock's
/// panel macro expands to are not its surface.
///
/// A partial check, as every scan here is: an item reached through a
/// re-exported module, or named in a signature split across lines past its
/// first, is not seen.
fn library_items_exposed_by_ui() -> Vec<String> {
    let mut out = Vec::new();
    for (path, text) in ui_sources() {
        if !path.contains("/crates/ui/src/") || path.ends_with("tests.rs") {
            continue;
        }
        out.extend(
            exposed_in(&text)
                .into_iter()
                .map(|code| format!("{path}: {code}")),
        );
    }
    out
}

/// The lines of one source that put a library item on the UI crate's
/// surface: a public signature or a public field naming one. An impl of a
/// library trait, or for a library type, is not surface: no crate but this
/// one can name the library to call it.
fn exposed_in(text: &str) -> Vec<String> {
    const LIBRARY: &[&str] = &["gpui_component::", "gpui_base::", "gpui_kit_assets::"];
    let mut out = Vec::new();
    let mut imported = Vec::new();
    for statement in text.split(';') {
        let statement = statement.trim();
        let Some(body) = LIBRARY.iter().find_map(|lib| {
            statement
                .strip_prefix("use ")
                .and_then(|s| s.strip_prefix(*lib))
        }) else {
            continue;
        };
        // `X as Y` brings `Y` in, and `X as _` nothing.
        let words: Vec<&str> = body
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| !w.is_empty())
            .collect();
        let mut i = 0;
        while i < words.len() {
            let (name, step) = match words.get(i + 1) {
                Some(&"as") => (words.get(i + 2).copied().unwrap_or("_"), 3),
                _ => (words[i], 1),
            };
            if name.starts_with(|c: char| c.is_ascii_uppercase()) {
                imported.push(name.to_string());
            }
            i += step;
        }
    }
    let mut in_private = false;
    for line in text.lines() {
        let code = line.trim_start();
        if code.starts_with("mod private") || code.starts_with("pub mod __private") {
            in_private = true;
        }
        if in_private && line.starts_with('}') {
            in_private = false;
            continue;
        }
        if in_private {
            continue;
        }
        let signature = [
            "pub fn ",
            "pub trait ",
            "pub type ",
            "pub use ",
            "pub const ",
        ]
        .iter()
        .any(|kind| code.starts_with(kind));
        // A public field: `pub name: Type`, or a tuple struct's `pub Type`,
        // on its struct's line or on a line of its own.
        let field = code.strip_prefix("pub ").is_some_and(|rest| {
            rest.split_once(':').is_some_and(|(name, _)| {
                !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
            }) || rest.ends_with(',')
        }) || (code.starts_with("pub struct ")
            && (code.contains("(pub ") || code.contains(", pub ")));
        if !(signature || field) || code.starts_with("pub use dock::__private") {
            continue;
        }
        let names_library = LIBRARY.iter().any(|lib| code.contains(lib))
            || imported.iter().any(|name| {
                code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .any(|word| word == name)
            });
        if names_library {
            out.push(code.to_string());
        }
    }
    out
}

/// The scan reads a public field of a library type as the surface it is,
/// and takes an imported name by its alias.
#[test]
fn exposure_scan_sees_public_fields() {
    let text = "use gpui_component::{Foo, dialog::Dialog as LibDialog};\n\
        pub struct A {\n    pub x: gpui_component::Foo,\n}\n\
        pub struct B {\n    pub y: Foo,\n}\n\
        pub struct C {\n    pub z: LibDialog,\n}\n\
        pub struct D(pub Foo);\n\
        pub struct E(u8, pub gpui_component::Bar);\n\
        pub struct F(\n    pub Foo,\n);\n\
        pub struct G(Foo);\n\
        pub fn dialog() -> Dialog {}\n";
    let found = exposed_in(text);
    for wanted in [
        "pub x: gpui_component::Foo",
        "pub y: Foo",
        "pub z: LibDialog",
        "pub struct D(pub Foo)",
        "pub gpui_component::Bar",
        "pub Foo,",
    ] {
        assert!(
            found.iter().any(|line| line.contains(wanted)),
            "{wanted:?} not seen in {found:?}"
        );
    }
    assert!(
        !found.iter().any(|line| line.contains("G(Foo)")),
        "a tuple struct's private field is not its surface: {found:?}"
    );
    assert!(
        !found.iter().any(|line| line.contains("-> Dialog")),
        "a name brought in under an alias is not the name itself: {found:?}"
    );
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

/// The UI crate's surface names none of the library's items: what the app
/// draws with is the UI crate's own, so moving to the library's next release,
/// or to a set of the owner's own, changes the UI crate alone.
#[test]
fn the_ui_crate_exposes_no_library_item() {
    let exposed = library_items_exposed_by_ui();
    assert!(
        exposed.is_empty(),
        "these public items name the component library; give them a type of the UI crate's own:\n{}",
        exposed.join("\n")
    );
}

/// The files outside the UI crate that draw a row from its parts, each with
/// why no shared builder fits it.
const ROW_BUILDERS: &[(&str, &str)] = &[
    (
        "crates/app/src/rail/row.rs",
        "the rail's kit: its rows drag, fade where they are cut and stand chosen",
    ),
    (
        "crates/app/src/workspace_page.rs",
        "a project's tile in a wrapping grid, the one tile in the app",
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
    assert!(draws_from_parts("use onehand_ui::row_parts::surface as s;"));
    assert!(draws_from_parts(
        "use onehand_ui::row_parts as p;\np::surface(id)"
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

/// The files the port to plain GPUI has finished, workspace-relative. A
/// listed file, its tests and the modules nested under it name the library
/// no more: once a part is drawn with GPUI alone, the library does not come
/// back into it. A part can still delegate to a wrapper that reaches the
/// library, so a listing says the file is clean, not that its part is done.
const PORTED: &[&str] = &[
    "crates/ui/src/badge.rs",
    "crates/ui/src/boxes.rs",
    "crates/ui/src/button/look.rs",
    "crates/ui/src/choice.rs",
    "crates/ui/src/choice_mark.rs",
    "crates/ui/src/confirm.rs",
    "crates/ui/src/control_size.rs",
    "crates/ui/src/control_size/tests.rs",
    "crates/ui/src/dock/skin.rs",
    "crates/ui/src/field/boxes.rs",
    "crates/ui/src/field/code.rs",
    "crates/ui/src/field/element.rs",
    "crates/ui/src/field/frame.rs",
    "crates/ui/src/field/history.rs",
    "crates/ui/src/field/state.rs",
    "crates/ui/src/field/text.rs",
    "crates/ui/src/field/timing.rs",
    "crates/ui/src/fold_row.rs",
    "crates/ui/src/fonts.rs",
    "crates/ui/src/inert.rs",
    "crates/ui/src/ink.rs",
    "crates/ui/src/layout.rs",
    "crates/ui/src/lead_row.rs",
    "crates/ui/src/lines.rs",
    "crates/ui/src/list_detail.rs",
    "crates/ui/src/menu/context/tests.rs",
    "crates/ui/src/menu/tests.rs",
    "crates/ui/src/named_row.rs",
    "crates/ui/src/notice.rs",
    "crates/ui/src/overlay/dialog.rs",
    "crates/ui/src/overlay/place.rs",
    "crates/ui/src/overlay/sheet.rs",
    "crates/ui/src/page.rs",
    "crates/ui/src/pick_row.rs",
    "crates/ui/src/resize/handle.rs",
    "crates/ui/src/resize/state.rs",
    "crates/ui/src/row.rs",
    "crates/ui/src/row_actions.rs",
    "crates/ui/src/stepper.rs",
    "crates/ui/src/strip.rs",
    "crates/ui/src/tabs.rs",
    "crates/ui/src/toast.rs",
    "crates/ui/src/toggle.rs",
    "crates/ui/src/tokens.rs",
    "crates/ui/src/wait.rs",
    "crates/ui/src/whole.rs",
    "crates/ui/src/zoom.rs",
];

/// The lines of code in `text` naming one of the library's crates, comments
/// left out.
fn library_lines(text: &str) -> Vec<String> {
    const CRATES: &[&str] = &["gpui_component", "gpui_base", "gpui_kit_assets"];
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .filter(|line| {
            line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| CRATES.contains(&word))
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn the_library_scan_reads_code_not_comments() {
    let text = "use gpui_component::{Icon, Sizable};\n\
        // gpui_component's own icon, said in a comment\n\
        let a = ::gpui_base::h_resizable(id);\n\
        let b = my_gpui_component_shim();\n";
    assert_eq!(
        library_lines(text),
        vec![
            "use gpui_component::{Icon, Sizable};".to_string(),
            "let a = ::gpui_base::h_resizable(id);".to_string(),
        ]
    );
}

/// Whether the source at `rel` is `listed` or lives under it: its tests and
/// nested modules sit in the folder named for the file, and a `mod.rs` is
/// its folder.
fn covered(rel: &str, listed: &str) -> bool {
    let folder = listed
        .strip_suffix("/mod.rs")
        .or_else(|| listed.strip_suffix(".rs"))
        .unwrap_or(listed);
    rel == listed || rel.starts_with(&format!("{folder}/"))
}

#[test]
fn a_ported_file_covers_its_tests_and_nested_modules() {
    let file = "crates/ui/src/toggle.rs";
    assert!(covered("crates/ui/src/toggle.rs", file));
    assert!(covered("crates/ui/src/toggle/tests.rs", file));
    assert!(covered("crates/ui/src/toggle/inner/deep.rs", file));
    assert!(!covered("crates/ui/src/toggles.rs", file));
    assert!(!covered("crates/ui/src/toggle_row.rs", file));
    let module = "crates/app/src/chat/mod.rs";
    assert!(covered("crates/app/src/chat/mod.rs", module));
    assert!(covered("crates/app/src/chat/composer.rs", module));
    assert!(!covered("crates/app/src/chat_list.rs", module));
}

/// A file the port has finished names none of the library's crates, nor do
/// its tests or nested modules; and every listed path is a source this guard
/// reads, so a renamed file, or one outside the scanned crates, is not
/// silently let go.
#[test]
fn a_ported_file_names_no_library() {
    let root = workspace_root();
    let sources: Vec<(String, String)> = ui_sources()
        .into_iter()
        .map(|(path, text)| {
            let rel = std::path::Path::new(&path)
                .strip_prefix(&root)
                .map(|p| p.display().to_string())
                .unwrap_or(path);
            (rel, text)
        })
        .collect();
    let unread: Vec<_> = PORTED
        .iter()
        .filter(|listed| !sources.iter().any(|(rel, _)| rel == *listed))
        .collect();
    assert!(
        unread.is_empty(),
        "these ported files are gone or outside the scanned crates: {unread:?}"
    );
    let offenders: Vec<String> = sources
        .iter()
        .filter(|(rel, _)| PORTED.iter().any(|listed| covered(rel, listed)))
        .flat_map(|(rel, text)| {
            library_lines(text)
                .into_iter()
                .map(move |line| format!("{rel}: {line}"))
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "a ported file names the component library again:\n{}",
        offenders.join("\n")
    );
}
