//! The storybook: a window onto `onehand_ui`'s parts, for the owner to look
//! at, in the app's own fonts, palette and zoom.
//!
//! It draws parts side by side (peers in one column, so one a few pixels off
//! its peers shows at once), parts put together as a screen puts them, at a
//! roomy and a narrow width, and one part at a time under strain (long names,
//! a narrow width, zoom), all at once rather than state by state.
//!
//! What it stays out of, on purpose: the app and its feature crates, and every
//! model, drive, session and I/O. A part gets plain sample values and handlers
//! that do nothing, but for a row builder's scene, where a press changes the
//! samples the storybook keeps as it would change the app's and says what it
//! did; a state a part does not have is said to be not applicable rather than
//! faked, and no part's API grows to make the samples look alike.
//! It draws only with `onehand_ui`, so it holds to the same rules as the app.
//! It is a tool for looking: a test that draws it proves nothing panics and
//! that each piece of a part stays inside its matrix cell, never that it
//! looks right.

#![warn(unreachable_pub)]

mod containers;
mod controls;
mod frame;
mod launch;
mod layers;
mod layout;
mod layouts;
mod marks;
mod matrix;
mod menus;
mod prose;
mod roles;
mod rows;
mod sample;
mod scenes;
mod splits;
mod strips;

use frame::Storybook;
use gpui::{App, AppContext as _};

/// Open the storybook's window and run until it is closed.
pub fn run() {
    gpui_platform::application()
        .with_assets(onehand_ui::Assets)
        .run(|cx: &mut App| {
            setup(cx);
            // Where the last run was, then what the command line names.
            let last = std::fs::read_to_string(launch::file()).unwrap_or_default();
            let args: Vec<String> = std::env::args().skip(1).collect();
            let place = launch::Place::default()
                .over(last.lines())
                .over(args.iter().map(String::as_str));
            onehand_ui::set_mode(place.mode, None, cx);
            cx.activate(true);
            cx.open_window(storybook_window(), |window, cx| {
                let storybook = cx.new(|cx| Storybook::new(cx).remembering(place));
                onehand_ui::window_root(storybook.into(), window, cx)
            })
            .expect("the storybook's window did not open");
        });
}

/// What the app sets up before its first window, with nothing behind it.
pub(crate) fn setup(cx: &mut App) {
    // Before anything else draws.
    onehand_ui::init(cx);
    // A root copies the layers registered when it is built, so this runs
    // before the window; the storybook holds no keys to release.
    onehand_ui::hear_key_up(cx, |_, _, _| {});
    // One key, so a part that shows the key a command is bound to has one
    // to show.
    cx.bind_keys([gpui::KeyBinding::new(
        sample::SAMPLE_KEY,
        sample::Sample,
        Some(sample::SAMPLE_CONTEXT),
    )]);
    // Before the palette names the bundled families.
    onehand_ui::fonts::register(cx);
    onehand_ui::install(
        onehand_ui::fonts::UI_FAMILY,
        onehand_ui::fonts::MONO_FAMILY,
        cx,
    );
    // Installing only stores the two palettes; choosing a mode is what puts
    // one in force, so without this the first frame is `init`'s default.
    onehand_ui::set_mode(onehand_ui::Mode::Light, None, cx);
}

/// An ordinary window with the desktop's own title bar: the storybook draws
/// none of its own.
fn storybook_window() -> gpui::WindowOptions {
    gpui::WindowOptions {
        titlebar: Some(gpui::TitlebarOptions {
            title: Some("onehand storybook".into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests;
