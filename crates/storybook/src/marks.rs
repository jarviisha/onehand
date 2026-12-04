//! The lines a view says its state in, and the small marks set into rows and
//! lines: badges, keys, the waiting marks, a run's steps, prose.

use crate::layout::{frame, page, section, state};
use crate::sample::{SHORT, WIDE};
use gpui::{
    AnyElement, App, IntoElement as _, Keystroke, ParentElement as _, SharedString, Styled as _,
    div,
};
use onehand_ui::tokens::CHROME_TEXT;
use onehand_ui::{
    Cut, Icon, Layout as _, Noun, Paint as _, StepMark, badge, cut_line, glyph, hint, key_cap,
    key_hint, label_badge, mark_slot, markdown, meta_ink, meta_line, neutral_tint, outlined_tag,
    problem_line, progress_ring, prompt_bubble, spinner, status_ink, status_line, step_dot,
    step_line, tint, waiting_line,
};

/// A sample in its frame, as wide as the page.
fn framed(sample: impl gpui::IntoElement, cx: &App) -> AnyElement {
    frame(div().w_full().child(sample), cx)
        .w_full()
        .into_any_element()
}

/// Samples side by side, each under the name of its state.
fn states(samples: Vec<(&str, AnyElement)>, cx: &App) -> AnyElement {
    div()
        .h_flex()
        .flex_wrap()
        .items_start()
        .gap_4()
        .children(
            samples
                .into_iter()
                .map(|(label, sample)| state(label, frame(sample, cx), cx)),
        )
        .into_any_element()
}

fn lines(cx: &App) -> Vec<AnyElement> {
    let ink = status_ink(cx);
    let cut = Cut::more(12).of(Noun::new("issue", "issues"));
    vec![
        section(
            "meta_line",
            "A line that says what is not there or not yet there, in the meta ink",
            framed(meta_line("No sessions yet", cx), cx),
            cx,
        ),
        section(
            "waiting_line",
            "Content on its way: one meta line with the waiting mark",
            framed(waiting_line("Loading issues", cx), cx),
            cx,
        ),
        section(
            "problem_line",
            "A failure a person started, said once, in the danger ink",
            framed(
                problem_line("The agent stopped: connection refused", cx),
                cx,
            ),
            cx,
        ),
        section(
            "cut_line",
            "Where a list's cap bites: how many are left out",
            framed(div().children(cut_line(&cut, cx)), cx),
            cx,
        ),
        section(
            "hint",
            "A line of guidance under a field or a section",
            framed(
                hint("Press Enter to send, Shift+Enter for a new line", cx),
                cx,
            ),
            cx,
        ),
        section(
            "status_line",
            "A line in a status's ink, one per status",
            states(
                vec![
                    ("Success", status_line("Saved", ink.success)),
                    ("Warning", status_line("Changed on disk", ink.warning)),
                    ("Danger", status_line("Could not save", ink.danger)),
                ],
                cx,
            ),
            cx,
        ),
    ]
}

fn small(cx: &App) -> Vec<AnyElement> {
    let palette = cx.palette();
    let ink = status_ink(cx);
    let key = |stroke: &str| Keystroke::parse(stroke).expect("a sample key that parses");
    let steps: Vec<AnyElement> = [
        (StepMark::Done, "Plan"),
        (StepMark::Current(2), "Build"),
        (StepMark::Waiting(3), "Review"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (mark, name))| step_line(i == 0, i == 2, step_dot(mark, cx), name, cx))
    .collect();
    vec![
        section(
            "badge",
            "A short state or label in a tint's fill and ink",
            states(
                vec![
                    (
                        "Neutral",
                        badge("Draft", neutral_tint(cx)).into_any_element(),
                    ),
                    (
                        "Hue",
                        badge("Running", tint(palette.blue, cx)).into_any_element(),
                    ),
                    ("Label", label_badge("enhancement", cx).into_any_element()),
                    (
                        "Outlined",
                        outlined_tag(
                            palette.secondary,
                            palette.secondary_foreground,
                            palette.border,
                        )
                        .child("pinned")
                        .into_any_element(),
                    ),
                ],
                cx,
            ),
            cx,
        ),
        section(
            "key_cap",
            "A key as it is pressed; key_hint is the one a menu row ends on",
            states(
                vec![
                    ("Key", key_cap(key("ctrl-k")).into_any_element()),
                    ("Bare", key_cap(key("enter")).bare().into_any_element()),
                    ("Hint", key_hint(key_cap(key("escape"))).into_any_element()),
                ],
                cx,
            ),
            cx,
        ),
        section(
            "spinner",
            "The mark of work under way",
            states(
                vec![
                    ("Plain", spinner().into_any_element()),
                    ("Beside meta", spinner().beside_meta().into_any_element()),
                    (
                        "Beside chrome",
                        spinner().beside_chrome().into_any_element(),
                    ),
                ],
                cx,
            ),
            cx,
        ),
        section(
            "progress_ring",
            "How far a count has come, named for the pointer",
            states(
                [
                    ("Calm", 40., meta_ink(cx)),
                    ("Warning", 80., ink.warning),
                    ("Danger", 95., ink.danger),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (label, percent, ring_ink))| {
                    let ring = progress_ring(
                        ("marks-ring", i),
                        percent,
                        ring_ink,
                        format!("{percent}% of the context"),
                    );
                    (label, ring)
                })
                .collect(),
                cx,
            ),
            cx,
        ),
        section(
            "step_line",
            "A run's steps on one rail, each led by its step_dot",
            framed(div().v_flex().children(steps), cx),
            cx,
        ),
        section(
            "glyph",
            "An icon from the library's set, in the ink around it; mark_slot holds a row's mark",
            states(
                vec![
                    ("Glyph", glyph(Icon::Folder).into_any_element()),
                    (
                        "In a slot",
                        mark_slot(glyph(Icon::Check)).into_any_element(),
                    ),
                ],
                cx,
            ),
            cx,
        ),
        section(
            "prompt_bubble",
            "A prompt a person sent, as the transcript draws it",
            framed(
                prompt_bubble(WIDE, CHROME_TEXT).child(
                    "Rename the storybook's views so each says what it shows, then run the tests",
                ),
                cx,
            ),
            cx,
        ),
        section(
            "markdown",
            "Prose as an agent writes it: headings, lists, code",
            framed(
                markdown(
                    "marks-markdown",
                    SharedString::from(format!(
                        "### {SHORT}\n\nA paragraph with `code` and **weight**.\n\n- one\n- two\n\n```rust\nfn main() {{}}\n```"
                    )),
                ),
                cx,
            ),
            cx,
        ),
    ]
}

/// The lines, then the small marks, each in a section of its own.
pub(crate) fn marks(cx: &App) -> AnyElement {
    page(
        "marks",
        "Lines and marks",
        "The lines a view says its state in, and the marks set into rows and lines",
        div()
            .v_flex()
            .gap_10()
            .children(lines(cx))
            .children(small(cx)),
        cx,
    )
}
