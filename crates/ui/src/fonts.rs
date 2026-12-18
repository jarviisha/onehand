//! The two families onehand ships inside the binary, and their registration.
//!
//! A family the machine happens to have is a different typeface on every
//! desktop, with metrics of its own: on one, SF Pro Display sat every button
//! label a pixel under its icon, because the line box is centred from the
//! face's declared ascent and descent, not from the letters. Shipping the faces
//! makes the text the same everywhere, and a family that is registered here
//! always resolves.
//!
//! Be Vietnam Pro is drawn for interface text, with Vietnamese diacritics
//! designed in rather than stacked on; JetBrains Mono for code and the
//! terminal grid. Both are under the SIL Open Font
//! License, whose text sits beside the files in `assets/fonts/`.
//!
//! Static faces rather than the variable ones: one file per weight the app
//! asks for (regular, medium, semibold, bold, and italic for prose), so no
//! weight depends on how a platform's text stack handles variation axes.

use gpui::App;
use std::borrow::Cow;

/// The interface family: the theme's `font_family`.
pub const UI_FAMILY: &str = "Be Vietnam Pro";
/// The family for code, paths, diffs and the terminal: the theme's
/// `mono_font_family`, unless `[font].monospace` names another installed one.
pub const MONO_FAMILY: &str = "JetBrains Mono";

const FACES: &[&[u8]] = &[
    include_bytes!("../../../assets/fonts/BeVietnamPro-Regular.ttf"),
    include_bytes!("../../../assets/fonts/BeVietnamPro-Italic.ttf"),
    include_bytes!("../../../assets/fonts/BeVietnamPro-Medium.ttf"),
    include_bytes!("../../../assets/fonts/BeVietnamPro-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/BeVietnamPro-Bold.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Bold.ttf"),
];

/// Hand the faces to the text system. Before the theme is installed and before
/// the monospace scan, so both find the families already there. A failure is
/// reported and survived: the theme still names the families, and the text
/// falls back to the system's face as it did before they were shipped.
pub fn register(cx: &mut App) {
    let faces = FACES.iter().map(|bytes| Cow::Borrowed(*bytes)).collect();
    if let Err(err) = cx.text_system().add_fonts(faces) {
        eprintln!("onehand: the bundled fonts did not load: {err}");
    }
}

/// The family GPUI resolves on every platform.
const SYSTEM_UI: &str = ".SystemUIFont";

/// The monospace families tried, in order, before any are shipped or chosen:
/// the platform's own, then others commonly installed.
const SYSTEM_MONO: &[&str] = if cfg!(target_os = "macos") {
    &["Menlo", "Monaco", "Courier New"]
} else if cfg!(target_os = "windows") {
    &["Consolas", "Cascadia Mono", "Courier New"]
} else {
    &[
        "DejaVu Sans Mono",
        "Noto Sans Mono",
        "Liberation Mono",
        "Ubuntu Mono",
    ]
};

/// The interface and monospace families the palette starts in: the system's
/// interface face and the first monospace one installed, else the
/// interface face, since GPUI panics on a line laid in a family it lacks.
pub(crate) fn system(cx: &App) -> (gpui::SharedString, gpui::SharedString) {
    let installed = cx.text_system().all_font_names();
    let mono = SYSTEM_MONO
        .iter()
        .find(|family| installed.iter().any(|name| name == *family))
        .copied()
        .unwrap_or(SYSTEM_UI);
    (SYSTEM_UI.into(), mono.into())
}
