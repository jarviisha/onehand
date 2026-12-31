use super::{foreground_busy, stream_tab};
use gpui::{TestAppContext, px};
use std::cell::Cell;
use std::rc::Rc;

/// A shell at its prompt is its own foreground group; a command in front
/// is a different one; and a terminal that will not say is neither.
#[test]
fn busy_is_a_foreground_group_other_than_the_shell() {
    assert_eq!(foreground_busy(Some(100), Some(100)), Some(false));
    assert_eq!(foreground_busy(Some(100), Some(240)), Some(true));
    assert_eq!(foreground_busy(Some(100), None), None);
    assert_eq!(foreground_busy(None, Some(240)), None);
}

/// What the reader gives reaches the grid, and its end is the tab's exit,
/// told once. A tab fed by a stream has no process here.
#[gpui::test]
#[expect(
    clippy::disallowed_methods,
    reason = "the stream needs some ink, and which one does not matter"
)]
fn a_stream_tab_shows_what_its_reader_gives_and_exits_at_eof(cx: &mut TestAppContext) {
    // The reader runs on a thread of its own, and a wake from it is activity
    // the test executor refuses unless parking is allowed.
    cx.executor().allow_parking();
    cx.update(onehand_ui::init);
    let exits = Rc::new(Cell::new(0));
    let tab = cx.update(|cx| {
        let exits = exits.clone();
        stream_tab(
            "sh".into(),
            std::io::Cursor::new(b"hello".to_vec()),
            std::io::sink(),
            |_, _| {},
            px(14.),
            gpui::black(),
            cx,
            move |_, _| exits.set(exits.get() + 1),
        )
    });
    let view = tab.view().clone();
    onehand_ui::add_root_window(cx, |_, _| view.clone());
    let start = std::time::Instant::now();
    while exits.get() == 0 && start.elapsed() < std::time::Duration::from_secs(5) {
        cx.run_until_parked();
        std::thread::yield_now();
    }
    cx.run_until_parked();
    assert_eq!(exits.get(), 1);
    cx.update(|cx| assert!(view.read(cx).row_text(0).contains("hello")));
    assert_eq!(tab.process_id(), None);
}

/// A locked tab's writer drops what it is given, and passes it on again
/// once unlocked.
#[test]
fn a_locked_writer_drops_what_is_typed() {
    use std::io::Write as _;
    use std::sync::{Arc, Mutex};
    struct Sink(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let got = Arc::new(Mutex::new(Vec::new()));
    let (mut writer, shut) = super::gated(Sink(got.clone()));
    writer.write_all(b"a").unwrap();
    shut.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(writer.write(b"rm -rf\r").unwrap(), 7);
    shut.store(false, std::sync::atomic::Ordering::Relaxed);
    writer.write_all(b"b").unwrap();
    assert_eq!(&*got.lock().unwrap(), b"ab");
}

/// A grid drawn from a cache, as a dock draws its panels, hears focus go to
/// a dialog and come back when Escape closes it: the child that asked for
/// focus reports is told both.
#[gpui::test]
#[expect(
    clippy::disallowed_methods,
    reason = "the stream needs some ink, and which one does not matter"
)]
fn a_grid_hears_focus_come_back_from_a_dialog(cx: &mut TestAppContext) {
    use gpui::{
        AppContext as _, FocusHandle, IntoElement, ParentElement as _, Render, Styled as _,
    };
    use std::sync::{Arc, Mutex};
    struct Sink(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    struct Holder {
        grid: gpui::AnyView,
        other: FocusHandle,
    }
    impl Render for Holder {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            use gpui::InteractiveElement as _;
            gpui::div()
                .size_full()
                .child(gpui::div().track_focus(&self.other).size_4())
                .child(
                    self.grid
                        .clone()
                        .cached(gpui::StyleRefinement::default().size_full()),
                )
        }
    }
    cx.executor().allow_parking();
    cx.update(onehand_ui::init);
    let written = Arc::new(Mutex::new(Vec::new()));
    let exits = Rc::new(Cell::new(0));
    let tab = cx.update(|cx| {
        let exits = exits.clone();
        stream_tab(
            "sh".into(),
            std::io::Cursor::new(b"\x1b[?1004h".to_vec()),
            Sink(written.clone()),
            |_, _| {},
            px(14.),
            gpui::black(),
            cx,
            move |_, _| exits.set(exits.get() + 1),
        )
    });
    let view = tab.view().clone();
    let other = cx.update(|cx| cx.focus_handle());
    let window = onehand_ui::add_root_window(cx, |_, cx| {
        cx.new(|_| Holder {
            grid: view.clone().into(),
            other: other.clone(),
        })
    });
    // Focus is only had in the window in front.
    window
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
    let start = std::time::Instant::now();
    while exits.get() == 0 && start.elapsed() < std::time::Duration::from_secs(5) {
        cx.run_until_parked();
        std::thread::yield_now();
    }
    let focus = |cx: &mut TestAppContext, grid: bool| {
        window
            .update(cx, |_, window, cx| {
                let handle = match grid {
                    true => view.read(cx).focus_handle().clone(),
                    false => other.clone(),
                };
                window.focus(&handle, cx);
            })
            .unwrap();
        cx.run_until_parked();
    };
    focus(cx, true);
    // What the app's keymap leaves Tab to the program by.
    let contexts = window
        .update(cx, |_, window, _| window.context_stack())
        .unwrap();
    assert!(contexts.iter().any(|at| at.contains(super::GRID_CONTEXT)));
    written.lock().unwrap().clear();
    window
        .update(cx, |_, window, cx| {
            use onehand_ui::Overlays as _;
            window.open_dialog(onehand_ui::DialogRole::Question, cx, |dialog, _, _| {
                dialog.child("Rename")
            })
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(&*written.lock().unwrap(), b"\x1b[O", "told focus went");
    written.lock().unwrap().clear();
    let mut vcx = gpui::VisualTestContext::from_window(window, cx);
    vcx.simulate_keystrokes("escape");
    vcx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    vcx.run_until_parked();
    assert_eq!(&*written.lock().unwrap(), b"\x1b[I", "told focus came back");
}
