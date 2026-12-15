//! How long Markdown takes as it streams in and is scrolled, drawn. Ignored by
//! default; run it alone with `--ignored --nocapture`. A long answer streamed
//! line by line, with a long fenced block in it, stands in for a reply arriving
//! in a long conversation; a table of the most rows a table view shows, streamed
//! row by row and then scrolled, for the largest table.

use super::{MarkdownState, markdown_view};
use gpui::{
    Context, IntoElement, ParentElement as _, Render, ScrollDelta, ScrollWheelEvent, Styled as _,
    TestAppContext, Window, div, point, px,
};
use std::time::{Duration, Instant};

/// Lines in the streamed answer, and lines of code in its fenced block.
const ANSWER_LINES: usize = 2000;
const BOX_LINES: usize = 400;
/// Rows in the table, and wheel steps taken over it.
const TABLE_ROWS: usize = 1000;
const WHEELS: usize = 200;
const WHEEL_STEP: f32 = 400.;

struct Doc(MarkdownState);

impl Render for Doc {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(800.)).child(
            markdown_view(&self.0)
                .scrollable(true)
                .selectable(true)
                .size_full(),
        )
    }
}

fn spread(mut times: Vec<Duration>) -> (Duration, Duration) {
    times.sort();
    (times[times.len() / 2], times[times.len() - 1])
}

/// The answer's lines, each ending in a line break: prose, a list, then the
/// fenced block, then prose again.
fn answer() -> Vec<String> {
    let mut lines = Vec::with_capacity(ANSWER_LINES);
    let prose = ANSWER_LINES - BOX_LINES - 2;
    for i in 0..prose / 2 {
        lines.push(match i % 10 {
            0 => format!("## Part {i}\n"),
            1..=3 => format!("- item {i} with `inline code` and **strong** words\n"),
            4 => "\n".to_string(),
            _ => format!("Paragraph line {i}: the quick brown fox jumps over the lazy dog.\n"),
        });
    }
    lines.push("```rust\n".to_string());
    for i in 0..BOX_LINES {
        lines.push(format!(
            "    let value_{i} = compute({i}, \"text\"); // note\n"
        ));
    }
    lines.push("```\n".to_string());
    while lines.len() < ANSWER_LINES {
        let i = lines.len();
        lines.push(format!(
            "Closing line {i}: the quick brown fox jumps over the lazy dog.\n"
        ));
    }
    lines
}

#[gpui::test]
#[ignore = "a timing, run alone"]
fn a_long_answer_streamed_in(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let lines = answer();
    let (view, cx) = cx.add_window_view(|_, cx| Doc(MarkdownState::new("", cx)));
    let state = view.read_with(cx, |view, _| view.0.clone());
    cx.run_until_parked();
    let mut times = Vec::with_capacity(lines.len());
    for line in &lines {
        let at = Instant::now();
        cx.update(|_, cx| state.push_str(line, cx));
        cx.run_until_parked();
        times.push(at.elapsed());
    }
    let total: Duration = times.iter().sum();
    let (median, worst) = spread(times);
    println!(
        "prose timing answer {ANSWER_LINES} lines ({BOX_LINES} in a fence): median {median:?}, \
         worst {worst:?}, total {total:?} per line pushed"
    );
}

#[gpui::test]
#[ignore = "a timing, run alone"]
fn the_largest_table_streamed_and_scrolled(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| {
        Doc(MarkdownState::new(
            "| name | kind | size | note |\n| --- | --- | ---: | --- |\n",
            cx,
        ))
    });
    let state = view.read_with(cx, |view, _| view.0.clone());
    cx.run_until_parked();
    let mut rows = Vec::with_capacity(TABLE_ROWS);
    for i in 0..TABLE_ROWS {
        let row = format!(
            "| file_{i}.rs | `source` | {} | row {i} of the table |\n",
            i * 37
        );
        let at = Instant::now();
        cx.update(|_, cx| state.push_str(&row, cx));
        cx.run_until_parked();
        rows.push(at.elapsed());
    }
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
    let (row, row_worst) = spread(rows);
    let (wheel, wheel_worst) = spread(wheels);
    println!(
        "prose timing table {TABLE_ROWS} rows: row median {row:?}, worst {row_worst:?}; wheel \
         median {wheel:?}, worst {wheel_worst:?} over {WHEELS}"
    );
}
