//! Rows and boxes are drawn by the UI crate: outside it nothing gives the
//! pointer, lifts a surface, fills a row's hover or rounds a box by hand,
//! but in the listed files, each for its reason.

use super::builders::tokens;
use super::visual::production;

/// Who may fill with a hover's grey: neither is a row under the pointer.
const HOVER_FILLS: &[(&str, &str)] = &[
    (
        "crates/app/src/board_page/entries.rs",
        "a column or a row an issue is held over",
    ),
    ("crates/app/src/drag.rs", "what is being dragged"),
];

/// Who may draw a box's corner: parts no box of the UI crate can be.
const BOX_CORNERS: &[(&str, &str)] = &[
    (
        "crates/app/src/chat/composer/popup.rs",
        "a list on a control, whose rows run to its edge",
    ),
    (
        "crates/app/src/chat/pane/runs.rs",
        "a record drawn across transcript rows, a part of its edge in each",
    ),
    (
        "crates/app/src/chat/transcript/parts/detail_box.rs",
        "the fade over a detail's foot, cut to the corner under it",
    ),
    (
        "crates/app/src/chat/transcript/prose.rs",
        "an answer's fenced code",
    ),
    (
        "crates/storybook/src/layout.rs",
        "the frame a sample stands in",
    ),
];

/// The names `source` uses that only the UI crate may, as a kind each.
fn by_hand(name: &str) -> Option<&'static str> {
    match name {
        "cursor_pointer" | "PointingHand" => Some("the pointer"),
        "list_hover" | "window_hover" => Some("a hover's fill"),
        "radius_lg" | "rounded_lg" => Some("a box's corner"),
        _ if name == "shadow" || name.starts_with("shadow_") => Some("a lift"),
        _ => None,
    }
}

#[test]
fn each_kind_of_surface_is_told_by_its_name() {
    assert_eq!(by_hand("shadow_lg"), Some("a lift"));
    assert_eq!(by_hand("window_hover"), Some("a hover's fill"));
    assert_eq!(by_hand("window_hover_foreground"), None);
    assert_eq!(by_hand("shadowed"), None);
}

/// A style reached through a variable, a helper or a macro of another crate
/// is not seen, nor are a box of a hairline and the small corner, a hover
/// filled from `row_parts::fills` or with another grey, a ring drawn by hand,
/// or a second box in a listed file.
#[test]
fn a_row_or_a_box_is_drawn_by_the_ui_crate() {
    let mut used = std::collections::BTreeSet::new();
    let mut offenders = Vec::new();
    let mut read = 0;
    for (path, lines) in production() {
        if path.contains("crates/ui/src/") {
            continue;
        }
        read += 1;
        for (line, name) in tokens(&lines) {
            let Some(kind) = by_hand(&name) else { continue };
            let listed = match kind {
                "a hover's fill" => HOVER_FILLS,
                "a box's corner" => BOX_CORNERS,
                _ => &[],
            };
            match listed.iter().find(|(file, _)| path.ends_with(file)) {
                Some((file, _)) => _ = used.insert(*file),
                None => offenders.push(format!("{path}:{line}: {kind} ({name})")),
            }
        }
    }
    assert!(
        read > 100,
        "read {read} files -- this scan has stopped scanning"
    );
    assert!(
        offenders.is_empty(),
        "drawn by hand:\n{}\ntake the row or the box of the UI crate that plays the part; \
         where none does, give it one named for the role.",
        offenders.join("\n")
    );
    let stale: Vec<_> = HOVER_FILLS
        .iter()
        .chain(BOX_CORNERS)
        .filter(|(file, _)| !used.contains(file))
        .collect();
    assert!(stale.is_empty(), "listed and no longer drawn: {stale:?}");
}
