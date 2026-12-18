//! Whether what moves on its own stands still, read into
//! [`App::reduce_motion`], which every entrance, scroll and spin here
//! consults. GPUI never reads the desktop's setting itself.
//!
//! The person's choice wins; until they make one, the desktop's wish holds.
//! Linux asks the XDG desktop portal's `org.freedesktop.appearance`
//! `reduced-motion` key, which GNOME and KDE back with their animation
//! switches, and follows it while the app runs. macOS reads its accessibility
//! setting and Windows its client-area animation setting, once at launch.
//! Under GPUI's test scheduler the desktop is never asked.
//!
//! Adapted from gpui-base 0.8.0's `reduce_motion.rs` (Apache-2.0, Longbridge).

use gpui::{App, Global};

/// What the desktop last asked for and what the person chose, if either.
#[derive(Default)]
struct Wishes {
    desktop: Option<bool>,
    chosen: Option<bool>,
}

impl Global for Wishes {}

/// Read the desktop's wish, and follow it from here on where the desktop
/// says when it changes.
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

/// The person's choice: hold still what moves on its own, let it move, or,
/// with none, do as the desktop asks.
pub fn choose_reduce_motion(chosen: Option<bool>, cx: &mut App) {
    cx.default_global::<Wishes>().chosen = chosen;
    settle(cx);
}

/// One reading of the desktop's wish.
fn apply(reduce: bool, cx: &mut App) {
    cx.default_global::<Wishes>().desktop = Some(reduce);
    settle(cx);
}

/// The flag as the wishes have it, every window drawn again when it moves.
fn settle(cx: &mut App) {
    let wishes = cx.default_global::<Wishes>();
    let reduce = wishes.chosen.or(wishes.desktop).unwrap_or(false);
    if cx.reduce_motion() != reduce {
        cx.set_reduce_motion(reduce);
        cx.refresh_windows();
    }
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

#[cfg(target_os = "macos")]
mod platform {
    use objc2_app_kit::NSWorkspace;

    /// The accessibility setting, read once: macOS posts no change the app
    /// listens for here.
    pub(super) fn follow(cx: &mut gpui::App) {
        let reduce = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        super::apply(reduce, cx);
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    use windows::core::BOOL;

    /// The client-area animation setting, read once: animations off is
    /// motion held still.
    pub(super) fn follow(cx: &mut gpui::App) {
        let mut animates = BOOL(0);
        // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL through
        // `pvParam` and ignores `uiParam`; the BOOL outlives the call.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&mut animates as *mut BOOL).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
            )
        };
        if read.is_ok() {
            super::apply(!animates.as_bool(), cx);
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform {
    pub(super) fn follow(_: &mut gpui::App) {}
}

#[cfg(test)]
mod tests {
    use super::{apply, choose_reduce_motion, follow};
    use gpui::TestAppContext;

    /// The desktop's wish sets the flag, and moves it again, while the
    /// person has chosen nothing.
    #[gpui::test]
    fn the_desktop_drives_the_flag_until_the_person_chooses(cx: &mut TestAppContext) {
        cx.update(|cx| {
            apply(true, cx);
            assert!(cx.reduce_motion());
            apply(false, cx);
            assert!(!cx.reduce_motion());
            apply(true, cx);
            choose_reduce_motion(Some(false), cx);
            assert!(!cx.reduce_motion());
            apply(true, cx);
            assert!(!cx.reduce_motion(), "the person's Off holds");
        });
    }

    /// A choice made before the desktop answers is kept when it does, and
    /// taking the choice back hands the flag to the desktop again.
    #[gpui::test]
    fn a_choice_holds_until_it_is_taken_back(cx: &mut TestAppContext) {
        cx.update(|cx| {
            choose_reduce_motion(Some(false), cx);
            apply(true, cx);
            assert!(!cx.reduce_motion());
            choose_reduce_motion(Some(true), cx);
            apply(false, cx);
            assert!(cx.reduce_motion(), "the person's On holds");
            choose_reduce_motion(None, cx);
            assert!(!cx.reduce_motion(), "the desktop's last wish");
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
