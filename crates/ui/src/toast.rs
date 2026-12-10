//! The four kinds of toast, and the one shape every toast's words take.
//!
//! The kind is chosen by what the news means: an action that failed, one done
//! only in part or that now needs the person, a long or background action
//! finished, or news that asks for nothing. A toast is one sentence with no
//! trailing period, which is trimmed here rather than at every source: much of
//! what a toast says is a reason written for other places too (a log line, an
//! issue comment), where the sentence keeps its period.
//!
//! Here rather than in the app for the reason [`crate::action`] is: a feature
//! crate's press can fail too, and says so the way the app's does.

use crate::Toast;
use gpui::{App, Window};
use gpui_component::notification::Notification;
use std::fmt::Display;

/// An action a person started that failed: *<What> failed: <why>*.
pub fn failed(what: &str, why: impl Display) -> Toast {
    Toast(Notification::error(failed_line(what, &why.to_string())))
}

/// An action a person started that failed, with the one way out the person
/// has from here: a button saying `then`, which does `press` and closes the
/// toast. The toast stays until it is answered or closed, since a way out
/// that hid itself would be gone before it was read; the same failure again
/// takes the place of the one standing rather than piling up beside it. The
/// library sizes the button to the toast's words.
pub fn failed_then(
    what: &str,
    why: impl Display,
    then: impl Into<gpui::SharedString>,
    press: impl Fn(&mut Window, &mut App) + 'static,
) -> Toast {
    struct WayOut;
    let (then, press) = (then.into(), std::rc::Rc::new(press));
    Toast(
        failed(what, why)
            .0
            .id1::<WayOut>(gpui::SharedString::from(what.to_string()))
            .action(move |_, _, cx| {
                use gpui::Styled as _;
                use gpui_component::button::{Button, ButtonVariants as _};
                let press = press.clone();
                // The notification takes the library's own button, until
                // toasts are drawn here.
                #[expect(
                    clippy::disallowed_methods,
                    reason = "the library's notification takes only its own button"
                )]
                let button = Button::new("toast-way-out").cursor_pointer();
                button.secondary().label(then.clone()).on_click(cx.listener(
                    move |note: &mut Notification, _, window, cx| {
                        press(window, cx);
                        note.dismiss(window, cx);
                    },
                ))
            }),
    )
}

/// An action that failed with no reason to give beyond its own name.
pub fn error(text: impl Display) -> Toast {
    Toast(Notification::error(line(&text.to_string())))
}

/// Done only in part, or something that now needs the person.
pub fn warning(text: impl Display) -> Toast {
    Toast(Notification::warning(line(&text.to_string())))
}

/// A long or background action finished, which the screen does not already
/// show.
pub fn success(text: impl Display) -> Toast {
    Toast(Notification::success(line(&text.to_string())))
}

/// News that asks for nothing.
pub fn info(text: impl Display) -> Toast {
    Toast(Notification::info(line(&text.to_string())))
}

/// Say how a write went, once: what `doing` failed at and why, or `done`
/// when it went and the screen does not already show it.
pub fn report<E: Display>(
    window: &mut Window,
    cx: &mut App,
    doing: &str,
    done: Option<&str>,
    written: Result<(), E>,
) {
    let note = match written {
        Ok(()) => done.map(success),
        Err(why) => Some(failed(doing, why)),
    };
    if let Some(note) = note {
        crate::Overlays::toast(window, note, cx);
    }
}

fn failed_line(what: &str, why: &str) -> String {
    line(&format!("{what} failed: {why}"))
}

/// `text` as a toast's one sentence: trimmed, its trailing period gone.
fn line(text: &str) -> String {
    let text = text.trim();
    text.strip_suffix('.').unwrap_or(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::{failed_line, line};

    #[test]
    fn a_toast_is_one_sentence_without_its_period() {
        assert_eq!(line("Removed the folder."), "Removed the folder");
        assert_eq!(line("  Reading…  "), "Reading…");
        assert_eq!(line("No period"), "No period");
        assert_eq!(
            failed_line("Saving the shortcuts", "permission denied."),
            "Saving the shortcuts failed: permission denied"
        );
    }
}
