//! The lines a view says its state in, and the small marks set into rows and
//! lines: badges, keys, the waiting marks, a run's steps, prose.

use crate::layout::{AROUND, framed, page_at_least, section, states};
use crate::sample::{BUBBLE_W, SAMPLE_CONTEXT, SHORT, Sample, Unbound};
use gpui::{
    AnyElement, App, IntoElement as _, Keystroke, ParentElement as _, SharedString, Styled as _,
    Window, div,
};
use onehand_ui::tokens::CHROME_TEXT;
use onehand_ui::tokens::PAGE_NARROW;
use onehand_ui::{
    BadgeTone, Cut, Icon, Layout as _, Noun, StepMark, badge, count_badge, cut_line, glyph, hint,
    key_cap, key_cap_for, key_hint, label_badge, mark_slot, markdown, meta_ink, meta_line,
    problem_line, progress_ring, prompt_bubble, spinner, status_ink, status_line, step_dot,
    step_line, waiting_line,
};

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
            framed(waiting_line("Reading the issues…", cx), cx),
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

fn small(window: &Window, cx: &App) -> Vec<AnyElement> {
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
            "A short state, count or label, coloured by what it means",
            states(
                [
                    ("Neutral", BadgeTone::Neutral),
                    ("Info", BadgeTone::Info),
                    ("Success", BadgeTone::Success),
                    ("Warning", BadgeTone::Warning),
                    ("Danger", BadgeTone::Danger),
                    ("Settled", BadgeTone::Settled),
                ]
                .map(|(name, tone)| (name, badge("Review", tone).into_any_element()))
                .into_iter()
                .chain([
                    ("Label", label_badge("enhancement").into_any_element()),
                    ("Count, needed", count_badge("3", true).into_any_element()),
                    (
                        "Count",
                        count_badge("2 to review", false).into_any_element(),
                    ),
                    (
                        "Giving way",
                        div()
                            .w(crate::roles::TIGHT_W)
                            .h_flex()
                            .child(badge("A longer answer", BadgeTone::Neutral).gives_way("longer"))
                            .into_any_element(),
                    ),
                ])
                .collect(),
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
                    ("key_cap_for, bound", bound(&Sample, window, cx)),
                    ("key_cap_for, unbound", bound(&Unbound, window, cx)),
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
            "An icon from onehand's set, in the ink around it; mark_slot holds a row's mark",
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
                prompt_bubble(BUBBLE_W, CHROME_TEXT).child(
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

/// The key `action` is bound to in the storybook's context, as a key cap,
/// or the line said where nothing binds it.
fn bound(action: &dyn gpui::Action, window: &Window, cx: &App) -> AnyElement {
    match key_cap_for(action, Some(SAMPLE_CONTEXT), window) {
        Some(key) => key.into_any_element(),
        None => meta_line("Nothing binds it", cx),
    }
}

/// The lines, then the small marks, each in a section of its own.
pub(crate) fn marks(window: &Window, cx: &App) -> AnyElement {
    page_at_least(
        "Lines and marks",
        "The lines a view says its state in, and the marks set into rows and lines",
        PAGE_NARROW,
        Some(gpui::rems(BUBBLE_W.0 + AROUND.0)),
        div()
            .v_flex()
            .gap_6()
            .children(lines(cx))
            .children(small(window, cx)),
        cx,
    )
}
