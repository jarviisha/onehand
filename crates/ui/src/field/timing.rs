//! How long a key typed into a long field takes, drawn. Ignored by default;
//! run it alone with `--ignored --nocapture`. A pasted prompt in the composer's own
//! field (growing from one line to eight) stands in for the longest text a
//! field here holds. The code editor's own case is the largest file it opens:
//! opened, scrolled top to bottom (the view checked to have moved) and typed
//! into at its end.

use super::{CodeBuffer, TextArea, code_buffer_view, text_area};
use gpui::{
    Context, IntoElement, ParentElement as _, Render, ScrollDelta, ScrollWheelEvent, Styled as _,
    TestAppContext, Window, div, point, px,
};
use std::time::{Duration, Instant};

/// Lines in the pasted prompt, and keys typed at its end.
const LINES: usize = 2000;
const KEYS: usize = 200;

struct Composer(TextArea);

impl Render for Composer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(800.)).child(text_area(&self.0, cx).w_full())
    }
}

fn spread(mut times: Vec<Duration>) -> (Duration, Duration) {
    times.sort();
    (times[times.len() / 2], times[times.len() - 1])
}

#[gpui::test]
#[ignore = "a timing, run alone"]
fn a_key_in_a_long_prompt(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let text: String = (0..LINES)
        .map(|i| format!("line {i}: the quick brown fox jumps over the lazy dog\n"))
        .collect();
    let (view, cx) = cx.add_window_view(|window, cx| {
        Composer(TextArea::new(window, cx, |b| {
            b.auto_grow(1, 8).default_value(text)
        }))
    });
    let area = view.read_with(cx, |view, _| view.0.clone());
    cx.update(|window, cx| {
        area.focus(window, cx);
        let end = area.value(cx).len();
        area.select(end..end, cx);
    });
    cx.run_until_parked();
    let mut times = Vec::with_capacity(KEYS);
    for _ in 0..KEYS {
        let at = Instant::now();
        cx.update(|window, cx| area.type_text("a", window, cx));
        cx.run_until_parked();
        times.push(at.elapsed());
    }
    let (median, worst) = spread(times);
    println!(
        "field timing prompt {LINES} lines: median {median:?}, worst {worst:?} over {KEYS} keys"
    );
}

/// The editor's largest file, in bytes, as the editor caps what it opens.
const FILE_BYTES: usize = 2 * 1024 * 1024;
/// Wheel steps taken over the file, each this far down.
const WHEELS: usize = 200;
const WHEEL_STEP: f32 = 2000.;

struct Editor(CodeBuffer);

impl Render for Editor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(800.)).child(code_buffer_view(&self.0, false))
    }
}

/// About eighty thousand short lines of Rust, `FILE_BYTES` long.
fn large_file() -> String {
    let unit = "/// A point on the grid, kept as two whole numbers.\n\
        #[derive(Clone, Copy, Debug, PartialEq)]\n\
        pub struct Point { x: i64, y: i64 }\n\
        \n\
        impl Point {\n\
        \x20   pub fn moved(self, by: i64) -> Self {\n\
        \x20       let text = \"moved\"; // a comment\n\
        \x20       Self { x: self.x + by, y: self.y - by * 2 }\n\
        \x20   }\n\
        }\n\n";
    unit.repeat(FILE_BYTES / unit.len())
}

#[gpui::test]
#[ignore = "a timing, run alone"]
fn the_largest_file_in_the_editor(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let text = large_file();
    let (lines, size) = (text.lines().count(), text.len());
    let at = Instant::now();
    let (view, cx) =
        cx.add_window_view(|window, cx| Editor(CodeBuffer::new(text, "rust", window, cx)));
    cx.run_until_parked();
    let opened = at.elapsed();
    let buffer = view.read_with(cx, |view, _| view.0.clone());

    let mut wheels = Vec::with_capacity(WHEELS);
    for _ in 0..WHEELS {
        let at = Instant::now();
        cx.simulate_event(ScrollWheelEvent {
            position: point(px(400.), px(400.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-WHEEL_STEP))),
            ..Default::default()
        });
        cx.run_until_parked();
        wheels.push(at.elapsed());
    }
    let scrolled = cx.update(|_, cx| buffer.0.read(cx).scroll.offset().y);
    assert!(
        scrolled < px(-WHEEL_STEP),
        "the wheels moved the view: {scrolled:?}"
    );

    cx.update(|window, cx| window.focus(&buffer.focus_handle(cx), cx));
    cx.simulate_keystrokes("ctrl-end");
    cx.run_until_parked();
    let mut keys = Vec::with_capacity(KEYS);
    for _ in 0..KEYS {
        let at = Instant::now();
        cx.simulate_input("a");
        cx.run_until_parked();
        keys.push(at.elapsed());
    }
    let typed = cx.update(|_, cx| buffer.value(cx).len()) - size;
    let (wheel, wheel_worst) = spread(wheels);
    let (key, key_worst) = spread(keys);
    println!(
        "editor timing {lines} lines: opened {opened:?}; wheel median {wheel:?}, worst \
         {wheel_worst:?} over {WHEELS}; key median {key:?}, worst {key_worst:?} over {KEYS} \
         ({typed} bytes typed)"
    );
}
