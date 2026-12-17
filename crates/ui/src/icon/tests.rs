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
        .map(|icon| icon.asset_name())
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
            .find(|icon| icon.asset_name() == name.as_str())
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
    for name in Icon::ALL.iter().map(|icon| icon.asset_name()) {
        let path = format!("onehand/icons/{name}.svg");
        assert!(
            embedded(&path).is_some_and(|bytes| !bytes.is_empty()),
            "{name} must be embedded at {path}"
        );
    }
    // A path outside our own prefix serves nothing.
    assert!(embedded("icons/folder.svg").is_none());
    assert!(Assets.load("icons/folder.svg").ok().flatten().is_none());
}

/// The close mark is Lucide's `x`: both its strokes. The other marks are
/// held as files of our own, which came byte for byte from the library's
/// bundle.
#[test]
fn the_close_mark_draws_both_strokes() {
    let svg = embedded(&Icon::Close.path()).expect("embedded");
    let svg = std::str::from_utf8(svg).expect("text");
    for stroke in ["M18 6 6 18", "m6 6 12 12"] {
        assert!(svg.contains(stroke), "close draws {stroke}");
    }
}

mod glyph {
    use crate::{Icon, glyph};
    use gpui::{
        Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, Window, div, px,
    };

    /// Each way a glyph is sized, drawn by us and by the library side by side.
    struct Pairs;

    /// A way of sizing a glyph, and its name.
    /// A way of sizing a glyph, and the side of the square the library's
    /// icon took for it.
    type Way = (&'static str, fn(crate::Glyph) -> crate::Glyph, f32);

    fn ways() -> Vec<Way> {
        vec![
            ("bare", |g| g, 13.),
            ("meta", |g| g.beside_meta(), 12.),
            ("chrome", |g| g.beside_chrome(), 14.),
            ("sized", |g| g.size_4(), 16.),
            ("sized meta", |g| g.size_4().beside_meta(), 12.),
        ]
    }

    impl Render for Pairs {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            window.set_rem_size(px(16.));
            let cell = |key: String, child: gpui::AnyElement| {
                div()
                    .flex_none()
                    .debug_selector(move || key.clone())
                    .child(child)
            };
            div()
                .flex()
                .items_start()
                .text_size(px(13.))
                .children(ways().into_iter().map(|(name, way, _)| {
                    cell(
                        format!("ours {name}"),
                        way(glyph(Icon::Folder)).into_any_element(),
                    )
                }))
        }
    }

    /// A glyph stands as tall and as wide as the library's icon did, in each
    /// way it is sized: as tall as its text, at a step, or at a set size.
    #[gpui::test]
    fn a_glyph_takes_the_room_the_library_icon_took(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pairs);
        cx.run_until_parked();
        for (name, _, side) in ways() {
            let key: &'static str = format!("ours {name}").leak();
            let ours = cx.debug_bounds(key).expect("drawn");
            assert_eq!(ours.size, gpui::size(px(side), px(side)), "{name}");
        }
        let bare = cx.debug_bounds("ours bare").expect("drawn").size;
        assert_eq!(bare.height, px(13.), "a bare glyph is as tall as its text");
    }
}

/// A glyph draws in the ink set on it, and in the ink around it only when
/// none is set.
#[test]
fn a_glyph_takes_the_ink_set_on_it() {
    use gpui::Styled as _;
    let hue = |h: f32| gpui::Hsla {
        h,
        s: 1.,
        l: 0.5,
        a: 1.,
    };
    let (set, around) = (hue(0.), hue(0.6));
    let mut inked = super::glyph(Icon::Folder).text_color(set);
    assert_eq!(super::ink(inked.style(), around), set);
    let mut bare = super::glyph(Icon::Folder);
    assert_eq!(super::ink(bare.style(), around), around);
}
