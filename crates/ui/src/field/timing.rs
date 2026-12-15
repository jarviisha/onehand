//! How long a key typed into a long field takes, drawn: the input layer's
//! timing, taken before and after it is replaced. Ignored by default; run it
//! alone with `--ignored --nocapture`. A pasted prompt in the composer's own
//! field (growing from one line to eight) stands in for the longest text a
//! field here holds.

use super::{TextArea, text_area};
use gpui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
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
