//! The desktop's wish for less motion, read into [`App::reduce_motion`],
//! which every entrance, scroll and spin here consults. GPUI never reads the
//! setting itself.
//!
//! Linux asks the XDG desktop portal's `org.freedesktop.appearance`
//! `reduced-motion` key, which GNOME and KDE back with their animation
//! switches, and follows it while the app runs. Elsewhere the flag is left
//! as it is.
//!
//! The app wins over the desktop: once something else has set the flag, a
//! later reading leaves it alone. Under GPUI's test scheduler the desktop is
//! never asked; a test that wants less motion sets the flag itself.
//!
//! Adapted from gpui-base 0.8.0's `reduce_motion.rs` (Apache-2.0, Longbridge).

use gpui::{App, Global};

/// What the desktop last asked for, as written into the flag.
#[derive(Default)]
struct Desktop {
    applied: Option<bool>,
}

impl Global for Desktop {}

/// Read the desktop's wish, and follow it from here on.
pub(crate) fn follow(cx: &mut App) {
    let on_test_scheduler = cx
        .background_executor()
        .scheduler_executor()
        .scheduler()
        .as_test()
        .is_some();
    if !on_test_scheduler {
        platform::follow(cx);
    }
}

/// One reading of the desktop's wish, written into the flag unless the app
/// set the flag since the last reading.
fn apply(reduce: bool, cx: &mut App) {
    let applied = cx
        .try_global::<Desktop>()
        .and_then(|desktop| desktop.applied);
    if cx.reduce_motion() != applied.unwrap_or(false) {
        return;
    }
    cx.set_reduce_motion(reduce);
    cx.default_global::<Desktop>().applied = Some(reduce);
}

#[cfg(target_os = "linux")]
mod platform {
    use ashpd::desktop::settings::{ReducedMotion, Settings};
    use futures::StreamExt as _;
    use gpui::App;

    /// The portal answers over D-Bus, so the first reading lands a moment
    /// after this returns, and each change after it.
    pub(super) fn follow(cx: &mut App) {
        cx.spawn(async move |cx| {
            let settings = Settings::new().await.ok()?;
            let reduces = |wish: ReducedMotion| matches!(wish, ReducedMotion::ReducedMotion);
            let now = settings.reduced_motion().await.ok()?;
            cx.update(|cx| super::apply(reduces(now), cx));
            let mut changes = settings.receive_reduced_motion_changed().await.ok()?;
            while let Some(wish) = changes.next().await {
                cx.update(|cx| super::apply(reduces(wish), cx));
            }
            Some(())
        })
        .detach();
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    pub(super) fn follow(_: &mut gpui::App) {}
}

#[cfg(test)]
mod tests {
    use super::{apply, follow};
    use gpui::TestAppContext;

    /// The desktop's wish sets the flag, and moves it again, until the app
    /// sets the flag itself; then the desktop no longer moves it.
    #[gpui::test]
    fn the_desktop_drives_the_flag_until_the_app_sets_it(cx: &mut TestAppContext) {
        cx.update(|cx| {
            apply(true, cx);
            assert!(cx.reduce_motion());
            apply(false, cx);
            assert!(!cx.reduce_motion());
            apply(true, cx);
            cx.set_reduce_motion(false);
            apply(true, cx);
            assert!(!cx.reduce_motion());
        });
    }

    /// A flag the app set before the first reading is kept.
    #[gpui::test]
    fn a_flag_set_before_the_first_reading_is_kept(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            apply(false, cx);
            assert!(cx.reduce_motion());
        });
    }

    /// Under the test scheduler the desktop is not asked.
    #[gpui::test]
    fn tests_never_ask_the_desktop(cx: &mut TestAppContext) {
        cx.update(follow);
        cx.run_until_parked();
        cx.update(|cx| assert!(!cx.reduce_motion()));
    }
}
