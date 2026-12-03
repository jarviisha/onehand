use super::{Assets, Icon, embedded};
use gpui::AssetSource as _;

/// Every icon, the library's bundled shapes among them, names a path the
/// window's asset source serves: one that resolves to nothing draws nothing,
/// and nothing else would say so.
#[test]
fn every_icon_names_a_served_path() {
    assert!(
        Icon::ALL.contains(&Icon::Folder),
        "the bundled shapes are named too"
    );
    for icon in Icon::ALL.iter().copied() {
        let path = icon.path();
        assert!(
            Assets
                .load(&path)
                .ok()
                .flatten()
                .is_some_and(|bytes| !bytes.is_empty()),
            "{icon:?} must load at {path}"
        );
    }
}

/// The registry, the pinned manifest and the checked-in SVGs must agree:
/// each is easy to update alone, and any two of them agreeing is not enough
/// to render an icon.
#[test]
fn registry_and_manifest_have_the_same_assets() {
    let manifest = include_str!("../../../../assets/icons/manifest.toml")
        .parse::<toml::Value>()
        .expect("icon manifest must be valid TOML");
    let mut declared = manifest["icons"]
        .as_table()
        .expect("icon manifest must contain an [icons] table")
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let mut registered = Icon::ALL
        .iter()
        .filter_map(|icon| icon.asset_name())
        .collect::<Vec<_>>();
    declared.sort_unstable();
    registered.sort_unstable();
    assert_eq!(registered, declared, "registry and manifest differ");
}

/// The stroke overrides are applied by the sync script, into files this
/// repo then ships. Nothing at build time reruns that script, so the shipped
/// bytes are the only evidence it ran -- and the one failure mode that
/// leaves no trace is a sync performed before the override existed, or a
/// weight edited back by hand. Read the files and check.
#[test]
fn every_stroke_override_names_a_fetched_icon_and_reached_its_file() {
    let manifest = include_str!("../../../../assets/icons/manifest.toml")
        .parse::<toml::Value>()
        .expect("icon manifest must be valid TOML");
    let fetched = manifest["icons"]
        .as_table()
        .expect("icon manifest must contain an [icons] table");
    let Some(strokes) = manifest.get("stroke").and_then(toml::Value::as_table) else {
        return;
    };
    for (name, width) in strokes {
        assert!(
            fetched.contains_key(name),
            "{name} has a stroke override but is not fetched"
        );
        let width = width
            .as_str()
            .expect("a stroke width is written as a string");
        let icon = Icon::ALL
            .iter()
            .copied()
            .find(|icon| icon.asset_name() == Some(name.as_str()))
            .expect("registry and manifest agree, checked above");
        let svg = embedded(&format!("onehand/icons/{name}.svg")).expect("embedded");
        let svg = std::str::from_utf8(svg).expect("an SVG is text");
        assert!(
            svg.contains(&format!("stroke-width=\"{width}\"")),
            "{icon:?} ships at a different weight than the manifest declares"
        );
    }
}

#[test]
fn every_icon_resolves_through_the_prefixed_path() {
    for name in Icon::ALL.iter().filter_map(|icon| icon.asset_name()) {
        let path = format!("onehand/icons/{name}.svg");
        assert!(
            embedded(&path).is_some_and(|bytes| !bytes.is_empty()),
            "{name} must be embedded at {path}"
        );
    }
    // A bundled library path must fall through to gpui-kit-assets.
    assert!(embedded("icons/folder.svg").is_none());
}
